//! UTM (`.utm`) typed generic wrapper.
//!
//! UTM resources are GFF-backed merchant/store templates.
//!
//! ## Scope of this slice
//! - Typed access for high-value merchant identity/pricing/script fields.
//! - Typed handling for `ItemList` inventory entries.
//! - Loss-aware conversion by preserving unmodeled fields through source templates.
//!
//! ## Field Layout (simplified)
//! ```text
//! UTM root struct
//! +-- ResRef / Tag / LocName / Comment
//! +-- MarkUp / MarkDown / OnOpenStore / BuySellFlag
//! +-- ItemList                         (List<Struct>)
//! |   +-- InventoryRes / Infinite / Dropable
//! |   `-- Repos_PosX / Repos_PosY
//! `-- additional fields preserved via source template
//! ```

use std::io::{Cursor, Read, Write};

use crate::gff_helpers::{
    get_bool, get_i32, get_locstring, get_resref, get_string, get_u16, get_u8, remove_field,
    upsert_field,
};
use crate::shared::InventoryGridPosition;
use rakata_core::StrRef;
use rakata_formats::{
    gff_schema::{FieldSchema, GffSchema, GffType},
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffStruct,
    GffValue,
};
use thiserror::Error;

/// Typed UTM model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq)]
pub struct Utm {
    /// Merchant template resref (`ResRef`).
    pub resref: String,
    /// Merchant tag (`Tag`).
    pub tag: String,
    /// Localized merchant name (`LocName`).
    pub name: GffLocalizedString,
    /// Markup percentage (`MarkUp`).
    pub mark_up: i32,
    /// Markdown percentage (`MarkDown`).
    pub mark_down: i32,
    /// On-open-store script (`OnOpenStore`).
    pub on_open_store: String,
    /// Toolset comment (`Comment`).
    pub comment: String,
    /// Deprecated ID field (`ID`).
    pub id: u8,
    /// Whether store can buy from the player (bit 0 of `BuySellFlag`).
    pub can_buy: bool,
    /// Whether store can sell to the player (bit 1 of `BuySellFlag`).
    pub can_sell: bool,
    /// Preserved unknown bits from `BuySellFlag`.
    pub buy_sell_unknown_bits: u8,
    /// Inventory entries (`ItemList`).
    pub inventory: Vec<UtmInventoryItem>,
    source_root: Option<GffStruct>,
}

impl Default for Utm {
    fn default() -> Self {
        Self {
            resref: String::new(),
            tag: String::new(),
            name: GffLocalizedString::new(StrRef::invalid()),
            mark_up: 0,
            mark_down: 0,
            on_open_store: String::new(),
            comment: String::new(),
            id: 0,
            can_buy: false,
            can_sell: false,
            buy_sell_unknown_bits: 0,
            inventory: Vec::new(),
            source_root: None,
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
        let buy_sell_flag = get_u8(root, "BuySellFlag").unwrap_or(0);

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
            source_root: Some(root.clone()),
        })
    }

    /// Converts this typed UTM value into a GFF container.
    ///
    /// If this value originated from [`Self::from_gff`], unmodeled fields are
    /// preserved by mutating a cloned source template.
    pub fn to_gff(&self) -> Gff {
        let mut root = self
            .source_root
            .clone()
            .unwrap_or_else(|| GffStruct::new(-1));

        upsert_field(&mut root, "ResRef", GffValue::ResRef(self.resref.clone()));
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
            GffValue::ResRef(self.on_open_store.clone()),
        );
        upsert_field(&mut root, "Comment", GffValue::String(self.comment.clone()));

        let buy_sell_flag =
            self.buy_sell_unknown_bits | u8::from(self.can_buy) | (u8::from(self.can_sell) << 1);
        upsert_field(&mut root, "BuySellFlag", GffValue::UInt8(buy_sell_flag));

        if root.field("ID").is_some() || self.id != 0 {
            upsert_field(&mut root, "ID", GffValue::UInt8(self.id));
        }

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
    pub inventory_res: String,
    /// Infinite-stock flag (`Infinite`).
    pub infinite: bool,
    /// Droppable flag (`Dropable`).
    pub droppable: bool,
    /// Repository position X (`Repos_PosX`).
    pub repos_pos_x: u16,
    /// Repository position Y (`Repos_PosY` or legacy `Repos_Posy`).
    pub repos_pos_y: u16,
    source_struct: Option<GffStruct>,
}

impl UtmInventoryItem {
    fn from_struct(structure: &GffStruct) -> Self {
        Self {
            inventory_res: get_resref(structure, "InventoryRes").unwrap_or_default(),
            infinite: get_bool(structure, "Infinite").unwrap_or(false),
            droppable: get_bool(structure, "Dropable").unwrap_or(false),
            repos_pos_x: get_u16(structure, "Repos_PosX").unwrap_or(0),
            repos_pos_y: get_u16(structure, "Repos_PosY")
                .or_else(|| get_u16(structure, "Repos_Posy"))
                .unwrap_or(0),
            source_struct: Some(structure.clone()),
        }
    }

    fn to_struct(&self, index: usize) -> GffStruct {
        let mut structure = self
            .source_struct
            .clone()
            .unwrap_or_else(|| GffStruct::new(
                i32::try_from(index).expect("store item index fits i32"),
            ));

        upsert_field(
            &mut structure,
            "InventoryRes",
            GffValue::ResRef(self.inventory_res.clone()),
        );

        if structure.field("Repos_PosX").is_some() || self.repos_pos_x != 0 {
            upsert_field(
                &mut structure,
                "Repos_PosX",
                GffValue::UInt16(self.repos_pos_x),
            );
        }

        if structure.field("Repos_PosY").is_some()
            || structure.field("Repos_Posy").is_some()
            || self.repos_pos_y != 0
        {
            upsert_field(
                &mut structure,
                "Repos_PosY",
                GffValue::UInt16(self.repos_pos_y),
            );
        }
        remove_field(&mut structure, "Repos_Posy");

        if self.droppable {
            upsert_field(&mut structure, "Dropable", GffValue::UInt8(1));
        } else {
            remove_field(&mut structure, "Dropable");
        }

        if self.infinite {
            upsert_field(&mut structure, "Infinite", GffValue::UInt8(1));
        } else {
            remove_field(&mut structure, "Infinite");
        }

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
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Infinite",
        expected_type: GffType::UInt8,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Dropable",
        expected_type: GffType::UInt8,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Repos_PosX",
        expected_type: GffType::UInt16,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Repos_PosY",
        expected_type: GffType::UInt16,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Repos_Posy",
        expected_type: GffType::UInt16,
        required: false,
        children: None,
    },
];

impl GffSchema for Utm {
    fn schema() -> &'static [FieldSchema] {
        static SCHEMA: &[FieldSchema] = &[
            // --- Engine-read scalars (6) ---
            FieldSchema {
                label: "Tag",
                expected_type: GffType::String,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "LocName",
                expected_type: GffType::LocalizedString,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "MarkDown",
                expected_type: GffType::Int32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "MarkUp",
                expected_type: GffType::Int32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "OnOpenStore",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "BuySellFlag",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            // --- Engine-read list ---
            FieldSchema {
                label: "ItemList",
                expected_type: GffType::List,
                required: false,
                children: Some(ITEM_LIST_CHILDREN),
            },
            // --- Toolset-only fields (3) ---
            FieldSchema {
                label: "ResRef",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Comment",
                expected_type: GffType::String,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "ID",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
        ];
        SCHEMA
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PYKOTOR_TEST_UTM: &[u8] = include_bytes!("../../../fixtures/test.utm");

    #[test]
    fn reads_core_utm_fields_from_fixture() {
        let utm = read_utm_from_bytes(PYKOTOR_TEST_UTM).expect("fixture must parse");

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
    fn preserves_unmodeled_fields_when_rebuilding_gff() {
        let mut gff = read_gff_from_bytes(PYKOTOR_TEST_UTM).expect("fixture must parse");
        gff.root
            .push_field("RustUnmodeledField", GffValue::UInt32(444_555));

        let utm = Utm::from_gff(&gff).expect("typed parse");
        let rebuilt = utm.to_gff();

        let extra = rebuilt
            .root
            .field("RustUnmodeledField")
            .expect("unmodeled field must remain");
        assert_eq!(extra, &GffValue::UInt32(444_555));
    }

    #[test]
    fn buy_sell_unknown_bits_are_preserved() {
        let mut gff = read_gff_from_bytes(PYKOTOR_TEST_UTM).expect("fixture must parse");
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
        let mut utm = read_utm_from_bytes(PYKOTOR_TEST_UTM).expect("fixture must parse");
        utm.tag = "dan_droid_rust".to_string();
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
        let mut cursor = Cursor::new(PYKOTOR_TEST_UTM);
        let via_reader = read_utm(&mut cursor).expect("reader parse succeeds");
        let via_bytes = read_utm_from_bytes(PYKOTOR_TEST_UTM).expect("bytes parse succeeds");

        assert_eq!(via_reader, via_bytes);
    }

    #[test]
    fn rejects_non_utm_file_type() {
        let mut gff = read_gff_from_bytes(PYKOTOR_TEST_UTM).expect("fixture must parse");
        gff.file_type = *b"UTI ";

        let err = Utm::from_gff(&gff).expect_err("UTI must be rejected as UTM input");
        assert!(matches!(
            err,
            UtmError::UnsupportedFileType(file_type) if file_type == *b"UTI "
        ));
    }

    #[test]
    fn type_mismatch_on_item_list_is_error() {
        let mut gff = read_gff_from_bytes(PYKOTOR_TEST_UTM).expect("fixture must parse");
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
        let utm = read_utm_from_bytes(PYKOTOR_TEST_UTM).expect("fixture must parse");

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
            .unwrap();
        assert!(item_list.children.is_some());
        assert_eq!(item_list.children.unwrap().len(), 7);
    }
}
