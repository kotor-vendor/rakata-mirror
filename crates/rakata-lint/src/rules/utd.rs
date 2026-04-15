use crate::diagnostic::{LintDiagnostic, Severity};
use rakata_generics::utd::Utd;

/// Run specific multi-field integrity validation constraints for `.utd` files.
/// Identifies Engine forcing behaviors and dead data.
pub fn lint(utd: &Utd) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // UTD-001: Static forces Plot.
    // Documentation: Static=1 forces plot=1.
    if utd.is_static && !utd.plot {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTD-001",
            fields: vec!["Plot".to_string()],
            severity: Severity::Warning,
            message:
                "Static is true, but Plot is false; the engine will force Plot to true at runtime"
                    .into(),
        });
    }

    // UTD-002: CurrentHP clamped to HP.
    // Documentation: CurrentHP clamped to HP on template load.
    if utd.current_hp > utd.maximum_hp {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTD-002",
            fields: vec!["CurrentHP".to_string(), "HP".to_string()],
            severity: Severity::Error,
            message: format!(
                "CurrentHP ({}) exceeds maximum HP ({}); the engine will clamp this to {} at runtime",
                utd.current_hp, utd.maximum_hp, utd.maximum_hp
            ),
        });
    }

    diagnostics
}
