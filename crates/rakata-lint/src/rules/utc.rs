use crate::diagnostic::{path, LintDiagnostic, Severity};
use rakata_generics::Utc;
use std::collections::HashSet;

/// Phase 1 lint rules for `.utc` (creature) files.
pub fn lint(utc: &Utc) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // UTC-001: Appearance_Head forced to 1 if 0.
    if utc.appearance_head == 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTC-001",
            fields: vec![path("Appearance_Head")],
            severity: Severity::Warning,
            message: "appearance head is 0, but the engine forces this to 1 at runtime".into(),
        });
    }

    // UTC-002: A creature object carries two class slots, so a longer list has
    // nowhere to put the rest. What the loader does with the extras is not
    // traced, so the message says what is known and stops there.
    if utc.classes.len() > 2 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTC-002",
            fields: vec![path("ClassList")],
            severity: Severity::Warning,
            message: format!(
                "creature has {} classes, but a creature carries only 2 class slots",
                utc.classes.len()
            ),
        });
    }

    // UTC-003: Duplicate class IDs crash the engine natively.
    let mut class_ids = HashSet::new();
    for curr_class in &utc.classes {
        if !class_ids.insert(curr_class.class_id) {
            diagnostics.push(LintDiagnostic {
                rule_id: "UTC-003",
                fields: vec![path("ClassList")],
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
            fields: vec![path("SaveWill")],
            severity: Severity::Info,
            message: "SaveWill is populated but KOTOR strictly ignores it (it actually reads 'willbonus' as the save modifier instead)".into(),
        });
    }

    if utc.save_fortitude != 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTC-004",
            fields: vec![path("SaveFortitude")],
            severity: Severity::Info,
            message: "SaveFortitude is populated but KOTOR strictly ignores it (it actually reads 'fortbonus' as the save modifier instead)".into(),
        });
    }

    // UTC-005: Gender clamped max 4.
    if utc.gender_id > 4 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTC-005",
            fields: vec![path("Gender")],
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
            fields: vec![path("GoodEvil")],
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
        toolset_fields.push(path("Comment"));
    }
    if utc.morale != 0 {
        toolset_fields.push(path("Morale"));
    }
    if utc.morale_recovery != 0 {
        toolset_fields.push(path("MoraleRecovery"));
    }
    if utc.morale_breakpoint != 0 {
        toolset_fields.push(path("MoraleBreakpoint"));
    }
    if utc.palette_id != 0 {
        toolset_fields.push(path("PaletteID"));
    }
    if utc.body_variation != 0 {
        toolset_fields.push(path("BodyVariation"));
    }
    if utc.texture_variation != 0 {
        toolset_fields.push(path("TextureVar"));
    }
    if utc.blindspot != 0.0 {
        toolset_fields.push(path("BlindSpot"));
    }
    if utc.multiplier_set != 0 {
        toolset_fields.push(path("MultiplierSet"));
    }
    if utc.no_perm_death {
        toolset_fields.push(path("NoPermDeath"));
    }
    if utc.ignore_cre_path {
        toolset_fields.push(path("IgnoreCrePath"));
    }
    if utc.hologram {
        toolset_fields.push(path("Hologram"));
    }
    if utc.will_not_render {
        toolset_fields.push(path("WillNotRender"));
    }
    if utc.lawfulness != 0 {
        toolset_fields.push(path("LawfulChaotic"));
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
