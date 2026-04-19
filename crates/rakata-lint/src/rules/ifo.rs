use crate::diagnostic::{LintDiagnostic, Severity};
use rakata_generics::Ifo;

/// Run specific multi-field integrity validation constraints for `.ifo` files.
pub fn lint(ifo: &Ifo) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // IFO-001: Direction Fallback
    if ifo.entry_dir_x == 0.0 && ifo.entry_dir_y == 0.0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "IFO-001",
            fields: vec!["Mod_Entry_Dir_X".to_string(), "Mod_Entry_Dir_Y".to_string()],
            severity: Severity::Warning,
            message: "Entry direction evaluates to 0.0; the engine will lock the player spawn facing east (1.0, 0.0)".into(),
        });
    }

    // IFO-002: XP Dead-Scaling
    if ifo.xp_scale == 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "IFO-002",
            fields: vec!["Mod_XPScale".to_string()],
            severity: Severity::Warning,
            message: "XP scale is 0, which will completely halt all localized XP acquisition"
                .into(),
        });
    }

    // IFO-003: Eternal Day/Night Bounds
    if ifo.dawn_hour == ifo.dusk_hour {
        diagnostics.push(LintDiagnostic {
            rule_id: "IFO-003",
            fields: vec!["Mod_DawnHour".to_string(), "Mod_DuskHour".to_string()],
            severity: Severity::Warning,
            message: "Dawn and Dusk hours are identical; the engine forcibly overrides transition indices to 3/4 to avoid lighting loop crashes.".into(),
        });
    }

    // IFO-004: Void Area Initialization
    if ifo.areas.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "IFO-004",
            fields: vec!["Mod_Area_list".to_string()],
            severity: Severity::Error,
            message: "Area list is completely empty, which will fault the engine load cycle".into(),
        });
    }

    // IFO-005: Dangling NWM Structure
    if ifo.is_nwm_file && ifo.nwm_res_name.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "IFO-005",
            fields: vec!["Mod_IsNWMFile".to_string(), "Mod_NWMResName".to_string()],
            severity: Severity::Warning,
            message: "Module flagged as NWM file but no NWM resource name is provided, leading to unstable execution".into(),
        });
    }

    diagnostics
}
