use crate::diagnostic::{LintDiagnostic, Severity};
use rakata_formats::gff::{GffStruct, GffValue};

/// Run specific multi-field integrity validation constraints for `.are` files.
/// Identifies conflicts such as indoor locations being configured with weather.
pub fn lint(root: &GffStruct) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // Context Rule: Indoor areas should generally not feature raining/snowing weather
    if let Some(GffValue::UInt8(wind_power)) = root.field("WindPower") {
        if *wind_power == 0 {
            if let Some(GffValue::UInt8(chance_rain)) = root.field("ChanceRain") {
                if *chance_rain > 0 {
                    diagnostics.push(LintDiagnostic {
                        rule_id: "ARE-001",
                        field: "ChanceRain".to_string(),
                        severity: Severity::Warning,
                        message: "weather rain is set, but wind power is 0 (indoor)".into(),
                    });
                }
            }
            if let Some(GffValue::UInt8(chance_snow)) = root.field("ChanceSnow") {
                if *chance_snow > 0 {
                    diagnostics.push(LintDiagnostic {
                        rule_id: "ARE-001",
                        field: "ChanceSnow".to_string(),
                        severity: Severity::Warning,
                        message: "weather snow is set, but wind power is 0 (indoor)".into(),
                    });
                }
            }
        }
    }

    diagnostics
}
