use crate::diagnostic::{LintDiagnostic, Severity};
use rakata_generics::Ifo;

/// Phase 1 lint rules for `.ifo` (module info) files.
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

    // IFO-002: Mod_XPScale is inert. Zero stays the trigger because it is what
    // somebody sets when trying to disable XP, which is the author who needs
    // telling that the edit does nothing.
    if ifo.xp_scale == 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "IFO-002",
            fields: vec!["Mod_XPScale".to_string()],
            severity: Severity::Info,
            message: "Mod_XPScale is 0, but the engine strictly ignores this and never applies it to awarded XP, so setting it has no in-engine effect".into(),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// `Ifo::default()` trips several other rules, so pick IFO-002 out by id
    /// rather than asserting on the diagnostic count.
    fn ifo_002(diags: &[LintDiagnostic]) -> Option<&LintDiagnostic> {
        diags.iter().find(|d| d.rule_id == "IFO-002")
    }

    #[test]
    fn zero_xp_scale_reports_the_field_as_inert() {
        let ifo = Ifo {
            xp_scale: 0,
            ..Ifo::default()
        };
        let diags = lint(&ifo);
        let d = ifo_002(&diags).expect("IFO-002 must fire on a zero scale");

        // Info, not Warning: the engine never applies this field, so a zero
        // has no consequence to warn about.
        assert_eq!(d.severity, Severity::Info);
        assert_eq!(d.fields, vec!["Mod_XPScale".to_string()]);

        // The message must not promise a gameplay effect. It said XP would
        // halt, which does not happen, and that is what this rule exists to
        // stop telling people.
        assert!(d.message.contains("no in-engine effect"));
        assert!(!d.message.to_lowercase().contains("halt"));
    }

    #[test]
    fn non_zero_xp_scale_is_silent() {
        let ifo = Ifo {
            xp_scale: 10,
            ..Ifo::default()
        };
        assert!(ifo_002(&lint(&ifo)).is_none());
    }
}
