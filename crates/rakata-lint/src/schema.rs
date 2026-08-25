//! Generic validation engine for GFF field schemas.
//!
//! [`validate_schema`] walks a parsed [`GffStruct`] against a [`Field`] slice,
//! producing diagnostics for type mismatches, missing required fields,
//! unrecognized fields, out-of-bounds values and fields the engine never
//! reads. Where a field's shape names children the walk recurses into them.

use std::collections::BTreeMap;

use rakata_formats::gff::{GffLabel, GffPath, GffPathSegment, GffStruct, GffValue};
use rakata_formats::schema::{gff_value_type, Constraint, Field, GffScalar, GffType, Life, Shape};

use crate::diagnostic::{LintDiagnostic, Severity};

/// Validate a [`GffStruct`] against a field schema.
///
/// Returns diagnostics for:
/// - **Type mismatches** (`SCHEMA-001`): field exists but has wrong GFF type.
/// - **Missing required fields** (`SCHEMA-002`): required field not present.
/// - **Unrecognized fields** (`SCHEMA-003`): field not in schema (may be
///   toolset-only, K2, or a typo).
/// - **Constraint bounds** (`SCHEMA-004`): numeric value outside the
///   `RangeInt` or `RangeFloat` constraint declared on the schema entry.
/// - **Dead fields** (`SCHEMA-005`): field is declared but the engine never
///   reads it, so setting it has no effect. See [`dead_field_note`].
///
/// Where a field's shape names children, validation recurses: a list validates
/// each element against the element schema, a struct validates the inner
/// struct against the child schema.
///
/// The `path` parameter builds dot-notation paths for nested diagnostics
/// (e.g., `"ClassList[0].Class"`). Pass `""` for the root struct.
pub fn validate_schema(root: &GffStruct, schema: &[Field], path: &GffPath) -> Vec<LintDiagnostic> {
    collapse_dead_fields(walk(root, &[schema], &[], path))
}

/// The GFF type a shape says the field holds.
fn expected_type(shape: &Shape) -> GffType {
    match shape {
        Shape::Scalar(ty) => *ty,
        Shape::Struct { .. } => GffType::Struct,
        Shape::List { .. } => GffType::List,
    }
}

/// The element schema for a list found on `owner`, arm resolved where it splits.
///
/// A split list's elements carry the shared block plus whichever arm the
/// selector picks, and the selector is a sibling of the list rather than a
/// field of an element. Reading it off `owner` is what lets a GIT saved-form
/// element avoid being reported unrecognized field by field.
///
/// The selector is read exactly as the view reads it: any value a `bool`
/// accepts, absent meaning clear. Diverging here would make the lint disagree
/// with the reader about which arm a file is in, which is worse than not
/// resolving it at all.
fn element_parts<'a>(
    owner: &GffStruct,
    element: &'a [&'static [Field]],
    split: Option<&'a rakata_formats::schema::Split>,
) -> (Vec<&'a [Field]>, Vec<&'a [Field]>) {
    let mut parts: Vec<&[Field]> = element.to_vec();
    let Some(split) = split else {
        return (parts, Vec::new());
    };
    let set = owner
        .field(split.selector.as_str())
        .and_then(<bool as GffScalar>::from_gff_value)
        .unwrap_or(false);
    let (chosen, other) = if set {
        (split.when_set, split.when_clear)
    } else {
        (split.when_clear, split.when_set)
    };
    parts.extend(chosen);
    (parts, other.to_vec())
}

/// Whether a value falls outside the bounds its entry declares.
///
/// Only the widths the schema's own constraints use. A 64-bit value has no
/// declared constraint anywhere, so widening it here would add a comparison
/// nothing reaches rather than coverage.
fn out_of_bounds(constraint: &Constraint, value: &GffValue) -> Option<String> {
    let int = |v: i64| match constraint {
        Constraint::RangeInt(min, max) if v < *min || v > *max => {
            Some(format!("value {v} out of bounds [{min}, {max}]"))
        }
        _ => None,
    };
    let float = |v: f64| match constraint {
        Constraint::RangeFloat(min, max) if v < *min || v > *max => {
            Some(format!("value {v} out of bounds [{min}, {max}]"))
        }
        _ => None,
    };
    match value {
        GffValue::UInt8(v) => int(i64::from(*v)),
        GffValue::Int8(v) => int(i64::from(*v)),
        GffValue::UInt16(v) => int(i64::from(*v)),
        GffValue::Int16(v) => int(i64::from(*v)),
        GffValue::UInt32(v) => int(i64::from(*v)),
        GffValue::Int32(v) => int(i64::from(*v)),
        GffValue::Single(v) => float(f64::from(*v)),
        GffValue::Double(v) => float(*v),
        _ => None,
    }
}

/// The walk itself, emitting one diagnostic per occurrence.
///
/// Recurses into itself rather than into [`validate_schema`], so the
/// aggregation runs exactly once over the whole tree instead of once per
/// nesting level.
///
/// Takes the schema in parts, because a type's own fields and a flattened
/// child's are separate slices and a label may sit in either.
fn walk(
    root: &GffStruct,
    parts: &[&[Field]],
    other_arm: &[&[Field]],
    path: &GffPath,
) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();
    let declared = |label: &str| {
        parts
            .iter()
            .flat_map(|p| p.iter())
            .find(|f| f.label == label)
    };
    let in_other_arm = |label: &str| {
        other_arm
            .iter()
            .flat_map(|p| p.iter())
            .any(|f| f.label == label)
    };

    for field in &root.fields {
        let field_path = path.then(GffPathSegment::Field(field.label));

        let Some(expected) = declared(field.label.as_str()) else {
            // A label the other arm declares is recognized, so SCHEMA-003 is
            // the wrong answer for it: that rule means "not in the schema at
            // all". A templated door placement carrying `Tag` is the standing
            // example. The engine's door loader reads a tag off the blueprint
            // and never off the placement, and calling the label unrecognized
            // would tell an author it is a typo when it is a field that will
            // be ignored.
            //
            // The reason is written from what is known here rather than taken
            // from the other arm's `Life`. That declaration is a measurement
            // at the other arm's path, and this is a different path.
            if in_other_arm(field.label.as_str()) {
                diagnostics.push(LintDiagnostic {
                    rule_id: "SCHEMA-005",
                    fields: vec![field_path],
                    severity: Severity::Info,
                    message: "field belongs to the other form of this list, which the file's \
                              selector did not choose, so nothing reads it here"
                        .into(),
                });
                continue;
            }
            // Field not in schema - may be toolset-only, K2, or a typo.
            diagnostics.push(LintDiagnostic {
                rule_id: "SCHEMA-003",
                fields: vec![field_path],
                severity: Severity::Info,
                message: "field not recognized by K1 engine".into(),
            });
            continue;
        };

        // Recognized, which is not the same as consumed. A field the engine
        // never reads is the one an author is most likely to set and least
        // likely to learn anything from, since the result is silence rather
        // than an error.
        if let Some(reason) = dead_field_note(expected.life) {
            diagnostics.push(LintDiagnostic {
                rule_id: "SCHEMA-005",
                fields: vec![field_path.clone()],
                severity: Severity::Info,
                message: reason,
            });
        }

        let actual_type = gff_value_type(&field.value);
        let wanted = expected_type(&expected.shape);
        if actual_type != wanted {
            diagnostics.push(LintDiagnostic {
                rule_id: "SCHEMA-001",
                fields: vec![field_path.clone()],
                severity: Severity::Warning,
                message: format!(
                    "expected {} but found {}",
                    wanted.name(),
                    actual_type.name()
                ),
            });
            continue;
        }

        if let Some(constraint) = &expected.constraint {
            if let Some(message) = out_of_bounds(constraint, &field.value) {
                diagnostics.push(LintDiagnostic {
                    rule_id: "SCHEMA-004",
                    fields: vec![field_path.clone()],
                    severity: Severity::Warning,
                    message,
                });
            }
        }

        match (&expected.shape, &field.value) {
            (Shape::Struct { fields }, GffValue::Struct(inner)) => {
                let child: Vec<&[Field]> = fields.to_vec();
                diagnostics.extend(walk(inner, &child, &[], &field_path));
            }
            (Shape::List { element, split, .. }, GffValue::List(elements)) => {
                let (child, other) = element_parts(root, element, split.as_ref());
                for (i, element) in elements.iter().enumerate() {
                    let elem_path = field_path.then(GffPathSegment::Index(i));
                    diagnostics.extend(walk(element, &child, &other, &elem_path));
                }
            }
            // A scalar has no children, and the mismatched pairings were
            // already reported above and skipped.
            _ => {}
        }
    }

    for entry in parts.iter().flat_map(|p| p.iter()) {
        if entry.required && root.field(entry.label.as_str()).is_none() {
            let field_path = path.then(GffPathSegment::Field(entry.label));
            diagnostics.push(LintDiagnostic {
                rule_id: "SCHEMA-002",
                fields: vec![field_path],
                severity: Severity::Warning,
                message: format!(
                    "required {} field missing",
                    expected_type(&entry.shape).name()
                ),
            });
        }
    }

    diagnostics
}

/// Folds the per-occurrence dead-field hits into one diagnostic per field.
///
/// A dead field is a property of the field, not of each struct carrying it,
/// and the dead ones are exactly the labels vanilla repeats: a dialogue holds
/// a `Comment` on every entry and every reply. One diagnostic per occurrence
/// buries every other rule under thousands of copies of one sentence.
///
/// The key is the label together with the reason, which is what the two
/// halves of the question actually are. Paths sharing a label and a reason
/// are one finding said twice, so `EntryList[].Comment` and
/// `ReplyList[].Comment` fold: same toolset field, same reason. Paths sharing
/// a label and differing in reason are two findings, so
/// `Door List[].Description` and `WaypointList[].Description` do not: one is
/// a blueprint value the instance path never reads back, the other has no
/// source at all because a waypoint resolves no template.
///
/// Keying on the path instead would split the first pair for nothing; keying
/// on the label alone would merge the second and discard a reason.
///
/// Every occurrence path is kept in `fields`, so nothing is lost: a caller
/// that wants them all has them, and one that wants a summary reads the count
/// off the message. The fold is per call, and a call is one resource, so two
/// files carrying the same dead field stay two diagnostics.
fn collapse_dead_fields(diagnostics: Vec<LintDiagnostic>) -> Vec<LintDiagnostic> {
    let mut out: Vec<LintDiagnostic> = Vec::with_capacity(diagnostics.len());
    // Label -> index into `out`, so the surviving order matches where each
    // label was first seen rather than an arbitrary map order.
    let mut seen: BTreeMap<(String, String), usize> = BTreeMap::new();

    for diagnostic in diagnostics {
        if diagnostic.rule_id != "SCHEMA-005" {
            out.push(diagnostic);
            continue;
        }
        let label = diagnostic
            .fields
            .first()
            .and_then(leaf_label)
            .map(GffLabel::to_string)
            .unwrap_or_default();
        // The message carries the reason verbatim, so keying on it splits two
        // paths that share a label and differ in why they are dead.
        let key = (label, diagnostic.message.clone());
        match seen.get(&key) {
            Some(&index) => out[index].fields.extend(diagnostic.fields),
            None => {
                seen.insert(key, out.len());
                out.push(diagnostic);
            }
        }
    }

    for index in seen.into_values() {
        let occurrences = out[index].fields.len();
        if occurrences > 1 {
            out[index].message = format!("{} ({occurrences} occurrences)", out[index].message);
        }
    }
    out
}

/// The label a path ends at, ignoring any trailing list index.
///
/// Read off the segments rather than by splitting a rendered path, which is
/// what an address being a value rather than a string buys.
fn leaf_label(path: &GffPath) -> Option<&GffLabel> {
    path.segments()
        .iter()
        .rev()
        .find_map(|segment| match segment {
            GffPathSegment::Field(label) => Some(label),
            GffPathSegment::Index(_) => None,
        })
}

/// **SCHEMA-005 (Dead Field):** what to say about a field the engine never
/// reads, or `None` for a live one.
///
/// Two kinds, because the advice differs. A `ReadOnlyDead` field is one an
/// author can set and be misled by, so the message is about the edit having no
/// effect. A `WriteOnlyDead` field is one the engine emitted itself, so the
/// author did not put it there and the message says that instead of implying
/// they did.
///
/// Both are `Info`. Nothing is broken: the file is valid, the engine loads it,
/// and the only cost is a change that does not take. That is worth surfacing
/// and not worth interrupting anyone over.
fn dead_field_note(life: Life) -> Option<String> {
    match life {
        Life::Live | Life::Unexamined => None,
        Life::ReadOnlyDead(reason) => Some(format!(
            "field is never read by the K1 engine, so setting it has no effect: {reason}"
        )),
        Life::WriteOnlyDead(reason) => Some(format!(
            "field is written by the K1 engine and never read back, so editing it has no effect: \
             {reason}"
        )),
    }
}

#[cfg(test)]
mod tests {
    //! The schemas here are synthetic: they exercise the rules, and their
    //! labels and flags carry no claim about K1. In particular a fixture
    //! marking `Tag` as `required` is testing that SCHEMA-002 fires on an
    //! absent required field, not asserting that the engine mishandles a
    //! creature with no tag. No production schema sets `required` yet, so
    //! nothing here can be read as an example of when to.

    use super::*;
    use rakata_formats::gff::GffLabel;
    use rakata_formats::gff::{GffField, GffLocalizedString};
    use rakata_formats::gff_label;
    use rakata_formats::schema::{Absent, ElementId, Silence, Split, Substitute};

    /// One synthetic entry, with the axes no rule here reads already filled.
    ///
    /// Only five of the eight say anything to this validator: the label, the
    /// shape, `life`, `required` and `constraint`. The absent-value axes are
    /// set to the state meaning nobody looked, which is the honest filler for
    /// a fixture making no claim about K1, and callers override the rest with
    /// `..entry(..)`.
    const fn entry(label: GffLabel, shape: Shape) -> Field {
        Field {
            label,
            shape,
            life: Life::Unexamined,
            absent: Absent::Silent(Silence::Unexamined, Substitute::NoValue),
            required: false,
            constraint: None,
            omission: None,
            modelled: true,
        }
    }

    fn make_struct(fields: Vec<(&str, GffValue)>) -> GffStruct {
        GffStruct {
            struct_id: -1,
            fields: fields
                .into_iter()
                .map(|(label, value)| GffField {
                    label: label
                        .try_into()
                        .expect("schema keys are statically bound to valid lengths"),
                    value,
                })
                .collect(),
        }
    }

    #[test]
    fn type_mismatch_detected() {
        let schema = &[Field {
            ..entry(gff_label!("Tag"), Shape::Scalar(GffType::String))
        }];
        // Put a DWORD where CExoString is expected.
        let root = make_struct(vec![("Tag", GffValue::UInt32(42))]);
        let diags = validate_schema(&root, schema, &GffPath::default());

        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "SCHEMA-001");
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Tag".to_string()]
        );
        assert_eq!(diags[0].severity, Severity::Warning);
    }

    #[test]
    fn correct_type_produces_no_diagnostic() {
        let schema = &[Field {
            ..entry(gff_label!("Tag"), Shape::Scalar(GffType::String))
        }];
        let root = make_struct(vec![("Tag", GffValue::String("hello".into()))]);
        let diags = validate_schema(&root, schema, &GffPath::default());

        assert!(diags.is_empty());
    }

    #[test]
    fn missing_required_field_detected() {
        let schema = &[Field {
            required: true,
            ..entry(gff_label!("Tag"), Shape::Scalar(GffType::String))
        }];
        let root = make_struct(vec![]);
        let diags = validate_schema(&root, schema, &GffPath::default());

        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "SCHEMA-002");
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Tag".to_string()]
        );
    }

    #[test]
    fn missing_optional_field_ok() {
        let schema = &[Field {
            ..entry(gff_label!("Tag"), Shape::Scalar(GffType::String))
        }];
        let root = make_struct(vec![]);
        let diags = validate_schema(&root, schema, &GffPath::default());

        assert!(diags.is_empty());
    }

    #[test]
    fn dead_field_reported_separately_from_an_unrecognized_one() {
        // The two used to be indistinguishable, because a dead label left out
        // of the schema is exactly what SCHEMA-003 fires on. Declaring it
        // moves it here, where the message can say what the engine does
        // instead of implying the label is unknown.
        let schema = &[
            Field {
                life: Life::ReadOnlyDead("test reason"),
                ..entry(gff_label!("Tag"), Shape::Scalar(GffType::String))
            },
            Field {
                life: Life::WriteOnlyDead("the engine assigns it at load"),
                ..entry(gff_label!("ObjectId"), Shape::Scalar(GffType::UInt32))
            },
        ];
        let root = make_struct(vec![
            ("Tag", GffValue::String("mydoor".into())),
            ("ObjectId", GffValue::UInt32(4)),
        ]);
        let diags = validate_schema(&root, schema, &GffPath::default());

        assert_eq!(diags.len(), 2);
        for diagnostic in &diags {
            assert_eq!(diagnostic.rule_id, "SCHEMA-005");
            assert_eq!(diagnostic.severity, Severity::Info);
        }
        // The two dead kinds do not get the same sentence: one is the
        // author's edit going nowhere, the other is the engine's own output.
        assert!(diags[0].message.contains("setting it has no effect"));
        assert!(diags[1].message.contains("written by the K1 engine"));
    }

    #[test]
    fn dead_fields_fold_on_a_shared_reason_and_split_on_a_different_one() {
        // Both halves of the key, because a key can be load-bearing on one
        // side and decorative on the other. Same label and same reason is one
        // finding said twice and must fold; same label and a different reason
        // is two findings and must not, or the surviving diagnostic tells an
        // author the wrong thing about one of them.
        const SHARED: &str = "the label string is not in the engine binary";
        const OTHER: &str = "a waypoint resolves no template, so it has no source at all";

        const fn dead(reason: &'static str) -> Field {
            Field {
                life: Life::ReadOnlyDead(reason),
                ..entry(gff_label!("Description"), Shape::Scalar(GffType::String))
            }
        }
        const DOORS: &[Field] = &[dead(SHARED)];
        const TRIGGERS: &[Field] = &[dead(SHARED)];
        const WAYPOINTS: &[Field] = &[dead(OTHER)];

        const fn list(label: GffLabel, element: &'static [&'static [Field]]) -> Field {
            entry(
                label,
                Shape::List {
                    element,
                    element_id: ElementId::Positional,
                    split: None,
                },
            )
        }
        let schema = &[
            list(gff_label!("DoorList"), &[DOORS]),
            list(gff_label!("TriggerList"), &[TRIGGERS]),
            list(gff_label!("WaypointList"), &[WAYPOINTS]),
        ];

        let element = || make_struct(vec![("Description", GffValue::String("x".into()))]);
        let mut root = GffStruct::new(0);
        root.push_field(
            gff_label!("DoorList"),
            GffValue::List(vec![element(), element()]),
        );
        root.push_field(gff_label!("TriggerList"), GffValue::List(vec![element()]));
        root.push_field(gff_label!("WaypointList"), GffValue::List(vec![element()]));

        let diags = validate_schema(&root, schema, &GffPath::default());
        assert_eq!(
            diags.len(),
            2,
            "the two paths sharing a reason fold; the third splits"
        );

        let folded = diags
            .iter()
            .find(|d| d.message.contains(SHARED))
            .expect("the shared reason reports once");
        assert_eq!(
            folded
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec![
                "DoorList[0].Description".to_string(),
                "DoorList[1].Description".to_string(),
                "TriggerList[0].Description".to_string(),
            ],
            "list elements and separate paths with one reason all fold together"
        );
        assert!(folded.message.contains("(3 occurrences)"));

        let split = diags
            .iter()
            .find(|d| d.message.contains(OTHER))
            .expect("the different reason keeps its own diagnostic and its own text");
        assert_eq!(
            split
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["WaypointList[0].Description".to_string()]
        );
    }

    /// A label from the arm the selector did not pick is recognized.
    ///
    /// The standing example is a templated door placement carrying `Tag`: the
    /// engine's templated loader takes the tag off the blueprint and never off
    /// the placement, so the label is real, ignored, and not a typo.
    /// SCHEMA-003 means "not in the schema at all", so answering with it here
    /// would tell an author to go looking for a misspelling.
    #[test]
    fn a_label_from_the_unselected_arm_is_dead_rather_than_unrecognized() {
        const SHARED: &[Field] = &[entry(
            gff_label!("XPosition"),
            Shape::Scalar(GffType::Single),
        )];
        const TEMPLATED: &[Field] = &[entry(
            gff_label!("TemplateResRef"),
            Shape::Scalar(GffType::ResRef),
        )];
        const SAVED: &[Field] = &[entry(gff_label!("Tag"), Shape::Scalar(GffType::String))];

        let schema = &[
            entry(gff_label!("UseTemplates"), Shape::Scalar(GffType::UInt8)),
            entry(
                gff_label!("Door List"),
                Shape::List {
                    element: &[SHARED],
                    element_id: ElementId::Fixed(8),
                    split: Some(Split {
                        selector: gff_label!("UseTemplates"),
                        when_set: &[TEMPLATED],
                        when_clear: &[SAVED],
                    }),
                },
            ),
        ];

        // A templated placement, so `Tag` sits in the arm not chosen.
        let mut root = GffStruct::new(0);
        root.push_field(gff_label!("UseTemplates"), GffValue::UInt8(1));
        root.push_field(
            gff_label!("Door List"),
            GffValue::List(vec![make_struct(vec![
                ("XPosition", GffValue::Single(1.0)),
                ("Tag", GffValue::String("door01".into())),
            ])]),
        );

        let diags = validate_schema(&root, schema, &GffPath::default());

        assert_eq!(diags.len(), 1, "got {diags:?}");
        assert_eq!(diags[0].rule_id, "SCHEMA-005");
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Door List[0].Tag".to_string()]
        );
        assert!(
            diags[0].message.contains("other form of this list"),
            "the message has to say why: {}",
            diags[0].message
        );
    }

    /// And the same label in the arm the selector did pick is just checked.
    ///
    /// Without this, routing every miss to SCHEMA-005 would pass the test
    /// above while making the arm resolution decorative.
    #[test]
    fn the_selected_arm_is_the_one_that_resolves() {
        const SHARED: &[Field] = &[entry(
            gff_label!("XPosition"),
            Shape::Scalar(GffType::Single),
        )];
        const TEMPLATED: &[Field] = &[entry(
            gff_label!("TemplateResRef"),
            Shape::Scalar(GffType::ResRef),
        )];
        const SAVED: &[Field] = &[entry(gff_label!("Tag"), Shape::Scalar(GffType::String))];

        let schema = &[
            entry(gff_label!("UseTemplates"), Shape::Scalar(GffType::UInt8)),
            entry(
                gff_label!("Door List"),
                Shape::List {
                    element: &[SHARED],
                    element_id: ElementId::Fixed(8),
                    split: Some(Split {
                        selector: gff_label!("UseTemplates"),
                        when_set: &[TEMPLATED],
                        when_clear: &[SAVED],
                    }),
                },
            ),
        ];

        // A saved placement, so `Tag` is in the chosen arm and says nothing.
        let mut root = GffStruct::new(0);
        root.push_field(gff_label!("UseTemplates"), GffValue::UInt8(0));
        root.push_field(
            gff_label!("Door List"),
            GffValue::List(vec![make_struct(vec![(
                "Tag",
                GffValue::String("door01".into()),
            )])]),
        );

        assert!(
            validate_schema(&root, schema, &GffPath::default()).is_empty(),
            "the chosen arm declares Tag, so there is nothing to report"
        );
    }

    #[test]
    fn a_single_dead_occurrence_carries_no_count_suffix() {
        let schema = &[Field {
            life: Life::ReadOnlyDead("test reason"),
            ..entry(gff_label!("Tag"), Shape::Scalar(GffType::String))
        }];
        let root = make_struct(vec![("Tag", GffValue::String("x".into()))]);
        let diags = validate_schema(&root, schema, &GffPath::default());

        assert_eq!(diags.len(), 1);
        assert!(!diags[0].message.contains("occurrences"));
    }

    #[test]
    fn a_live_field_produces_no_dead_diagnostic() {
        let schema = &[Field {
            ..entry(gff_label!("Tag"), Shape::Scalar(GffType::String))
        }];
        let root = make_struct(vec![("Tag", GffValue::String("ok".into()))]);
        assert!(validate_schema(&root, schema, &GffPath::default()).is_empty());
    }

    #[test]
    fn unrecognized_field_reported() {
        let schema = &[Field {
            ..entry(gff_label!("Tag"), Shape::Scalar(GffType::String))
        }];
        let root = make_struct(vec![
            ("Tag", GffValue::String("ok".into())),
            ("UnknownField", GffValue::UInt8(1)),
        ]);
        let diags = validate_schema(&root, schema, &GffPath::default());

        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "SCHEMA-003");
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["UnknownField".to_string()]
        );
        assert_eq!(diags[0].severity, Severity::Info);
    }

    #[test]
    fn localized_string_type_check() {
        let schema = &[Field {
            ..entry(
                gff_label!("LocalizedName"),
                Shape::Scalar(GffType::LocalizedString),
            )
        }];
        let root = make_struct(vec![(
            "LocalizedName",
            GffValue::LocalizedString(GffLocalizedString {
                string_ref: (-1i32).into(),
                substrings: vec![],
            }),
        )]);
        let diags = validate_schema(&root, schema, &GffPath::default());

        assert!(diags.is_empty());
    }

    #[test]
    fn multiple_issues_collected() {
        let schema = &[
            Field {
                required: true,
                ..entry(gff_label!("Tag"), Shape::Scalar(GffType::String))
            },
            Field {
                ..entry(gff_label!("Appearance"), Shape::Scalar(GffType::UInt8))
            },
        ];
        // Tag missing (required), Appearance wrong type, Bonus unrecognized.
        let root = make_struct(vec![
            ("Appearance", GffValue::UInt32(999)),
            ("Bonus", GffValue::Int32(5)),
        ]);
        let diags = validate_schema(&root, schema, &GffPath::default());

        assert_eq!(diags.len(), 3);
        let rule_ids: Vec<&str> = diags.iter().map(|d| d.rule_id).collect();
        assert!(rule_ids.contains(&"SCHEMA-001")); // Appearance type mismatch
        assert!(rule_ids.contains(&"SCHEMA-002")); // Tag missing
        assert!(rule_ids.contains(&"SCHEMA-003")); // Bonus unrecognized
    }

    #[test]
    fn recurses_into_list_children() {
        const CHILD_SCHEMA: &[Field] = &[Field {
            ..entry(gff_label!("Sound"), Shape::Scalar(GffType::ResRef))
        }];
        let schema = &[Field {
            ..entry(
                gff_label!("Sounds"),
                Shape::List {
                    element: &[CHILD_SCHEMA],
                    element_id: ElementId::Positional,
                    split: None,
                },
            )
        }];

        // Good element and bad element.
        let good_elem = GffStruct {
            struct_id: 0,
            fields: vec![GffField {
                label: "Sound"
                    .try_into()
                    .expect("schema keys are statically bound to valid lengths"),
                value: GffValue::resref_lit("beep"),
            }],
        };
        let bad_elem = GffStruct {
            struct_id: 0,
            fields: vec![GffField {
                label: "Sound"
                    .try_into()
                    .expect("schema keys are statically bound to valid lengths"),
                value: GffValue::UInt32(999), // wrong type
            }],
        };
        let root = make_struct(vec![("Sounds", GffValue::List(vec![good_elem, bad_elem]))]);

        let diags = validate_schema(&root, schema, &GffPath::default());
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "SCHEMA-001");
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Sounds[1].Sound".to_string()]
        );
    }

    #[test]
    fn recurses_into_struct_children() {
        const CHILD_SCHEMA: &[Field] = &[Field {
            ..entry(gff_label!("MapResX"), Shape::Scalar(GffType::Int32))
        }];
        let schema = &[Field {
            ..entry(
                gff_label!("Map"),
                Shape::Struct {
                    fields: &[CHILD_SCHEMA],
                },
            )
        }];

        let inner = GffStruct {
            struct_id: 0,
            fields: vec![GffField {
                label: "MapResX"
                    .try_into()
                    .expect("schema keys are statically bound to valid lengths"),
                value: GffValue::String("oops".into()), // wrong type
            }],
        };
        let root = make_struct(vec![("Map", GffValue::Struct(Box::new(inner)))]);

        let diags = validate_schema(&root, schema, &GffPath::default());
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "SCHEMA-001");
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Map.MapResX".to_string()]
        );
    }

    #[test]
    fn nested_path_includes_prefix() {
        const CHILD_SCHEMA: &[Field] = &[Field {
            ..entry(gff_label!("X"), Shape::Scalar(GffType::Single))
        }];
        let schema = &[Field {
            ..entry(
                gff_label!("Geometry"),
                Shape::List {
                    element: &[CHILD_SCHEMA],
                    element_id: ElementId::Positional,
                    split: None,
                },
            )
        }];

        let elem = GffStruct {
            struct_id: 0,
            fields: vec![GffField {
                label: "X"
                    .try_into()
                    .expect("schema keys are statically bound to valid lengths"),
                value: GffValue::UInt32(0), // wrong type
            }],
        };
        let root = make_struct(vec![("Geometry", GffValue::List(vec![elem]))]);

        // Validate with a non-empty prefix to test nesting.
        let diags = validate_schema(
            &root,
            schema,
            &"TriggerList[2]".parse().expect("a literal path"),
        );
        assert_eq!(diags.len(), 1);
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["TriggerList[2].Geometry[0].X".to_string()]
        );
    }

    #[test]
    fn constraint_bounds_validation() {
        let schema = &[
            Field {
                constraint: Some(Constraint::RangeInt(0, 100)),
                ..entry(gff_label!("ValidInt"), Shape::Scalar(GffType::Int32))
            },
            Field {
                constraint: Some(Constraint::RangeInt(0, 100)),
                ..entry(gff_label!("InvalidInt"), Shape::Scalar(GffType::Int32))
            },
            Field {
                constraint: Some(Constraint::RangeFloat(-1.0, 1.0)),
                ..entry(gff_label!("ValidFloat"), Shape::Scalar(GffType::Single))
            },
            Field {
                constraint: Some(Constraint::RangeFloat(-1.0, 1.0)),
                ..entry(gff_label!("InvalidFloat"), Shape::Scalar(GffType::Single))
            },
        ];

        let root = make_struct(vec![
            ("ValidInt", GffValue::Int32(50)),
            ("InvalidInt", GffValue::Int32(101)),
            ("ValidFloat", GffValue::Single(0.5)),
            ("InvalidFloat", GffValue::Single(-2.0)),
        ]);

        let diags = validate_schema(&root, schema, &GffPath::default());
        assert_eq!(diags.len(), 2);

        assert_eq!(diags[0].rule_id, "SCHEMA-004");
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["InvalidInt".to_string()]
        );

        assert_eq!(diags[1].rule_id, "SCHEMA-004");
        assert_eq!(
            diags[1]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["InvalidFloat".to_string()]
        );
    }
}
