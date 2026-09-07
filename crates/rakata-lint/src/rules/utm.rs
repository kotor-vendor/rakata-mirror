use crate::diagnostic::{at, path, LintDiagnostic, Severity};
use rakata_formats::gff::{GffStruct, GffValue};
use rakata_generics::Utm;

/// Whether entry `index` spells its shop-grid Y coordinate with a capital `Y`.
///
/// The reader takes either spelling and collapses them into one member, so the
/// typed view cannot say which was on disk. A finding has to name the label the
/// file actually holds or a caller goes looking for one that is not there.
/// Anything that is not the capitalised spelling, including an element that
/// carries neither, reports as the engine's own lowercase label.
fn carries_capitalised_y(root: &GffStruct, index: usize) -> bool {
    let Some(GffValue::List(items)) = root.field("ItemList") else {
        return false;
    };
    let Some(element) = items.get(index) else {
        return false;
    };
    element.field("Repos_Posy").is_none() && element.field("Repos_PosY").is_some()
}

/// Phase 1 lint rules for `.utm` (merchant) files.
///
/// Takes the raw `root` alongside the typed view because the shop-grid Y
/// coordinate has two spellings the reader accepts and the typed view keeps
/// only one member for. Naming the wrong one sends a caller looking for a
/// label the file does not contain.
pub fn lint(utm: &Utm, root: &GffStruct) -> Vec<LintDiagnostic> {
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
            legacy_coords.push(if carries_capitalised_y(root, index) {
                at("ItemList[].Repos_PosY", &[index])
            } else {
                at("ItemList[].Repos_Posy", &[index])
            });
        }
    }

    if !legacy_coords.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTM-001",
            fields: legacy_coords,
            severity: Severity::Info,
            message: "Inventory items carry legacy shop-grid coordinates; LoadStore never reads them and the shop UI is built when the player opens it".into(),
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

    // UTM-003: Legacy Store UI Behaviour
    if !utm.can_buy() && !utm.can_sell() && utm.unknown_flag_bits() == 0 {
        diagnostics.push(LintDiagnostic {
            rule_id: "UTM-003",
            fields: vec![path("BuySellFlag")],
            severity: Severity::Warning,
            message: "BuySellFlag is 0 (missing or empty); the engine falls back to legacy UI behaviour and clamps MarkUp to 100.".into(),
        });
    }

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_formats::gff::GffLabel;
    use rakata_generics::utm::UtmInventoryItem;

    /// An `ItemList` whose element `index` carries `label` with a set value.
    fn root_with_y_label(index: usize, label: Option<&'static str>) -> GffStruct {
        let mut items = vec![GffStruct::new(-1); index + 1];
        if let Some(label) = label {
            items[index].push_field(GffLabel::from_static(label), GffValue::UInt16(2));
        }
        let mut root = GffStruct::new(-1);
        root.push_field(GffLabel::from_static("ItemList"), GffValue::List(items));
        root
    }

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

        let root = root_with_y_label(2, Some("Repos_Posy"));
        let found: Vec<LintDiagnostic> = lint(&utm, &root)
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
                "ItemList[2].Repos_Posy".to_owned(),
            ]
        );
    }

    /// The reader takes either spelling, so the finding has to name the one on
    /// disk. Both directions are asserted: naming the wrong label sends a
    /// caller searching for something the file does not contain.
    #[test]
    fn the_finding_names_the_y_spelling_the_file_actually_carries() {
        let utm = Utm {
            inventory: vec![UtmInventoryItem {
                repos_pos_y: 2,
                ..UtmInventoryItem::default()
            }],
            ..Utm::default()
        };

        let named = |label: Option<&'static str>| {
            lint(&utm, &root_with_y_label(0, label))
                .into_iter()
                .find(|d| d.rule_id == "UTM-001")
                .expect("a set coordinate is always one finding")
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
        };

        assert_eq!(named(Some("Repos_Posy")), vec!["ItemList[0].Repos_Posy"]);
        assert_eq!(named(Some("Repos_PosY")), vec!["ItemList[0].Repos_PosY"]);
        assert_eq!(
            named(None),
            vec!["ItemList[0].Repos_Posy"],
            "with no label on disk, the engine's own spelling is the honest guess"
        );
    }

    /// An inventory with none of them says nothing at all.
    #[test]
    fn an_inventory_without_legacy_coordinates_reports_nothing() {
        let utm = Utm {
            inventory: vec![UtmInventoryItem::default(); 3],
            ..Utm::default()
        };
        let root = root_with_y_label(2, None);
        assert!(lint(&utm, &root).iter().all(|d| d.rule_id != "UTM-001"));
    }
}
