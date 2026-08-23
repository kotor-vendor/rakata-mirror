//! Store placements in a GIT.

use rakata_core::ResRef;
use rakata_formats::{GffLocalizedString, GffModel, GffStruct};

use super::item::SavedItem;
use super::GitObjectPlacement;
/// A store instance placed in the area (struct type 0xb).
///
/// Stores use `ResRef` (not `TemplateResRef`) for the template reference.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_manual_element]
pub struct GitStore {
    /// The block both forms carry, which the list declares as its element.
    ///
    /// No `#[gff]`: the arm contributes its parts to the split, and the
    /// element is this block, so declaring it here too would make one label
    /// two declarations. The arm's own codec reads and writes it.
    pub common: GitObjectPlacement,
    /// Template resref (`ResRef`). Note the non-standard field name.
    #[gff(ResRef, unexamined)]
    pub resref: ResRef,
}

// =========================================================================
// The saved form
// =========================================================================

// Merchant stores as stored inside a save game.
//
// A static `.git` store is a placement referencing a `.utm`. A savegame
// store carries the whole object inline, stock included, which is what makes
// a merchant's current inventory survive a reload after you have bought half
// of it.
//
// Unlike a placeable's container, a store always writes its `ItemList`:
// every store in the fixture saves has the field, and none of them is empty.
// Store items also carry an `Infinite` flag that no other list writes; see
// [`SavedItem`](crate::saved_item::SavedItem).
//
// ## What is not modelled
//
// `ActionList`, `VarTable` and `SWVarTable` are live runtime state whose
// layouts are only partly audited, and they are skipped for the same reason
// [`SavedCreature`](crate::git::creature::SavedCreature) skips them.

/// A merchant store as stored inside a save game's module `GIT`.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_manual_element]
pub struct SavedStore {
    /// The block both forms carry, which the list declares as its element.
    ///
    /// No `#[gff]`: the arm contributes its parts to the split, and the
    /// element is this block, so declaring it here too would make one label
    /// two declarations. The arm's own codec reads and writes it.
    pub common: GitObjectPlacement,
    /// Whether the store buys, sells, or both (`BuySellFlag`).
    #[gff(BuySellFlag, constructed = 3)]
    pub buy_sell_flag: u8,
    /// Accepts scripted commands (`Commandable`).
    #[gff(Commandable, unexamined)]
    pub commandable: bool,
    /// Current stock (`ItemList`).
    #[gff(ItemList, not_a_constant, list = SavedItem, element_extra = GitObjectPlacement, element_id = positional)]
    pub items: Vec<SavedItem>,
    /// Displayed name (`LocName`).
    #[gff(LocName, stamped)]
    pub loc_name: GffLocalizedString,
    /// Percentage taken when buying from the player (`MarkDown`).
    #[gff(MarkDown, stamped)]
    pub mark_down: i32,
    /// Percentage added when selling to the player (`MarkUp`).
    #[gff(MarkUp, stamped)]
    pub mark_up: i32,
    /// `OnOpenStore`.
    #[gff(OnOpenStore, stamped)]
    pub on_open_store: ResRef,
    /// Object tag (`Tag`).
    #[gff(Tag, stamped)]
    pub tag: String,
}

impl GitStore {
    /// Reads one element, with the block the list declares as its element.
    pub fn read_element(structure: &GffStruct) -> Self {
        Self {
            common: GitObjectPlacement::read_declared(structure),
            ..Self::read_declared(structure)
        }
    }

    /// Writes one element, the common block included.
    pub fn write_element(&self, structure: &mut GffStruct) {
        self.write_declared(structure);
        self.common.write_declared(structure);
    }
}

impl SavedStore {
    /// Reads one element, with the block the list declares as its element.
    pub fn read_element(structure: &GffStruct) -> Self {
        Self {
            common: GitObjectPlacement::read_declared(structure),
            ..Self::read_declared(structure)
        }
    }

    /// Writes one element, the common block included.
    pub fn write_element(&self, structure: &mut GffStruct) {
        self.write_declared(structure);
        self.common.write_declared(structure);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::ObjectId;

    /// One value written into an element struct carrying the list's own id.
    macro_rules! written {
        ($value:expr, $id:expr) => {{
            let mut element = GffStruct::new($id);
            $value.write_element(&mut element);
            element
        }};
    }

    #[test]
    fn round_trips_through_a_list_element() {
        let store = SavedStore {
            tag: "dan_merchant".to_string(),
            common: GitObjectPlacement {
                x_position: 3.0,
                object_id: ObjectId::new(0x8000_0009),
                ..GitObjectPlacement::default()
            },
            buy_sell_flag: 3,
            mark_up: 100,
            mark_down: 50,
            items: vec![SavedItem {
                tag: "g_w_blstrpstl001".to_string(),
                stack_size: 1,
                infinite: Some(true),
                ..SavedItem::default()
            }],
            on_open_store: ResRef::new("k_store_open").expect("valid resref"),
            ..SavedStore::default()
        };

        let parsed = SavedStore::read_element(&written!(store, 0));

        assert_eq!(parsed, store);
    }

    #[test]
    fn stock_keeps_its_infinite_flags() {
        let store = SavedStore {
            items: vec![SavedItem {
                infinite: Some(true),
                ..SavedItem::default()
            }],
            ..SavedStore::default()
        };

        let parsed = SavedStore::read_element(&written!(store, 0));

        assert_eq!(parsed.items[0].infinite, Some(true));
    }
}
