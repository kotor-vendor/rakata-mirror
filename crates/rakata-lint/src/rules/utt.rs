use crate::diagnostic::{LintDiagnostic, Severity};
use rakata_generics::Utt;

/// Run specific multi-field integrity validation constraints for `.utt` files.
/// Identifies Engine forcing behaviors and dead data.
pub fn lint(utt: &Utt) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // UTT-001: Transition Fields Validation
    // Documentation: If Type==1 (Transition), it should have a meaningful link.
    if utt.type_id == 1
        && utt.linked_to.is_empty()
        && utt.linked_to_module.is_blank()
        && !utt.transition_destination.string_ref.is_valid()
        && utt.transition_destination.substrings.is_empty()
    {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTT-001",
            fields: vec![
                "Type".to_string(),
                "LinkedTo".to_string(),
                "LinkedToModule".to_string(),
                "TransitionDestin".to_string(),
            ],
            severity: Severity::Warning,
            message: "Trigger is a transition (Type=1) but has no destination configured".into(),
        });
    }

    // UTT-002: Trap Consistency
    // Documentation: TrapDetectDC/DisarmDC are ignored by engine (pulled from 2DA).
    // Also if TrapFlag=1 but Type!=2, engine won't treat it as a trap.
    if utt.trap_detect_dc != 0 || utt.trap_disarm_dc != 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTT-002",
            fields: vec!["TrapDetectDC".to_string(), "DisarmDC".to_string()],
            severity: Severity::Info,
            message: "Trigger trap DCs are ignored by the engine; it derives them from traps.2da"
                .into(),
        });
    }
    if utt.is_trap && utt.type_id != 2 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTT-002",
            fields: vec!["TrapFlag".to_string(), "Type".to_string()],
            severity: Severity::Warning,
            message: "Trigger has TrapFlag=1 but Type is not 2 (Trap); the engine will not treat this as a trap".into(),
        });
    }

    // UTT-003: Geometry vertex count < 3.
    // Documentation: Triggers must be polygons with at least 3 vertices.
    if utt.geometry.len() < 3 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTT-003",
            fields: vec!["Geometry".to_string()],
            severity: Severity::Warning,
            message: format!(
                "Trigger geometry has only {} vertices; valid polygons require at least 3",
                utt.geometry.len()
            ),
        });
    }

    // UTT-004: OnClick default bug.
    // Documentation: OnClick only fires for Transition triggers (Type 1), not Generic triggers (Type 0).
    // Toolset often defaults OnClick to void_script.
    if utt.type_id == 0 && !utt.on_click.is_blank() {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTT-004",
            fields: vec!["OnClick".to_string(), "Type".to_string()],
            severity: Severity::Info,
            message: "OnClick script is set on a Generic trigger; this event only fires for Transition triggers"
                .into(),
        });
    }

    // UTT-005: HighlightHeight clamping.
    // Documentation: Values <= 0.0 are ignored by the engine, defaulting to 0.1.
    if utt.highlight_height <= 0.0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTT-005",
            fields: vec!["HighlightHeight".to_string()],
            severity: Severity::Info,
            message: "HighlightHeight is <= 0.0; the engine will ignore this and default to 0.1"
                .into(),
        });
    }

    // UTT-006: Portrait ResRef shadowing.
    // Documentation: If PortraitId < 0xFFFE, the Portrait ResRef field is ignored.
    if utt.portrait_id < 0xFFFE && !utt.portrait.is_blank() {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTT-006",
            fields: vec!["PortraitId".to_string(), "Portrait".to_string()],
            severity: Severity::Warning,
            message: format!(
                "PortraitId is {} (< 0xFFFE), so the engine will completely shadow and ignore the Portrait resref '{}'",
                utt.portrait_id, utt.portrait
            ),
        });
    }

    // UTT-007: PartyRequired is dead data.
    // Documentation: PartyRequired was a NWN field never read by the K1 engine.
    if utt.party_required {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTT-007",
            fields: vec!["PartyRequired".to_string()],
            severity: Severity::Info,
            message: "PartyRequired is set but is never read by the K1 engine (dead data)".into(),
        });
    }

    diagnostics
}
