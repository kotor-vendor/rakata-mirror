use crate::diagnostic::{LintDiagnostic, Severity};
use rakata_generics::{Git, GitObjects};

/// Phase 1 lint rules for `.git` (module instance) files.
pub fn lint(git: &Git) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // GIT-001: Weather Zeroing (Info). If not 0xFF / 0, it will be zeroed if interior.
    if git.current_weather != 0xFF || git.weather_started {
        diagnostics.push(LintDiagnostic {
            rule_id: "GIT-001",
            fields: vec!["CurrentWeather".to_string(), "WeatherStarted".to_string()],
            severity: Severity::Info,
            message: "If this is an interior area, the engine will forcibly override CurrentWeather to 0xFF and WeatherStarted to 0".into(),
        });
    }

    // GIT-002: Camera Array Bounds. 51 or more cameras triggers a load failure.
    if git.cameras.len() >= 51 {
        diagnostics.push(LintDiagnostic {
            rule_id: "GIT-002",
            fields: vec!["CameraList".to_string()],
            severity: Severity::Error,
            message: "CameraList contains 51 or more entries, which triggers an immediate engine load failure".into(),
        });
    }

    if let Some(props) = &git.area_properties {
        // GIT-003: Stealth Clamping Constraint. Current XP clamped to Max XP.
        if props.stealth_xp_current > props.stealth_xp_max {
            diagnostics.push(LintDiagnostic {
                rule_id: "GIT-003",
                fields: vec!["StealthXPCurrent".to_string(), "StealthXPMax".to_string()],
                severity: Severity::Warning,
                message:
                    "StealthXPCurrent exceeds StealthXPMax; the engine will natively clamp this value"
                        .into(),
            });
        }

        // GIT-004: Volume Sub-Type Truncation. > 255 wraps to 8-bit byte.
        if props.ambient_snd_day_vol > 255 || props.ambient_snd_day_vol < 0 {
            diagnostics.push(LintDiagnostic {
                rule_id: "GIT-004",
                fields: vec!["AmbientSndDayVol".to_string()],
                severity: Severity::Warning,
                message: "AmbientSndDayVol exceeds 8-bit bounds (0-255); the engine will truncate and wrap this value".into(),
            });
        }

        if props.ambient_snd_nit_vol > 255 || props.ambient_snd_nit_vol < 0 {
            diagnostics.push(LintDiagnostic {
                rule_id: "GIT-004",
                fields: vec!["AmbientSndNitVol".to_string()],
                severity: Severity::Warning,
                message: "AmbientSndNitVol exceeds 8-bit bounds (0-255); the engine will truncate and wrap this value".into(),
            });
        }
    }

    // GIT-005: GeneratedType Truncation on sounds. Both forms of the list
    // carry the field, so unlike the template-resolution rules this one has
    // something to check in a savegame GIT too.
    let generated_type_truncation = match &git.sounds {
        GitObjects::Static(sounds) => sounds.iter().any(|s| s.generated_type > 255),
        GitObjects::Saved(sounds) => sounds.iter().any(|s| s.generated_type > 255),
    };
    if generated_type_truncation {
        diagnostics.push(LintDiagnostic {
            rule_id: "GIT-005",
            fields: vec!["GeneratedType".to_string()],
            severity: Severity::Warning,
            message: "A sound's GeneratedType exceeds 255; the engine will truncate and wrap this value to an 8-bit byte on save".into(),
        });
    }

    diagnostics
}
