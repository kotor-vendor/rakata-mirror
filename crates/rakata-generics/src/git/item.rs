//! Item placements in a GIT.

use rakata_core::ResRef;
use rakata_formats::{
    gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffType, ReaderSubstitute,
    },
    GffLocalizedString, GffStruct, GffValue, GffView,
};

use super::object_id_or_invalid;
use crate::shared::ObjectId;
use rakata_formats::gff::{
    get_bool, get_f32, get_i32, get_locstring, get_resref, get_string, get_u16, get_u32, get_u8,
    upsert_field,
};
use rakata_formats::gff_label;

/// One entry of a placed item's `PropertiesList`.
///
/// A copy of `Uti`'s element while the two vocabularies coexist. All ten
/// labels are recorded identically on both sides -- type, required,
/// constraint, omission, liveness, absent-value and substitute -- so the two
/// collapse back into one type when GIT moves.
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

/// An item instance placed in the area (struct type 0).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitItem {
    /// Template resref (`TemplateResRef`).
    pub template_resref: ResRef,
    /// X position (`XPosition`).
    pub x_position: f32,
    /// Y position (`YPosition`).
    pub y_position: f32,
    /// Z position (`ZPosition`).
    pub z_position: f32,
    /// X orientation (`XOrientation`).
    pub x_orientation: f32,
    /// Y orientation (`YOrientation`).
    pub y_orientation: f32,
    /// Z orientation (`ZOrientation`).
    pub z_orientation: f32,
    /// Runtime object ID (`ObjectId`). Save-game only.
    pub object_id: ObjectId,
}

impl GitItem {
    pub(crate) fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            template_resref: get_resref(s, "TemplateResRef").unwrap_or_default(),
            x_position: get_f32(s, "XPosition").unwrap_or(0.0),
            y_position: get_f32(s, "YPosition").unwrap_or(0.0),
            z_position: get_f32(s, "ZPosition").unwrap_or(0.0),
            x_orientation: get_f32(s, "XOrientation").unwrap_or(0.0),
            y_orientation: get_f32(s, "YOrientation").unwrap_or(0.0),
            z_orientation: get_f32(s, "ZOrientation").unwrap_or(0.0),
            object_id: object_id_or_invalid(s),
        }
    }

    pub(crate) fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        upsert_field(
            &mut s,
            gff_label!("TemplateResRef"),
            GffValue::ResRef(self.template_resref),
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
        upsert_field(
            &mut s,
            gff_label!("ObjectId"),
            GffValue::UInt32(self.object_id.get()),
        );
        s
    }
}

/// GIT `List` (item) entry child schema (struct type 0).
pub(crate) static ITEM_LIST_CHILDREN: &[FieldSchema] = &[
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
        label: "DELETING",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member")),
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
        label: "Dropable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("uti.md: the constructor flips both bits on, and the read is a hardcoded-literal-0 read with no presence check, so it overwrites that constructed true back to false on every load, present or absent")),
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
        label: "MaxCharges",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("uti.md: MaxCharges has no default of its own; when missing the engine reuses whatever Charges just resolved to, including the constant 50 fallback if Charges was absent"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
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
        label: "NewItem",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "NonEquippable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Pickpocketable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("uti.md: the constructor flips both bits on, and the read is a hardcoded-literal-0 read with no presence check, so it overwrites that constructed true back to false on every load, present or absent")),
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
    FieldSchema {
        label: "PropertiesList",
        expected_type: GffType::List,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("uti.md: a container item with the list absent loads with an empty inner inventory, and a non-container never has the list looked for at all"), ReaderSubstitute::NotDerived),
        children: Some(UtiProperty::DECLARED_SCHEMA),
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
        label: "Upgrades",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt32(0), DocCitation::new("uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

// =========================================================================
// The saved form
// =========================================================================

// Items as stored inside a save game.
//
// A saved creature's `ItemList` and `Equip_ItemList` store the whole item
// inline, properties included, where a `.utc` would store an `InventoryRes` or
// `EquippedRes` resref and let the loader fetch the `.uti`. That is the same
// `UseTemplates = 0` rule the containing `GIT` follows, one level further down;
// see `docs/src/formats/save/index.md`.
//
// ## Saved items live in more than one list
//
// The same struct shape turns up in a creature's `ItemList` and
// `Equip_ItemList`, in a placeable's and a store's `ItemList`, and in the
// area's own loose-item `List`. Which optional fields appear depends on the
// list, not on the item:
//
// - `BodyVariation` and `TextureVar` appear on equipped creature items, and
//   on some placeable and store items. No carried creature item in the
//   fixture saves has them.
// - `Infinite` appears on every store item and on nothing else.
//
// All three are modelled as [`Option`] so an item read out of one list
// writes back into the same shape rather than gaining fields the engine
// would not have put there.
//
// ## What a blueprint has that a snapshot does not
//
// The authoring metadata a `.uti` carries is absent here, which costs nothing
// because the engine bypasses it there too -- see the legacy-artifacts row on
// `docs/src/formats/gff/uti.md`. Going the other way, a snapshot adds
// `ObjectId` and a full position and orientation, because a saved item exists
// somewhere in the world rather than in a template library.

/// One item as stored in a save.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SavedItem {
    /// Object tag (`Tag`).
    pub tag: String,
    /// Runtime object id (`ObjectId`).
    pub object_id: ObjectId,
    /// Base item row (`BaseItem`).
    pub base_item: i32,
    /// Localized name (`LocalizedName`).
    pub localized_name: GffLocalizedString,
    /// Unidentified description (`Description`).
    pub description: GffLocalizedString,
    /// Identified description (`DescIdentified`).
    pub description_identified: GffLocalizedString,

    /// Stack size (`StackSize`).
    pub stack_size: u16,
    /// Remaining charges (`Charges`).
    pub charges: u8,
    /// Maximum charges (`MaxCharges`).
    pub max_charges: u8,
    /// Base cost (`Cost`).
    pub cost: u32,
    /// Additional cost (`AddCost`).
    pub add_cost: u32,
    /// Upgrade bitfield (`Upgrades`).
    pub upgrades: u32,
    /// Model variation (`ModelVariation`).
    pub model_variation: u8,

    /// Identified flag (`Identified`).
    pub identified: bool,
    /// Droppable flag (`Dropable`).
    pub droppable: bool,
    /// Plot-item flag (`Plot`).
    pub plot: bool,
    /// Stolen flag (`Stolen`).
    pub stolen: bool,
    /// Pickpocketable flag (`Pickpocketable`).
    pub pickpocketable: bool,
    /// Non-equippable flag (`NonEquippable`).
    pub non_equippable: bool,
    /// Newly-acquired flag (`NewItem`).
    pub new_item: bool,
    /// Pending-deletion flag (`DELETING`).
    pub deleting: bool,

    /// Body variation (`BodyVariation`). Not written for every list.
    pub body_variation: Option<u8>,
    /// Texture variation (`TextureVar`). Not written for every list.
    pub texture_var: Option<u8>,
    /// Restocks without limit (`Infinite`). Store inventories only.
    pub infinite: Option<bool>,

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

    /// Item properties (`PropertiesList`). The element shape matches a
    /// blueprint's field for field, so this reuses [`UtiProperty`] and its
    /// conversions rather than re-deriving the same reads.
    pub properties: Vec<UtiProperty>,
}

impl SavedItem {
    /// Creates an empty saved item.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads one `ItemList` or `Equip_ItemList` element.
    pub fn from_struct(structure: &GffStruct) -> Self {
        Self {
            tag: get_string(structure, "Tag").unwrap_or_default(),
            object_id: object_id_or_invalid(structure),
            base_item: get_i32(structure, "BaseItem").unwrap_or(30),
            localized_name: get_locstring(structure, "LocalizedName")
                .cloned()
                .unwrap_or_default(),
            description: get_locstring(structure, "Description")
                .cloned()
                .unwrap_or_default(),
            description_identified: get_locstring(structure, "DescIdentified")
                .cloned()
                .unwrap_or_default(),

            stack_size: get_u16(structure, "StackSize").unwrap_or(1),
            charges: get_u8(structure, "Charges").unwrap_or(50),
            max_charges: get_u8(structure, "MaxCharges").unwrap_or(0),
            cost: get_u32(structure, "Cost").unwrap_or(0),
            add_cost: get_u32(structure, "AddCost").unwrap_or(0),
            upgrades: get_u32(structure, "Upgrades").unwrap_or(0),
            model_variation: get_u8(structure, "ModelVariation").unwrap_or(0),

            identified: get_bool(structure, "Identified").unwrap_or(true),
            droppable: get_bool(structure, "Dropable").unwrap_or(false),
            plot: get_bool(structure, "Plot").unwrap_or(false),
            stolen: get_bool(structure, "Stolen").unwrap_or(false),
            pickpocketable: get_bool(structure, "Pickpocketable").unwrap_or(false),
            non_equippable: get_bool(structure, "NonEquippable").unwrap_or(false),
            new_item: get_bool(structure, "NewItem").unwrap_or(false),
            deleting: get_bool(structure, "DELETING").unwrap_or(false),

            // Absent rather than zero: the engine writes these only in the
            // lists that use them, and filling them in would add fields it
            // never put there.
            body_variation: get_u8(structure, "BodyVariation"),
            texture_var: get_u8(structure, "TextureVar"),
            infinite: get_bool(structure, "Infinite"),

            x_position: get_f32(structure, "XPosition").unwrap_or(0.0),
            y_position: get_f32(structure, "YPosition").unwrap_or(0.0),
            z_position: get_f32(structure, "ZPosition").unwrap_or(0.0),
            x_orientation: get_f32(structure, "XOrientation").unwrap_or(0.0),
            y_orientation: get_f32(structure, "YOrientation").unwrap_or(0.0),
            z_orientation: get_f32(structure, "ZOrientation").unwrap_or(0.0),

            properties: match structure.field("PropertiesList") {
                Some(GffValue::List(entries)) => entries
                    .iter()
                    .map(UtiProperty::read_declared_fields)
                    .collect::<Vec<_>>(),
                _ => Vec::new(),
            },
        }
    }

    /// Writes this item back into a list element.
    pub fn to_struct(&self, index: usize) -> GffStruct {
        let mut s = GffStruct::new(i32::try_from(index).expect("item index fits i32"));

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
            gff_label!("BaseItem"),
            GffValue::Int32(self.base_item),
        );
        upsert_field(
            &mut s,
            gff_label!("LocalizedName"),
            GffValue::LocalizedString(self.localized_name.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("Description"),
            GffValue::LocalizedString(self.description.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("DescIdentified"),
            GffValue::LocalizedString(self.description_identified.clone()),
        );

        upsert_field(
            &mut s,
            gff_label!("StackSize"),
            GffValue::UInt16(self.stack_size),
        );
        upsert_field(&mut s, gff_label!("Charges"), GffValue::UInt8(self.charges));
        upsert_field(
            &mut s,
            gff_label!("MaxCharges"),
            GffValue::UInt8(self.max_charges),
        );
        upsert_field(&mut s, gff_label!("Cost"), GffValue::UInt32(self.cost));
        upsert_field(
            &mut s,
            gff_label!("AddCost"),
            GffValue::UInt32(self.add_cost),
        );
        upsert_field(
            &mut s,
            gff_label!("Upgrades"),
            GffValue::UInt32(self.upgrades),
        );
        upsert_field(
            &mut s,
            gff_label!("ModelVariation"),
            GffValue::UInt8(self.model_variation),
        );

        upsert_field(
            &mut s,
            gff_label!("Identified"),
            GffValue::UInt8(self.identified.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("Dropable"),
            GffValue::UInt8(self.droppable.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("Plot"),
            GffValue::UInt8(self.plot.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("Stolen"),
            GffValue::UInt8(self.stolen.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("Pickpocketable"),
            GffValue::UInt8(self.pickpocketable.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("NonEquippable"),
            GffValue::UInt8(self.non_equippable.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("NewItem"),
            GffValue::UInt8(self.new_item.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("DELETING"),
            GffValue::UInt8(self.deleting.into()),
        );

        if let Some(value) = self.body_variation {
            upsert_field(&mut s, gff_label!("BodyVariation"), GffValue::UInt8(value));
        }
        if let Some(value) = self.texture_var {
            upsert_field(&mut s, gff_label!("TextureVar"), GffValue::UInt8(value));
        }
        if let Some(value) = self.infinite {
            upsert_field(
                &mut s,
                gff_label!("Infinite"),
                GffValue::UInt8(value.into()),
            );
        }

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

        upsert_field(
            &mut s,
            gff_label!("PropertiesList"),
            GffValue::List(
                self.properties
                    .iter()
                    .map(|property| {
                        // The holder owns the element id now, so the child no
                        // longer builds its own struct.
                        let mut element = GffStruct::new(0);
                        property.write_declared_fields(&mut element);
                        element
                    })
                    .collect(),
            ),
        );

        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> SavedItem {
        SavedItem {
            tag: "g_w_blstrpstl001".to_string(),
            object_id: ObjectId::new(0x8000_0042),
            base_item: 4,
            stack_size: 1,
            charges: 3,
            cost: 250,
            identified: true,
            droppable: true,
            x_position: 12.5,
            properties: vec![UtiProperty {
                cost_table: 2,
                cost_value: 7,
                property_name: 45,
                subtype: 3,
                chance_appear: 100,
                useable: Some(true),
                uses_per_day: Some(5),
                ..UtiProperty::default()
            }],
            ..SavedItem::default()
        }
    }

    #[test]
    fn round_trips_through_a_list_element() {
        let item = sample();

        let parsed = SavedItem::from_struct(&item.to_struct(0));

        assert_eq!(parsed, item);
    }

    #[test]
    fn an_item_does_not_gain_list_specific_fields() {
        // A carried creature item has none of the three; writing zeros back
        // would add fields the engine never wrote there.
        let item = sample();
        assert_eq!(item.body_variation, None);

        let written = item.to_struct(0);

        assert!(written.field("BodyVariation").is_none());
        assert!(written.field("TextureVar").is_none());
        assert!(written.field("Infinite").is_none());
    }

    #[test]
    fn a_store_item_keeps_its_infinite_flag() {
        let item = SavedItem {
            infinite: Some(true),
            ..sample()
        };

        let parsed = SavedItem::from_struct(&item.to_struct(0));

        assert_eq!(parsed.infinite, Some(true));
    }

    #[test]
    fn an_equipped_item_keeps_its_equip_only_fields() {
        let item = SavedItem {
            body_variation: Some(2),
            texture_var: Some(1),
            ..sample()
        };

        let parsed = SavedItem::from_struct(&item.to_struct(0));

        assert_eq!(parsed.body_variation, Some(2));
        assert_eq!(parsed.texture_var, Some(1));
    }

    #[test]
    fn optional_property_fields_stay_absent_when_unset() {
        let item = SavedItem {
            properties: vec![UtiProperty::default()],
            ..SavedItem::default()
        };

        let written = item.to_struct(0);
        let GffValue::List(entries) = written.field("PropertiesList").expect("written") else {
            panic!("PropertiesList should be a list");
        };

        assert!(entries[0].field("Useable").is_none());
        assert!(entries[0].field("UsesPerDay").is_none());
        assert!(entries[0].field("UpgradeType").is_none());
    }
}
