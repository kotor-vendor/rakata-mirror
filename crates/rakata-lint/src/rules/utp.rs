use crate::diagnostic::{LintDiagnostic, Severity};
use rakata_formats::GffStruct;
use rakata_generics::Utp;

/// Phase 1 lint rules for `.utp` (placeable) files.
///
/// Takes the raw struct alongside the typed view because one rule is about a
/// label the view deliberately does not model. `Utp` dropped `OnFailToOpen`
/// once the audit confirmed the placeable loader never reads it, and a field
/// the type does not carry cannot be reported from the type.
pub fn lint(utp: &Utp, root: &GffStruct) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // UTP-001: Static=1 forces Plot=1.
    if utp.is_static && !utp.plot {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTP-001",
            fields: vec!["Plot".to_string()],
            severity: Severity::Warning,
            message:
                "Static is true, but Plot is false; the engine will force Plot to true at runtime"
                    .into(),
        });
    }

    // UTP-002: Engine reads GroundPile then immediately overwrites it with 1.
    if !utp.ground_pile {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTP-002",
            fields: vec!["GroundPile".to_string()],
            severity: Severity::Info,
            message: "GroundPile is false; the engine will force this to true at runtime".into(),
        });
    }

    // UTP-003: OnFailToOpen is door-specific (UTD); the placeable engine never
    // reads it. Read off the raw tree, since the typed view drops dead labels.
    let on_fail_to_open_is_set = matches!(
        root.field("OnFailToOpen"),
        Some(rakata_formats::GffValue::ResRef(value)) if !value.is_blank()
    );
    if on_fail_to_open_is_set {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTP-003",
            fields: vec!["OnFailToOpen".to_string()],
            severity: Severity::Info,
            message:
                "OnFailToOpen script is set, but placeables do not use this event; it is dead data"
                    .into(),
        });
    }

    // UTP-004: CurrentHP is clamped to HP on template load.
    if utp.current_hp > utp.maximum_hp {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTP-004",
            fields: vec!["CurrentHP".to_string(), "HP".to_string()],
            severity: Severity::Error,
            message: format!(
                "CurrentHP ({}) exceeds maximum HP ({}); the engine will clamp this to {} at runtime",
                utp.current_hp, utp.maximum_hp, utp.maximum_hp
            ),
        });
    }

    // UTP-005: When PortraitId < 0xFFFE, the engine ignores the Portrait resref.
    if utp.portrait_id < 0xFFFE && !utp.portrait.is_blank() {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTP-005",
            fields: vec!["PortraitId".to_string(), "Portrait".to_string()],
            severity: Severity::Warning,
            message: format!(
                "PortraitId is {} (< 0xFFFE), so the engine will completely shadow and ignore the Portrait resref '{}'",
                utp.portrait_id, utp.portrait
            ),
        });
    }

    diagnostics
}
