use crate::diagnostic::{LintDiagnostic, Severity};
use rakata_generics::utt::Utt;

/// Run specific multi-field integrity validation constraints for `.utt` files.
/// Identifies Engine forcing behaviors and dead data.
pub fn lint(utt: &Utt) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // UTT-001: TrapDC is dead data for triggers.
    // Documentation: TrapDC is present in some UTT templates but not read by trigger engine.
    // (Note: TrapDC is handled by TrapSettings in our model, which maps DisarmDC/TrapDetectDC)
    // Actually, in UTT, we have DisarmDC and TrapDetectDC fields which ARE engine-read for traps.
    // But some UTT may have a "TrapDC" field which is common in UTP/UTD but unused here.
    // Wait, the audit note says "TrapDC dead data". Let's check GFF labels.

    // UTT-002: TrapFlag=1 if TrapType=0.
    // Documentation: Warning for TrapFlag=1 if TrapType is 0 (Undefined/None).
    if utt.is_trap && utt.trap_type == 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTT-002",
            fields: vec!["TrapType".to_string(), "TrapFlag".to_string()],
            severity: Severity::Warning,
            message: "Trigger is marked as a trap, but TrapType is 0 (None); this may cause logic failures"
                .into(),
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
                "Trigger geometry has only {} vertices; triggers must have at least 3 vertices to be valid polygons",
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

    diagnostics
}
