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

    // ARE-002: ChanceRain/Snow/Lightning and WindPower are truncated to bytes.
    if are.chance_rain > 255 {
        diagnostics.push(LintDiagnostic {
            rule_id: "ARE-002",
            fields: vec!["ChanceRain".to_string()],
            severity: Severity::Warning,
            message: "ChanceRain is an INT in GFF but truncated to a byte at runtime; values > 255 wrap around".into(),
        });
    }

    if are.chance_snow > 255 {
        diagnostics.push(LintDiagnostic {
            rule_id: "ARE-002",
            fields: vec!["ChanceSnow".to_string()],
            severity: Severity::Warning,
            message: "ChanceSnow is an INT in GFF but truncated to a byte at runtime; values > 255 wrap around".into(),
        });
    }

    if are.chance_lightning > 255 {
        diagnostics.push(LintDiagnostic {
            rule_id: "ARE-002",
            fields: vec!["ChanceLightning".to_string()],
            severity: Severity::Warning,
            message: "ChanceLightning is an INT in GFF but truncated to a byte at runtime; values > 255 wrap around".into(),
        });
    }

    if are.wind_power > 255 {
        diagnostics.push(LintDiagnostic {
            rule_id: "ARE-002",
            fields: vec!["WindPower".to_string()],
            severity: Severity::Warning,
            message: "WindPower is an INT in GFF but truncated to a byte at runtime; values > 255 wrap around".into(),
        });
    }

    // ARE-003: Fog near/far fields are clamped to >= 0.0.
    if are.moon_fog_near < 0.0 || are.moon_fog_far < 0.0 || are.fog_near < 0.0 || are.fog_far < 0.0
    {
        diagnostics.push(LintDiagnostic {
            rule_id: "ARE-003",
            fields: vec![
                "MoonFogNear".to_string(),
                "MoonFogFar".to_string(),
                "SunFogNear".to_string(),
                "SunFogFar".to_string(),
            ],
            severity: Severity::Warning,
            message: "fog distances < 0.0 are clamped to 0.0 by the engine".into(),
        });
    }

    // ARE-004: Tag is always lowercased on load.
    if are.tag.chars().any(|c| c.is_uppercase()) {
        diagnostics.push(LintDiagnostic {
            rule_id: "ARE-004",
            fields: vec!["Tag".to_string()],
            severity: Severity::Warning,
            message: "Tag contains uppercase characters, but the engine lowercases area tags upon loading".into(),
        });
    }

    // ARE-005: Identify toolset/K2-only fields.
    let mut toolset_fields = Vec::new();
    if are.disable_transit {
        toolset_fields.push("DisableTransit".to_string());
    }
    if are.no_hang_back {
        toolset_fields.push("NoHangBack".to_string());
    }
    if are.player_only {
        toolset_fields.push("PlayerOnly".to_string());
    }
    if are.player_vs_player != 0 {
        toolset_fields.push("PlayerVsPlayer".to_string());
    }

    if !toolset_fields.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "ARE-005",
            fields: toolset_fields,
            severity: Severity::Info,
            message: "these toolset or K2-specific fields are never read by the K1 engine".into(),
        });
    }

    diagnostics
}
