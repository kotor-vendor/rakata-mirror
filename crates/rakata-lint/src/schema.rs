//! Generic validation engine for GFF field schemas.
//!
//! The [`validate_schema`] function walks a parsed [`GffStruct`] against a
//! [`FieldSchema`] slice, producing diagnostics for type mismatches, missing
//! required fields, and unrecognized fields. When a schema entry has
//! [`children`](FieldSchema::children), validation recurses into List elements
//! or Struct children.

use std::collections::BTreeMap;

use rakata_formats::gff::{GffStruct, GffValue};
use rakata_formats::gff_schema::{gff_value_type, FieldLife, FieldSchema};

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
/// When a schema entry has `children`, validation recurses:
/// - **List** fields: each element struct is validated against the child schema.
/// - **Struct** fields: the inner struct is validated against the child schema.
///
/// The `path` parameter builds dot-notation paths for nested diagnostics
/// (e.g., `"ClassList[0].Class"`). Pass `""` for the root struct.
pub fn validate_schema(
    root: &GffStruct,
    schema: &[FieldSchema],
    path: &str,
) -> Vec<LintDiagnostic> {
    collapse_dead_fields(walk(root, schema, path))
}

/// The walk itself, emitting one diagnostic per occurrence.
///
/// Recurses into itself rather than into [`validate_schema`], so the
/// aggregation runs exactly once over the whole tree instead of once per
/// nesting level.
fn walk(root: &GffStruct, schema: &[FieldSchema], path: &str) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // Check each field present in the GFF against the schema.
    for field in &root.fields {
        let field_path = if path.is_empty() {
            field.label.to_string()
        } else {
            format!("{path}.{}", field.label.as_str())
        };

        if let Some(expected) = schema.iter().find(|s| s.label == field.label.as_str()) {
            // Recognized, which is not the same as consumed. A field the
            // engine never reads is the one an author is most likely to set
            // and least likely to learn anything from, since the result is
            // silence rather than an error.
            if let Some(reason) = dead_field_note(expected.life) {
                diagnostics.push(LintDiagnostic {
                    rule_id: "SCHEMA-005",
                    fields: vec![field_path.clone()],
                    severity: Severity::Info,
                    message: reason,
                });
            }

            // Field is recognized - check type.
            let actual_type = gff_value_type(&field.value);
            if actual_type != expected.expected_type {
                diagnostics.push(LintDiagnostic {
                    rule_id: "SCHEMA-001",
                    fields: vec![field_path.clone()],
                    severity: Severity::Warning,
                    message: format!(
                        "expected {} but found {}",
                        expected.expected_type.name(),
                        actual_type.name(),
                    ),
                });
            } else {
                // Type matches. Evaluate constraints if any.
                if let Some(constraint) = &expected.constraint {
                    match (constraint, &field.value) {
                        (
                            rakata_formats::gff_schema::FieldConstraint::RangeInt(min, max),
                            GffValue::UInt8(v),
                        ) if i64::from(*v) < *min || i64::from(*v) > *max => {
                            diagnostics.push(LintDiagnostic {
                                rule_id: "SCHEMA-004",
                                fields: vec![field_path.clone()],
                                severity: Severity::Warning,
                                message: format!("value {v} out of bounds [{min}, {max}]"),
                            });
                        }
                        (
                            rakata_formats::gff_schema::FieldConstraint::RangeInt(min, max),
                            GffValue::Int8(v),
                        ) if i64::from(*v) < *min || i64::from(*v) > *max => {
                            diagnostics.push(LintDiagnostic {
                                rule_id: "SCHEMA-004",
                                fields: vec![field_path.clone()],
                                severity: Severity::Warning,
                                message: format!("value {v} out of bounds [{min}, {max}]"),
                            });
                        }
                        (
                            rakata_formats::gff_schema::FieldConstraint::RangeInt(min, max),
                            GffValue::UInt16(v),
                        ) if i64::from(*v) < *min || i64::from(*v) > *max => {
                            diagnostics.push(LintDiagnostic {
                                rule_id: "SCHEMA-004",
                                fields: vec![field_path.clone()],
                                severity: Severity::Warning,
                                message: format!("value {v} out of bounds [{min}, {max}]"),
                            });
                        }
                        (
                            rakata_formats::gff_schema::FieldConstraint::RangeInt(min, max),
                            GffValue::Int16(v),
                        ) if i64::from(*v) < *min || i64::from(*v) > *max => {
                            diagnostics.push(LintDiagnostic {
                                rule_id: "SCHEMA-004",
                                fields: vec![field_path.clone()],
                                severity: Severity::Warning,
                                message: format!("value {v} out of bounds [{min}, {max}]"),
                            });
                        }
                        (
                            rakata_formats::gff_schema::FieldConstraint::RangeInt(min, max),
                            GffValue::UInt32(v),
                        ) if i64::from(*v) < *min || i64::from(*v) > *max => {
                            diagnostics.push(LintDiagnostic {
                                rule_id: "SCHEMA-004",
                                fields: vec![field_path.clone()],
                                severity: Severity::Warning,
                                message: format!("value {v} out of bounds [{min}, {max}]"),
                            });
                        }
                        (
                            rakata_formats::gff_schema::FieldConstraint::RangeInt(min, max),
                            GffValue::Int32(v),
                        ) if i64::from(*v) < *min || i64::from(*v) > *max => {
                            diagnostics.push(LintDiagnostic {
                                rule_id: "SCHEMA-004",
                                fields: vec![field_path.clone()],
                                severity: Severity::Warning,
                                message: format!("value {v} out of bounds [{min}, {max}]"),
                            });
                        }
                        (
                            rakata_formats::gff_schema::FieldConstraint::RangeFloat(min, max),
                            GffValue::Single(v),
                        ) if f64::from(*v) < *min || f64::from(*v) > *max => {
                            diagnostics.push(LintDiagnostic {
                                rule_id: "SCHEMA-004",
                                fields: vec![field_path.clone()],
                                severity: Severity::Warning,
                                message: format!("value {v} out of bounds [{min}, {max}]"),
                            });
                        }
                        (
                            rakata_formats::gff_schema::FieldConstraint::RangeFloat(min, max),
                            GffValue::Double(v),
                        ) if *v < *min || *v > *max => {
                            diagnostics.push(LintDiagnostic {
                                rule_id: "SCHEMA-004",
                                fields: vec![field_path.clone()],
                                severity: Severity::Warning,
                                message: format!("value {v} out of bounds [{min}, {max}]"),
                            });
                        }
                        _ => {}
                    }
                }

                if let Some(children) = expected.children {
                    // Type matches and has children - recurse.
                    match &field.value {
                        GffValue::List(elements) => {
                            for (i, element) in elements.iter().enumerate() {
                                let elem_path = format!("{field_path}[{i}]");
                                diagnostics.extend(walk(element, children, &elem_path));
                            }
                        }
                        GffValue::Struct(inner) => {
                            diagnostics.extend(walk(inner, children, &field_path));
                        }
                        _ => {} // type already checked above
                    }
                }
            }
        } else {
            // Field not in schema - may be toolset-only, K2, or a typo.
            diagnostics.push(LintDiagnostic {
                rule_id: "SCHEMA-003",
                fields: vec![field_path],
                severity: Severity::Info,
                message: "field not recognized by K1 engine".into(),
            });
        }
    }

    // Check for missing required fields.
    for entry in schema {
        if entry.required && root.field(entry.label).is_none() {
            let field_path = if path.is_empty() {
                entry.label.to_string()
            } else {
                format!("{path}.{}", entry.label)
            };
            diagnostics.push(LintDiagnostic {
                rule_id: "SCHEMA-002",
                fields: vec![field_path],
                severity: Severity::Warning,
                message: format!("required {} field missing", entry.expected_type.name()),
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
            .map(|path| leaf_label(path).to_string())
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

/// The label at the end of a dotted path, with any list index stripped.
fn leaf_label(path: &str) -> &str {
    let leaf = path.rsplit('.').next().unwrap_or(path);
    match leaf.find('[') {
        Some(i) => &leaf[..i],
        None => leaf,
    }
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
fn dead_field_note(life: FieldLife) -> Option<String> {
    match life {
        FieldLife::Live(_) | FieldLife::Unexamined => None,
        FieldLife::ReadOnlyDead(reason) => Some(format!(
            "field is never read by the K1 engine, so setting it has no effect: {reason}"
        )),
        FieldLife::WriteOnlyDead(reason) => Some(format!(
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
    use rakata_formats::gff::{GffField, GffLocalizedString};
    use rakata_formats::gff_label;
    use rakata_formats::gff_schema::{AbsentDefault, GffType, ReaderSubstitute};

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
        let schema = &[FieldSchema {
            label: "Tag",
            expected_type: GffType::String,
            life: FieldLife::Unexamined,
            required: false,
            absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
            children: None,
            constraint: None,
            omit_at_default: None,
        }];
        // Put a DWORD where CExoString is expected.
        let root = make_struct(vec![("Tag", GffValue::UInt32(42))]);
        let diags = validate_schema(&root, schema, "");

        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "SCHEMA-001");
        assert_eq!(diags[0].fields, vec!["Tag".to_string()]);
        assert_eq!(diags[0].severity, Severity::Warning);
    }

    #[test]
    fn correct_type_produces_no_diagnostic() {
        let schema = &[FieldSchema {
            label: "Tag",
            expected_type: GffType::String,
            life: FieldLife::Unexamined,
            required: false,
            absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
            children: None,
            constraint: None,
            omit_at_default: None,
        }];
        let root = make_struct(vec![("Tag", GffValue::String("hello".into()))]);
        let diags = validate_schema(&root, schema, "");

        assert!(diags.is_empty());
    }

    #[test]
    fn missing_required_field_detected() {
        let schema = &[FieldSchema {
            label: "Tag",
            expected_type: GffType::String,
            life: FieldLife::Unexamined,
            required: true,
            absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
            children: None,
            constraint: None,
            omit_at_default: None,
        }];
        let root = make_struct(vec![]);
        let diags = validate_schema(&root, schema, "");

        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "SCHEMA-002");
        assert_eq!(diags[0].fields, vec!["Tag".to_string()]);
    }

    #[test]
    fn missing_optional_field_ok() {
        let schema = &[FieldSchema {
            label: "Tag",
            expected_type: GffType::String,
            life: FieldLife::Unexamined,
            required: false,
            absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
            children: None,
            constraint: None,
            omit_at_default: None,
        }];
        let root = make_struct(vec![]);
        let diags = validate_schema(&root, schema, "");

        assert!(diags.is_empty());
    }

    #[test]
    fn dead_field_reported_separately_from_an_unrecognized_one() {
        // The two used to be indistinguishable, because a dead label left out
        // of the schema is exactly what SCHEMA-003 fires on. Declaring it
        // moves it here, where the message can say what the engine does
        // instead of implying the label is unknown.
        let schema = &[
            FieldSchema {
                label: "Tag",
                expected_type: GffType::String,
                life: FieldLife::ReadOnlyDead("test reason"),
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ObjectId",
                expected_type: GffType::UInt32,
                life: FieldLife::WriteOnlyDead("the engine assigns it at load"),
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
        ];
        let root = make_struct(vec![
            ("Tag", GffValue::String("mydoor".into())),
            ("ObjectId", GffValue::UInt32(4)),
        ]);
        let diags = validate_schema(&root, schema, "");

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

        let leaf = |life| FieldSchema {
            label: "Description",
            expected_type: GffType::String,
            life,
            required: false,
            absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
            children: None,
            constraint: None,
            omit_at_default: None,
        };
        static DOORS: &[FieldSchema] = &[FieldSchema {
            label: "Description",
            expected_type: GffType::String,
            life: FieldLife::ReadOnlyDead(SHARED),
            required: false,
            absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
            children: None,
            constraint: None,
            omit_at_default: None,
        }];
        static WAYPOINTS: &[FieldSchema] = &[FieldSchema {
            label: "Description",
            expected_type: GffType::String,
            life: FieldLife::ReadOnlyDead(OTHER),
            required: false,
            absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
            children: None,
            constraint: None,
            omit_at_default: None,
        }];
        static TRIGGERS: &[FieldSchema] = &[FieldSchema {
            label: "Description",
            expected_type: GffType::String,
            life: FieldLife::ReadOnlyDead(SHARED),
            required: false,
            absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
            children: None,
            constraint: None,
            omit_at_default: None,
        }];
        let _ = leaf(FieldLife::Unexamined);

        let list = |children| FieldSchema {
            label: "x",
            expected_type: GffType::List,
            life: FieldLife::Unexamined,
            required: false,
            absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
            children: Some(children),
            constraint: None,
            omit_at_default: None,
        };
        let schema = &[
            FieldSchema {
                label: "DoorList",
                ..list(DOORS)
            },
            FieldSchema {
                label: "TriggerList",
                ..list(TRIGGERS)
            },
            FieldSchema {
                label: "WaypointList",
                ..list(WAYPOINTS)
            },
        ];

        let element = || make_struct(vec![("Description", GffValue::String("x".into()))]);
        let mut root = GffStruct::new(0);
        root.push_field(
            gff_label!("DoorList"),
            GffValue::List(vec![element(), element()]),
        );
        root.push_field(gff_label!("TriggerList"), GffValue::List(vec![element()]));
        root.push_field(gff_label!("WaypointList"), GffValue::List(vec![element()]));

        let diags = validate_schema(&root, schema, "");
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
            folded.fields,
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
            split.fields,
            vec!["WaypointList[0].Description".to_string()]
        );
    }

    #[test]
    fn a_single_dead_occurrence_carries_no_count_suffix() {
        let schema = &[FieldSchema {
            label: "Tag",
            expected_type: GffType::String,
            life: FieldLife::ReadOnlyDead("test reason"),
            required: false,
            absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
            children: None,
            constraint: None,
            omit_at_default: None,
        }];
        let root = make_struct(vec![("Tag", GffValue::String("x".into()))]);
        let diags = validate_schema(&root, schema, "");

        assert_eq!(diags.len(), 1);
        assert!(!diags[0].message.contains("occurrences"));
    }

    #[test]
    fn a_live_field_produces_no_dead_diagnostic() {
        let schema = &[FieldSchema {
            label: "Tag",
            expected_type: GffType::String,
            life: FieldLife::Unexamined,
            required: false,
            absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
            children: None,
            constraint: None,
            omit_at_default: None,
        }];
        let root = make_struct(vec![("Tag", GffValue::String("ok".into()))]);
        assert!(validate_schema(&root, schema, "").is_empty());
    }

    #[test]
    fn unrecognized_field_reported() {
        let schema = &[FieldSchema {
            label: "Tag",
            expected_type: GffType::String,
            life: FieldLife::Unexamined,
            required: false,
            absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
            children: None,
            constraint: None,
            omit_at_default: None,
        }];
        let root = make_struct(vec![
            ("Tag", GffValue::String("ok".into())),
            ("UnknownField", GffValue::UInt8(1)),
        ]);
        let diags = validate_schema(&root, schema, "");

        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "SCHEMA-003");
        assert_eq!(diags[0].fields, vec!["UnknownField".to_string()]);
        assert_eq!(diags[0].severity, Severity::Info);
    }

    #[test]
    fn localized_string_type_check() {
        let schema = &[FieldSchema {
            label: "LocalizedName",
            expected_type: GffType::LocalizedString,
            life: FieldLife::Unexamined,
            required: false,
            absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
            children: None,
            constraint: None,
            omit_at_default: None,
        }];
        let root = make_struct(vec![(
            "LocalizedName",
            GffValue::LocalizedString(GffLocalizedString {
                string_ref: (-1i32).into(),
                substrings: vec![],
            }),
        )]);
        let diags = validate_schema(&root, schema, "");

        assert!(diags.is_empty());
    }

    #[test]
    fn multiple_issues_collected() {
        let schema = &[
            FieldSchema {
                label: "Tag",
                expected_type: GffType::String,
                life: FieldLife::Unexamined,
                required: true,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Appearance",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
        ];
        // Tag missing (required), Appearance wrong type, Bonus unrecognized.
        let root = make_struct(vec![
            ("Appearance", GffValue::UInt32(999)),
            ("Bonus", GffValue::Int32(5)),
        ]);
        let diags = validate_schema(&root, schema, "");

        assert_eq!(diags.len(), 3);
        let rule_ids: Vec<&str> = diags.iter().map(|d| d.rule_id).collect();
        assert!(rule_ids.contains(&"SCHEMA-001")); // Appearance type mismatch
        assert!(rule_ids.contains(&"SCHEMA-002")); // Tag missing
        assert!(rule_ids.contains(&"SCHEMA-003")); // Bonus unrecognized
    }

    #[test]
    fn recurses_into_list_children() {
        let child_schema: &[FieldSchema] = &[FieldSchema {
            label: "Sound",
            expected_type: GffType::ResRef,
            life: FieldLife::Unexamined,
            required: false,
            absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
            children: None,
            constraint: None,
            omit_at_default: None,
        }];
        let schema = &[FieldSchema {
            label: "Sounds",
            expected_type: GffType::List,
            life: FieldLife::Unexamined,
            required: false,
            absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
            children: Some(child_schema),
            constraint: None,
            omit_at_default: None,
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

        let diags = validate_schema(&root, schema, "");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "SCHEMA-001");
        assert_eq!(diags[0].fields, vec!["Sounds[1].Sound".to_string()]);
    }

    #[test]
    fn recurses_into_struct_children() {
        let child_schema: &[FieldSchema] = &[FieldSchema {
            label: "MapResX",
            expected_type: GffType::Int32,
            life: FieldLife::Unexamined,
            required: false,
            absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
            children: None,
            constraint: None,
            omit_at_default: None,
        }];
        let schema = &[FieldSchema {
            label: "Map",
            expected_type: GffType::Struct,
            life: FieldLife::Unexamined,
            required: false,
            absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
            children: Some(child_schema),
            constraint: None,
            omit_at_default: None,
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

        let diags = validate_schema(&root, schema, "");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "SCHEMA-001");
        assert_eq!(diags[0].fields, vec!["Map.MapResX".to_string()]);
    }

    #[test]
    fn nested_path_includes_prefix() {
        let child_schema: &[FieldSchema] = &[FieldSchema {
            label: "X",
            expected_type: GffType::Single,
            life: FieldLife::Unexamined,
            required: false,
            absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
            children: None,
            constraint: None,
            omit_at_default: None,
        }];
        let schema = &[FieldSchema {
            label: "Geometry",
            expected_type: GffType::List,
            life: FieldLife::Unexamined,
            required: false,
            absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
            children: Some(child_schema),
            constraint: None,
            omit_at_default: None,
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
        let diags = validate_schema(&root, schema, "TriggerList[2]");
        assert_eq!(diags.len(), 1);
        assert_eq!(
            diags[0].fields,
            vec!["TriggerList[2].Geometry[0].X".to_string()]
        );
    }

    #[test]
    fn constraint_bounds_validation() {
        use rakata_formats::gff_schema::FieldConstraint;

        let schema = &[
            FieldSchema {
                label: "ValidInt",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: Some(FieldConstraint::RangeInt(0, 100)),
                omit_at_default: None,
            },
            FieldSchema {
                label: "InvalidInt",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: Some(FieldConstraint::RangeInt(0, 100)),
                omit_at_default: None,
            },
            FieldSchema {
                label: "ValidFloat",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: Some(FieldConstraint::RangeFloat(-1.0, 1.0)),
                omit_at_default: None,
            },
            FieldSchema {
                label: "InvalidFloat",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: Some(FieldConstraint::RangeFloat(-1.0, 1.0)),
                omit_at_default: None,
            },
        ];

        let root = make_struct(vec![
            ("ValidInt", GffValue::Int32(50)),
            ("InvalidInt", GffValue::Int32(101)),
            ("ValidFloat", GffValue::Single(0.5)),
            ("InvalidFloat", GffValue::Single(-2.0)),
        ]);

        let diags = validate_schema(&root, schema, "");
        assert_eq!(diags.len(), 2);

        assert_eq!(diags[0].rule_id, "SCHEMA-004");
        assert_eq!(diags[0].fields, vec!["InvalidInt".to_string()]);

        assert_eq!(diags[1].rule_id, "SCHEMA-004");
        assert_eq!(diags[1].fields, vec!["InvalidFloat".to_string()]);
    }
}
