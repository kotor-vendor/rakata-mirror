use crate::diagnostic::{LintDiagnostic, Severity};
use rakata_generics::are::Are;

/// Run specific multi-field integrity validation constraints for `.are` files.
/// Identifies conflicts such as indoor locations being configured with weather.
pub fn lint(are: &Are) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // Context Rule: Interior areas (Flags & 1) will aggressively discard all weather properties.
    if (are.flags & 1) != 0 {
        if are.chance_rain > 0 {
            diagnostics.push(LintDiagnostic {
                rule_id: "ARE-001",
                fields: vec!["ChanceRain".to_string(), "Flags".to_string()],
                severity: Severity::Warning,
                message: "weather rain is set, but area is flagged interior and the engine will discard it".into(),
            });
        }

        if are.chance_snow > 0 {
            diagnostics.push(LintDiagnostic {
                rule_id: "ARE-001",
                fields: vec!["ChanceSnow".to_string(), "Flags".to_string()],
                severity: Severity::Warning,
                message: "weather snow is set, but area is flagged interior and the engine will discard it".into(),
            });
        }

        if are.chance_lightning > 0 {
            diagnostics.push(LintDiagnostic {
                rule_id: "ARE-001",
                fields: vec!["ChanceLightning".to_string(), "Flags".to_string()],
                severity: Severity::Warning,
                message: "weather lightning is set, but area is flagged interior and the engine will discard it".into(),
            });
        }

        if are.wind_power > 0 {
            diagnostics.push(LintDiagnostic {
                rule_id: "ARE-001",
                fields: vec!["WindPower".to_string(), "Flags".to_string()],
                severity: Severity::Warning,
                message:
                    "wind power is set, but area is flagged interior and the engine will discard it"
                        .into(),
            });
        }
    }

    diagnostics
}
