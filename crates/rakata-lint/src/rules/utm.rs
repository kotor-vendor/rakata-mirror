use crate::diagnostic::{LintDiagnostic, Severity};
use rakata_generics::Utm;

/// Run specific multi-field integrity validation constraints for `.utm` files.
pub fn lint(utm: &Utm) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // UTM-001: Legacy Grid Coordinates
    let mut has_legacy_coords = false;
    for item in &utm.inventory {
        if item.repos_pos_x != 0 || item.repos_pos_y != 0 {
            has_legacy_coords = true;
            break;
        }
    }

    if has_legacy_coords {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTM-001",
            fields: vec!["Repos_PosX".to_string(), "Repos_PosY".to_string()],
            severity: Severity::Info,
            message: "Inventory items contain legacy grid coordinates; the engine dynamically builds the UI and completely ignores these values".into(),
        });
    }

    // UTM-002: Unknown Buy/Sell Flags
    if utm.buy_sell_unknown_bits != 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTM-002",
            fields: vec!["BuySellFlag".to_string()],
            severity: Severity::Warning,
            message: "BuySellFlag contains unrecognized active bits outside of the standard buy (bit 0) and sell (bit 1) toggles".into(),
        });
    }

    // UTM-003: Legacy Store UI Behavior
    if !utm.can_buy && !utm.can_sell && utm.buy_sell_unknown_bits == 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTM-003",
            fields: vec!["BuySellFlag".to_string()],
            severity: Severity::Warning,
            message: "BuySellFlag is 0 (missing or empty); the engine will fall back to legacy UI behaviors, forcefully clamping MarkUp to 100.".into(),
        });
    }

    diagnostics
}
