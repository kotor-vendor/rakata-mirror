use crate::diagnostic::{LintDiagnostic, Severity};
use rakata_generics::uti::Uti;

/// Run specific multi-field integrity validation constraints for `.uti` files.
/// Identifies conflicts such as engine defaults and ignored fields.
pub fn lint(uti: &Uti) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // UTI-001: ModelVariation defaults to 1 if it is 0.
    if uti.model_variation == 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTI-001",
            fields: vec!["ModelVariation".to_string()],
            severity: Severity::Warning,
            message: "model variation is 0, but the engine forces this to 1 at runtime".into(),
        });
    }

    // UTI-002: Cost is ignored/informational (engine computes it).
    if uti.cost != 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTI-002",
            fields: vec!["Cost".to_string()],
            severity: Severity::Info,
            message: "Cost is populated, but the engine strictly ignores this and computes the item's cost dynamically".into(),
        });
    }

    // UTI-003: BodyVariation is ignored (engine reads from baseitems.2da).
    if uti.body_variation != 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTI-003",
            fields: vec!["BodyVariation".to_string()],
            severity: Severity::Info,
            message: "BodyVariation is populated, but the engine strictly ignores this and queries 'baseitems.2da' instead".into(),
        });
    }

    // UTI-004: Identify Toolset-only or dead fields
    let mut toolset_fields = Vec::new();
    if !uti.template_resref.is_empty() {
        toolset_fields.push("TemplateResRef".to_string());
    }
    if !uti.comment.is_empty() {
        toolset_fields.push("Comment".to_string());
    }
    if uti.palette_id != 0 {
        toolset_fields.push("PaletteID".to_string());
    }
    if uti.upgrade_level != 0 {
        toolset_fields.push("UpgradeLevel".to_string());
    }

    if !toolset_fields.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTI-004",
            fields: toolset_fields,
            severity: Severity::Info,
            message: "these toolset-specific fields are never read by the K1 engine".into(),
        });
    }

    // UTI-005: TextureVar is only read if model_type == 1.
    if uti.texture_variation != 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTI-005",
            fields: vec!["TextureVar".to_string()],
            severity: Severity::Info,
            message: "TextureVar is only evaluated conditionally if the item's 2DA 'model_type' is exactly 1".into(),
        });
    }

    diagnostics
}
