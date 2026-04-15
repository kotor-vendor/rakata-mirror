use crate::diagnostic::{LintDiagnostic, Severity};
use rakata_generics::are::Are;

/// Run specific multi-field integrity validation constraints for `.are` files.
/// Identifies conflicts such as indoor locations being configured with weather.
pub fn lint(are: &Are) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // Context Rule: Indoor areas should generally not feature raining/snowing weather.
    if are.wind_power == 0 {
        if are.chance_rain > 0 {
            diagnostics.push(LintDiagnostic {
                rule_id: "ARE-001",
                field: "ChanceRain".to_string(),
                severity: Severity::Warning,
                message: "weather rain is set, but wind power is 0 (indoor)".into(),
            });
        }

        if are.chance_snow > 0 {
            diagnostics.push(LintDiagnostic {
                rule_id: "ARE-001",
                field: "ChanceSnow".to_string(),
                severity: Severity::Warning,
                message: "weather snow is set, but wind power is 0 (indoor)".into(),
            });
        }
    }

    diagnostics
}
