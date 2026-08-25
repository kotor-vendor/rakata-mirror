use crate::diagnostic::{at, path, LintDiagnostic, Severity};
use rakata_formats::{GffStruct, GffValue};
use rakata_generics::Uti;

/// The `PropertiesList` scalars the engine writes behind a per-field presence
/// gate, into an array it allocates without zeroing.
///
/// `Useable`, `UsesPerDay` and `UpgradeType` are deliberately not here. Those
/// three are stamped unconditionally, which makes them the only entry fields
/// with a defined value when the file omits them.
const GATED_PROPERTY_SCALARS: [&str; 7] = [
    "PropertyName",
    "Subtype",
    "CostTable",
    "CostValue",
    "Param1",
    "Param1Value",
    "ChanceAppear",
];

/// Phase 1 lint rules for `.uti` (item) files.
///
/// Takes the raw `root` alongside the typed view because two rules trigger on
/// *absent* labels, which a typed view cannot report: by the time a
/// `UtiProperty` exists, `Uti::from_gff` has already substituted a value and
/// what the file carried is no longer recoverable.
pub fn lint(uti: &Uti, root: &GffStruct) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // UTI-001: ModelVariation defaults to 1 if it is 0.
    if uti.model_variation == 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTI-001",
            fields: vec![path("ModelVariation")],
            severity: Severity::Warning,
            message: "model variation is 0, but the engine forces this to 1 at runtime".into(),
        });
    }

    // UTI-002: Cost is ignored/informational (engine computes it).
    if uti.cost != 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTI-002",
            fields: vec![path("Cost")],
            severity: Severity::Info,
            message: "Cost is populated, but the engine strictly ignores this and computes the item's cost dynamically".into(),
        });
    }

    // UTI-003: BodyVariation is ignored (engine reads from baseitems.2da).
    if uti.body_variation != 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTI-003",
            fields: vec![path("BodyVariation")],
            severity: Severity::Info,
            message: "BodyVariation is populated, but the engine strictly ignores this and queries 'baseitems.2da' instead".into(),
        });
    }

    // UTI-004: Identify Toolset-only or dead fields
    let mut toolset_fields = Vec::new();
    if !uti.template_resref.is_empty() {
        toolset_fields.push(path("TemplateResRef"));
    }
    if !uti.comment.is_empty() {
        toolset_fields.push(path("Comment"));
    }
    if uti.palette_id != 0 {
        toolset_fields.push(path("PaletteID"));
    }
    if uti.upgrade_level != 0 {
        toolset_fields.push(path("UpgradeLevel"));
    }

    if !toolset_fields.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTI-004",
            fields: toolset_fields,
            severity: Severity::Info,
            message: "these toolset-specific fields are never read by the K1 engine".into(),
        });
    }

    // UTI-005: TextureVar is only read if model_type == 1.
    if uti.texture_variation != 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTI-005",
            fields: vec![path("TextureVar")],
            severity: Severity::Info,
            message: "TextureVar is only evaluated conditionally if the item's 2DA 'model_type' is exactly 1".into(),
        });
    }

    diagnostics.extend(lint_properties_list(root));

    diagnostics
}

/// UTI-008 and UTI-009: `PropertiesList` entries the engine leaves holding
/// uninitialized heap memory.
///
/// Two distinct shapes, and a check written for one does not see the other.
/// An entry missing some of its gated scalars keeps garbage in those members;
/// an entry that is an empty struct is counted when the array is sized and
/// then skipped when it is populated, so the whole slot is garbage.
///
/// Neither is visible by any other route. The file parses, the round trip is
/// stable, and no vanilla item trips either, because the toolset that wrote
/// them always fills the fields in. Only a hand-edited or generated `.uti`
/// reaches this, which is the population a linter exists for.
fn lint_properties_list(root: &GffStruct) -> Vec<LintDiagnostic> {
    let Some(GffValue::List(entries)) = root.field("PropertiesList") else {
        return Vec::new();
    };

    let mut diagnostics = Vec::new();
    for (idx, entry) in entries.iter().enumerate() {
        // UTI-009: an entirely empty entry, which is not the same as an entry
        // missing every gated scalar. It is checked first and short-circuits,
        // since a struct with no fields is missing all seven and would
        // otherwise report as both.
        if entry.fields.is_empty() {
            diagnostics.push(LintDiagnostic {
                rule_id: "UTI-009",
                fields: vec![at("PropertiesList[]", &[idx])],
                severity: Severity::Error,
                message: format!(
                    "PropertiesList[{idx}] is an empty struct; the engine counts it when sizing the property array and then skips it when populating, so the slot keeps uninitialized heap instead of the entry being dropped"
                ),
            });
            continue;
        }

        let missing: Vec<String> = GATED_PROPERTY_SCALARS
            .iter()
            .filter(|label| entry.field(label).is_none())
            .map(|label| format!("PropertiesList[{idx}].{label}"))
            .collect();
        if missing.is_empty() {
            continue;
        }

        // UTI-008. Distinct from SCHEMA-002, which also fires on these and
        // says the author probably meant to set the field. The point here is
        // the consequence: the value the game uses is not in the file, is not
        // any particular number, and need not repeat between loads.
        let omitted = missing
            .iter()
            .filter_map(|path| path.rsplit('.').next())
            .collect::<Vec<_>>()
            .join(", ");
        diagnostics.push(LintDiagnostic {
            rule_id: "UTI-008",
            fields: missing.iter().map(|name| path(name)).collect(),
            severity: Severity::Error,
            message: format!(
                "PropertiesList[{idx}] is partly specified, omitting {omitted}; each of these writes is gated on its own presence flag and the property array is never zeroed, so the engine uses whatever the heap held rather than 0"
            ),
        });
    }
    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_formats::gff_label;

    use rakata_formats::GffStruct;

    /// A `PropertiesList` entry carrying every gated scalar, which is what a
    /// toolset-written item looks like and must stay silent.
    fn full_entry() -> GffStruct {
        let mut s = GffStruct::new(0);
        s.push_field(gff_label!("PropertyName"), GffValue::UInt16(1));
        s.push_field(gff_label!("Subtype"), GffValue::UInt16(0));
        s.push_field(gff_label!("CostTable"), GffValue::UInt8(0));
        s.push_field(gff_label!("CostValue"), GffValue::UInt16(0));
        s.push_field(gff_label!("Param1"), GffValue::UInt8(0));
        s.push_field(gff_label!("Param1Value"), GffValue::UInt8(0));
        s.push_field(gff_label!("ChanceAppear"), GffValue::UInt8(100));
        s
    }

    fn root_with(entries: Vec<GffStruct>) -> GffStruct {
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("PropertiesList"), GffValue::List(entries));
        root
    }

    fn only(diags: &[LintDiagnostic], rule: &str) -> usize {
        diags.iter().filter(|d| d.rule_id == rule).count()
    }

    #[test]
    fn a_complete_entry_is_silent() {
        assert!(lint_properties_list(&root_with(vec![full_entry()])).is_empty());
    }

    #[test]
    fn an_absent_properties_list_is_silent() {
        assert!(lint_properties_list(&GffStruct::new(-1)).is_empty());
    }

    #[test]
    fn a_partly_specified_entry_names_every_omitted_scalar() {
        let mut entry = full_entry();
        entry.fields.retain(|f| {
            let label = f.label.as_str();
            label != "CostValue" && label != "Param1"
        });

        let diags = lint_properties_list(&root_with(vec![entry]));
        assert_eq!(diags.len(), 1);
        let d = &diags[0];
        assert_eq!(d.rule_id, "UTI-008");
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(
            d.fields.iter().map(ToString::to_string).collect::<Vec<_>>(),
            vec![
                "PropertiesList[0].CostValue".to_string(),
                "PropertiesList[0].Param1".to_string(),
            ]
        );
        // The consequence is the message's job. Reporting the omission alone
        // is what SCHEMA-002 already does.
        assert!(d.message.contains("heap"));
    }

    #[test]
    fn an_empty_entry_reports_the_slot_not_the_seven_scalars() {
        let diags = lint_properties_list(&root_with(vec![GffStruct::new(0)]));
        assert_eq!(diags.len(), 1, "the two rules must not both fire");
        let d = &diags[0];
        assert_eq!(d.rule_id, "UTI-009");
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(
            d.fields.iter().map(ToString::to_string).collect::<Vec<_>>(),
            vec!["PropertiesList[0]".to_string()]
        );
    }

    #[test]
    fn an_entry_with_only_ungated_fields_is_partly_specified() {
        // Useable, UsesPerDay and UpgradeType are stamped unconditionally, so
        // an entry carrying only those has a defined value for them and
        // garbage for all seven gated scalars. It is not empty, so it is
        // UTI-008 rather than UTI-009.
        let mut entry = GffStruct::new(0);
        entry.push_field(gff_label!("Useable"), GffValue::UInt8(1));

        let diags = lint_properties_list(&root_with(vec![entry]));
        assert_eq!(only(&diags, "UTI-008"), 1);
        assert_eq!(only(&diags, "UTI-009"), 0);
        assert_eq!(diags[0].fields.len(), GATED_PROPERTY_SCALARS.len());
    }

    #[test]
    fn each_entry_is_reported_independently() {
        let mut partial = full_entry();
        partial
            .fields
            .retain(|f| f.label.as_str() != "ChanceAppear");

        let diags =
            lint_properties_list(&root_with(vec![full_entry(), partial, GffStruct::new(0)]));
        assert_eq!(only(&diags, "UTI-008"), 1);
        assert_eq!(only(&diags, "UTI-009"), 1);
        // Index 0 is the healthy entry, so neither diagnostic may name it.
        assert!(diags.iter().all(|d| !d
            .fields
            .iter()
            .any(|f| f.to_string().starts_with("PropertiesList[0]"))));
    }
}
