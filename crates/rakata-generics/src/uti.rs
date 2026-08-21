//! UTI (`.uti`) typed generic wrapper.
//!
//! Items cover all loot, weapons, armour and usable gear: how the item appears
//! on a character, the properties and stat bonuses it applies, its cost, and
//! how it behaves once dropped into the world.
//!
//! ## Scope
//! - Typed access for all engine-read and toolset item fields.
//! - Typed handling for `PropertiesList` item-property entries.
//! - Lossless typed roundtrip - all fields are written unconditionally.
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

use std::io::{Cursor, Read, Write};

use rakata_core::ResRef;
use rakata_formats::gff::{get_u8, upsert_field, upsert_unless_matching};
use rakata_formats::gff_label;
use rakata_formats::{
    gff_schema::{FieldSchema, GffSchema},
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffStruct,
    GffValue, GffView,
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

/// One `PropertiesList` entry.
///
/// Three fields are `Option` rather than values. Each is written behind
/// its own presence flag, so a value here would make an absent field
/// reappear on write in a file that never carried it.
#[derive(Debug, Clone, PartialEq, Eq, GffView)]
pub struct UtiProperty {
    /// Cost table index (`CostTable`).
    #[gff("CostTable", life = unexamined, absent = undefined(0, why = "uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide"), required)]
    pub cost_table: u8,
    /// Cost table value (`CostValue`).
    #[gff("CostValue", life = unexamined, absent = undefined(0, why = "uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide"), required)]
    pub cost_value: u16,
    /// Parameter table index (`Param1`).
    #[gff("Param1", life = unexamined, absent = undefined(0, why = "uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide"), required)]
    pub param1: u8,
    /// Parameter value (`Param1Value`).
    #[gff("Param1Value", life = unexamined, absent = undefined(0, why = "uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide"), required)]
    pub param1_value: u8,
    /// Property identifier (`PropertyName`).
    #[gff("PropertyName", life = unexamined, absent = undefined(0, why = "uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide"), required)]
    pub property_name: u16,
    /// Property subtype (`Subtype`).
    #[gff("Subtype", life = unexamined, absent = undefined(0, why = "uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide"), required)]
    pub subtype: u16,
    /// Chance the property appears (`ChanceAppear`).
    #[gff("ChanceAppear", life = unexamined, absent = undefined(100, why = "uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide"), required)]
    pub chance_appear: u8,
    /// Usable flag (`Useable`), when the entry carries one.
    #[gff("Useable", life = unexamined, absent = not_a_constant(true, why = "uti.md: when a PropertiesList entry omits a field the engine fills it from a fixed table keyed on PropertyName, Useable=1 for active properties and 0 for passive, so the value is table-derived rather than a single literal"))]
    pub useable: Option<bool>,
    /// Uses per day (`UsesPerDay`), when the entry carries one.
    #[gff("UsesPerDay", life = unexamined, absent = stamped(0, why = "uti.md: Useable, UsesPerDay and UpgradeType are stamped unconditionally with no presence gate, the only PropertiesList fields that are deterministic when absent"))]
    pub uses_per_day: Option<u8>,
    /// Upgrade type (`UpgradeType`), when the entry carries one.
    #[gff("UpgradeType", life = unexamined, absent = stamped(0, why = "uti.md: Useable, UsesPerDay and UpgradeType are stamped unconditionally with no presence gate, the only PropertiesList fields that are deterministic when absent"))]
    pub upgrade_type: Option<u8>,
}

/// Typed UTI model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq, GffView)]
#[gff(schema_only("ModelPart1", shape = UInt8, life = unexamined, absent = not_a_constant(why = "uti.md: ModelPart1's read takes as its fallback whatever the preceding failed ModelVariation read produced, itself the item's own prior model_variation, so it is a chain of two carry-overs rather than a constant")))]
pub struct Uti {
    /// `TemplateResRef`. Never read by the K1 engine.
    #[gff("TemplateResRef", life = unexamined, absent = unexamined(""))]
    pub template_resref: ResRef,
    /// Base item identifier (`BaseItem`).
    #[gff("BaseItem", life = unexamined, absent = constructed(30, why = "uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member"))]
    pub base_item: i32,
    /// Localized item name (`LocalizedName`).
    #[gff("LocalizedName", life = unexamined, absent = constructed(why = "uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member"))]
    pub name: GffLocalizedString,
    /// Localized description shown before identification (`Description`).
    #[gff("Description", life = unexamined, absent = constructed(why = "uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member"))]
    pub description_unidentified: GffLocalizedString,
    /// Localized description shown when identified (`DescIdentified`).
    #[gff("DescIdentified", life = unexamined, absent = constructed(why = "uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member"))]
    pub description_identified: GffLocalizedString,
    /// Item tag (`Tag`).
    #[gff("Tag", life = unexamined, absent = constructed("", why = "uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member"))]
    pub tag: String,
    /// Charges (`Charges`).
    #[gff("Charges", life = unexamined, absent = stamped(50, why = "uti.md: Charges falls back to the constant 50, which MaxCharges then chains off"))]
    pub charges: u8,
    /// Item cost (`Cost`). Ignored by the engine, which computes item cost dynamically.
    #[gff("Cost", life = unexamined, absent = unexamined(0))]
    pub cost: u32,
    /// Maximum stack size (`StackSize`).
    #[gff("StackSize", life = unexamined, absent = constructed(1, why = "uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member"))]
    pub stack_size: u16,
    /// Plot item flag (`Plot`).
    #[gff("Plot", life = unexamined, absent = constructed(false, why = "uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member"))]
    pub plot: bool,
    /// Additional cost modifier (`AddCost`).
    #[gff("AddCost", life = unexamined, absent = constructed(0, why = "uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member"))]
    pub add_cost: u32,
    /// Palette identifier (`PaletteID`). Never read by the K1 engine.
    #[gff("PaletteID", life = read_only_dead("uti.md: UTI-004 records this as a toolset-only field bypassed on load entirely and never read by the K1 engine"), absent = not_a_constant(0, why = "uti.md: nothing reads this, so there is no absent-value for a reader to hold"))]
    pub palette_id: u8,
    /// Toolset comment (`Comment`). Never read by the K1 engine.
    #[gff("Comment", life = read_only_dead("uti.md: UTI-004 records this as a toolset-only field bypassed on load entirely and never read by the K1 engine"), absent = not_a_constant("", why = "uti.md: nothing reads this, so there is no absent-value for a reader to hold"))]
    pub comment: String,
    /// Body variation (`BodyVariation`). Ignored by the engine, which reads from `baseitems.2da` instead.
    #[gff("BodyVariation", life = read_only_dead("uti.md: read by nothing on the item path"), absent = not_a_constant(0, why = "uti.md: nothing reads this, so there is no absent-value for a reader to hold"))]
    pub body_variation: u8,
    /// Texture variation (`TextureVar`). Only evaluated when the item's 2DA `model_type` is exactly 1.
    #[gff("TextureVar", life = unexamined, absent = stamped(1, why = "uti.md: TextureVar is the exception among the carry-over fields; when consulted at all it is read with a hardcoded literal default of 1, unconditional"))]
    pub texture_variation: u8,
    /// Upgrade level (`UpgradeLevel`). Never read by the K1 engine.
    #[gff("UpgradeLevel", life = read_only_dead("uti.md: UTI-004 records this as a toolset-only field bypassed on load entirely and never read by the K1 engine"), absent = not_a_constant(0, why = "uti.md: nothing reads this, so there is no absent-value for a reader to hold"))]
    pub upgrade_level: u8,
    /// Stolen flag (`Stolen`).
    #[gff("Stolen", life = unexamined, absent = constructed(false, why = "uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member"))]
    pub stolen: bool,
    /// Identified flag (`Identified`). `SaveItem` hardcodes this to `true`, so any other value is dead once a save is written.
    #[gff("Identified", life = unexamined, absent = stamped(true, why = "uti.md: Identified's load-side default is a hardcoded 1, stamped unconditionally with no presence check, unlike most of this item's boolean flags"))]
    pub identified: bool,
    /// Droppable flag (`Dropable`). Sets bit 3 of the item's internal memory flags.
    #[gff("Dropable", life = unexamined, absent = stamped(false, why = "uti.md: the constructor flips both bits on, and the read is a hardcoded-literal-0 read with no presence check, so it overwrites that constructed true back to false on every load, present or absent"), omit = audited_constant(993))]
    pub droppable: bool,
    /// Pickpocketable flag (`Pickpocketable`). Sets bit 4 of the item's internal memory flags.
    #[gff("Pickpocketable", life = unexamined, absent = stamped(false, why = "uti.md: the constructor flips both bits on, and the read is a hardcoded-literal-0 read with no presence check, so it overwrites that constructed true back to false on every load, present or absent"), omit = audited_constant(993))]
    pub pickpocketable: bool,
    /// Non-equippable flag (`NonEquippable`).
    #[gff("NonEquippable", life = unexamined, absent = constructed(false, why = "uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member"), omit = audited_constant(993))]
    pub non_equippable: bool,
    /// New-item flag (`NewItem`).
    #[gff("NewItem", life = unexamined, absent = constructed(false, why = "uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member"), omit = audited_constant(993))]
    pub new_item: bool,
    /// Deleting flag (`DELETING`).
    #[gff("DELETING", life = unexamined, absent = constructed(false, why = "uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member"), omit = audited_constant(993))]
    pub deleting: bool,
    /// Upgrade bitfield (`Upgrades`).
    #[gff("Upgrades", life = unexamined, absent = constructed(0, why = "uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member"), omit = audited_constant(993))]
    pub upgrades: u32,
    /// Item property entries (`PropertiesList`).
    #[gff("PropertiesList", life = unexamined, absent = not_a_constant(why = "uti.md: a container item with the list absent loads with an empty inner inventory, and a non-container never has the list looked for at all"), element_id = 0)]
    pub properties: Vec<UtiProperty>,
    /// Maximum charges (`MaxCharges`).
    ///
    /// Absent, this is whatever `Charges` resolved to rather than a literal,
    /// so `from_gff` reads it and the declaration only records the schema.
    #[gff("MaxCharges", life = unexamined, absent = not_a_constant(why = "uti.md: MaxCharges has no default of its own; when missing the engine reuses whatever Charges just resolved to, including the constant 50 fallback if Charges was absent"), omit = matches("Charges", 993), manual(UInt8), default = 50)]
    pub max_charges: u8,
    /// Model variation (`ModelVariation`).
    ///
    /// Absent entirely, the engine falls back to the older `ModelPart1` label
    /// before applying the same zero-check, so an ancient file carrying only
    /// `ModelPart1` still gets a model. That chain is why `from_gff` reads it.
    #[gff("ModelVariation", life = unexamined, absent = not_a_constant(why = "uti.md: an absent ModelVariation falls back to the older ModelPart1 label before the same zero-check applies, so it resolves from a sibling rather than a literal"), manual(UInt8), default = 0)]
    pub model_variation: u8,
}

impl Uti {
    /// Creates an empty UTI value.
    #[must_use]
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
        if gff.file_type != *b"UTI " && gff.file_type != *b"GFF " {
            return Err(UtiError::UnsupportedFileType(gff.file_type));
        }
        let root = &gff.root;

        let mut uti = Self::read_declared_fields(root);

        uti.model_variation = get_u8(root, "ModelVariation")
            .or_else(|| get_u8(root, "ModelPart1"))
            .unwrap_or(0);
        uti.max_charges = get_u8(root, "MaxCharges").unwrap_or(uti.charges);

        Ok(uti)
    }

    /// Converts this typed UTI value into a GFF container.
    #[must_use]
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);
        self.write_declared_fields(&mut root);

        upsert_unless_matching(
            &mut root,
            Self::DECLARED_SCHEMA,
            gff_label!("MaxCharges"),
            GffValue::UInt8(self.max_charges),
            &GffValue::UInt8(self.charges),
        );
        upsert_field(
            &mut root,
            gff_label!("ModelVariation"),
            GffValue::UInt8(self.model_variation),
        );

        Gff::new(*b"UTI ", root)
    }
}

impl GffSchema for Uti {
    fn schema() -> &'static [FieldSchema] {
        Self::DECLARED_SCHEMA
    }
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
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_uti<R: Read>(reader: &mut R) -> Result<Uti, UtiError> {
    let gff = read_gff(reader)?;
    Uti::from_gff(&gff)
}

/// Reads typed UTI data directly from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_uti_from_bytes(bytes: &[u8]) -> Result<Uti, UtiError> {
    let gff = read_gff_from_bytes(bytes)?;
    Uti::from_gff(&gff)
}

/// Writes typed UTI data to an output writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, uti))
)]
pub fn write_uti<W: Write>(writer: &mut W, uti: &Uti) -> Result<(), UtiError> {
    let gff = uti.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Serializes typed UTI data into a byte vector.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(uti)))]
pub fn write_uti_to_vec(uti: &Uti) -> Result<Vec<u8>, UtiError> {
    let mut cursor = Cursor::new(Vec::new());
    write_uti(&mut cursor, uti)?;
    Ok(cursor.into_inner())
}

/// UTI `PropertiesList` entry child schema.
#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(uti.properties[0].uses_per_day, None);
        assert_eq!(uti.properties[0].upgrade_type, None);
        assert_eq!(uti.properties[1].upgrade_type, Some(24));
    }

    #[test]
    fn all_fields_survive_typed_roundtrip() {
        let uti = read_uti_from_bytes(TEST_UTI).expect("fixture must parse");
        let bytes = write_uti_to_vec(&uti).expect("write succeeds");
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
        uti.properties[0].uses_per_day = Some(5);
        uti.properties[0].upgrade_type = Some(5);

        let encoded = write_uti_to_vec(&uti).expect("encode");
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
        assert_eq!(reparsed.properties[0].uses_per_day, Some(5));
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
        let from_uti = write_uti_to_vec(&uti).expect("uti encode");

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
        let schema = Uti::schema();
        let mut labels: Vec<&str> = schema.iter().map(|f| f.label).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in UTI schema");
    }

    #[test]
    fn schema_properties_list_has_children() {
        let props = Uti::schema()
            .iter()
            .find(|f| f.label == "PropertiesList")
            .expect("test fixture must be valid");
        assert!(props.children.is_some());
        assert_eq!(
            props.children.expect("test fixture must be valid").len(),
            10
        );
    }
}
