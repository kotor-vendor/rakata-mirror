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

use rakata_core::ResRef;
use rakata_formats::gff::get_u16;
use rakata_formats::schema::FromGff;
use rakata_formats::GENERIC_FILE_TYPE;
use rakata_formats::{
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffModel,
    GffStruct,
};
use thiserror::Error;

/// Bit 0 of `BuySellFlag`: the store buys from the player.
const BUY_BIT: u8 = 0b0000_0001;
/// Bit 1 of `BuySellFlag`: the store sells to the player.
const SELL_BIT: u8 = 0b0000_0010;

/// Typed UTM model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct Utm {
    /// Merchant template resref (`ResRef`).
    #[gff(ResRef, unexamined)]
    pub resref: ResRef,
    /// Merchant tag (`Tag`).
    #[gff(Tag, stamped)]
    pub tag: String,
    /// Localized merchant name (`LocName`).
    #[gff(LocName, stamped)]
    pub name: GffLocalizedString,
    /// Markup percentage (`MarkUp`).
    #[gff(MarkUp, stamped)]
    pub mark_up: i32,
    /// Markdown percentage (`MarkDown`).
    #[gff(MarkDown, stamped)]
    pub mark_down: i32,
    /// On-open-store script (`OnOpenStore`).
    #[gff(OnOpenStore, stamped)]
    pub on_open_store: ResRef,
    /// Toolset comment (`Comment`).
    #[gff(Comment, unexamined)]
    pub comment: String,
    /// Deprecated ID field (`ID`).
    #[gff(ID, unexamined)]
    pub id: u8,
    /// What the store will trade (`BuySellFlag`), as the byte the file holds.
    ///
    /// The whole byte, rather than a member per bit. Bit 0 is buy and bit 1 is
    /// sell; the rest are unaccounted for and are preserved by being here at
    /// all. [`Self::can_buy`] and [`Self::can_sell`] read the two that mean
    /// something, which keeps the declared field the label's actual value the
    /// way every other entry in the tree is.
    #[gff(BuySellFlag, constructed = 3)]
    pub buy_sell_flag: u8,
    /// Inventory entries (`ItemList`).
    #[gff(ItemList, not_a_constant, list = UtmInventoryItem, element_id = positional)]
    pub inventory: Vec<UtmInventoryItem>,
}

impl Utm {
    /// Creates an empty UTM value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the store buys from the player.
    pub fn can_buy(&self) -> bool {
        self.buy_sell_flag & BUY_BIT != 0
    }

    /// Whether the store sells to the player.
    pub fn can_sell(&self) -> bool {
        self.buy_sell_flag & SELL_BIT != 0
    }

    /// The bits of `BuySellFlag` nothing is known to read.
    pub fn unknown_flag_bits(&self) -> u8 {
        self.buy_sell_flag & !(BUY_BIT | SELL_BIT)
    }

    /// Builds typed UTM data from a parsed GFF container.
    ///
    /// # Errors
    ///
    /// Returns [`UtmError::UnsupportedFileType`] for a container that is
    /// neither `UTM ` nor the generic `GFF ` form.
    pub fn from_gff(gff: &Gff) -> Result<Self, UtmError> {
        if gff.file_type != <Utm as FromGff>::MAGIC && gff.file_type != GENERIC_FILE_TYPE {
            return Err(UtmError::UnsupportedFileType(gff.file_type));
        }

        Ok(Self::read_declared(&gff.root))
    }

    /// Converts this typed UTM value into a GFF container.
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);
        self.write_declared(&mut root);
        Gff::new(*b"UTM ", root)
    }
}

/// One UTM inventory entry from the `ItemList` field.
///
/// `ObjectId` and `Repos_PosY` are declared without members. The first is a
/// value the engine resolves that no consumer has asked for; the second is a
/// spelling of the row below that only non-binary sources produce.
#[derive(Debug, Clone, PartialEq, Eq, GffModel)]
#[gff_entry(ObjectId, wire = u32, stamped = 0x7F00_0000)]
#[gff_entry(
    Repos_PosY,
    wire = u16,
    read_only_dead = "an older tool's shop-grid coordinate; the engine builds its shop UI dynamically when opened and never reads these",
    not_a_constant
)]
pub struct UtmInventoryItem {
    /// Inventory item resref (`InventoryRes`).
    #[gff(InventoryRes, unexamined)]
    pub inventory_res: ResRef,
    /// Repository position X (`Repos_PosX`). Legacy field completely ignored by the engine, which builds the UI dynamically.
    #[gff(
        Repos_PosX,
        read_only_dead = "an older tool's shop-grid coordinate; the engine builds its shop UI dynamically when opened and never reads these",
        not_a_constant
    )]
    pub repos_pos_x: u16,
    /// Repository position Y (`Repos_Posy`). Legacy field completely ignored by the engine, which builds the UI dynamically.
    ///
    /// The read is hand-written: it takes the `Repos_PosY` spelling too, which
    /// a binary GFF cannot carry but other sources produce. The write is an
    /// ordinary upsert of the canonical one.
    #[gff(
        Repos_Posy,
        read_only_dead = "an older tool's shop-grid coordinate; the engine builds its shop UI dynamically when opened and never reads these",
        not_a_constant,
        manual_read
    )]
    pub repos_pos_y: u16,
    /// Droppable flag (`Dropable`).
    /// `LoadStore`'s own item loop never reads this; it comes from the item
    /// load chain, through the same function at the same address a placeable's
    /// contained items reach. So the resolution transfers by identity: an
    /// absent label lands on the read's unconditional literal zero.
    #[gff(Dropable, stamped, omit = audited_constant(38))]
    pub droppable: bool,
    /// Infinite-stock flag (`Infinite`).
    #[gff(Infinite, stamped)]
    pub infinite: bool,
}

impl UtmInventoryItem {
    /// Reads one `ItemList` element.
    fn read_element(structure: &GffStruct) -> Self {
        let mut item = Self::read_declared(structure);
        if let Some(found) =
            get_u16(structure, "Repos_Posy").or_else(|| get_u16(structure, "Repos_PosY"))
        {
            item.repos_pos_y = found;
        }
        item
    }
}

/// Errors produced while reading or writing typed UTM data.
#[derive(Debug, Error)]
pub enum UtmError {
    /// Source file type is not supported by this parser.
    #[error("unsupported UTM file type: {0:?}")]
    UnsupportedFileType([u8; 4]),
    /// Underlying GFF parser/writer error.
    #[error(transparent)]
    Gff(#[from] GffBinaryError),
}

/// Reads typed UTM data from a reader at the current stream position.
///
/// # Errors
///
/// [`UtmError::Gff`] when the stream is not a readable GFF, and
/// [`UtmError::UnsupportedFileType`] when it is a GFF of some other format,
/// carrying the fourcc that was found.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_utm<R: Read>(reader: &mut R) -> Result<Utm, UtmError> {
    let gff = read_gff(reader)?;
    Utm::from_gff(&gff)
}

/// Reads typed UTM data directly from bytes.
///
/// # Errors
///
/// [`UtmError::Gff`] when `bytes` are not a readable GFF, and
/// [`UtmError::UnsupportedFileType`] when they are a GFF of some other format,
/// carrying the fourcc that was found.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_utm_from_bytes(bytes: &[u8]) -> Result<Utm, UtmError> {
    let gff = read_gff_from_bytes(bytes)?;
    Utm::from_gff(&gff)
}

/// Authors the UTM file the typed view describes, into a writer.
///
/// # Errors
///
/// [`UtmError::Gff`] when the writer fails or a value will not encode. The
/// typed view fixes the file type, so `UnsupportedFileType` cannot arise on
/// this side.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, utm))
)]
pub fn author_utm<W: Write>(writer: &mut W, utm: &Utm) -> Result<(), UtmError> {
    let gff = utm.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Authors the UTM file the typed view describes, as bytes.
///
/// # Errors
///
/// [`UtmError::Gff`] when a value will not encode. Writing into a `Vec` has no
/// I/O to fail at.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(utm)))]
pub fn author_utm_to_vec(utm: &Utm) -> Result<Vec<u8>, UtmError> {
    let mut cursor = Cursor::new(Vec::new());
    author_utm(&mut cursor, utm)?;
    Ok(cursor.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_formats::schema::{HasSchema, Shape};
    use rakata_formats::{gff_label, GffValue};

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
        assert!(utm.can_buy());
        assert!(utm.can_sell());
        assert_eq!(utm.unknown_flag_bits(), 0);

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
        let bytes = author_utm_to_vec(&utm).expect("write succeeds");
        let reparsed = read_utm_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(reparsed, utm);
    }

    #[test]
    fn buy_sell_unknown_bits_are_preserved() {
        let mut gff = read_gff_from_bytes(TEST_UTM).expect("fixture must parse");
        gff.root.fields.retain(|field| field.label != "BuySellFlag");
        gff.root
            .push_field(gff_label!("BuySellFlag"), GffValue::UInt8(0b0000_0100));

        let utm = Utm::from_gff(&gff).expect("typed parse");
        assert!(!utm.can_buy());
        assert!(!utm.can_sell());
        assert_eq!(utm.unknown_flag_bits(), 0b0000_0100);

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
        utm.buy_sell_flag = 0b0000_0010;
        utm.inventory[0].droppable = true;

        let bytes = author_utm_to_vec(&utm).expect("write succeeds");
        let reparsed = read_utm_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(reparsed.tag, "dan_droid_rust");
        assert!(!reparsed.can_buy());
        assert!(reparsed.can_sell());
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
    fn a_mistyped_item_list_reads_as_empty() {
        let mut gff = read_gff_from_bytes(TEST_UTM).expect("fixture must parse");
        gff.root.fields.retain(|field| field.label != "ItemList");
        gff.root
            .push_field(gff_label!("ItemList"), GffValue::UInt32(99));

        let utm = Utm::from_gff(&gff).expect("a mistyped list is not a read failure");

        assert!(utm.inventory.is_empty());
    }

    #[test]
    fn write_utm_matches_direct_gff_writer() {
        let utm = read_utm_from_bytes(TEST_UTM).expect("fixture must parse");

        let via_typed = author_utm_to_vec(&utm).expect("typed write succeeds");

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
        let mut labels: Vec<&str> = Utm::schema().iter().map(|f| f.label.as_str()).collect();
        labels.sort_unstable();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in UTM schema");
    }

    #[test]
    fn schema_item_list_carries_its_element() {
        let item_list = Utm::schema()
            .iter()
            .find(|f| f.label.as_str() == "ItemList")
            .expect("ItemList is declared");
        let Shape::List { element, .. } = item_list.shape else {
            panic!("ItemList is a list");
        };
        // Five members and the two labels no member holds.
        assert_eq!(element.iter().map(|p| p.len()).sum::<usize>(), 7);
    }
}
