//! Creature placements in a GIT.

use rakata_core::ResRef;
use rakata_formats::{
    gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffType, ReaderSubstitute,
    },
    GffLocalizedString, GffStruct, GffValue,
};

use super::item::SavedItem;
use super::object_id_or_invalid;
use crate::shared::{ObjectId, PORTRAIT_ID_USE_RESREF};
use crate::utc::UtcSkills;
use rakata_formats::gff::{
    get_f32, get_i16, get_i32, get_i8, get_locstring, get_resref, get_string, get_u16, get_u32,
    get_u8, upsert_field,
};
use rakata_formats::gff_label;

/// A creature instance placed in the area (struct type 4).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitCreature {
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
}

// `ObjectId` is modelled on `SavedCreature` below and deliberately not here,
// which reads as an oversight now that the two forms share a file.
//
// The static creature path never reads the label. The constructor takes the
// placeholder as a bare literal with no lookup against `ObjectId` anywhere in
// that branch, which is the same never-looked-up status as `.utc`'s `Tail`
// and `Wings` rather than a read with a default behind it.
//
// This is creature-specific. Every other object type reads the label once
// before the static-versus-saved branch, so their static forms are genuinely
// read-with-default and keep the field.
//
// The label stays declared in the schema, so a static creature carrying one
// is legitimate content rather than an unrecognized field. Saying it is dead
// *here* and live on the saved form is not something `FieldLife` can express,
// since it is one path with two lives, and that gap is recorded with the
// wider schema question rather than worked around.
impl GitCreature {
    pub(crate) fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            template_resref: get_resref(s, "TemplateResRef").unwrap_or_default(),
            x_position: get_f32(s, "XPosition").unwrap_or(0.0),
            y_position: get_f32(s, "YPosition").unwrap_or(0.0),
            z_position: get_f32(s, "ZPosition").unwrap_or(0.0),
            x_orientation: get_f32(s, "XOrientation").unwrap_or(0.0),
            y_orientation: get_f32(s, "YOrientation").unwrap_or(0.0),
            z_orientation: get_f32(s, "ZOrientation").unwrap_or(0.0),
        }
    }

    pub(crate) fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(4);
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
        s
    }
}

/// GIT `Creature List` entry child schema (struct type 4).
/// A known power inside a saved creature's `KnownList0`.
pub(crate) static SAVED_KNOWN_POWER_CHILDREN: &[FieldSchema] = &[FieldSchema {
    label: "Spell",
    expected_type: GffType::UInt16,
    life: FieldLife::Unexamined,
    required: false,
    absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
    children: None,
    constraint: None,
    omit_at_default: None,
}];

/// A per-class uses-per-day entry inside `SpellsPerDayList`.
pub(crate) static SAVED_SPELLS_PER_DAY_CHILDREN: &[FieldSchema] = &[FieldSchema {
    label: "NumSpellsLeft",
    expected_type: GffType::UInt8,
    life: FieldLife::Unexamined,
    required: false,
    absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
    children: None,
    constraint: None,
    omit_at_default: None,
}];

/// One class slot on a saved creature.
pub(crate) static SAVED_CLASS_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Class",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ClassLevel",
        expected_type: GffType::Int16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "KnownList0",
        expected_type: GffType::List,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new(
                "utc.md: an absent or empty KnownList0 simply leaves that class with zero known \
powers, no abort",
            ),
            ReaderSubstitute::NotDerived,
        ),
        children: Some(SAVED_KNOWN_POWER_CHILDREN),
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "SpellsPerDayList",
        expected_type: GffType::List,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new(
                "utc.md: a Jedi-only SpellsPerDayList/NumSpellsLeft block; an absent list is a \
soft no-op",
            ),
            ReaderSubstitute::NotDerived,
        ),
        children: Some(SAVED_SPELLS_PER_DAY_CHILDREN),
        constraint: None,
        omit_at_default: None,
    },
];

/// One positional skill rank. The list carries eight, matching `skills.2da`.
pub(crate) static SAVED_SKILL_CHILDREN: &[FieldSchema] = &[FieldSchema {
    label: "Rank",
    expected_type: GffType::UInt8,
    life: FieldLife::Unexamined,
    required: false,
    absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
    children: None,
    constraint: None,
    omit_at_default: None,
}];

/// One feat id on a saved creature.
pub(crate) static SAVED_FEAT_CHILDREN: &[FieldSchema] = &[FieldSchema {
    label: "Feat",
    expected_type: GffType::UInt16,
    life: FieldLife::Unexamined,
    required: false,
    absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
    children: None,
    constraint: None,
    omit_at_default: None,
}];

pub(crate) static CREATURE_LIST_CHILDREN: &[FieldSchema] = &[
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
        label: "AIState",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Age",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "AmbientAnimState",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Animation",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Appearance_Head",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Appearance_Type",
        expected_type: GffType::UInt16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "AreaId",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ArmorClass",
        expected_type: GffType::Int16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "BodyBag",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Cha",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ChallengeRating",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ClassList",
        expected_type: GffType::List,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: Some(SAVED_CLASS_CHILDREN),
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Color_Hair",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Color_Skin",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Color_Tattoo1",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Color_Tattoo2",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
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
        label: "Con",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Conversation",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CreatnScrptFird",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CreatureSize",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CurrentForce",
        expected_type: GffType::Int16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CurrentHitPoints",
        expected_type: GffType::Int16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "DeadSelectable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Deity",
        expected_type: GffType::String,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Description",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "DetectMode",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Dex",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Disarmable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "DuplicatingHead",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Equip_ItemList",
        expected_type: GffType::List,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: Some(crate::git::item::ITEM_LIST_CHILDREN),
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Experience",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "FactionID",
        expected_type: GffType::UInt16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "FeatList",
        expected_type: GffType::List,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("utc.md: a genuinely absent FeatList and a present-but-empty one hit the exact \
same skip and are behaviourally identical, both leaving the object's existing feats untouched"), ReaderSubstitute::NotDerived),
        children: Some(SAVED_FEAT_CHILDREN),
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "FirstName",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ForcePoints",
        expected_type: GffType::Int16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "FortSaveThrow",
        expected_type: GffType::Int8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Gender",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Gold",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "GoodEvil",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "HitPoints",
        expected_type: GffType::Int16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Int",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Interruptable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "IsDestroyable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "IsPC",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "IsRaiseable",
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
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: Some(crate::git::item::ITEM_LIST_CHILDREN),
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "JoiningXP",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "LastName",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Listening",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "MClassLevUpIn",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "MaxForcePoints",
        expected_type: GffType::Int16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "MaxHitPoints",
        expected_type: GffType::Int16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Min1HP",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "MovementRate",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "NaturalAC",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "NotReorienting",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "PM_IsDisguised",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "PartyInteract",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Phenotype",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Plot",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "PortraitId",
        expected_type: GffType::UInt16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt16(PORTRAIT_ID_USE_RESREF),
            DocCitation::new("utc.md: PortraitId uses a literal sentinel default of 0xFFFF, not a carry-over"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "PregameCurrent",
        expected_type: GffType::Int16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Race",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "RefSaveThrow",
        expected_type: GffType::Int8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ScriptAttacked",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ScriptDamaged",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ScriptDeath",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ScriptDialogue",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ScriptDisturbed",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ScriptEndDialogu",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ScriptEndRound",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ScriptHeartbeat",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ScriptOnBlocked",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ScriptOnNotice",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ScriptRested",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ScriptSpawn",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ScriptSpellAt",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ScriptUserDefine",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "SkillList",
        expected_type: GffType::List,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: Some(SAVED_SKILL_CHILDREN),
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "SkillPoints",
        expected_type: GffType::UInt16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "SoundSetFile",
        expected_type: GffType::UInt16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "StartingPackage",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "StealthMode",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Str",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Subrace",
        expected_type: GffType::String,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "SubraceIndex",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Tail",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "UseBackupHead",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "WillSaveThrow",
        expected_type: GffType::Int8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Wings",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Wis",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "fortbonus",
        expected_type: GffType::Int16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "refbonus",
        expected_type: GffType::Int16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "willbonus",
        expected_type: GffType::Int16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

// =========================================================================
// The saved form
// =========================================================================

// Saved creature snapshots from a save game's module `GIT`.
//
// A module `GIT` inside a save sets `UseTemplates = 0`, so each creature
// element is a full snapshot rather than a placement pointing at a `.utc`.
// See `docs/src/formats/save/index.md` for what that changes.
//
// ## Why this is not built on [`Utc`](crate::utc::Utc)
//
// The two serializations overlap heavily but neither contains the other, and
// the fields they do not share are not a tidy category. A handful are genuine
// authoring metadata that a runtime snapshot has no use for
// (`TemplateResRef`, `PaletteID`, `Comment`). The rest are ordinary character
// data that the save writer either drops or stores differently: a blueprint
// carries both `Portrait` and `PortraitId` while a snapshot carries only
// `PortraitId`; a blueprint's `SaveWill` / `SaveFortitude` are the documented
// dead fields while a snapshot carries computed `WillSaveThrow` /
// `FortSaveThrow` totals plus round-tripping `willbonus` / `fortbonus`
// inputs; `WalkRate` becomes `MovementRate`.
//
// Sharing a "creature core" between the two would therefore draw a line
// through the middle of character data based on which representation the save
// writer happened to pick, which describes no real concept. So the overlapping
// fields are spelled out here as well as in [`Utc`](crate::utc::Utc). The cost
// is duplication; the benefit is that each type writes exactly the field set
// it enumerates, with no hand-maintained list of exceptions.
//
// If you go looking to quantify that overlap, note that "a root-level field of
// [`Utc`](crate::utc::Utc)" is not a well-defined set. Its list helpers handle
// both the list's own label and the labels of the elements inside it, so
// whether `Spell`, `Feat` or `Rank` counts as root or nested depends entirely
// on how you slice the source. Counts derived that way do not reconcile and
// are not worth deriving. The field *names* on either side are exact; the
// arithmetic over them is not, and nothing here depends on it.
//
// ## What is not modelled yet
//
// Progression and inventory are covered: `ClassList`, `FeatList`,
// `SkillList`, `ItemList` and `Equip_ItemList` all read and write.
//
// `ActionList`, `EffectList`, `ExpressionList`, `PerceptionList`, `VarTable`
// and the `CombatInfo` / `CombatRoundData` / `SWVarTable` structs are live
// runtime state whose layouts are only partly audited.
//
// Neither group is read or written here. That follows the projection rule: a
// typed view models what it enumerates and drops the rest, and byte-exact
// preservation stays with the raw [`Gff`](rakata_formats::Gff) tree.

/// A creature as stored inside a save game's module `GIT`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SavedCreature {
    // --- Identity ---
    /// Object tag (`Tag`).
    pub tag: String,
    /// Localized first name (`FirstName`).
    pub first_name: GffLocalizedString,
    /// Localized last name (`LastName`).
    pub last_name: GffLocalizedString,
    /// Localized description (`Description`).
    pub description: GffLocalizedString,
    /// Runtime object id (`ObjectId`).
    pub object_id: ObjectId,
    /// Runtime area id the creature belongs to (`AreaId`).
    pub area_id: u32,
    /// Dialogue this creature opens (`Conversation`). Not a script hook.
    pub conversation: ResRef,

    // --- Placement ---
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

    // --- Appearance ---
    /// Appearance row (`Appearance_Type`).
    pub appearance_type: u16,
    /// Head appearance (`Appearance_Head`).
    pub appearance_head: u8,
    /// Portrait row (`PortraitId`). A snapshot carries only the id; a
    /// blueprint additionally carries a `Portrait` resref.
    pub portrait_id: u16,
    /// Body-model phenotype (`Phenotype`).
    pub phenotype: i32,
    /// Skin colour index (`Color_Skin`).
    pub color_skin: u8,
    /// Hair colour index (`Color_Hair`).
    pub color_hair: u8,
    /// First tattoo colour index (`Color_Tattoo1`).
    pub color_tattoo1: u8,
    /// Second tattoo colour index (`Color_Tattoo2`).
    pub color_tattoo2: u8,
    /// Head-duplication flag (`DuplicatingHead`).
    pub duplicating_head: u8,
    /// Backup-head flag (`UseBackupHead`).
    pub use_backup_head: u8,
    /// Party-member disguise flag (`PM_IsDisguised`).
    pub is_disguised: u8,
    /// Corpse body-bag appearance (`BodyBag`).
    pub body_bag: u8,

    // --- Abilities ---
    /// Strength (`Str`).
    pub strength: u8,
    /// Dexterity (`Dex`).
    pub dexterity: u8,
    /// Constitution (`Con`).
    pub constitution: u8,
    /// Intelligence (`Int`).
    pub intelligence: u8,
    /// Wisdom (`Wis`).
    pub wisdom: u8,
    /// Charisma (`Cha`).
    pub charisma: u8,

    // --- Vitals ---
    /// Live hit points (`CurrentHitPoints`).
    pub current_hit_points: i16,
    /// Base hit points carried from the template (`HitPoints`).
    pub hit_points: i16,
    /// Computed maximum hit points (`MaxHitPoints`). Rebuilt on load from
    /// class levels and the Constitution modifier, so an edit here does
    /// nothing.
    pub max_hit_points: i16,
    /// Current-HP mirror (`PregameCurrent`). Written on every save and read
    /// by nothing.
    pub pregame_current: i16,
    /// Live Force points (`ForcePoints`).
    pub force_points: i16,
    /// Current Force pool (`CurrentForce`).
    pub current_force: i16,
    /// Computed maximum Force points (`MaxForcePoints`).
    pub max_force_points: i16,

    // --- Computed combat totals ---
    /// Computed armour class (`ArmorClass`). Rebuilt on load from armour
    /// tables, natural AC, the Dexterity modifier, feats and active effects.
    pub armor_class: i16,
    /// Computed Reflex save total (`RefSaveThrow`). Rebuilt on load.
    pub ref_save_throw: i8,
    /// Computed Will save total (`WillSaveThrow`). Rebuilt on load.
    pub will_save_throw: i8,
    /// Computed Fortitude save total (`FortSaveThrow`). Rebuilt on load.
    pub fort_save_throw: i8,
    /// Permanent Reflex bonus (`refbonus`). Unlike the total above, this is
    /// an input the engine reads back.
    pub ref_bonus: i16,
    /// Permanent Will bonus (`willbonus`). Read back on load.
    pub will_bonus: i16,
    /// Permanent Fortitude bonus (`fortbonus`). Read back on load.
    pub fort_bonus: i16,
    /// Natural armour class (`NaturalAC`).
    pub natural_ac: u8,

    // --- Progression ---
    /// Accumulated experience (`Experience`).
    pub experience: u32,
    /// Carried gold (`Gold`). Skipped on load for creatures currently in the
    /// party, whose wealth lives in the shared party pool instead.
    pub gold: u32,
    /// Unspent skill points (`SkillPoints`).
    pub skill_points: u16,
    /// Multiclass level-up bookkeeping (`MClassLevUpIn`). Written on every
    /// save and read by nothing.
    pub multiclass_level_up_in: u8,
    /// Joining experience (`JoiningXP`). Read only by the fresh-spawn path,
    /// so it resets to zero when a save is continued.
    pub joining_xp: i32,
    /// Starting package row (`StartingPackage`).
    pub starting_package: u8,
    /// Challenge rating (`ChallengeRating`).
    pub challenge_rating: f32,
    /// Age (`Age`).
    pub age: i32,

    // --- Identity tables ---
    /// Race row (`Race`).
    pub race: u8,
    /// Subrace name (`Subrace`).
    pub subrace: String,
    /// Subrace row (`SubraceIndex`).
    pub subrace_index: u8,
    /// Deity name (`Deity`).
    pub deity: String,
    /// Gender row (`Gender`).
    pub gender: u8,
    /// Alignment on the light/dark axis (`GoodEvil`). The engine clamps this
    /// to a maximum of 100.
    pub good_evil: u8,
    /// Faction id indexing the session faction table (`FactionID`).
    pub faction_id: u16,
    /// Sound-set row (`SoundSetFile`).
    pub sound_set_file: u16,

    // --- Runtime behaviour ---
    /// AI state (`AIState`).
    pub ai_state: i32,
    /// Orientation-lock flag (`NotReorienting`).
    pub not_reorienting: u8,
    /// Detect mode (`DetectMode`). The loader reads the byte only to step
    /// past it and resets every restored creature to mode 1.
    pub detect_mode: u8,
    /// Stealth mode (`StealthMode`).
    pub stealth_mode: u8,
    /// Player-commandable flag (`Commandable`).
    pub commandable: u8,
    /// Listening flag (`Listening`).
    pub listening: u8,
    /// Party-interaction flag (`PartyInteract`).
    pub party_interact: u8,
    /// Plot-protection flag (`Plot`).
    pub plot: u8,
    /// Minimum-one-hit-point flag (`Min1HP`).
    pub min1_hp: u8,
    /// Interruptable flag (`Interruptable`).
    pub interruptable: u8,
    /// Disarmable flag (`Disarmable`).
    pub disarmable: u8,
    /// Destroyable flag (`IsDestroyable`).
    pub is_destroyable: u8,
    /// Raiseable flag (`IsRaiseable`).
    pub is_raiseable: u8,
    /// Corpse-selectable flag (`DeadSelectable`).
    pub dead_selectable: u8,
    /// Player-character flag (`IsPC`).
    pub is_pc: u8,
    /// Spawn-script-fired flag (`CreatnScrptFird`).
    pub creation_script_fired: u8,
    /// Ambient animation state (`AmbientAnimState`).
    pub ambient_anim_state: u8,
    /// Current animation (`Animation`).
    pub animation: i32,
    /// Creature size row (`CreatureSize`).
    pub creature_size: i32,
    /// Movement rate row (`MovementRate`). A blueprint spells this `WalkRate`.
    pub movement_rate: u8,

    // --- Progression lists ---
    /// Class levels and known powers (`ClassList`).
    pub classes: Vec<SavedClass>,
    /// Feat ids (`FeatList`).
    pub feats: Vec<u16>,
    /// Skill ranks (`SkillList`), positional as the engine stores them.
    pub skills: UtcSkills,
    /// Carried inventory (`ItemList`).
    pub inventory: Vec<SavedItem>,
    /// Equipped items (`Equip_ItemList`).
    pub equipment: Vec<SavedItem>,

    // --- Legacy ---
    /// Tail appearance (`Tail`). Hardcoded to zero on read; written anyway.
    pub tail: u8,
    /// Wing appearance (`Wings`). Hardcoded to zero on read; written anyway.
    pub wings: u8,

    // --- Scripts ---
    /// On-attacked script (`ScriptAttacked`).
    pub on_attacked: ResRef,
    /// On-damaged script (`ScriptDamaged`).
    pub on_damaged: ResRef,
    /// On-death script (`ScriptDeath`).
    pub on_death: ResRef,
    /// On-dialogue script (`ScriptDialogue`).
    pub on_dialog: ResRef,
    /// On-disturbed script (`ScriptDisturbed`).
    pub on_disturbed: ResRef,
    /// On-end-dialog script (`ScriptEndDialogu`).
    pub on_end_dialog: ResRef,
    /// On-end-round script (`ScriptEndRound`).
    pub on_end_round: ResRef,
    /// On-heartbeat script (`ScriptHeartbeat`).
    pub on_heartbeat: ResRef,
    /// On-blocked script (`ScriptOnBlocked`).
    pub on_blocked: ResRef,
    /// On-notice script (`ScriptOnNotice`).
    pub on_notice: ResRef,
    /// On-rested script (`ScriptRested`).
    pub on_rested: ResRef,
    /// On-spawn script (`ScriptSpawn`).
    pub on_spawn: ResRef,
    /// On-spell-at script (`ScriptSpellAt`).
    pub on_spell: ResRef,
    /// On-user-defined script (`ScriptUserDefine`).
    pub on_user_defined: ResRef,
}

impl SavedCreature {
    /// Creates an empty snapshot.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads a snapshot from one `Creature List` element.
    ///
    /// Every field is optional: a `UseTemplates = 0` element that omits one
    /// resolves to the engine's hardcoded default, which is what the
    /// per-field fallbacks here reproduce.
    pub fn from_struct(structure: &GffStruct) -> Self {
        Self {
            tag: get_string(structure, "Tag").unwrap_or_default(),
            first_name: get_locstring(structure, "FirstName")
                .cloned()
                .unwrap_or_default(),
            last_name: get_locstring(structure, "LastName")
                .cloned()
                .unwrap_or_default(),
            description: get_locstring(structure, "Description")
                .cloned()
                .unwrap_or_default(),
            object_id: object_id_or_invalid(structure),
            area_id: get_u32(structure, "AreaId").unwrap_or(0),
            conversation: get_resref(structure, "Conversation").unwrap_or_default(),

            x_position: get_f32(structure, "XPosition").unwrap_or(0.0),
            y_position: get_f32(structure, "YPosition").unwrap_or(0.0),
            z_position: get_f32(structure, "ZPosition").unwrap_or(0.0),
            x_orientation: get_f32(structure, "XOrientation").unwrap_or(0.0),
            y_orientation: get_f32(structure, "YOrientation").unwrap_or(0.0),
            z_orientation: get_f32(structure, "ZOrientation").unwrap_or(0.0),

            appearance_type: get_u16(structure, "Appearance_Type").unwrap_or(0),
            appearance_head: get_u8(structure, "Appearance_Head").unwrap_or(0),
            portrait_id: get_u16(structure, "PortraitId").unwrap_or(PORTRAIT_ID_USE_RESREF),
            phenotype: get_i32(structure, "Phenotype").unwrap_or(0),
            color_skin: get_u8(structure, "Color_Skin").unwrap_or(0),
            color_hair: get_u8(structure, "Color_Hair").unwrap_or(0),
            color_tattoo1: get_u8(structure, "Color_Tattoo1").unwrap_or(0),
            color_tattoo2: get_u8(structure, "Color_Tattoo2").unwrap_or(0),
            duplicating_head: get_u8(structure, "DuplicatingHead").unwrap_or(0),
            use_backup_head: get_u8(structure, "UseBackupHead").unwrap_or(0),
            is_disguised: get_u8(structure, "PM_IsDisguised").unwrap_or(0),
            body_bag: get_u8(structure, "BodyBag").unwrap_or(0),

            strength: get_u8(structure, "Str").unwrap_or(0),
            dexterity: get_u8(structure, "Dex").unwrap_or(0),
            constitution: get_u8(structure, "Con").unwrap_or(0),
            intelligence: get_u8(structure, "Int").unwrap_or(0),
            wisdom: get_u8(structure, "Wis").unwrap_or(0),
            charisma: get_u8(structure, "Cha").unwrap_or(0),

            current_hit_points: get_i16(structure, "CurrentHitPoints").unwrap_or(0),
            hit_points: get_i16(structure, "HitPoints").unwrap_or(0),
            max_hit_points: get_i16(structure, "MaxHitPoints").unwrap_or(0),
            pregame_current: get_i16(structure, "PregameCurrent").unwrap_or(0),
            force_points: get_i16(structure, "ForcePoints").unwrap_or(0),
            current_force: get_i16(structure, "CurrentForce").unwrap_or(0),
            max_force_points: get_i16(structure, "MaxForcePoints").unwrap_or(0),

            armor_class: get_i16(structure, "ArmorClass").unwrap_or(0),
            ref_save_throw: get_i8(structure, "RefSaveThrow").unwrap_or(0),
            will_save_throw: get_i8(structure, "WillSaveThrow").unwrap_or(0),
            fort_save_throw: get_i8(structure, "FortSaveThrow").unwrap_or(0),
            ref_bonus: get_i16(structure, "refbonus").unwrap_or(0),
            will_bonus: get_i16(structure, "willbonus").unwrap_or(0),
            fort_bonus: get_i16(structure, "fortbonus").unwrap_or(0),
            natural_ac: get_u8(structure, "NaturalAC").unwrap_or(0),

            experience: get_u32(structure, "Experience").unwrap_or(0),
            gold: get_u32(structure, "Gold").unwrap_or(0),
            skill_points: get_u16(structure, "SkillPoints").unwrap_or(0),
            multiclass_level_up_in: get_u8(structure, "MClassLevUpIn").unwrap_or(0),
            joining_xp: get_i32(structure, "JoiningXP").unwrap_or(0),
            starting_package: get_u8(structure, "StartingPackage").unwrap_or(0),
            challenge_rating: get_f32(structure, "ChallengeRating").unwrap_or(0.0),
            age: get_i32(structure, "Age").unwrap_or(0),

            race: get_u8(structure, "Race").unwrap_or(0),
            subrace: get_string(structure, "Subrace").unwrap_or_default(),
            subrace_index: get_u8(structure, "SubraceIndex").unwrap_or(0),
            deity: get_string(structure, "Deity").unwrap_or_default(),
            gender: get_u8(structure, "Gender").unwrap_or(0),
            good_evil: get_u8(structure, "GoodEvil").unwrap_or(0),
            faction_id: get_u16(structure, "FactionID").unwrap_or(0),
            sound_set_file: get_u16(structure, "SoundSetFile").unwrap_or(0),

            ai_state: get_i32(structure, "AIState").unwrap_or(0),
            not_reorienting: get_u8(structure, "NotReorienting").unwrap_or(0),
            detect_mode: get_u8(structure, "DetectMode").unwrap_or(0),
            stealth_mode: get_u8(structure, "StealthMode").unwrap_or(0),
            commandable: get_u8(structure, "Commandable").unwrap_or(0),
            listening: get_u8(structure, "Listening").unwrap_or(0),
            party_interact: get_u8(structure, "PartyInteract").unwrap_or(0),
            plot: get_u8(structure, "Plot").unwrap_or(0),
            min1_hp: get_u8(structure, "Min1HP").unwrap_or(0),
            interruptable: get_u8(structure, "Interruptable").unwrap_or(0),
            disarmable: get_u8(structure, "Disarmable").unwrap_or(0),
            is_destroyable: get_u8(structure, "IsDestroyable").unwrap_or(0),
            is_raiseable: get_u8(structure, "IsRaiseable").unwrap_or(0),
            dead_selectable: get_u8(structure, "DeadSelectable").unwrap_or(0),
            is_pc: get_u8(structure, "IsPC").unwrap_or(0),
            creation_script_fired: get_u8(structure, "CreatnScrptFird").unwrap_or(0),
            ambient_anim_state: get_u8(structure, "AmbientAnimState").unwrap_or(0),
            animation: get_i32(structure, "Animation").unwrap_or(0),
            creature_size: get_i32(structure, "CreatureSize").unwrap_or(0),
            movement_rate: get_u8(structure, "MovementRate").unwrap_or(0),

            classes: read_list(structure, "ClassList", SavedClass::from_struct),
            feats: read_list(structure, "FeatList", |e| get_u16(e, "Feat").unwrap_or(0)),
            skills: read_skills(structure),
            inventory: read_list(structure, "ItemList", SavedItem::from_struct),
            equipment: read_list(structure, "Equip_ItemList", SavedItem::from_struct),

            tail: get_u8(structure, "Tail").unwrap_or(0),
            wings: get_u8(structure, "Wings").unwrap_or(0),

            on_attacked: get_resref(structure, "ScriptAttacked").unwrap_or_default(),
            on_damaged: get_resref(structure, "ScriptDamaged").unwrap_or_default(),
            on_death: get_resref(structure, "ScriptDeath").unwrap_or_default(),
            on_dialog: get_resref(structure, "ScriptDialogue").unwrap_or_default(),
            on_disturbed: get_resref(structure, "ScriptDisturbed").unwrap_or_default(),
            on_end_dialog: get_resref(structure, "ScriptEndDialogu").unwrap_or_default(),
            on_end_round: get_resref(structure, "ScriptEndRound").unwrap_or_default(),
            on_heartbeat: get_resref(structure, "ScriptHeartbeat").unwrap_or_default(),
            on_blocked: get_resref(structure, "ScriptOnBlocked").unwrap_or_default(),
            on_notice: get_resref(structure, "ScriptOnNotice").unwrap_or_default(),
            on_rested: get_resref(structure, "ScriptRested").unwrap_or_default(),
            on_spawn: get_resref(structure, "ScriptSpawn").unwrap_or_default(),
            on_spell: get_resref(structure, "ScriptSpellAt").unwrap_or_default(),
            on_user_defined: get_resref(structure, "ScriptUserDefine").unwrap_or_default(),
        }
    }

    /// Writes this snapshot into a `Creature List` element.
    ///
    /// Emits exactly the fields this type models; the runtime lists and nested
    /// structs named in the module docs are not written because they are not
    /// read.
    pub fn to_struct(&self, index: usize) -> GffStruct {
        let mut s = GffStruct::new(i32::try_from(index).expect("creature index fits i32"));

        upsert_field(
            &mut s,
            gff_label!("Tag"),
            GffValue::String(self.tag.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("FirstName"),
            GffValue::LocalizedString(self.first_name.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("LastName"),
            GffValue::LocalizedString(self.last_name.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("Description"),
            GffValue::LocalizedString(self.description.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("ObjectId"),
            GffValue::UInt32(self.object_id.get()),
        );
        upsert_field(&mut s, gff_label!("AreaId"), GffValue::UInt32(self.area_id));
        upsert_field(
            &mut s,
            gff_label!("Conversation"),
            GffValue::ResRef(self.conversation),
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
            gff_label!("Appearance_Type"),
            GffValue::UInt16(self.appearance_type),
        );
        upsert_field(
            &mut s,
            gff_label!("Appearance_Head"),
            GffValue::UInt8(self.appearance_head),
        );
        upsert_field(
            &mut s,
            gff_label!("PortraitId"),
            GffValue::UInt16(self.portrait_id),
        );
        upsert_field(
            &mut s,
            gff_label!("Phenotype"),
            GffValue::Int32(self.phenotype),
        );
        upsert_field(
            &mut s,
            gff_label!("Color_Skin"),
            GffValue::UInt8(self.color_skin),
        );
        upsert_field(
            &mut s,
            gff_label!("Color_Hair"),
            GffValue::UInt8(self.color_hair),
        );
        upsert_field(
            &mut s,
            gff_label!("Color_Tattoo1"),
            GffValue::UInt8(self.color_tattoo1),
        );
        upsert_field(
            &mut s,
            gff_label!("Color_Tattoo2"),
            GffValue::UInt8(self.color_tattoo2),
        );
        upsert_field(
            &mut s,
            gff_label!("DuplicatingHead"),
            GffValue::UInt8(self.duplicating_head),
        );
        upsert_field(
            &mut s,
            gff_label!("UseBackupHead"),
            GffValue::UInt8(self.use_backup_head),
        );
        upsert_field(
            &mut s,
            gff_label!("PM_IsDisguised"),
            GffValue::UInt8(self.is_disguised),
        );
        upsert_field(
            &mut s,
            gff_label!("BodyBag"),
            GffValue::UInt8(self.body_bag),
        );

        upsert_field(&mut s, gff_label!("Str"), GffValue::UInt8(self.strength));
        upsert_field(&mut s, gff_label!("Dex"), GffValue::UInt8(self.dexterity));
        upsert_field(
            &mut s,
            gff_label!("Con"),
            GffValue::UInt8(self.constitution),
        );
        upsert_field(
            &mut s,
            gff_label!("Int"),
            GffValue::UInt8(self.intelligence),
        );
        upsert_field(&mut s, gff_label!("Wis"), GffValue::UInt8(self.wisdom));
        upsert_field(&mut s, gff_label!("Cha"), GffValue::UInt8(self.charisma));

        upsert_field(
            &mut s,
            gff_label!("CurrentHitPoints"),
            GffValue::Int16(self.current_hit_points),
        );
        upsert_field(
            &mut s,
            gff_label!("HitPoints"),
            GffValue::Int16(self.hit_points),
        );
        upsert_field(
            &mut s,
            gff_label!("MaxHitPoints"),
            GffValue::Int16(self.max_hit_points),
        );
        upsert_field(
            &mut s,
            gff_label!("PregameCurrent"),
            GffValue::Int16(self.pregame_current),
        );
        upsert_field(
            &mut s,
            gff_label!("ForcePoints"),
            GffValue::Int16(self.force_points),
        );
        upsert_field(
            &mut s,
            gff_label!("CurrentForce"),
            GffValue::Int16(self.current_force),
        );
        upsert_field(
            &mut s,
            gff_label!("MaxForcePoints"),
            GffValue::Int16(self.max_force_points),
        );

        upsert_field(
            &mut s,
            gff_label!("ArmorClass"),
            GffValue::Int16(self.armor_class),
        );
        upsert_field(
            &mut s,
            gff_label!("RefSaveThrow"),
            GffValue::Int8(self.ref_save_throw),
        );
        upsert_field(
            &mut s,
            gff_label!("WillSaveThrow"),
            GffValue::Int8(self.will_save_throw),
        );
        upsert_field(
            &mut s,
            gff_label!("FortSaveThrow"),
            GffValue::Int8(self.fort_save_throw),
        );
        upsert_field(
            &mut s,
            gff_label!("refbonus"),
            GffValue::Int16(self.ref_bonus),
        );
        upsert_field(
            &mut s,
            gff_label!("willbonus"),
            GffValue::Int16(self.will_bonus),
        );
        upsert_field(
            &mut s,
            gff_label!("fortbonus"),
            GffValue::Int16(self.fort_bonus),
        );
        upsert_field(
            &mut s,
            gff_label!("NaturalAC"),
            GffValue::UInt8(self.natural_ac),
        );

        upsert_field(
            &mut s,
            gff_label!("Experience"),
            GffValue::UInt32(self.experience),
        );
        upsert_field(&mut s, gff_label!("Gold"), GffValue::UInt32(self.gold));
        upsert_field(
            &mut s,
            gff_label!("SkillPoints"),
            GffValue::UInt16(self.skill_points),
        );
        upsert_field(
            &mut s,
            gff_label!("MClassLevUpIn"),
            GffValue::UInt8(self.multiclass_level_up_in),
        );
        upsert_field(
            &mut s,
            gff_label!("JoiningXP"),
            GffValue::Int32(self.joining_xp),
        );
        upsert_field(
            &mut s,
            gff_label!("StartingPackage"),
            GffValue::UInt8(self.starting_package),
        );
        upsert_field(
            &mut s,
            gff_label!("ChallengeRating"),
            GffValue::Single(self.challenge_rating),
        );
        upsert_field(&mut s, gff_label!("Age"), GffValue::Int32(self.age));

        upsert_field(&mut s, gff_label!("Race"), GffValue::UInt8(self.race));
        upsert_field(
            &mut s,
            gff_label!("Subrace"),
            GffValue::String(self.subrace.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("SubraceIndex"),
            GffValue::UInt8(self.subrace_index),
        );
        upsert_field(
            &mut s,
            gff_label!("Deity"),
            GffValue::String(self.deity.clone()),
        );
        upsert_field(&mut s, gff_label!("Gender"), GffValue::UInt8(self.gender));
        upsert_field(
            &mut s,
            gff_label!("GoodEvil"),
            GffValue::UInt8(self.good_evil),
        );
        upsert_field(
            &mut s,
            gff_label!("FactionID"),
            GffValue::UInt16(self.faction_id),
        );
        upsert_field(
            &mut s,
            gff_label!("SoundSetFile"),
            GffValue::UInt16(self.sound_set_file),
        );

        upsert_field(
            &mut s,
            gff_label!("AIState"),
            GffValue::Int32(self.ai_state),
        );
        upsert_field(
            &mut s,
            gff_label!("NotReorienting"),
            GffValue::UInt8(self.not_reorienting),
        );
        upsert_field(
            &mut s,
            gff_label!("DetectMode"),
            GffValue::UInt8(self.detect_mode),
        );
        upsert_field(
            &mut s,
            gff_label!("StealthMode"),
            GffValue::UInt8(self.stealth_mode),
        );
        upsert_field(
            &mut s,
            gff_label!("Commandable"),
            GffValue::UInt8(self.commandable),
        );
        upsert_field(
            &mut s,
            gff_label!("Listening"),
            GffValue::UInt8(self.listening),
        );
        upsert_field(
            &mut s,
            gff_label!("PartyInteract"),
            GffValue::UInt8(self.party_interact),
        );
        upsert_field(&mut s, gff_label!("Plot"), GffValue::UInt8(self.plot));
        upsert_field(&mut s, gff_label!("Min1HP"), GffValue::UInt8(self.min1_hp));
        upsert_field(
            &mut s,
            gff_label!("Interruptable"),
            GffValue::UInt8(self.interruptable),
        );
        upsert_field(
            &mut s,
            gff_label!("Disarmable"),
            GffValue::UInt8(self.disarmable),
        );
        upsert_field(
            &mut s,
            gff_label!("IsDestroyable"),
            GffValue::UInt8(self.is_destroyable),
        );
        upsert_field(
            &mut s,
            gff_label!("IsRaiseable"),
            GffValue::UInt8(self.is_raiseable),
        );
        upsert_field(
            &mut s,
            gff_label!("DeadSelectable"),
            GffValue::UInt8(self.dead_selectable),
        );
        upsert_field(&mut s, gff_label!("IsPC"), GffValue::UInt8(self.is_pc));
        upsert_field(
            &mut s,
            gff_label!("CreatnScrptFird"),
            GffValue::UInt8(self.creation_script_fired),
        );
        upsert_field(
            &mut s,
            gff_label!("AmbientAnimState"),
            GffValue::UInt8(self.ambient_anim_state),
        );
        upsert_field(
            &mut s,
            gff_label!("Animation"),
            GffValue::Int32(self.animation),
        );
        upsert_field(
            &mut s,
            gff_label!("CreatureSize"),
            GffValue::Int32(self.creature_size),
        );
        upsert_field(
            &mut s,
            gff_label!("MovementRate"),
            GffValue::UInt8(self.movement_rate),
        );

        upsert_field(
            &mut s,
            gff_label!("ClassList"),
            GffValue::List(
                self.classes
                    .iter()
                    .enumerate()
                    .map(|(i, c)| c.to_struct(i))
                    .collect(),
            ),
        );
        upsert_field(
            &mut s,
            gff_label!("FeatList"),
            GffValue::List(
                self.feats
                    .iter()
                    .enumerate()
                    .map(|(i, feat)| {
                        let mut e = GffStruct::new(i32::try_from(i).expect("feat index fits i32"));
                        upsert_field(&mut e, gff_label!("Feat"), GffValue::UInt16(*feat));
                        e
                    })
                    .collect(),
            ),
        );
        upsert_field(
            &mut s,
            gff_label!("SkillList"),
            GffValue::List(write_skills(&self.skills)),
        );
        upsert_field(
            &mut s,
            gff_label!("ItemList"),
            GffValue::List(
                self.inventory
                    .iter()
                    .enumerate()
                    .map(|(index, item)| item.to_struct(index))
                    .collect(),
            ),
        );
        upsert_field(
            &mut s,
            gff_label!("Equip_ItemList"),
            GffValue::List(
                self.equipment
                    .iter()
                    .enumerate()
                    .map(|(index, item)| item.to_struct(index))
                    .collect(),
            ),
        );

        upsert_field(&mut s, gff_label!("Tail"), GffValue::UInt8(self.tail));
        upsert_field(&mut s, gff_label!("Wings"), GffValue::UInt8(self.wings));

        upsert_field(
            &mut s,
            gff_label!("ScriptAttacked"),
            GffValue::ResRef(self.on_attacked),
        );
        upsert_field(
            &mut s,
            gff_label!("ScriptDamaged"),
            GffValue::ResRef(self.on_damaged),
        );
        upsert_field(
            &mut s,
            gff_label!("ScriptDeath"),
            GffValue::ResRef(self.on_death),
        );
        upsert_field(
            &mut s,
            gff_label!("ScriptDialogue"),
            GffValue::ResRef(self.on_dialog),
        );
        upsert_field(
            &mut s,
            gff_label!("ScriptDisturbed"),
            GffValue::ResRef(self.on_disturbed),
        );
        upsert_field(
            &mut s,
            gff_label!("ScriptEndDialogu"),
            GffValue::ResRef(self.on_end_dialog),
        );
        upsert_field(
            &mut s,
            gff_label!("ScriptEndRound"),
            GffValue::ResRef(self.on_end_round),
        );
        upsert_field(
            &mut s,
            gff_label!("ScriptHeartbeat"),
            GffValue::ResRef(self.on_heartbeat),
        );
        upsert_field(
            &mut s,
            gff_label!("ScriptOnBlocked"),
            GffValue::ResRef(self.on_blocked),
        );
        upsert_field(
            &mut s,
            gff_label!("ScriptOnNotice"),
            GffValue::ResRef(self.on_notice),
        );
        upsert_field(
            &mut s,
            gff_label!("ScriptRested"),
            GffValue::ResRef(self.on_rested),
        );
        upsert_field(
            &mut s,
            gff_label!("ScriptSpawn"),
            GffValue::ResRef(self.on_spawn),
        );
        upsert_field(
            &mut s,
            gff_label!("ScriptSpellAt"),
            GffValue::ResRef(self.on_spell),
        );
        upsert_field(
            &mut s,
            gff_label!("ScriptUserDefine"),
            GffValue::ResRef(self.on_user_defined),
        );

        s
    }
}

/// One entry from a saved creature's `ClassList`.
///
/// Distinct from [`UtcClass`](crate::utc::UtcClass): a saved class also
/// carries `SpellsPerDayList`, which a blueprint does not.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SavedClass {
    /// Class row (`Class`).
    pub class_id: i32,
    /// Level in this class (`ClassLevel`).
    pub class_level: i16,
    /// Known power ids from `KnownList0` (`Spell`).
    pub powers: Vec<u16>,
    /// Remaining casts per level from `SpellsPerDayList` (`NumSpellsLeft`).
    pub spells_per_day: Vec<u8>,
}

impl SavedClass {
    fn from_struct(structure: &GffStruct) -> Self {
        Self {
            class_id: get_i32(structure, "Class").unwrap_or(0),
            class_level: get_i16(structure, "ClassLevel").unwrap_or(0),
            powers: read_list(structure, "KnownList0", |e| {
                get_u16(e, "Spell").unwrap_or(0)
            }),
            spells_per_day: read_list(structure, "SpellsPerDayList", |e| {
                get_u8(e, "NumSpellsLeft").unwrap_or(0)
            }),
        }
    }

    fn to_struct(&self, index: usize) -> GffStruct {
        let mut s = GffStruct::new(i32::try_from(index).expect("class index fits i32"));
        upsert_field(&mut s, gff_label!("Class"), GffValue::Int32(self.class_id));
        upsert_field(
            &mut s,
            gff_label!("ClassLevel"),
            GffValue::Int16(self.class_level),
        );
        upsert_field(
            &mut s,
            gff_label!("KnownList0"),
            GffValue::List(
                self.powers
                    .iter()
                    .enumerate()
                    .map(|(i, spell)| {
                        let mut e = GffStruct::new(i32::try_from(i).expect("power index fits i32"));
                        upsert_field(&mut e, gff_label!("Spell"), GffValue::UInt16(*spell));
                        e
                    })
                    .collect(),
            ),
        );
        upsert_field(
            &mut s,
            gff_label!("SpellsPerDayList"),
            GffValue::List(
                self.spells_per_day
                    .iter()
                    .enumerate()
                    .map(|(i, left)| {
                        let mut e = GffStruct::new(i32::try_from(i).expect("spell level fits i32"));
                        upsert_field(&mut e, gff_label!("NumSpellsLeft"), GffValue::UInt8(*left));
                        e
                    })
                    .collect(),
            ),
        );
        s
    }
}

/// Maps each element of a list field through `build`, or yields nothing when
/// the field is absent or not a list.
fn read_list<T>(structure: &GffStruct, label: &str, build: impl Fn(&GffStruct) -> T) -> Vec<T> {
    match structure.field(label) {
        Some(GffValue::List(entries)) => entries.iter().map(build).collect(),
        _ => Vec::new(),
    }
}

/// Reads `SkillList`, which the engine stores positionally: one `Rank` per
/// skill row, in `skills.2da` order.
fn read_skills(structure: &GffStruct) -> UtcSkills {
    let ranks = read_list(structure, "SkillList", |e| get_u8(e, "Rank").unwrap_or(0));
    let at = |index: usize| ranks.get(index).copied().unwrap_or(0);
    UtcSkills {
        computer_use: at(0),
        demolitions: at(1),
        stealth: at(2),
        awareness: at(3),
        persuade: at(4),
        repair: at(5),
        security: at(6),
        treat_injury: at(7),
    }
}

/// Writes the eight skill ranks back in engine order.
fn write_skills(skills: &UtcSkills) -> Vec<GffStruct> {
    [
        skills.computer_use,
        skills.demolitions,
        skills.stealth,
        skills.awareness,
        skills.persuade,
        skills.repair,
        skills.security,
        skills.treat_injury,
    ]
    .iter()
    .enumerate()
    .map(|(index, rank)| {
        let mut e = GffStruct::new(i32::try_from(index).expect("skill index fits i32"));
        upsert_field(&mut e, gff_label!("Rank"), GffValue::UInt8(*rank));
        e
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_a_gff_struct() {
        let mut creature = SavedCreature::new();
        creature.tag = "bastila".to_string();
        creature.current_hit_points = 42;
        creature.gold = 1250;
        creature.good_evil = 75;
        creature.ref_bonus = -3;
        creature.on_death = ResRef::new("k_hen_death").expect("valid resref");
        creature.conversation = ResRef::new("k_hen_dlg").expect("valid resref");

        let parsed = SavedCreature::from_struct(&creature.to_struct(0));

        assert_eq!(parsed, creature);
    }

    #[test]
    fn an_absent_field_falls_back_to_the_engine_default() {
        // A UseTemplates = 0 element that omits a field gets the engine's
        // hardcoded default, not a blueprint value.
        let empty = SavedCreature::from_struct(&GffStruct::new(0));

        assert_eq!(empty.current_hit_points, 0);
        assert_eq!(empty.gold, 0);
        assert!(empty.tag.is_empty());
    }

    #[test]
    fn progression_lists_round_trip() {
        let mut creature = SavedCreature::new();
        creature.classes = vec![SavedClass {
            class_id: 3,
            class_level: 7,
            powers: vec![10, 22, 41],
            spells_per_day: vec![0, 2, 1],
        }];
        creature.feats = vec![1, 5, 9, 44];
        creature.skills.stealth = 6;
        creature.skills.treat_injury = 12;

        let parsed = SavedCreature::from_struct(&creature.to_struct(0));

        assert_eq!(parsed.classes, creature.classes);
        assert_eq!(parsed.feats, creature.feats);
        assert_eq!(parsed.skills, creature.skills);
    }

    #[test]
    fn skill_ranks_keep_their_engine_order() {
        // SkillList is positional: rank N belongs to skills.2da row N.
        let mut creature = SavedCreature::new();
        creature.skills.computer_use = 1;
        creature.skills.persuade = 4;

        let written = creature.to_struct(0);
        let GffValue::List(entries) = written.field("SkillList").expect("written") else {
            panic!("SkillList should be a list");
        };

        assert_eq!(entries.len(), 8);
        assert_eq!(get_u8(&entries[0], "Rank"), Some(1));
        assert_eq!(get_u8(&entries[4], "Rank"), Some(4));
    }

    #[test]
    fn a_class_without_powers_still_round_trips() {
        let mut creature = SavedCreature::new();
        creature.classes = vec![SavedClass {
            class_id: 1,
            class_level: 2,
            ..SavedClass::default()
        }];

        let parsed = SavedCreature::from_struct(&creature.to_struct(0));

        assert_eq!(parsed.classes[0].class_id, 1);
        assert!(parsed.classes[0].powers.is_empty());
        assert!(parsed.classes[0].spells_per_day.is_empty());
    }

    #[test]
    fn a_default_snapshot_writes_every_script_hook() {
        // The positional Vec this replaced wrote nothing by default and
        // truncated silently if it were short.
        let written = SavedCreature::default().to_struct(0);

        for label in [
            "ScriptAttacked",
            "ScriptDamaged",
            "ScriptDeath",
            "ScriptDialogue",
            "ScriptDisturbed",
            "ScriptEndDialogu",
            "ScriptEndRound",
            "ScriptHeartbeat",
            "ScriptOnBlocked",
            "ScriptOnNotice",
            "ScriptRested",
            "ScriptSpawn",
            "ScriptSpellAt",
            "ScriptUserDefine",
            "Conversation",
        ] {
            assert!(written.field(label).is_some(), "{label} was not written");
        }
    }

    #[test]
    fn negative_save_bonuses_survive() {
        // refbonus / willbonus / fortbonus are signed inputs the engine reads
        // back, unlike the computed totals beside them.
        let mut creature = SavedCreature::new();
        creature.ref_bonus = -5;
        creature.will_bonus = -1;
        creature.fort_save_throw = -2;

        let parsed = SavedCreature::from_struct(&creature.to_struct(0));

        assert_eq!(parsed.ref_bonus, -5);
        assert_eq!(parsed.will_bonus, -1);
        assert_eq!(parsed.fort_save_throw, -2);
    }
}
