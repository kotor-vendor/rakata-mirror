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

    // UTC-005: Gender clamped max 4.
    if utc.gender_id > 4 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTC-005",
            fields: vec!["Gender".to_string()],
            severity: Severity::Warning,
            message: format!(
                "gender is set to {}, but the engine clamps this to a maximum of 4",
                utc.gender_id
            ),
        });
    }

    // UTC-006: GoodEvil clamped max 100.
    if utc.alignment > 100 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTC-006",
            fields: vec!["GoodEvil".to_string()],
            severity: Severity::Warning,
            message: format!(
                "alignment (GoodEvil) is set to {}, but the engine clamps this to a maximum of 100",
                utc.alignment
            ),
        });
    }

    // UTC-007: Identify Toolset-only or dead fields
    let mut toolset_fields = Vec::new();
    if !utc.comment.is_empty() {
        toolset_fields.push("Comment".to_string());
    }
    if utc.morale != 0 {
        toolset_fields.push("Morale".to_string());
    }
    if utc.morale_recovery != 0 {
        toolset_fields.push("MoraleRecovery".to_string());
    }
    if utc.morale_breakpoint != 0 {
        toolset_fields.push("MoraleBreakpoint".to_string());
    }
    if utc.palette_id != 0 {
        toolset_fields.push("PaletteID".to_string());
    }
    if utc.body_variation != 0 {
        toolset_fields.push("BodyVariation".to_string());
    }
    if utc.texture_variation != 0 {
        toolset_fields.push("TextureVar".to_string());
    }
    if utc.blindspot != 0.0 {
        toolset_fields.push("BlindSpot".to_string());
    }
    if utc.multiplier_set != 0 {
        toolset_fields.push("MultiplierSet".to_string());
    }
    if utc.no_perm_death {
        toolset_fields.push("NoPermDeath".to_string());
    }
    if utc.ignore_cre_path {
        toolset_fields.push("IgnoreCrePath".to_string());
    }
    if utc.hologram {
        toolset_fields.push("Hologram".to_string());
    }
    if utc.will_not_render {
        toolset_fields.push("WillNotRender".to_string());
    }
    if utc.lawfulness != 0 {
        toolset_fields.push("LawfulChaotic".to_string());
    }

    if !toolset_fields.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTC-007",
            fields: toolset_fields,
            severity: Severity::Info,
            message: "these toolset-specific fields are never read by the K1 engine".into(),
        });
    }

    diagnostics
}
