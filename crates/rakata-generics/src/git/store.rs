//! Store placements in a GIT.

use rakata_core::ResRef;
use rakata_formats::{
    gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffType, ReaderSubstitute,
    },
    GffLocalizedString, GffStruct, GffValue,
};

use super::item::SavedItem;
use super::object_id_or_invalid;
use crate::shared::ObjectId;
use rakata_formats::gff::{
    get_f32, get_i32, get_locstring, get_resref, get_string, get_u8, upsert_field,
};
use rakata_formats::gff_label;

/// A store instance placed in the area (struct type 0xb).
///
/// Stores use `ResRef` (not `TemplateResRef`) for the template reference.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitStore {
    /// Template resref (`ResRef`). Note the non-standard field name.
    pub resref: ResRef,
    /// X orientation (`XOrientation`).
    pub x_orientation: f32,
    /// Y orientation (`YOrientation`).
    pub y_orientation: f32,
    /// Z orientation (`ZOrientation`).
    pub z_orientation: f32,
    /// X position (`XPosition`).
    pub x_position: f32,
    /// Y position (`YPosition`).
    pub y_position: f32,
    /// Z position (`ZPosition`).
    pub z_position: f32,
    /// Runtime object ID (`ObjectId`). Save-game only.
    pub object_id: ObjectId,
}

impl GitStore {
    pub(crate) fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            resref: get_resref(s, "ResRef").unwrap_or_default(),
            x_orientation: get_f32(s, "XOrientation").unwrap_or(0.0),
            y_orientation: get_f32(s, "YOrientation").unwrap_or(0.0),
            z_orientation: get_f32(s, "ZOrientation").unwrap_or(0.0),
            x_position: get_f32(s, "XPosition").unwrap_or(0.0),
            y_position: get_f32(s, "YPosition").unwrap_or(0.0),
            z_position: get_f32(s, "ZPosition").unwrap_or(0.0),
            object_id: object_id_or_invalid(s),
        }
    }

    pub(crate) fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(11);
        upsert_field(&mut s, gff_label!("ResRef"), GffValue::ResRef(self.resref));
        upsert_field(
            &mut s,
            gff_label!("XOrientation"),
            GffValue::Single(self.x_orientation),
        );
        upsert_field(
            &mut s,
            gff_label!("YOrientation"),
            GffValue::Single(self.y_orientation),
        );
        upsert_field(
            &mut s,
            gff_label!("ZOrientation"),
            GffValue::Single(self.z_orientation),
        );
        upsert_field(
            &mut s,
            gff_label!("XPosition"),
            GffValue::Single(self.x_position),
        );
        upsert_field(
            &mut s,
            gff_label!("YPosition"),
            GffValue::Single(self.y_position),
        );
        upsert_field(
            &mut s,
            gff_label!("ZPosition"),
            GffValue::Single(self.z_position),
        );
        upsert_field(
            &mut s,
            gff_label!("ObjectId"),
            GffValue::UInt32(self.object_id.get()),
        );
        s
    }
}

/// GIT `StoreList` entry child schema (struct type 0xb).
pub(crate) static STORE_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt32(0x7F00_0000),
            DocCitation::new("git.md: every one of the nine area-level list dispatchers uses the identical ObjectId default of 0x7F000000, read once ahead of the static/saved branch, so one default covers every list in both forms"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ResRef",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "XOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "YOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ZOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "XPosition",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "YPosition",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ZPosition",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "BuySellFlag",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(3), DocCitation::new("utm.md: BuySellFlag falls back to whatever the store already holds rather than resetting to a literal, and a freshly constructed store starts at 3, buy and sell both allowed")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Commandable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ItemList",
        expected_type: GffType::List,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("utm.md: LoadStore gates its whole ItemList block on the list being found and is purely additive either way, so an absent list leaves the store's existing stock untouched rather than cleared"), ReaderSubstitute::NotDerived),
        children: Some(crate::git::item::ITEM_LIST_CHILDREN),
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "LocName",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::EmptyLocalizedString, DocCitation::new("utm.md: Tag and LocName are unconditional literal stamps, MarkUp and MarkDown unconditional literal 0, and OnOpenStore an unconditional empty resref, none with a presence check consulted afterward")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "MarkDown",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("utm.md: Tag and LocName are unconditional literal stamps, MarkUp and MarkDown unconditional literal 0, and OnOpenStore an unconditional empty resref, none with a presence check consulted afterward")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "MarkUp",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("utm.md: Tag and LocName are unconditional literal stamps, MarkUp and MarkDown unconditional literal 0, and OnOpenStore an unconditional empty resref, none with a presence check consulted afterward")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnOpenStore",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utm.md: Tag and LocName are unconditional literal stamps, MarkUp and MarkDown unconditional literal 0, and OnOpenStore an unconditional empty resref, none with a presence check consulted afterward")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utm.md: Tag and LocName are unconditional literal stamps, MarkUp and MarkDown unconditional literal 0, and OnOpenStore an unconditional empty resref, none with a presence check consulted afterward")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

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
// [`SavedCreature`](crate::saved_creature::SavedCreature) skips them.

/// A merchant store as stored inside a save game's module `GIT`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SavedStore {
    /// Object tag (`Tag`).
    pub tag: String,
    /// Runtime object id (`ObjectId`).
    pub object_id: ObjectId,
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
            object_id: object_id_or_invalid(structure),
            loc_name: get_locstring(structure, "LocName")
                .cloned()
                .unwrap_or_default(),

            buy_sell_flag: get_u8(structure, "BuySellFlag").unwrap_or(3),
            mark_up: get_i32(structure, "MarkUp").unwrap_or(0),
            mark_down: get_i32(structure, "MarkDown").unwrap_or(0),
            items: match structure.field("ItemList") {
                Some(GffValue::List(entries)) => {
                    entries.iter().map(SavedItem::from_struct).collect()
                }
                _ => Vec::new(),
            },

            commandable: rakata_formats::gff::get_bool(structure, "Commandable").unwrap_or(false),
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

        upsert_field(
            &mut s,
            gff_label!("Tag"),
            GffValue::String(self.tag.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("ObjectId"),
            GffValue::UInt32(self.object_id.get()),
        );
        upsert_field(
            &mut s,
            gff_label!("LocName"),
            GffValue::LocalizedString(self.loc_name.clone()),
        );

        upsert_field(
            &mut s,
            gff_label!("BuySellFlag"),
            GffValue::UInt8(self.buy_sell_flag),
        );
        upsert_field(&mut s, gff_label!("MarkUp"), GffValue::Int32(self.mark_up));
        upsert_field(
            &mut s,
            gff_label!("MarkDown"),
            GffValue::Int32(self.mark_down),
        );
        upsert_field(
            &mut s,
            gff_label!("ItemList"),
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
            gff_label!("Commandable"),
            GffValue::UInt8(self.commandable.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("OnOpenStore"),
            GffValue::ResRef(self.on_open_store),
        );

        upsert_field(
            &mut s,
            gff_label!("XPosition"),
            GffValue::Single(self.x_position),
        );
        upsert_field(
            &mut s,
            gff_label!("YPosition"),
            GffValue::Single(self.y_position),
        );
        upsert_field(
            &mut s,
            gff_label!("ZPosition"),
            GffValue::Single(self.z_position),
        );
        upsert_field(
            &mut s,
            gff_label!("XOrientation"),
            GffValue::Single(self.x_orientation),
        );
        upsert_field(
            &mut s,
            gff_label!("YOrientation"),
            GffValue::Single(self.y_orientation),
        );
        upsert_field(
            &mut s,
            gff_label!("ZOrientation"),
            GffValue::Single(self.z_orientation),
        );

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
            object_id: ObjectId::new(0x8000_0009),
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
