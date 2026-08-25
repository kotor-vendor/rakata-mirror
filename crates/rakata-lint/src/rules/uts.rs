use crate::diagnostic::{path, LintDiagnostic, Severity};
use rakata_core::ResRef;
use rakata_generics::Uts;

/// Phase 1 lint rules for `.uts` (sound) files.
pub fn lint(uts: &Uts) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // UTS-001: Volume Ceiling
    if uts.volume > 127 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTS-001",
            fields: vec![path("Volume")],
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
            fields: vec![path("Sounds")],
            severity: Severity::Warning,
            message: "The sounds list contains blank entries; the engine will physically ignore these and not map them to playable memory".into(),
        });
    }

    // UTS-003: Emitter Verification
    if uts.sounds.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTS-003",
            fields: vec![path("Sounds")],
            severity: Severity::Error,
            message: "Sound object contains no audio references; it will be loaded into active memory as a completely dead node".into(),
        });
    }

    // UTS-004: Byte Truncation Warnings
    if uts.generated_type > 255 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTS-004",
            fields: vec![path("GeneratedType")],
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
        legacy_fields.push(path("TemplateResRef"));
    }
    if uts.elevation != 0.0 {
        legacy_fields.push(path("Elevation"));
    }
    if uts.priority != 0 {
        legacy_fields.push(path("Priority"));
    }
    if uts.palette_id != 0 {
        legacy_fields.push(path("PaletteID"));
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
