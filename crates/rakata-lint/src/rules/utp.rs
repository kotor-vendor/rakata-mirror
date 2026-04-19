use crate::diagnostic::{LintDiagnostic, Severity};
use rakata_generics::Utp;

/// Run specific multi-field integrity validation constraints for `.utp` files.
/// Identifies Engine forcing behaviors and dead data.
pub fn lint(utp: &Utp) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // UTP-001: Static forces Plot.
    // Documentation: Static=1 forces plot=1.
    if utp.is_static && !utp.plot {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTP-001",
            fields: vec!["Plot".to_string()],
            severity: Severity::Warning,
            message:
                "Static is true, but Plot is false; the engine will force Plot to true at runtime"
                    .into(),
        });
    }

    // UTP-002: GroundPile forced to 1.
    // Documentation: Engine reads value then immediately overwrites with 1.
    if !utp.ground_pile {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTP-002",
            fields: vec!["GroundPile".to_string()],
            severity: Severity::Info,
            message: "GroundPile is false; the engine will force this to true at runtime".into(),
        });
    }

    // UTP-003: OnFailToOpen is dead data for placeables.
    // Documentation: OnFailToOpen is door-specific (UTD), NOT read by placeable engine.
    if !utp.on_fail_to_open.is_blank() {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTP-003",
            fields: vec!["OnFailToOpen".to_string()],
            severity: Severity::Info,
            message:
                "OnFailToOpen script is set, but placeables do not use this event; it is dead data"
                    .into(),
        });
    }

    // UTP-004: CurrentHP clamped to HP.
    // Documentation: CurrentHP clamped to HP on template load.
    if utp.current_hp > utp.maximum_hp {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTP-004",
            fields: vec!["CurrentHP".to_string(), "HP".to_string()],
            severity: Severity::Error,
            message: format!(
                "CurrentHP ({}) exceeds maximum HP ({}); the engine will clamp this to {} at runtime",
                utp.current_hp, utp.maximum_hp, utp.maximum_hp
            ),
        });
    }

    // UTP-005: PortraitId shadowing.
    // Documentation: If PortraitId < 0xFFFE, the Portrait string resref is ignored.
    if utp.portrait_id < 0xFFFE && !utp.portrait.is_blank() {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTP-005",
            fields: vec!["PortraitId".to_string(), "Portrait".to_string()],
            severity: Severity::Warning,
            message: format!(
                "PortraitId is {} (< 0xFFFE), so the engine will completely shadow and ignore the Portrait resref '{}'",
                utp.portrait_id, utp.portrait
            ),
        });
    }

    diagnostics
}
