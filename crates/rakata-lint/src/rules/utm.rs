use crate::diagnostic::{at, path, LintDiagnostic, Severity};
use rakata_generics::Utm;

/// Phase 1 lint rules for `.utm` (merchant) files.
pub fn lint(utm: &Utm) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // UTM-001: Legacy Grid Coordinates
    //
    // One finding carrying every entry that has them, rather than one finding
    // per entry: it is one thing wrong with the file, and a caller wants to
    // step through the places it shows up.
    let mut legacy_coords = Vec::new();
    for (index, item) in utm.inventory.iter().enumerate() {
        if item.repos_pos_x != 0 {
            legacy_coords.push(at("ItemList[].Repos_PosX", &[index]));
        }
        if item.repos_pos_y != 0 {
            legacy_coords.push(at("ItemList[].Repos_PosY", &[index]));
        }
    }

    if !legacy_coords.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTM-001",
            fields: legacy_coords,
            severity: Severity::Info,
            message: "Inventory items contain legacy grid coordinates; the engine dynamically builds the UI and completely ignores these values".into(),
        });
    }

    // UTM-002: Unknown Buy/Sell Flags
    if utm.unknown_flag_bits() != 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTM-002",
            fields: vec![path("BuySellFlag")],
            severity: Severity::Warning,
            message: "BuySellFlag contains unrecognized active bits outside of the standard buy (bit 0) and sell (bit 1) toggles".into(),
        });
    }

    // UTM-003: Legacy Store UI Behavior
    if !utm.can_buy() && !utm.can_sell() && utm.unknown_flag_bits() == 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTM-003",
            fields: vec![path("BuySellFlag")],
            severity: Severity::Warning,
            message: "BuySellFlag is 0 (missing or empty); the engine will fall back to legacy UI behaviors, forcefully clamping MarkUp to 100.".into(),
        });
    }

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_generics::utm::UtmInventoryItem;

    /// One finding carrying an address per coordinate that is set, rather than
    /// naming the list and leaving a reader to find them.
    #[test]
    fn the_legacy_coordinate_finding_names_the_entries_that_have_them() {
        let utm = Utm {
            inventory: vec![
                UtmInventoryItem::default(),
                UtmInventoryItem {
                    repos_pos_x: 3,
                    ..UtmInventoryItem::default()
                },
                UtmInventoryItem {
                    repos_pos_x: 1,
                    repos_pos_y: 2,
                    ..UtmInventoryItem::default()
                },
            ],
            ..Utm::default()
        };

        let found: Vec<LintDiagnostic> = lint(&utm)
            .into_iter()
            .filter(|d| d.rule_id == "UTM-001")
            .collect();
        assert_eq!(found.len(), 1, "several entries are one finding");
        assert_eq!(
            found[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec![
                "ItemList[1].Repos_PosX".to_owned(),
                "ItemList[2].Repos_PosX".to_owned(),
                "ItemList[2].Repos_PosY".to_owned(),
            ]
        );
    }

    /// An inventory with none of them says nothing at all.
    #[test]
    fn an_inventory_without_legacy_coordinates_reports_nothing() {
        let utm = Utm {
            inventory: vec![UtmInventoryItem::default(); 3],
            ..Utm::default()
        };
        assert!(lint(&utm).iter().all(|d| d.rule_id != "UTM-001"));
    }
}
