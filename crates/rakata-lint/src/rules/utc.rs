use crate::diagnostic::{LintDiagnostic, Severity};
use rakata_generics::utc::Utc;
use std::collections::HashSet;

/// Run specific multi-field integrity validation constraints for `.utc` files.
/// Identifies conflicts such as duplicate class arrays and ignored save values.
pub fn lint(utc: &Utc) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // UTC-001: Appearance_Head forced to 1 if 0.
    if utc.appearance_head == 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTC-001",
            fields: vec!["Appearance_Head".to_string()],
            severity: Severity::Warning,
            message: "appearance head is 0, but the engine forces this to 1 at runtime".into(),
        });
    }

    // UTC-002: Class count greater than 2 is ignored.
    if utc.classes.len() > 2 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTC-002",
            fields: vec!["ClassList".to_string()],
            severity: Severity::Warning,
            message:
                "creature has more than 2 classes; the engine ignores classes beyond the second"
                    .into(),
        });
    }

    // UTC-003: Duplicate class IDs crash the engine natively.
    let mut class_ids = HashSet::new();
    for curr_class in &utc.classes {
        if !class_ids.insert(curr_class.class_id) {
            diagnostics.push(LintDiagnostic {
                rule_id: "UTC-003",
                fields: vec!["ClassList".to_string()],
                severity: Severity::Error,
                message: format!(
                    "duplicate class ID ({}) detected; this causes a fatal engine crash (0x5f7) upon loading",
                    curr_class.class_id
                ),
            });
        }
    }

    // UTC-004: SaveWill / SaveFortitude are totally ignored as dead data.
    if utc.save_will != 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTC-004",
            fields: vec!["SaveWill".to_string()],
            severity: Severity::Info,
            message: "SaveWill is populated but KOTOR strictly ignores it (it actually reads 'willbonus' as the save modifier instead)".into(),
        });
    }

    if utc.save_fortitude != 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTC-004",
            fields: vec!["SaveFortitude".to_string()],
            severity: Severity::Info,
            message: "SaveFortitude is populated but KOTOR strictly ignores it (it actually reads 'fortbonus' as the save modifier instead)".into(),
        });
    }

    diagnostics
}
