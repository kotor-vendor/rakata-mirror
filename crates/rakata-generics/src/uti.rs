//! UTI (`.uti`) typed generic wrapper.
//!
//! Items cover all loot, weapons, armour and usable gear: how the item appears
//! on a character, the properties and stat bonuses it applies, its cost, and
//! how it behaves once dropped into the world.
//!
//! ## Scope
//! - Typed access for all engine-read and toolset item fields.
//! - Typed handling for `PropertiesList` item-property entries.
//!
//! ## Field Layout (simplified)
//! ```text
//! UTI root struct
//! +-- TemplateResRef / Tag / Comment
//! +-- BaseItem / Charges / Cost / StackSize / AddCost
//! +-- MaxCharges / Upgrades
//! +-- LocalizedName / Description / DescIdentified
//! +-- ModelVariation / BodyVariation / TextureVar
//! +-- Plot / Stolen / Identified / UpgradeLevel
//! +-- Dropable / Pickpocketable / NonEquippable / NewItem / DELETING
//! `-- PropertiesList                 (List<Struct>)
//!     +-- PropertyName / Subtype
//!     +-- CostTable / CostValue
//!     +-- Param1 / Param1Value
//!     +-- ChanceAppear
//!     `-- UpgradeType (optional)
//! ```
//!
//! ## Two fields our reader works out from a sibling
//!
//! `MaxCharges` falls back to `Charges` and `ModelVariation` to `ModelPart1`.
//! Their entries record that a value is produced without modelling how, for
//! the reason the engine side already refuses the same thing: a derivation in
//! a static table would be a small expression language serving two fields.
//! Both derivations are in [`Uti::from_gff`], where they read as code.

use std::io::{Cursor, Read, Write};

use rakata_core::ResRef;
use rakata_formats::gff::{get_u8, upsert_field};
use rakata_formats::gff_label;
use rakata_formats::schema::FromGff;
use rakata_formats::GENERIC_FILE_TYPE;
use rakata_formats::{
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffModel,
    GffStruct, GffValue,
};
use thiserror::Error;

/// Returns `true` when `base_item` belongs to the canonical armor base-item set.
///
/// Derived from the base-item classification in `baseitems.2da` (KotOR I/II).
/// PyKotor arrives at the same set independently, which is a useful check on
/// the reading but not where these values come from.
pub const fn is_armor_base_item(base_item: i32) -> bool {
    match base_item {
        // Contiguous core armor block.
        35..=43 => true,
        // Non-contiguous armor-classified base items.
        53 | 58 | 63..=65 | 69 | 71 | 85 | 89 | 98 | 100 | 102 | 103 => true,
        _ => false,
    }
}

/// Typed UTI model built from/to [`Gff`] data.
///
/// `ModelPart1` is declared without a member: it is the older spelling
/// `ModelVariation` falls back to, so the value lands in that field and the
/// label still has to be recognised.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(
    ModelPart1,
    wire = u8,
    not_a_constant,
    from_siblings
)]
pub struct Uti {
    /// `TemplateResRef`. Never read by the K1 engine.
    #[gff(TemplateResRef, unexamined)]
    pub template_resref: ResRef,
    /// Base item identifier (`BaseItem`).
    #[gff(BaseItem, constructed = 30)]
    pub base_item: i32,
    /// Localized item name (`LocalizedName`).
    #[gff(LocalizedName, constructed)]
    pub name: GffLocalizedString,
    /// Localized description shown before identification (`Description`).
    #[gff(Description, constructed)]
    pub description_unidentified: GffLocalizedString,
    /// Localized description shown when identified (`DescIdentified`).
    #[gff(DescIdentified, constructed)]
    pub description_identified: GffLocalizedString,
    /// Item tag (`Tag`).
    #[gff(Tag, constructed)]
    pub tag: String,
    /// Charges (`Charges`).
    #[gff(Charges, stamped = 50)]
    pub charges: u8,
    /// Item cost (`Cost`). Ignored by the engine, which computes item cost dynamically.
    #[gff(Cost, unexamined)]
    pub cost: u32,
    /// Maximum stack size (`StackSize`).
    #[gff(StackSize, constructed = 1)]
    pub stack_size: u16,
    /// Plot item flag (`Plot`).
    #[gff(Plot, constructed)]
    pub plot: bool,
    /// Additional cost modifier (`AddCost`).
    #[gff(AddCost, constructed)]
    pub add_cost: u32,
    /// Palette identifier (`PaletteID`). Never read by the K1 engine.
    #[gff(
        PaletteID,
        read_only_dead = "UTI-004 records this as a toolset-only field bypassed on load entirely and never read by the K1 engine",
        not_a_constant
    )]
    pub palette_id: u8,
    /// Toolset comment (`Comment`). Never read by the K1 engine.
    #[gff(
        Comment,
        read_only_dead = "UTI-004 records this as a toolset-only field bypassed on load entirely and never read by the K1 engine",
        not_a_constant
    )]
    pub comment: String,
    /// Body variation (`BodyVariation`). Ignored by the engine, which reads from `baseitems.2da` instead.
    #[gff(
        BodyVariation,
        read_only_dead = "read by nothing on the item path",
        not_a_constant
    )]
    pub body_variation: u8,
    /// Texture variation (`TextureVar`). Only evaluated when the item's 2DA `model_type` is exactly 1.
    #[gff(TextureVar, stamped = 1)]
    pub texture_variation: u8,
    /// Upgrade level (`UpgradeLevel`). Never read by the K1 engine.
    #[gff(
        UpgradeLevel,
        read_only_dead = "UTI-004 records this as a toolset-only field bypassed on load entirely and never read by the K1 engine",
        not_a_constant
    )]
    pub upgrade_level: u8,
    /// Stolen flag (`Stolen`).
    #[gff(Stolen, constructed)]
    pub stolen: bool,
    /// Identified flag (`Identified`). `SaveItem` hardcodes this to `true`, so any other value is dead once a save is written.
    #[gff(Identified, stamped = true)]
    pub identified: bool,
    /// Droppable flag (`Dropable`). Sets bit 3 of the item's internal memory flags.
    #[gff(Dropable, stamped, omit = audited_constant(993))]
    pub droppable: bool,
    /// Pickpocketable flag (`Pickpocketable`). Sets bit 4 of the item's internal memory flags.
    #[gff(Pickpocketable, stamped, omit = audited_constant(993))]
    pub pickpocketable: bool,
    /// Non-equippable flag (`NonEquippable`).
    #[gff(NonEquippable, constructed, omit = audited_constant(993))]
    pub non_equippable: bool,
    /// New-item flag (`NewItem`).
    #[gff(NewItem, constructed, omit = audited_constant(993))]
    pub new_item: bool,
    /// Deleting flag (`DELETING`).
    #[gff(DELETING, constructed, omit = audited_constant(993))]
    pub deleting: bool,
    /// Upgrade bitfield (`Upgrades`).
    #[gff(Upgrades, constructed, omit = audited_constant(993))]
    pub upgrades: u32,
    /// Item property entries (`PropertiesList`).
    #[gff(PropertiesList, not_a_constant, list = UtiProperty, element_id = 0)]
    pub properties: Vec<UtiProperty>,
    /// Maximum charges (`MaxCharges`).
    ///
    /// Absent, this is whatever `Charges` resolved to rather than a literal,
    /// so `from_gff` reads it and the declaration only records the schema.
    #[gff(MaxCharges, from_siblings, manual_read, manual_write, not_a_constant, omit = matches("Charges", 993))]
    pub max_charges: u8,
    /// Model variation (`ModelVariation`).
    ///
    /// Absent entirely, the engine falls back to the older `ModelPart1` label
    /// before applying the same zero-check, so an ancient file carrying only
    /// `ModelPart1` still gets a model. That chain is why `from_gff` reads it.
    #[gff(
        ModelVariation,
        from_siblings,
        manual_read,
        manual_write,
        not_a_constant
    )]
    pub model_variation: u8,
}

impl Uti {
    /// Creates an empty UTI value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` when this item's `BaseItem` belongs to the armor family.
    #[must_use]
    pub fn is_armor(&self) -> bool {
        is_armor_base_item(self.base_item)
    }

    /// Builds typed UTI data from a parsed GFF container.
    ///
    /// # Errors
    ///
    /// Returns [`UtiError::UnsupportedFileType`] for a container that is
    /// neither `UTI ` nor the generic `GFF ` form.
    pub fn from_gff(gff: &Gff) -> Result<Self, UtiError> {
        if gff.file_type != <Uti as FromGff>::MAGIC && gff.file_type != GENERIC_FILE_TYPE {
            return Err(UtiError::UnsupportedFileType(gff.file_type));
        }

        let root = &gff.root;
        let mut uti = Self::read_declared(root);

        uti.model_variation = get_u8(root, "ModelVariation")
            .or_else(|| get_u8(root, "ModelPart1"))
            .unwrap_or(0);
        uti.max_charges = get_u8(root, "MaxCharges").unwrap_or(uti.charges);

        Ok(uti)
    }

    /// Converts this typed UTI value into a GFF container.
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);
        self.write_declared(&mut root);

        // The engine's own writer leaves `MaxCharges` out when it matches the
        // sibling it chains off. That test needs both fields, so it is here
        // rather than on the entry, which sees one.
        if self.max_charges != self.charges {
            upsert_field(
                &mut root,
                gff_label!("MaxCharges"),
                GffValue::UInt8(self.max_charges),
            );
        }
        upsert_field(
            &mut root,
            gff_label!("ModelVariation"),
            GffValue::UInt8(self.model_variation),
        );

        Gff::new(*b"UTI ", root)
    }
}

/// One entry of an item's `PropertiesList`.
#[derive(Debug, Clone, PartialEq, Eq, GffModel)]
pub struct UtiProperty {
    /// Cost table index (`CostTable`).
    #[gff(CostTable, required, undefined)]
    pub cost_table: u8,
    /// Cost table value (`CostValue`).
    #[gff(CostValue, required, undefined)]
    pub cost_value: u16,
    /// Parameter table index (`Param1`).
    #[gff(Param1, required, undefined)]
    pub param1: u8,
    /// Parameter value (`Param1Value`).
    #[gff(Param1Value, required, undefined)]
    pub param1_value: u8,
    /// Property identifier (`PropertyName`).
    #[gff(PropertyName, required, undefined)]
    pub property_name: u16,
    /// Property subtype (`Subtype`).
    #[gff(Subtype, required, undefined)]
    pub subtype: u16,
    /// Chance the property appears (`ChanceAppear`).
    #[gff(ChanceAppear, required, undefined = 100)]
    pub chance_appear: u8,
    /// Usable flag (`Useable`), when the entry carries one.
    #[gff(Useable, not_a_constant, optional = bool)]
    pub useable: Option<bool>,
    /// Uses per day (`UsesPerDay`).
    ///
    /// No vanilla `.uti` carries this label on any property entry, across all
    /// 993 of them, so the omission stands in for the absence and the model
    /// does not have to.
    #[gff(UsesPerDay, stamped, omit = audited_constant(993))]
    pub uses_per_day: u8,
    /// Upgrade type (`UpgradeType`), when the entry carries one.
    ///
    /// Held optionally because absence and an explicit `0` are both real: of
    /// 2040 property entries in the install, 1118 omit the label, 890 carry a
    /// value and 32 carry a zero. An omission keyed on the engine's own
    /// absent-value would drop those 32.
    ///
    /// The entry says the engine stamps `0` and our reader hands back `None`,
    /// which the vocabulary cannot express in one place: `Absent::Resolves`
    /// has no substitute slot, because it was shaped for the case where our
    /// value is the engine's. Recorded here until that is settled.
    #[gff(UpgradeType, stamped, optional = u8)]
    pub upgrade_type: Option<u8>,
}

/// Errors produced while reading or writing typed UTI data.
#[derive(Debug, Error)]
pub enum UtiError {
    /// Source file type is not supported by this parser.
    #[error("unsupported UTI file type: {0:?}")]
    UnsupportedFileType([u8; 4]),
    /// Underlying GFF parser/writer error.
    #[error(transparent)]
    Gff(#[from] GffBinaryError),
}

/// Reads typed UTI data from a reader at the current stream position.
///
/// # Errors
///
/// [`UtiError::Gff`] when the stream is not a readable GFF, and
/// [`UtiError::UnsupportedFileType`] when it is a GFF of some other format,
/// carrying the fourcc that was found.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_uti<R: Read>(reader: &mut R) -> Result<Uti, UtiError> {
    let gff = read_gff(reader)?;
    Uti::from_gff(&gff)
}

/// Reads typed UTI data directly from bytes.
///
/// # Errors
///
/// [`UtiError::Gff`] when `bytes` are not a readable GFF, and
/// [`UtiError::UnsupportedFileType`] when they are a GFF of some other format,
/// carrying the fourcc that was found.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_uti_from_bytes(bytes: &[u8]) -> Result<Uti, UtiError> {
    let gff = read_gff_from_bytes(bytes)?;
    Uti::from_gff(&gff)
}

/// Authors the UTI file the typed view describes, into a writer.
///
/// # Errors
///
/// [`UtiError::Gff`] when the writer fails or a value will not encode. The
/// typed view fixes the file type, so `UnsupportedFileType` cannot arise on
/// this side.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, uti))
)]
pub fn author_uti<W: Write>(writer: &mut W, uti: &Uti) -> Result<(), UtiError> {
    let gff = uti.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Authors the UTI file the typed view describes, as bytes.
///
/// # Errors
///
/// [`UtiError::Gff`] when a value will not encode. Writing into a `Vec` has no
/// I/O to fail at.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(uti)))]
pub fn author_uti_to_vec(uti: &Uti) -> Result<Vec<u8>, UtiError> {
    let mut cursor = Cursor::new(Vec::new());
    author_uti(&mut cursor, uti)?;
    Ok(cursor.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_formats::schema::{HasSchema, Shape};

    use rakata_formats::GffLocalizedString;

    const TEST_UTI: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.uti"
    ));

    #[test]
    fn model_variation_falls_back_to_the_legacy_model_part_label() {
        // An ancient file carries `ModelPart1` and no `ModelVariation`, and
        // the engine reads the former in that case. A round-trip cannot show
        // this: the view writes the canonical label, so the old one is gone
        // on the second pass whether or not it was ever read.
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("ModelPart1"), GffValue::UInt8(3));
        let uti = Uti::from_gff(&Gff::new(*b"UTI ", root)).expect("parses");
        assert_eq!(uti.model_variation, 3, "the legacy label must be read");

        // Present but zero is not absent, so no fallback: the engine's own
        // zero-check handles that case and would otherwise be bypassed here.
        let mut both = GffStruct::new(-1);
        both.push_field(gff_label!("ModelVariation"), GffValue::UInt8(0));
        both.push_field(gff_label!("ModelPart1"), GffValue::UInt8(7));
        let uti = Uti::from_gff(&Gff::new(*b"UTI ", both)).expect("parses");
        assert_eq!(
            uti.model_variation, 0,
            "a present zero wins over the fallback"
        );

        // Written canonically: the legacy spelling is not re-emitted.
        let written = uti.to_gff();
        assert!(written.root.field("ModelVariation").is_some());
        assert!(written.root.field("ModelPart1").is_none());
    }

    #[test]
    fn reads_core_uti_fields_from_fixture() {
        let uti = read_uti_from_bytes(TEST_UTI).expect("fixture must parse");

        assert_eq!(uti.template_resref, "g_a_class4001");
        assert_eq!(uti.base_item, 38);
        assert_eq!(uti.name.string_ref.raw(), 5632);
        assert_eq!(uti.description_unidentified.string_ref.raw(), 456);
        assert_eq!(uti.description_identified.string_ref.raw(), 5633);
        assert_eq!(uti.tag, "G_A_CLASS4001");
        assert_eq!(uti.charges, 13);
        assert_eq!(uti.max_charges, 13);
        assert_eq!(uti.cost, 50);
        assert_eq!(uti.stack_size, 1);
        assert!(uti.plot);
        assert_eq!(uti.add_cost, 50);
        assert_eq!(uti.palette_id, 1);
        assert_eq!(uti.comment, "itemo");
        assert_eq!(uti.model_variation, 2);
        assert_eq!(uti.body_variation, 3);
        assert_eq!(uti.texture_variation, 1);
        assert_eq!(uti.upgrade_level, 0);
        assert!(uti.is_armor());
        assert!(uti.stolen);
        assert!(uti.identified);
        assert!(!uti.droppable);
        assert!(!uti.pickpocketable);
        assert!(!uti.non_equippable);
        assert!(!uti.new_item);
        assert!(!uti.deleting);
        assert_eq!(uti.upgrades, 0);

        assert_eq!(uti.properties.len(), 2);
        assert_eq!(uti.properties[0].property_name, 45);
        assert_eq!(uti.properties[0].subtype, 6);
        assert_eq!(uti.properties[0].cost_table, 1);
        assert_eq!(uti.properties[0].cost_value, 1);
        assert_eq!(uti.properties[0].param1, 255);
        assert_eq!(uti.properties[0].param1_value, 1);
        assert_eq!(uti.properties[0].chance_appear, 100);
        assert_eq!(uti.properties[0].useable, None);
        assert_eq!(uti.properties[0].uses_per_day, 0);
        assert_eq!(uti.properties[0].upgrade_type, None);
        assert_eq!(uti.properties[1].upgrade_type, Some(24));
    }

    #[test]
    fn all_fields_survive_typed_roundtrip() {
        let uti = read_uti_from_bytes(TEST_UTI).expect("fixture must parse");
        let bytes = author_uti_to_vec(&uti).expect("write succeeds");
        let reparsed = read_uti_from_bytes(&bytes).expect("reparse succeeds");
        assert_eq!(reparsed, uti);
    }

    #[test]
    fn typed_edits_roundtrip_through_gff_writer() {
        let mut uti = read_uti_from_bytes(TEST_UTI).expect("fixture must parse");
        uti.tag = "g_a_class4001_mod".into();
        uti.cost = 777;
        uti.plot = false;
        uti.max_charges = 55;
        uti.droppable = true;
        uti.pickpocketable = true;
        uti.non_equippable = true;
        uti.new_item = true;
        uti.deleting = true;
        uti.upgrades = 0xABCD;
        uti.properties[0].chance_appear = 25;
        uti.properties[0].useable = Some(true);
        uti.properties[0].uses_per_day = 5;
        uti.properties[0].upgrade_type = Some(5);

        let encoded = author_uti_to_vec(&uti).expect("encode");
        let reparsed = read_uti_from_bytes(&encoded).expect("decode");

        assert_eq!(reparsed.tag, "g_a_class4001_mod");
        assert_eq!(reparsed.cost, 777);
        assert!(!reparsed.plot);
        assert_eq!(reparsed.max_charges, 55);
        assert!(reparsed.droppable);
        assert!(reparsed.pickpocketable);
        assert!(reparsed.non_equippable);
        assert!(reparsed.new_item);
        assert!(reparsed.deleting);
        assert_eq!(reparsed.upgrades, 0xABCD);
        assert_eq!(reparsed.properties[0].chance_appear, 25);
        assert_eq!(reparsed.properties[0].useable, Some(true));
        assert_eq!(reparsed.properties[0].uses_per_day, 5);
        assert_eq!(reparsed.properties[0].upgrade_type, Some(5));
    }

    #[test]
    fn applies_runtime_defaults_for_missing_charge_and_flag_fields() {
        let mut root = GffStruct::new(-1);
        root.push_field(
            gff_label!("TemplateResRef"),
            GffValue::resref_lit("g_i_test"),
        );
        root.push_field(gff_label!("BaseItem"), GffValue::Int32(1));
        root.push_field(
            gff_label!("LocalizedName"),
            GffValue::LocalizedString(GffLocalizedString::new(1)),
        );
        root.push_field(
            gff_label!("Description"),
            GffValue::LocalizedString(GffLocalizedString::new(2)),
        );
        root.push_field(
            gff_label!("DescIdentified"),
            GffValue::LocalizedString(GffLocalizedString::new(3)),
        );
        root.push_field(gff_label!("PropertiesList"), GffValue::List(Vec::new()));
        let gff = Gff::new(*b"UTI ", root);

        let uti = Uti::from_gff(&gff).expect("must parse");
        assert_eq!(uti.charges, 50);
        assert_eq!(uti.max_charges, 50);
        assert!(uti.identified);
        assert!(!uti.droppable);
        assert!(!uti.pickpocketable);
        assert!(!uti.non_equippable);
        assert!(!uti.new_item);
        assert!(!uti.deleting);
        assert_eq!(uti.upgrades, 0);
    }

    #[test]
    fn reads_runtime_state_fields_from_gff() {
        let mut root = GffStruct::new(-1);
        root.push_field(
            gff_label!("TemplateResRef"),
            GffValue::resref_lit("g_i_test"),
        );
        root.push_field(gff_label!("BaseItem"), GffValue::Int32(1));
        root.push_field(
            gff_label!("LocalizedName"),
            GffValue::LocalizedString(GffLocalizedString::new(1)),
        );
        root.push_field(
            gff_label!("Description"),
            GffValue::LocalizedString(GffLocalizedString::new(2)),
        );
        root.push_field(
            gff_label!("DescIdentified"),
            GffValue::LocalizedString(GffLocalizedString::new(3)),
        );
        root.push_field(gff_label!("Charges"), GffValue::UInt8(9));
        root.push_field(gff_label!("MaxCharges"), GffValue::UInt8(12));
        root.push_field(gff_label!("Identified"), GffValue::UInt8(0));
        root.push_field(gff_label!("Dropable"), GffValue::UInt8(1));
        root.push_field(gff_label!("Pickpocketable"), GffValue::UInt8(1));
        root.push_field(gff_label!("NonEquippable"), GffValue::UInt8(1));
        root.push_field(gff_label!("NewItem"), GffValue::UInt8(1));
        root.push_field(gff_label!("DELETING"), GffValue::UInt8(1));
        root.push_field(gff_label!("Upgrades"), GffValue::UInt32(0x1234_5678));
        root.push_field(gff_label!("PropertiesList"), GffValue::List(Vec::new()));
        let gff = Gff::new(*b"UTI ", root);

        let uti = Uti::from_gff(&gff).expect("must parse");
        assert_eq!(uti.charges, 9);
        assert_eq!(uti.max_charges, 12);
        assert!(!uti.identified);
        assert!(uti.droppable);
        assert!(uti.pickpocketable);
        assert!(uti.non_equippable);
        assert!(uti.new_item);
        assert!(uti.deleting);
        assert_eq!(uti.upgrades, 0x1234_5678);
    }

    #[test]
    fn rejects_non_uti_file_type() {
        let gff = Gff::new(*b"UTC ", GffStruct::new(-1));
        let err = Uti::from_gff(&gff).expect_err("must fail");
        assert!(matches!(err, UtiError::UnsupportedFileType(file_type) if file_type == *b"UTC "));
    }

    #[test]
    fn read_uti_from_reader_matches_bytes_path() {
        let mut cursor = Cursor::new(TEST_UTI);
        let via_reader = read_uti(&mut cursor).expect("reader parse");
        let via_bytes = read_uti_from_bytes(TEST_UTI).expect("bytes parse");
        assert_eq!(via_reader.template_resref, via_bytes.template_resref);
        assert_eq!(via_reader.properties.len(), via_bytes.properties.len());
    }

    #[test]
    fn a_mistyped_properties_list_reads_as_empty() {
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("PropertiesList"), GffValue::UInt32(7));
        let gff = Gff::new(*b"UTI ", root);

        let uti = Uti::from_gff(&gff).expect("a mistyped list is not a read failure");

        assert!(uti.properties.is_empty());
    }

    #[test]
    fn write_uti_matches_direct_gff_writer() {
        let uti = read_uti_from_bytes(TEST_UTI).expect("fixture parse");
        let from_uti = author_uti_to_vec(&uti).expect("uti encode");

        let gff = uti.to_gff();
        let from_gff = rakata_formats::write_gff_to_vec(&gff).expect("gff encode");
        assert_eq!(from_uti, from_gff);
    }

    #[test]
    fn armor_base_item_helper_matches_known_values() {
        assert!(is_armor_base_item(38));
        assert!(is_armor_base_item(103));
        assert!(!is_armor_base_item(1));
        assert!(!is_armor_base_item(-1));
    }

    #[test]
    fn schema_field_count() {
        assert_eq!(Uti::schema().len(), 28); // 20 engine + 1 list + 7 toolset
    }

    #[test]
    fn schema_no_duplicate_labels() {
        let mut labels: Vec<&str> = Uti::schema().iter().map(|f| f.label.as_str()).collect();
        labels.sort_unstable();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in UTI schema");
    }

    #[test]
    fn schema_properties_list_carries_its_element() {
        let props = Uti::schema()
            .iter()
            .find(|f| f.label.as_str() == "PropertiesList")
            .expect("PropertiesList is declared");
        let Shape::List { element, .. } = props.shape else {
            panic!("PropertiesList is a list");
        };
        assert_eq!(element.iter().map(|p| p.len()).sum::<usize>(), 10);
    }
}
