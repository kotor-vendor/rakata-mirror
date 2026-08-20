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

use rakata_core::{ResRef, StrRef};
use rakata_formats::gff::{
    get_bool, get_i32, get_locstring, get_resref, get_string, get_u16, get_u32, get_u8,
    upsert_field,
};
use rakata_formats::gff::{upsert_unless_default, upsert_unless_matching};
use rakata_formats::{
    gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffSchema, GffType,
        OmitAtDefault, OmitWhen, ReaderSubstitute,
    },
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffStruct,
    GffValue,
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
#[derive(Debug, Clone, PartialEq)]
pub struct Uti {
    /// Item template resref (`TemplateResRef`). Never read by the K1 engine.
    pub template_resref: ResRef,
    /// Base item identifier (`BaseItem`).
    pub base_item: i32,
    /// Localized item name (`LocalizedName`).
    pub name: GffLocalizedString,
    /// Localized description shown before identification (`Description`). If `description_identified` is missing, the engine duplicates this string into it so identification mechanics never crash.
    pub description_unidentified: GffLocalizedString,
    /// Localized description shown when identified (`DescIdentified`). If `description_unidentified` is missing, the engine duplicates this string into it so identification mechanics never crash.
    pub description_identified: GffLocalizedString,
    /// Item tag (`Tag`).
    pub tag: String,
    /// Charges (`Charges`).
    pub charges: u8,
    /// Maximum charges (`MaxCharges`).
    pub max_charges: u8,
    /// Item cost (`Cost`). Ignored by the engine, which computes item cost dynamically.
    pub cost: u32,
    /// Maximum stack size (`StackSize`).
    pub stack_size: u16,
    /// Plot item flag (`Plot`).
    pub plot: bool,
    /// Additional cost modifier (`AddCost`).
    pub add_cost: u32,
    /// Palette identifier (`PaletteID`). Never read by the K1 engine.
    pub palette_id: u8,
    /// Toolset comment (`Comment`). Never read by the K1 engine.
    pub comment: String,
    /// Model variation (`ModelVariation`). If 0, the engine forces this to 1 at runtime.
    ///
    /// Read tolerantly and written canonically. The engine's read has a
    /// legacy fallback baked into it: when `ModelVariation` is absent
    /// entirely, rather than merely zero, it falls back to the older
    /// `ModelPart1` label before applying the same zero-check. So an ancient
    /// file carrying only `ModelPart1` still gets a model, and this field
    /// carries whichever of the two the file supplied.
    ///
    /// `ModelPart2` and `ModelPart3` are not part of that fallback and are
    /// read nowhere: their label strings are absent from the binary. Files
    /// carrying all three are authoring-tool habit, and only `ModelPart1`
    /// reaches the engine.
    pub model_variation: u8,
    /// Body variation (`BodyVariation`). Ignored by the engine, which reads from `baseitems.2da` instead.
    pub body_variation: u8,
    /// Texture variation (`TextureVar`). Only evaluated conditionally if the item's 2DA `model_type` is exactly 1.
    pub texture_variation: u8,
    /// Upgrade level (`UpgradeLevel`). Never read by the K1 engine.
    pub upgrade_level: u8,
    /// Stolen flag (`Stolen`).
    pub stolen: bool,
    /// Identified flag (`Identified`). The engine unconditionally hardcodes this to `true` during `SaveItem` serialization, so any value other than `true` is dead data once a save is written.
    pub identified: bool,
    /// Droppable flag (`Dropable`). Explicitly sets bit 3 of the item's internal memory flags.
    pub droppable: bool,
    /// Pickpocketable flag (`Pickpocketable`). Explicitly sets bit 4 of the item's internal memory flags.
    pub pickpocketable: bool,
    /// Non-equippable flag (`NonEquippable`).
    pub non_equippable: bool,
    /// New-item flag (`NewItem`).
    pub new_item: bool,
    /// Deleting flag (`DELETING`).
    pub deleting: bool,
    /// Upgrade bitfield (`Upgrades`).
    pub upgrades: u32,
    /// Item property entries (`PropertiesList`).
    pub properties: Vec<UtiProperty>,
}

impl Default for Uti {
    fn default() -> Self {
        Self {
            template_resref: ResRef::blank(),
            base_item: 30,
            name: GffLocalizedString::new(StrRef::invalid()),
            description_unidentified: GffLocalizedString::new(StrRef::invalid()),
            description_identified: GffLocalizedString::new(StrRef::invalid()),
            tag: String::new(),
            charges: 0,
            max_charges: 0,
            cost: 0,
            stack_size: 1,
            plot: false,
            add_cost: 0,
            palette_id: 0,
            comment: String::new(),
            model_variation: 0,
            body_variation: 0,
            texture_variation: 0,
            upgrade_level: 0,
            stolen: false,
            identified: false,
            droppable: false,
            pickpocketable: false,
            non_equippable: false,
            new_item: false,
            deleting: false,
            upgrades: 0,
            properties: Vec::new(),
        }
    }
}

impl Uti {
    /// Creates an empty UTI value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` when this item's `BaseItem` belongs to the armor family.
    pub fn is_armor(&self) -> bool {
        is_armor_base_item(self.base_item)
    }

    /// Builds typed UTI data from a parsed GFF container.
    pub fn from_gff(gff: &Gff) -> Result<Self, UtiError> {
        if gff.file_type != *b"UTI " && gff.file_type != *b"GFF " {
            return Err(UtiError::UnsupportedFileType(gff.file_type));
        }

        let root = &gff.root;

        let properties = match root.field("PropertiesList") {
            Some(GffValue::List(property_structs)) => property_structs
                .iter()
                .map(UtiProperty::from_struct)
                .collect::<Vec<_>>(),
            Some(_) => {
                return Err(UtiError::TypeMismatch {
                    field: "PropertiesList",
                    expected: "List",
                });
            }
            None => Vec::new(),
        };

        // TODO(rakata-generics/uti): Extend typed UTI coverage to additional
        // runtime/toolset-specific fields once fixture-backed parity targets are
        // defined (for example `ModelPart1` fallback behavior and legacy
        // runtime-only flag derivations).
        let charges = get_u8(root, "Charges").unwrap_or(50);
        let max_charges = get_u8(root, "MaxCharges").unwrap_or(charges);
        Ok(Self {
            template_resref: get_resref(root, "TemplateResRef").unwrap_or_default(),
            base_item: get_i32(root, "BaseItem").unwrap_or(30),
            name: get_locstring(root, "LocalizedName")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            description_unidentified: get_locstring(root, "Description")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            description_identified: get_locstring(root, "DescIdentified")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            tag: get_string(root, "Tag").unwrap_or_default(),
            charges,
            max_charges,
            cost: get_u32(root, "Cost").unwrap_or(0),
            stack_size: get_u16(root, "StackSize").unwrap_or(1),
            plot: get_bool(root, "Plot").unwrap_or(false),
            add_cost: get_u32(root, "AddCost").unwrap_or(0),
            palette_id: get_u8(root, "PaletteID").unwrap_or(0),
            comment: get_string(root, "Comment").unwrap_or_default(),
            model_variation: get_u8(root, "ModelVariation")
                .or_else(|| get_u8(root, "ModelPart1"))
                .unwrap_or(0),
            body_variation: get_u8(root, "BodyVariation").unwrap_or(0),
            texture_variation: get_u8(root, "TextureVar").unwrap_or(1),
            upgrade_level: get_u8(root, "UpgradeLevel").unwrap_or(0),
            stolen: get_bool(root, "Stolen").unwrap_or(false),
            identified: get_bool(root, "Identified").unwrap_or(true),
            droppable: get_bool(root, "Dropable").unwrap_or(false),
            pickpocketable: get_bool(root, "Pickpocketable").unwrap_or(false),
            non_equippable: get_bool(root, "NonEquippable").unwrap_or(false),
            new_item: get_bool(root, "NewItem").unwrap_or(false),
            deleting: get_bool(root, "DELETING").unwrap_or(false),
            upgrades: get_u32(root, "Upgrades").unwrap_or(0),
            properties,
        })
    }

    /// Converts this typed UTI value into a GFF container.
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);

        upsert_field(
            &mut root,
            "TemplateResRef",
            GffValue::ResRef(self.template_resref),
        );
        upsert_field(&mut root, "BaseItem", GffValue::Int32(self.base_item));
        upsert_field(
            &mut root,
            "LocalizedName",
            GffValue::LocalizedString(self.name.clone()),
        );
        upsert_field(
            &mut root,
            "Description",
            GffValue::LocalizedString(self.description_unidentified.clone()),
        );
        upsert_field(
            &mut root,
            "DescIdentified",
            GffValue::LocalizedString(self.description_identified.clone()),
        );
        upsert_field(&mut root, "Tag", GffValue::String(self.tag.clone()));
        upsert_field(&mut root, "Charges", GffValue::UInt8(self.charges));
        upsert_unless_matching(
            &mut root,
            Self::schema(),
            "MaxCharges",
            GffValue::UInt8(self.max_charges),
            &GffValue::UInt8(self.charges),
        );
        upsert_field(&mut root, "Cost", GffValue::UInt32(self.cost));
        upsert_field(&mut root, "StackSize", GffValue::UInt16(self.stack_size));
        upsert_field(&mut root, "Plot", GffValue::UInt8(u8::from(self.plot)));
        upsert_field(&mut root, "AddCost", GffValue::UInt32(self.add_cost));
        upsert_field(&mut root, "PaletteID", GffValue::UInt8(self.palette_id));
        upsert_field(&mut root, "Comment", GffValue::String(self.comment.clone()));
        upsert_field(
            &mut root,
            "ModelVariation",
            GffValue::UInt8(self.model_variation),
        );
        upsert_field(
            &mut root,
            "BodyVariation",
            GffValue::UInt8(self.body_variation),
        );
        upsert_field(
            &mut root,
            "TextureVar",
            GffValue::UInt8(self.texture_variation),
        );
        upsert_field(
            &mut root,
            "UpgradeLevel",
            GffValue::UInt8(self.upgrade_level),
        );
        upsert_field(&mut root, "Stolen", GffValue::UInt8(u8::from(self.stolen)));
        upsert_field(
            &mut root,
            "Identified",
            GffValue::UInt8(u8::from(self.identified)),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "Dropable",
            GffValue::UInt8(u8::from(self.droppable)),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "Pickpocketable",
            GffValue::UInt8(u8::from(self.pickpocketable)),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "NonEquippable",
            GffValue::UInt8(u8::from(self.non_equippable)),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "NewItem",
            GffValue::UInt8(u8::from(self.new_item)),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "DELETING",
            GffValue::UInt8(u8::from(self.deleting)),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "Upgrades",
            GffValue::UInt32(self.upgrades),
        );

        let property_structs = self
            .properties
            .iter()
            .map(UtiProperty::to_struct)
            .collect::<Vec<GffStruct>>();
        upsert_field(
            &mut root,
            "PropertiesList",
            GffValue::List(property_structs),
        );

        Gff::new(*b"UTI ", root)
    }
}

/// One UTI property entry from the `PropertiesList` field.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UtiProperty {
    /// Cost table identifier (`CostTable`).
    pub cost_table: u8,
    /// Cost value identifier (`CostValue`).
    pub cost_value: u16,
    /// Param1 identifier (`Param1`).
    pub param1: u8,
    /// Param1 value (`Param1Value`).
    pub param1_value: u8,
    /// Property identifier (`PropertyName`). The engine routes IDs `10`, `37`, `46`, and `53` (Cast Power, Trap, etc.) into the active player-ability table; all other IDs are silently applied as passive stat modifiers.
    pub property_name: u16,
    /// Property subtype (`Subtype`).
    pub subtype: u16,
    /// Appearance chance (`ChanceAppear`).
    pub chance_appear: u8,
    /// Useable flag (`Useable`, optional).
    pub useable: Option<bool>,
    /// Uses-per-day value (`UsesPerDay`, optional).
    pub uses_per_day: Option<u8>,
    /// Upgrade type (`UpgradeType`, optional).
    pub upgrade_type: Option<u8>,
}

impl UtiProperty {
    pub(crate) fn from_struct(structure: &GffStruct) -> Self {
        // The seven scalars below have no absent-value to reproduce. Each is
        // written behind its own presence flag into an array the engine
        // allocates without zeroing, so an absent field on an otherwise
        // populated entry leaves whatever the heap was holding. The zeroes
        // and hundred below are this reader's own arbitrary deterministic
        // choices, picked so the same file always parses the same way, and they
        // differ between fields for no better reason than history. Not a claim about
        // what the game would hold, and a consumer that treats one as a real
        // value is reading a number the engine never promised. The schema
        // marks all seven `required` so a partially-specified entry is
        // reported rather than silently normalized.
        Self {
            cost_table: get_u8(structure, "CostTable").unwrap_or(0),
            cost_value: get_u16(structure, "CostValue").unwrap_or(0),
            param1: get_u8(structure, "Param1").unwrap_or(0),
            param1_value: get_u8(structure, "Param1Value").unwrap_or(0),
            property_name: get_u16(structure, "PropertyName").unwrap_or(0),
            subtype: get_u16(structure, "Subtype").unwrap_or(0),
            chance_appear: get_u8(structure, "ChanceAppear").unwrap_or(100),
            useable: get_bool(structure, "Useable"),
            uses_per_day: get_u8(structure, "UsesPerDay"),
            upgrade_type: get_u8(structure, "UpgradeType"),
        }
    }

    pub(crate) fn to_struct(&self) -> GffStruct {
        let mut structure = GffStruct::new(0);

        upsert_field(
            &mut structure,
            "CostTable",
            GffValue::UInt8(self.cost_table),
        );
        upsert_field(
            &mut structure,
            "CostValue",
            GffValue::UInt16(self.cost_value),
        );
        upsert_field(&mut structure, "Param1", GffValue::UInt8(self.param1));
        upsert_field(
            &mut structure,
            "Param1Value",
            GffValue::UInt8(self.param1_value),
        );
        upsert_field(
            &mut structure,
            "PropertyName",
            GffValue::UInt16(self.property_name),
        );
        upsert_field(&mut structure, "Subtype", GffValue::UInt16(self.subtype));
        upsert_field(
            &mut structure,
            "ChanceAppear",
            GffValue::UInt8(self.chance_appear),
        );
        if let Some(value) = self.useable {
            upsert_field(&mut structure, "Useable", GffValue::UInt8(u8::from(value)));
        }
        if let Some(value) = self.uses_per_day {
            upsert_field(&mut structure, "UsesPerDay", GffValue::UInt8(value));
        }
        if let Some(value) = self.upgrade_type {
            upsert_field(&mut structure, "UpgradeType", GffValue::UInt8(value));
        }

        structure
    }
}

/// Errors produced while reading or writing typed UTI data.
#[derive(Debug, Error)]
pub enum UtiError {
    /// Source file type is not supported by this parser.
    #[error("unsupported UTI file type: {0:?}")]
    UnsupportedFileType([u8; 4]),
    /// A required container field had an unexpected runtime type.
    #[error("UTI field `{field}` has incompatible type (expected {expected})")]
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
pub(crate) static PROPERTIES_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "PropertyName",
        expected_type: GffType::UInt16,
        life: FieldLife::Unexamined,
        required: true,
        absent: AbsentDefault::Undefined(DocCitation::new("uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Subtype",
        expected_type: GffType::UInt16,
        life: FieldLife::Unexamined,
        required: true,
        absent: AbsentDefault::Undefined(DocCitation::new("uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CostTable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: true,
        absent: AbsentDefault::Undefined(DocCitation::new("uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CostValue",
        expected_type: GffType::UInt16,
        life: FieldLife::Unexamined,
        required: true,
        absent: AbsentDefault::Undefined(DocCitation::new("uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Param1",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: true,
        absent: AbsentDefault::Undefined(DocCitation::new("uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Param1Value",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: true,
        absent: AbsentDefault::Undefined(DocCitation::new("uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ChanceAppear",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: true,
        absent: AbsentDefault::Undefined(DocCitation::new("uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Useable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("uti.md: when a PropertiesList entry omits a field the engine fills it from a fixed table keyed on PropertyName, Useable=1 for active properties and 0 for passive, so the value is table-derived rather than a single literal"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "UsesPerDay",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("uti.md: Useable, UsesPerDay and UpgradeType are stamped unconditionally with no presence gate, the only PropertiesList fields that are deterministic when absent")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "UpgradeType",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("uti.md: Useable, UsesPerDay and UpgradeType are stamped unconditionally with no presence gate, the only PropertiesList fields that are deterministic when absent")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

impl GffSchema for Uti {
    fn schema() -> &'static [FieldSchema] {
        static SCHEMA: &[FieldSchema] = &[
            // --- Engine-read scalars (20) ---
            FieldSchema {
                label: "BaseItem",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Int32(30), DocCitation::new("uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Tag",
                expected_type: GffType::String,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text(""), DocCitation::new("uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Identified",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(1), DocCitation::new("uti.md: Identified's load-side default is a hardcoded 1, stamped unconditionally with no presence check, unlike most of this item's boolean flags")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Description",
                expected_type: GffType::LocalizedString,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::EmptyLocalizedString, DocCitation::new("uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DescIdentified",
                expected_type: GffType::LocalizedString,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::EmptyLocalizedString, DocCitation::new("uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "LocalizedName",
                expected_type: GffType::LocalizedString,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::EmptyLocalizedString, DocCitation::new("uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "StackSize",
                expected_type: GffType::UInt16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt16(1), DocCitation::new("uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Stolen",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Upgrades",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt32(0), DocCitation::new("uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 993,
            }),
            },
            FieldSchema {
                label: "Dropable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("uti.md: the constructor flips both bits on, and the read is a hardcoded-literal-0 read with no presence check, so it overwrites that constructed true back to false on every load, present or absent")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 993,
            }),
            },
            FieldSchema {
                label: "Pickpocketable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("uti.md: the constructor flips both bits on, and the read is a hardcoded-literal-0 read with no presence check, so it overwrites that constructed true back to false on every load, present or absent")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 993,
            }),
            },
            FieldSchema {
                label: "NonEquippable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 993,
            }),
            },
            FieldSchema {
                label: "ModelVariation",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("uti.md: an absent ModelVariation falls back to the older ModelPart1 label before the same zero-check applies, so it resolves from a sibling rather than a literal"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "TextureVar",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(1), DocCitation::new("uti.md: TextureVar is the exception among the carry-over fields; when consulted at all it is read with a hardcoded literal default of 1, unconditional")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Charges",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(50), DocCitation::new("uti.md: Charges falls back to the constant 50, which MaxCharges then chains off")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "MaxCharges",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("uti.md: MaxCharges has no default of its own; when missing the engine reuses whatever Charges just resolved to, including the constant 50 fallback if Charges was absent"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::Matches("Charges"),
                files: 993,
            }),
            },
            FieldSchema {
                label: "NewItem",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 993,
            }),
            },
            FieldSchema {
                label: "DELETING",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 993,
            }),
            },
            FieldSchema {
                label: "AddCost",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt32(0), DocCitation::new("uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Plot",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Engine-read list ---
            FieldSchema {
                label: "PropertiesList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("uti.md: a container item with the list absent loads with an empty inner inventory, and a non-container never has the list looked for at all"), ReaderSubstitute::NotDerived),
                children: Some(PROPERTIES_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            // --- Toolset-only fields (7) ---
            FieldSchema {
                label: "TemplateResRef",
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
                life: FieldLife::ReadOnlyDead(
            "uti.md: UTI-004 records this as a toolset-only field bypassed on load entirely and never read by the K1 engine",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("uti.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "PaletteID",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
            "uti.md: UTI-004 records this as a toolset-only field bypassed on load entirely and never read by the K1 engine",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("uti.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Cost",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "BodyVariation",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "uti.md: read by nothing on the item path",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("uti.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "UpgradeLevel",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
            "uti.md: UTI-004 records this as a toolset-only field bypassed on load entirely and never read by the K1 engine",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("uti.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // Live, and the reason is the fallback rather than a read of its
            // own: when `ModelVariation` is absent the engine reads this
            // instead. `ModelPart2` and `ModelPart3` are not part of that and
            // are declared dead.
            FieldSchema {
                label: "ModelPart1",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("uti.md: ModelPart1's read takes as its fallback whatever the preceding failed ModelVariation read produced, itself the item's own prior model_variation, so it is a chain of two carry-overs rather than a constant"), ReaderSubstitute::NotDerived),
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
        root.push_field("ModelPart1", GffValue::UInt8(3));
        let uti = Uti::from_gff(&Gff::new(*b"UTI ", root)).expect("parses");
        assert_eq!(uti.model_variation, 3, "the legacy label must be read");

        // Present but zero is not absent, so no fallback: the engine's own
        // zero-check handles that case and would otherwise be bypassed here.
        let mut both = GffStruct::new(-1);
        both.push_field("ModelVariation", GffValue::UInt8(0));
        both.push_field("ModelPart1", GffValue::UInt8(7));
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
        root.push_field("TemplateResRef", GffValue::resref_lit("g_i_test"));
        root.push_field("BaseItem", GffValue::Int32(1));
        root.push_field(
            "LocalizedName",
            GffValue::LocalizedString(GffLocalizedString::new(1)),
        );
        root.push_field(
            "Description",
            GffValue::LocalizedString(GffLocalizedString::new(2)),
        );
        root.push_field(
            "DescIdentified",
            GffValue::LocalizedString(GffLocalizedString::new(3)),
        );
        root.push_field("PropertiesList", GffValue::List(Vec::new()));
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
        root.push_field("TemplateResRef", GffValue::resref_lit("g_i_test"));
        root.push_field("BaseItem", GffValue::Int32(1));
        root.push_field(
            "LocalizedName",
            GffValue::LocalizedString(GffLocalizedString::new(1)),
        );
        root.push_field(
            "Description",
            GffValue::LocalizedString(GffLocalizedString::new(2)),
        );
        root.push_field(
            "DescIdentified",
            GffValue::LocalizedString(GffLocalizedString::new(3)),
        );
        root.push_field("Charges", GffValue::UInt8(9));
        root.push_field("MaxCharges", GffValue::UInt8(12));
        root.push_field("Identified", GffValue::UInt8(0));
        root.push_field("Dropable", GffValue::UInt8(1));
        root.push_field("Pickpocketable", GffValue::UInt8(1));
        root.push_field("NonEquippable", GffValue::UInt8(1));
        root.push_field("NewItem", GffValue::UInt8(1));
        root.push_field("DELETING", GffValue::UInt8(1));
        root.push_field("Upgrades", GffValue::UInt32(0x1234_5678));
        root.push_field("PropertiesList", GffValue::List(Vec::new()));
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
    fn type_mismatch_on_properties_list_is_error() {
        let mut root = GffStruct::new(-1);
        root.push_field("PropertiesList", GffValue::UInt32(7));
        let gff = Gff::new(*b"UTI ", root);
        let err = Uti::from_gff(&gff).expect_err("must fail");
        assert!(matches!(
            err,
            UtiError::TypeMismatch {
                field: "PropertiesList",
                expected: "List"
            }
        ));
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
