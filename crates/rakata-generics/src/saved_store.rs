//! Merchant stores as stored inside a save game.
//!
//! A static `.git` store is a placement referencing a `.utm`. A savegame
//! store carries the whole object inline, stock included, which is what makes
//! a merchant's current inventory survive a reload after you have bought half
//! of it.
//!
//! Unlike a placeable's container, a store always writes its `ItemList`:
//! every store in the fixture saves has the field, and none of them is empty.
//! Store items also carry an `Infinite` flag that no other list writes; see
//! [`SavedItem`](crate::saved_item::SavedItem).
//!
//! ## What is not modelled
//!
//! `ActionList`, `VarTable` and `SWVarTable` are live runtime state whose
//! layouts are only partly audited, and they are skipped for the same reason
//! [`SavedCreature`](crate::saved_creature::SavedCreature) skips them.

use crate::gff_helpers::{
    get_f32, get_i32, get_locstring, get_resref, get_string, get_u32, get_u8, upsert_field,
};
use crate::saved_item::SavedItem;
use rakata_core::ResRef;
use rakata_formats::{GffLocalizedString, GffStruct, GffValue};

/// A merchant store as stored inside a save game's module `GIT`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SavedStore {
    /// Object tag (`Tag`).
    pub tag: String,
    /// Runtime object id (`ObjectId`).
    pub object_id: u32,
    /// Displayed name (`LocName`).
    pub loc_name: GffLocalizedString,

    /// Whether the store buys, sells, or both (`BuySellFlag`).
    pub buy_sell_flag: u8,
    /// Percentage added when selling to the player (`MarkUp`).
    pub mark_up: i32,
    /// Percentage taken when buying from the player (`MarkDown`).
    pub mark_down: i32,
    /// Current stock (`ItemList`).
    pub items: Vec<SavedItem>,

    /// Accepts scripted commands (`Commandable`).
    pub commandable: bool,
    /// `OnOpenStore`.
    pub on_open_store: ResRef,

    /// World X position (`XPosition`).
    pub x_position: f32,
    /// World Y position (`YPosition`).
    pub y_position: f32,
    /// World Z position (`ZPosition`).
    pub z_position: f32,
    /// Facing X component (`XOrientation`).
    pub x_orientation: f32,
    /// Facing Y component (`YOrientation`).
    pub y_orientation: f32,
    /// Facing Z component (`ZOrientation`).
    pub z_orientation: f32,
}

impl SavedStore {
    /// Creates an empty saved store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads one saved `StoreList` element.
    pub fn from_struct(structure: &GffStruct) -> Self {
        Self {
            tag: get_string(structure, "Tag").unwrap_or_default(),
            object_id: get_u32(structure, "ObjectId").unwrap_or(0),
            loc_name: get_locstring(structure, "LocName")
                .cloned()
                .unwrap_or_default(),

            buy_sell_flag: get_u8(structure, "BuySellFlag").unwrap_or(0),
            mark_up: get_i32(structure, "MarkUp").unwrap_or(0),
            mark_down: get_i32(structure, "MarkDown").unwrap_or(0),
            items: match structure.field("ItemList") {
                Some(GffValue::List(entries)) => {
                    entries.iter().map(SavedItem::from_struct).collect()
                }
                _ => Vec::new(),
            },

            commandable: crate::gff_helpers::get_bool(structure, "Commandable").unwrap_or(false),
            on_open_store: get_resref(structure, "OnOpenStore").unwrap_or_default(),

            x_position: get_f32(structure, "XPosition").unwrap_or(0.0),
            y_position: get_f32(structure, "YPosition").unwrap_or(0.0),
            z_position: get_f32(structure, "ZPosition").unwrap_or(0.0),
            x_orientation: get_f32(structure, "XOrientation").unwrap_or(0.0),
            y_orientation: get_f32(structure, "YOrientation").unwrap_or(0.0),
            z_orientation: get_f32(structure, "ZOrientation").unwrap_or(0.0),
        }
    }

    /// Writes this store back into a `StoreList` element.
    pub fn to_struct(&self, index: usize) -> GffStruct {
        let mut s = GffStruct::new(i32::try_from(index).expect("store index fits i32"));

        upsert_field(&mut s, "Tag", GffValue::String(self.tag.clone()));
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id));
        upsert_field(
            &mut s,
            "LocName",
            GffValue::LocalizedString(self.loc_name.clone()),
        );

        upsert_field(&mut s, "BuySellFlag", GffValue::UInt8(self.buy_sell_flag));
        upsert_field(&mut s, "MarkUp", GffValue::Int32(self.mark_up));
        upsert_field(&mut s, "MarkDown", GffValue::Int32(self.mark_down));
        upsert_field(
            &mut s,
            "ItemList",
            GffValue::List(
                self.items
                    .iter()
                    .enumerate()
                    .map(|(index, item)| item.to_struct(index))
                    .collect(),
            ),
        );

        upsert_field(
            &mut s,
            "Commandable",
            GffValue::UInt8(self.commandable.into()),
        );
        upsert_field(&mut s, "OnOpenStore", GffValue::ResRef(self.on_open_store));

        upsert_field(&mut s, "XPosition", GffValue::Single(self.x_position));
        upsert_field(&mut s, "YPosition", GffValue::Single(self.y_position));
        upsert_field(&mut s, "ZPosition", GffValue::Single(self.z_position));
        upsert_field(&mut s, "XOrientation", GffValue::Single(self.x_orientation));
        upsert_field(&mut s, "YOrientation", GffValue::Single(self.y_orientation));
        upsert_field(&mut s, "ZOrientation", GffValue::Single(self.z_orientation));

        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_a_list_element() {
        let store = SavedStore {
            tag: "dan_merchant".to_string(),
            object_id: 0x8000_0009,
            buy_sell_flag: 3,
            mark_up: 100,
            mark_down: 50,
            items: vec![SavedItem {
                tag: "g_w_blstrpstl001".to_string(),
                stack_size: 1,
                infinite: Some(true),
                ..SavedItem::default()
            }],
            x_position: 3.0,
            on_open_store: ResRef::new("k_store_open").expect("valid resref"),
            ..SavedStore::default()
        };

        let parsed = SavedStore::from_struct(&store.to_struct(0));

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

        let parsed = SavedStore::from_struct(&store.to_struct(0));

        assert_eq!(parsed.items[0].infinite, Some(true));
    }
}
