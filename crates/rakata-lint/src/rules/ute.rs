use crate::diagnostic::{LintDiagnostic, Severity};
use rakata_generics::ute::Ute;

/// Run specific multi-field integrity validation constraints for `.ute` files.
pub fn lint(ute: &Ute) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // UTE-001: Dead Difficulty Traces
    if ute.difficulty > 0 && ute.difficulty_index >= 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTE-001",
            fields: vec!["Difficulty".to_string(), "DifficultyIndex".to_string()],
            severity: Severity::Warning,
            message: "Difficulty is statically defined but will be ignored by the engine in favor of DifficultyIndex".into(),
        });
    }

    // UTE-002: Deficient Spawn Loops
    if ute.active && ute.creatures.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTE-002",
            fields: vec!["Active".to_string(), "CreatureList".to_string()],
            severity: Severity::Warning,
            message: "Encounter is marked Active but contains no entries in CreatureList".into(),
        });
    }

    // UTE-003: Dead Field Evaluation
    let mut dead_fields = Vec::new();
    if !ute.template_resref.is_blank() {
        dead_fields.push("TemplateResRef".to_string());
    }
    if !ute.comment.is_empty() {
        dead_fields.push("Comment".to_string());
    }
    if ute.palette_id != 0 {
        dead_fields.push("PaletteID".to_string());
    }
    if !dead_fields.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTE-003",
            fields: dead_fields,
            severity: Severity::Info,
            message:
                "File contains data in legacy artifacts that are completely ignored by the engine"
                    .into(),
        });
    }

    // UTE-004: Geometry Integrity Risk
    if ute.geometry.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTE-004",
            fields: vec!["Geometry".to_string()],
            severity: Severity::Warning,
            message: "Geometry has 0 vertices; if the list is explicitly defined in the GFF structure, the engine will crash on load".into(),
        });
    }

    diagnostics
}
