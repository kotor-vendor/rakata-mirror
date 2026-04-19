use crate::diagnostic::{LintDiagnostic, Severity};
use rakata_core::ResRef;
use rakata_generics::uts::Uts;

/// Run specific multi-field integrity validation constraints for `.uts` files.
pub fn lint(uts: &Uts) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // UTS-001: Volume Ceiling
    if uts.volume > 127 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTS-001",
            fields: vec!["Volume".to_string()],
            severity: Severity::Warning,
            message: format!(
                "Volume ({}) exceeds the 0-127 engine boundary and may cause severe distortion/clipping",
                uts.volume
            ),
        });
    }

    // UTS-002: Audio Integrity
    let has_blank_sound = uts.sounds.iter().any(|s| s.sound == ResRef::blank());
    if has_blank_sound {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTS-002",
            fields: vec!["Sounds".to_string()],
            severity: Severity::Warning,
            message: "The sounds list contains blank entries; the engine will physically ignore these and not map them to playable memory".into(),
        });
    }

    // UTS-003: Emitter Verification
    if uts.sounds.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTS-003",
            fields: vec!["Sounds".to_string()],
            severity: Severity::Error,
            message: "Sound object contains no audio references; it will be loaded into active memory as a completely dead node".into(),
        });
    }

    // UTS-004: Byte Truncation Warnings
    if uts.generated_type > 255 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTS-004",
            fields: vec!["GeneratedType".to_string()],
            severity: Severity::Error,
            message: format!(
                "GeneratedType ({}) exceeds 255; the engine stores this as a single byte and will aggressively truncate it, physically corrupting the intended behavior",
                uts.generated_type
            ),
        });
    }

    // UTS-005: Legacy Engine Artifacts
    let mut legacy_fields = Vec::new();
    if uts.template_resref != ResRef::blank() {
        legacy_fields.push("TemplateResRef".to_string());
    }
    if uts.elevation != 0.0 {
        legacy_fields.push("Elevation".to_string());
    }
    if uts.priority != 0 {
        legacy_fields.push("Priority".to_string());
    }
    if uts.palette_id != 0 {
        legacy_fields.push("PaletteID".to_string());
    }

    if !legacy_fields.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTS-005",
            fields: legacy_fields,
            severity: Severity::Info,
            message: "Contains legacy Odyssey Engine artifacts (e.g., from Neverwinter Nights) that the KOTOR engine never natively evaluates".into(),
        });
    }

    diagnostics
}
