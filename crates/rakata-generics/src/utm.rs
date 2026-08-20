//! UTM (`.utm`) typed generic wrapper.
//!
//! Merchants are storefronts. A shop behaves as a container interface that buys
//! and sells `.uti` items, so a `.utm` is mostly economic markups and inventory
//! parameters rather than item data of its own.
//!
//! ## Field Layout
//! ```text
//! UTM root struct
//! +-- ResRef / Tag / LocName / Comment
//! +-- MarkUp / MarkDown / OnOpenStore / BuySellFlag / ID
//! +-- ItemList                         (List<Struct>)
//!     +-- InventoryRes / Infinite / Dropable
//!     +-- Repos_PosX / Repos_Posy
//! ```

use std::io::{Cursor, Read, Write};

use crate::shared::InventoryGridPosition;
use rakata_core::{ResRef, StrRef};
use rakata_formats::gff::{
    get_bool, get_i32, get_locstring, get_resref, get_string, get_u16, get_u8, upsert_field,
};
use rakata_formats::{
    gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffSchema, GffType,
        ReaderSubstitute,
    },
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffStruct,
    GffValue,
};
use thiserror::Error;

/// Typed UTM model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq)]
pub struct Utm {
    /// Merchant template resref (`ResRef`).
    pub resref: ResRef,
    /// Merchant tag (`Tag`).
    pub tag: String,
    /// Localized merchant name (`LocName`).
    pub name: GffLocalizedString,
    /// Markup percentage (`MarkUp`).
    pub mark_up: i32,
    /// Markdown percentage (`MarkDown`).
    pub mark_down: i32,
    /// On-open-store script (`OnOpenStore`).
    pub on_open_store: ResRef,
    /// Toolset comment (`Comment`).
    pub comment: String,
    /// Deprecated ID field (`ID`).
    pub id: u8,
    /// Whether store can buy from the player (bit 0 of `BuySellFlag`).
    pub can_buy: bool,
    /// Whether store can sell to the player (bit 1 of `BuySellFlag`).
    pub can_sell: bool,
    /// Preserved unknown bits from `BuySellFlag`. Only bit 0 (buy) and bit 1 (sell) are standard.
    pub buy_sell_unknown_bits: u8,
    /// Inventory entries (`ItemList`).
    pub inventory: Vec<UtmInventoryItem>,
}

impl Default for Utm {
    fn default() -> Self {
        Self {
            resref: ResRef::blank(),
            tag: String::new(),
            name: GffLocalizedString::new(StrRef::invalid()),
            mark_up: 0,
            mark_down: 0,
            on_open_store: ResRef::blank(),
            comment: String::new(),
            id: 0,
            // A fresh store constructs to BuySellFlag 3: both bits set.
            can_buy: true,
            can_sell: true,
            buy_sell_unknown_bits: 0,
            inventory: Vec::new(),
        }
    }
}

impl Utm {
    /// Creates an empty UTM value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds typed UTM data from a parsed GFF container.
    pub fn from_gff(gff: &Gff) -> Result<Self, UtmError> {
        if gff.file_type != *b"UTM " && gff.file_type != *b"GFF " {
            return Err(UtmError::UnsupportedFileType(gff.file_type));
        }

        let root = &gff.root;

        let inventory = match root.field("ItemList") {
            Some(GffValue::List(item_structs)) => item_structs
                .iter()
                .map(UtmInventoryItem::from_struct)
                .collect::<Vec<_>>(),
            Some(_) => {
                return Err(UtmError::TypeMismatch {
                    field: "ItemList",
                    expected: "List",
                });
            }
            None => Vec::new(),
        };

        // K1 `LoadStore` reads `BuySellFlag` as raw bits and runtime behavior
        // is controlled by bit 0 (buy) + bit 1 (sell).
        // A fresh store constructs to 3, buy and sell both allowed, and the
        // read carries that over rather than resetting to a literal.
        let buy_sell_flag = get_u8(root, "BuySellFlag").unwrap_or(3);

        Ok(Self {
            resref: get_resref(root, "ResRef").unwrap_or_default(),
            tag: get_string(root, "Tag").unwrap_or_default(),
            name: get_locstring(root, "LocName")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            mark_up: get_i32(root, "MarkUp").unwrap_or(0),
            mark_down: get_i32(root, "MarkDown").unwrap_or(0),
            on_open_store: get_resref(root, "OnOpenStore").unwrap_or_default(),
            comment: get_string(root, "Comment").unwrap_or_default(),
            id: get_u8(root, "ID").unwrap_or(0),
            can_buy: (buy_sell_flag & 0b0000_0001) != 0,
            can_sell: (buy_sell_flag & 0b0000_0010) != 0,
            buy_sell_unknown_bits: buy_sell_flag & !0b0000_0011,
            inventory,
        })
    }

    /// Converts this typed UTM value into a GFF container.
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);

        upsert_field(&mut root, "ResRef", GffValue::ResRef(self.resref));
        upsert_field(&mut root, "Tag", GffValue::String(self.tag.clone()));
        upsert_field(
            &mut root,
            "LocName",
            GffValue::LocalizedString(self.name.clone()),
        );
        upsert_field(&mut root, "MarkUp", GffValue::Int32(self.mark_up));
        upsert_field(&mut root, "MarkDown", GffValue::Int32(self.mark_down));
        upsert_field(
            &mut root,
            "OnOpenStore",
            GffValue::ResRef(self.on_open_store),
        );
        upsert_field(&mut root, "Comment", GffValue::String(self.comment.clone()));
        upsert_field(&mut root, "ID", GffValue::UInt8(self.id));

        let buy_sell_flag =
            self.buy_sell_unknown_bits | u8::from(self.can_buy) | (u8::from(self.can_sell) << 1);
        upsert_field(&mut root, "BuySellFlag", GffValue::UInt8(buy_sell_flag));

        let item_structs = self
            .inventory
            .iter()
            .enumerate()
            .map(|(index, item)| item.to_struct(index))
            .collect::<Vec<GffStruct>>();
        upsert_field(&mut root, "ItemList", GffValue::List(item_structs));

        Gff::new(*b"UTM ", root)
    }
}

/// One UTM inventory entry from the `ItemList` field.
#[derive(Debug, Clone, PartialEq)]
pub struct UtmInventoryItem {
    /// Inventory item resref (`InventoryRes`).
    pub inventory_res: ResRef,
    /// Infinite-stock flag (`Infinite`).
    pub infinite: bool,
    /// Droppable flag (`Dropable`).
    pub droppable: bool,
    /// Repository position X (`Repos_PosX`). Legacy field completely ignored by the engine, which builds the UI dynamically.
    pub repos_pos_x: u16,
    /// Repository position Y (`Repos_PosY`). Legacy field completely ignored by the engine, which builds the UI dynamically.
    pub repos_pos_y: u16,
}

impl UtmInventoryItem {
    fn from_struct(structure: &GffStruct) -> Self {
        Self {
            inventory_res: get_resref(structure, "InventoryRes").unwrap_or_default(),
            infinite: get_bool(structure, "Infinite").unwrap_or(false),
            droppable: get_bool(structure, "Dropable").unwrap_or(false),
            repos_pos_x: get_u16(structure, "Repos_PosX").unwrap_or(0),
            repos_pos_y: get_u16(structure, "Repos_Posy")
                .or_else(|| get_u16(structure, "Repos_PosY"))
                .unwrap_or(0),
        }
    }

    fn to_struct(&self, index: usize) -> GffStruct {
        let mut structure =
            GffStruct::new(i32::try_from(index).expect("store item index fits i32"));

        upsert_field(
            &mut structure,
            "InventoryRes",
            GffValue::ResRef(self.inventory_res),
        );
        upsert_field(
            &mut structure,
            "Repos_PosX",
            GffValue::UInt16(self.repos_pos_x),
        );
        upsert_field(
            &mut structure,
            "Repos_Posy",
            GffValue::UInt16(self.repos_pos_y),
        );
        upsert_field(
            &mut structure,
            // Written unconditionally. `LoadStore`'s own `ItemList` loop
            // never reads this label at all; it is inherited from the item
            // load chain, which makes it a question about liveness at this
            // path rather than about defaults, and it is tracked as one.
            "Dropable",
            GffValue::UInt8(u8::from(self.droppable)),
        );
        upsert_field(
            &mut structure,
            "Infinite",
            GffValue::UInt8(u8::from(self.infinite)),
        );

        structure
    }

    /// Returns this item's repository/grid position as a shared typed value.
    pub fn position(&self) -> InventoryGridPosition {
        InventoryGridPosition {
            x: self.repos_pos_x,
            y: self.repos_pos_y,
        }
    }

    /// Applies repository/grid position from a shared typed value.
    pub fn set_position(&mut self, position: InventoryGridPosition) {
        self.repos_pos_x = position.x;
        self.repos_pos_y = position.y;
    }
}

/// Errors produced while reading or writing typed UTM data.
#[derive(Debug, Error)]
pub enum UtmError {
    /// Source file type is not supported by this parser.
    #[error("unsupported UTM file type: {0:?}")]
    UnsupportedFileType([u8; 4]),
    /// A required container field had an unexpected runtime type.
    #[error("UTM field `{field}` has incompatible type (expected {expected})")]
    TypeMismatch {
        /// Field label where mismatch occurred.
        field: &'static str,
        /// Expected runtime value kind.
        expected: &'static str,
    },
    /// Underlying GFF parser/writer error.
    #[error(transparent)]
    Gff(#[from] GffBinaryError),
}

/// Reads typed UTM data from a reader at the current stream position.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_utm<R: Read>(reader: &mut R) -> Result<Utm, UtmError> {
    let gff = read_gff(reader)?;
    Utm::from_gff(&gff)
}

/// Reads typed UTM data directly from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_utm_from_bytes(bytes: &[u8]) -> Result<Utm, UtmError> {
    let gff = read_gff_from_bytes(bytes)?;
    Utm::from_gff(&gff)
}

/// Writes typed UTM data to an output writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, utm))
)]
pub fn write_utm<W: Write>(writer: &mut W, utm: &Utm) -> Result<(), UtmError> {
    let gff = utm.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Serializes typed UTM data into a byte vector.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(utm)))]
pub fn write_utm_to_vec(utm: &Utm) -> Result<Vec<u8>, UtmError> {
    let mut cursor = Cursor::new(Vec::new());
    write_utm(&mut cursor, utm)?;
    Ok(cursor.into_inner())
}

/// UTM `ItemList` entry child schema.
static ITEM_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "InventoryRes",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Infinite",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utm.md: Infinite is read directly off each ItemList entry with an unconditional literal 0 default, setting a bit the store loader owns exclusively")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0x7F00_0000), DocCitation::new("utm.md: the read's fallback is the 0x7F000000 sentinel; CSWSObject's base constructor then discards a matching value for a freshly allocated unique id, which is resolution rather than the read's own answer")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Dropable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("utm.md: LoadStore's ItemList loop never reads Dropable; it is inherited from the item load chain, and on the pure template-store path the entry is never asked for it at all"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Repos_PosX",
        expected_type: GffType::UInt16,
        life: FieldLife::ReadOnlyDead(
            "utm.md: an older tool's shop-grid coordinate; the engine builds its shop UI dynamically when opened and never reads these",
        ),
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("utm.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Repos_PosY",
        expected_type: GffType::UInt16,
        life: FieldLife::ReadOnlyDead(
            "utm.md: an older tool's shop-grid coordinate; the engine builds its shop UI dynamically when opened and never reads these",
        ),
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("utm.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Repos_Posy",
        expected_type: GffType::UInt16,
        life: FieldLife::ReadOnlyDead(
            "utm.md: an older tool's shop-grid coordinate; the engine builds its shop UI dynamically when opened and never reads these",
        ),
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("utm.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

impl GffSchema for Utm {
    fn schema() -> &'static [FieldSchema] {
        static SCHEMA: &[FieldSchema] = &[
            // --- Engine-read scalars (6) ---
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
                label: "BuySellFlag",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(3), DocCitation::new("utm.md: BuySellFlag falls back to whatever the store already holds rather than resetting to a literal, and a freshly constructed store starts at 3, buy and sell both allowed")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Engine-read list ---
            FieldSchema {
                label: "ItemList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utm.md: LoadStore gates its whole ItemList block on the list being found and is purely additive either way, so an absent list leaves the store's existing stock untouched rather than cleared"), ReaderSubstitute::NotDerived),
                children: Some(ITEM_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            // --- Toolset-only fields (3) ---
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
                label: "Comment",
                expected_type: GffType::String,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ID",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
        ];
        SCHEMA
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_UTM: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.utm"
    ));

    #[test]
    fn reads_core_utm_fields_from_fixture() {
        let utm = read_utm_from_bytes(TEST_UTM).expect("fixture must parse");

        assert_eq!(utm.resref, "dan_droid");
        assert_eq!(utm.tag, "dan_droid");
        assert_eq!(utm.name.string_ref.raw(), 33_399);
        assert_eq!(utm.mark_up, 100);
        assert_eq!(utm.mark_down, 25);
        assert_eq!(utm.on_open_store, "onopenstore");
        assert_eq!(utm.comment, "comment");
        assert_eq!(utm.id, 5);
        assert!(utm.can_buy);
        assert!(utm.can_sell);
        assert_eq!(utm.buy_sell_unknown_bits, 0);

        assert_eq!(utm.inventory.len(), 2);
        assert_eq!(utm.inventory[0].inventory_res, "g_i_drdltplat001");
        assert!(!utm.inventory[0].droppable);
        assert!(!utm.inventory[0].infinite);
        assert_eq!(utm.inventory[0].repos_pos_x, 0);

        assert_eq!(utm.inventory[1].inventory_res, "g_i_drdltplat002");
        assert!(!utm.inventory[1].droppable);
        assert!(utm.inventory[1].infinite);
        assert_eq!(utm.inventory[1].repos_pos_x, 1);
    }

    #[test]
    fn all_fields_survive_typed_roundtrip() {
        let utm = read_utm_from_bytes(TEST_UTM).expect("fixture must parse");
        let bytes = write_utm_to_vec(&utm).expect("write succeeds");
        let reparsed = read_utm_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(reparsed, utm);
    }

    #[test]
    fn buy_sell_unknown_bits_are_preserved() {
        let mut gff = read_gff_from_bytes(TEST_UTM).expect("fixture must parse");
        gff.root.fields.retain(|field| field.label != "BuySellFlag");
        gff.root
            .push_field("BuySellFlag", GffValue::UInt8(0b0000_0100));

        let utm = Utm::from_gff(&gff).expect("typed parse");
        assert!(!utm.can_buy);
        assert!(!utm.can_sell);
        assert_eq!(utm.buy_sell_unknown_bits, 0b0000_0100);

        let rebuilt = utm.to_gff();
        assert_eq!(
            rebuilt.root.field("BuySellFlag"),
            Some(&GffValue::UInt8(0b0000_0100))
        );
    }

    #[test]
    fn typed_edits_roundtrip_through_gff_writer() {
        let mut utm = read_utm_from_bytes(TEST_UTM).expect("fixture must parse");
        utm.tag = "dan_droid_rust".into();
        utm.can_buy = false;
        utm.can_sell = true;
        utm.inventory[0].droppable = true;

        let bytes = write_utm_to_vec(&utm).expect("write succeeds");
        let reparsed = read_utm_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(reparsed.tag, "dan_droid_rust");
        assert!(!reparsed.can_buy);
        assert!(reparsed.can_sell);
        assert!(reparsed.inventory[0].droppable);
    }

    #[test]
    fn read_utm_from_reader_matches_bytes_path() {
        let mut cursor = Cursor::new(TEST_UTM);
        let via_reader = read_utm(&mut cursor).expect("reader parse succeeds");
        let via_bytes = read_utm_from_bytes(TEST_UTM).expect("bytes parse succeeds");

        assert_eq!(via_reader, via_bytes);
    }

    #[test]
    fn rejects_non_utm_file_type() {
        let mut gff = read_gff_from_bytes(TEST_UTM).expect("fixture must parse");
        gff.file_type = *b"UTI ";

        let err = Utm::from_gff(&gff).expect_err("UTI must be rejected as UTM input");
        assert!(matches!(
            err,
            UtmError::UnsupportedFileType(file_type) if file_type == *b"UTI "
        ));
    }

    #[test]
    fn type_mismatch_on_item_list_is_error() {
        let mut gff = read_gff_from_bytes(TEST_UTM).expect("fixture must parse");
        gff.root.fields.retain(|field| field.label != "ItemList");
        gff.root.push_field("ItemList", GffValue::UInt32(99));

        let err = Utm::from_gff(&gff).expect_err("type mismatch must be rejected");
        assert!(matches!(
            err,
            UtmError::TypeMismatch {
                field: "ItemList",
                expected: "List",
            }
        ));
    }

    #[test]
    fn write_utm_matches_direct_gff_writer() {
        let utm = read_utm_from_bytes(TEST_UTM).expect("fixture must parse");

        let via_typed = write_utm_to_vec(&utm).expect("typed write succeeds");

        let mut direct = Cursor::new(Vec::new());
        write_gff(&mut direct, &utm.to_gff()).expect("direct write succeeds");

        assert_eq!(via_typed, direct.into_inner());
    }

    #[test]
    fn schema_field_count() {
        assert_eq!(Utm::schema().len(), 10); // 6 engine + 1 list + 3 toolset
    }

    #[test]
    fn schema_no_duplicate_labels() {
        let schema = Utm::schema();
        let mut labels: Vec<&str> = schema.iter().map(|f| f.label).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in UTM schema");
    }

    #[test]
    fn schema_item_list_has_children() {
        let item_list = Utm::schema()
            .iter()
            .find(|f| f.label == "ItemList")
            .expect("test fixture must be valid");
        assert!(item_list.children.is_some());
        assert_eq!(
            item_list
                .children
                .expect("test fixture must be valid")
                .len(),
            7
        );
    }
}
