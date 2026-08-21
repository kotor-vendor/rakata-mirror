//! Area-of-effect objects, which savegame GITs carry and module GITs do not.

use rakata_core::ResRef;
use rakata_formats::{
    gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffType, ReaderSubstitute,
    },
    GffStruct, GffValue,
};

use super::object_id_or_invalid;
use crate::shared::ObjectId;
use rakata_formats::gff::{
    get_f32, get_i32, get_resref, get_string, get_u32, get_u8, upsert_field,
};
use rakata_formats::gff_label;

/// The dimensions an area-of-effect object covers.
///
/// `Shape` decides which dimension fields the loader reads at all: `0` reads
/// `Radius` and nothing else, `1` reads `Length` and `Width` and nothing
/// else, and any other value reads neither, leaving the effect with no
/// geometry. Modelling that as one value keeps a circle from carrying a width
/// and a rectangle from carrying a radius.
#[derive(Debug, Clone, PartialEq)]
pub enum GitAreaEffectShape {
    /// `Shape = 0`: a circle of `Radius`.
    Circle {
        /// Effect radius (`Radius`).
        radius: f32,
    },
    /// `Shape = 1`: a rectangle of `Length` by `Width`.
    Rectangle {
        /// Effect length (`Length`).
        length: f32,
        /// Effect width (`Width`).
        width: f32,
    },
    /// Any other `Shape` byte, which the loader treats as no geometry.
    None(u8),
}

impl Default for GitAreaEffectShape {
    fn default() -> Self {
        Self::Circle { radius: 0.0 }
    }
}

/// An area-of-effect object placed in the area (struct type 13).
///
/// These are runtime spell and ability effects. Unlike every other object
/// list, they have no blueprint: no loader in the binary ever opens a
/// template for one, so `UseTemplates` has nothing to select between and
/// [`Git::area_effects`](super::Git::area_effects) is a plain [`Vec`] rather than a [`GitObjects`](super::GitObjects).
///
/// # Not exercised by the fixture corpus
///
/// Every save in `fixtures/saves/` has an empty `AreaEffectList`, so this
/// field set comes from the engine's own load and save paths rather than from
/// real data. A test asserts the lists are still empty, so a corpus that
/// grows one fails loudly instead of quietly going unchecked.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitAreaEffect {
    /// Object tag (`Tag`).
    pub tag: String,
    /// Runtime object id (`ObjectId`).
    ///
    /// Defaults to the engine-wide `OBJECT_INVALID` placeholder rather than
    /// zero, which is what a freshly constructed object carries.
    pub object_id: ObjectId,
    /// Effect row (`AreaEffectId`), into `vfx_persistent.2da`.
    pub area_effect_id: i32,
    /// Originating spell (`SpellId`).
    pub spell_id: u32,
    /// Save DC of the originating spell (`SpellSaveDC`).
    pub spell_save_dc: i32,
    /// Level of the originating spell (`SpellLevel`).
    pub spell_level: i32,
    /// Metamagic applied to the originating spell (`MetaMagicType`).
    pub meta_magic_type: u8,

    /// The ground the effect covers.
    pub shape: GitAreaEffectShape,

    /// Object that created the effect (`CreatorId`).
    pub creator_id: u32,
    /// Object the effect is attached to (`LinkedToObject`).
    pub linked_to_object: u32,
    /// Last object to enter the effect (`LastEntered`).
    pub last_entered: u32,
    /// Last object to leave the effect (`LastLeft`).
    pub last_left: u32,

    /// Remaining duration (`Duration`).
    pub duration: u32,
    /// How the duration is counted (`DurationType`).
    pub duration_type: u8,
    /// Day of the last heartbeat (`LastHrtbtDay`).
    pub last_heartbeat_day: u32,
    /// Time of the last heartbeat (`LastHrtbtTime`).
    pub last_heartbeat_time: u32,

    /// X position (`PositionX`).
    pub position_x: f32,
    /// Y position (`PositionY`).
    pub position_y: f32,
    /// Z position (`PositionZ`).
    pub position_z: f32,
    /// X orientation (`OrientationX`).
    pub orientation_x: f32,
    /// Y orientation (`OrientationY`).
    pub orientation_y: f32,
    /// Z orientation (`OrientationZ`).
    pub orientation_z: f32,

    /// `OnHeartbeat`. Written by the engine, never read back.
    pub on_heartbeat: ResRef,
    /// `OnUserDefined`. Written by the engine, never read back.
    pub on_user_defined: ResRef,
    /// `OnObjEnter`. Written by the engine, never read back.
    pub on_obj_enter: ResRef,
    /// `OnObjExit`. Written by the engine, never read back.
    pub on_obj_exit: ResRef,
}

impl GitAreaEffect {
    pub(crate) fn from_gff_struct(s: &GffStruct) -> Self {
        let shape = match get_u8(s, "Shape").unwrap_or(0) {
            0 => GitAreaEffectShape::Circle {
                radius: get_f32(s, "Radius").unwrap_or(0.0),
            },
            1 => GitAreaEffectShape::Rectangle {
                length: get_f32(s, "Length").unwrap_or(0.0),
                width: get_f32(s, "Width").unwrap_or(0.0),
            },
            other => GitAreaEffectShape::None(other),
        };

        Self {
            tag: get_string(s, "Tag").unwrap_or_default(),
            object_id: object_id_or_invalid(s),
            area_effect_id: get_i32(s, "AreaEffectId").unwrap_or(0),
            spell_id: get_u32(s, "SpellId").unwrap_or(0),
            spell_save_dc: get_i32(s, "SpellSaveDC").unwrap_or(0),
            spell_level: get_i32(s, "SpellLevel").unwrap_or(0),
            meta_magic_type: get_u8(s, "MetaMagicType").unwrap_or(0),

            shape,

            creator_id: get_u32(s, "CreatorId").unwrap_or(0),
            linked_to_object: get_u32(s, "LinkedToObject").unwrap_or(0),
            last_entered: get_u32(s, "LastEntered").unwrap_or(0),
            last_left: get_u32(s, "LastLeft").unwrap_or(0),

            duration: get_u32(s, "Duration").unwrap_or(0),
            duration_type: get_u8(s, "DurationType").unwrap_or(0),
            last_heartbeat_day: get_u32(s, "LastHrtbtDay").unwrap_or(0),
            last_heartbeat_time: get_u32(s, "LastHrtbtTime").unwrap_or(0),

            position_x: get_f32(s, "PositionX").unwrap_or(0.0),
            position_y: get_f32(s, "PositionY").unwrap_or(0.0),
            position_z: get_f32(s, "PositionZ").unwrap_or(0.0),
            orientation_x: get_f32(s, "OrientationX").unwrap_or(0.0),
            orientation_y: get_f32(s, "OrientationY").unwrap_or(0.0),
            orientation_z: get_f32(s, "OrientationZ").unwrap_or(0.0),

            on_heartbeat: get_resref(s, "OnHeartbeat").unwrap_or_default(),
            on_user_defined: get_resref(s, "OnUserDefined").unwrap_or_default(),
            on_obj_enter: get_resref(s, "OnObjEnter").unwrap_or_default(),
            on_obj_exit: get_resref(s, "OnObjExit").unwrap_or_default(),
        }
    }

    pub(crate) fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(13);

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
            gff_label!("AreaEffectId"),
            GffValue::Int32(self.area_effect_id),
        );
        upsert_field(
            &mut s,
            gff_label!("SpellId"),
            GffValue::UInt32(self.spell_id),
        );
        upsert_field(
            &mut s,
            gff_label!("SpellSaveDC"),
            GffValue::Int32(self.spell_save_dc),
        );
        upsert_field(
            &mut s,
            gff_label!("SpellLevel"),
            GffValue::Int32(self.spell_level),
        );
        upsert_field(
            &mut s,
            gff_label!("MetaMagicType"),
            GffValue::UInt8(self.meta_magic_type),
        );

        // Only the fields the loader would read back for this shape. A
        // circle with a Width would be a field the engine never wrote.
        match &self.shape {
            GitAreaEffectShape::Circle { radius } => {
                upsert_field(&mut s, gff_label!("Shape"), GffValue::UInt8(0));
                upsert_field(&mut s, gff_label!("Radius"), GffValue::Single(*radius));
            }
            GitAreaEffectShape::Rectangle { length, width } => {
                upsert_field(&mut s, gff_label!("Shape"), GffValue::UInt8(1));
                upsert_field(&mut s, gff_label!("Length"), GffValue::Single(*length));
                upsert_field(&mut s, gff_label!("Width"), GffValue::Single(*width));
            }
            GitAreaEffectShape::None(raw) => {
                upsert_field(&mut s, gff_label!("Shape"), GffValue::UInt8(*raw));
            }
        }

        upsert_field(
            &mut s,
            gff_label!("CreatorId"),
            GffValue::UInt32(self.creator_id),
        );
        upsert_field(
            &mut s,
            gff_label!("LinkedToObject"),
            GffValue::UInt32(self.linked_to_object),
        );
        upsert_field(
            &mut s,
            gff_label!("LastEntered"),
            GffValue::UInt32(self.last_entered),
        );
        upsert_field(
            &mut s,
            gff_label!("LastLeft"),
            GffValue::UInt32(self.last_left),
        );

        upsert_field(
            &mut s,
            gff_label!("Duration"),
            GffValue::UInt32(self.duration),
        );
        upsert_field(
            &mut s,
            gff_label!("DurationType"),
            GffValue::UInt8(self.duration_type),
        );
        upsert_field(
            &mut s,
            gff_label!("LastHrtbtDay"),
            GffValue::UInt32(self.last_heartbeat_day),
        );
        upsert_field(
            &mut s,
            gff_label!("LastHrtbtTime"),
            GffValue::UInt32(self.last_heartbeat_time),
        );

        upsert_field(
            &mut s,
            gff_label!("PositionX"),
            GffValue::Single(self.position_x),
        );
        upsert_field(
            &mut s,
            gff_label!("PositionY"),
            GffValue::Single(self.position_y),
        );
        upsert_field(
            &mut s,
            gff_label!("PositionZ"),
            GffValue::Single(self.position_z),
        );
        upsert_field(
            &mut s,
            gff_label!("OrientationX"),
            GffValue::Single(self.orientation_x),
        );
        upsert_field(
            &mut s,
            gff_label!("OrientationY"),
            GffValue::Single(self.orientation_y),
        );
        upsert_field(
            &mut s,
            gff_label!("OrientationZ"),
            GffValue::Single(self.orientation_z),
        );

        // The engine writes these four and no loader reads them back, so a
        // restored effect never fires them again. They are written anyway to
        // match what the engine's own writer produces.
        upsert_field(
            &mut s,
            gff_label!("OnHeartbeat"),
            GffValue::ResRef(self.on_heartbeat),
        );
        upsert_field(
            &mut s,
            gff_label!("OnUserDefined"),
            GffValue::ResRef(self.on_user_defined),
        );
        upsert_field(
            &mut s,
            gff_label!("OnObjEnter"),
            GffValue::ResRef(self.on_obj_enter),
        );
        upsert_field(
            &mut s,
            gff_label!("OnObjExit"),
            GffValue::ResRef(self.on_obj_exit),
        );

        s
    }
}

/// GIT `AreaEffectList` entry child schema (struct type 0xd).
pub(crate) static AREA_EFFECT_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("git.md: the area-of-effect table gives this field's load default directly")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "AreaEffectId",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("git.md: a fresh object starts elsewhere, but the constant load default is what a save genuinely omitting the field resolves to")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "SpellId",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("git.md: a fresh object starts elsewhere, but the constant load default is what a save genuinely omitting the field resolves to")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "SpellSaveDC",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("git.md: a fresh object starts elsewhere, but the constant load default is what a save genuinely omitting the field resolves to")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "SpellLevel",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("git.md: the area-of-effect table gives this field's load default directly")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "MetaMagicType",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("git.md: the area-of-effect table gives this field's load default directly")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Shape",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("git.md: the area-of-effect table gives this field's load default directly")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Radius",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("git.md: read and written only under the matching Shape, so a file with the other shape never reaches this read at all"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Length",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("git.md: read and written only under the matching Shape, so a file with the other shape never reaches this read at all"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Width",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("git.md: read and written only under the matching Shape, so a file with the other shape never reaches this read at all"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CreatorId",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("git.md: a fresh object starts elsewhere, but the constant load default is what a save genuinely omitting the field resolves to")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "LinkedToObject",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("git.md: a fresh object starts elsewhere, but the constant load default is what a save genuinely omitting the field resolves to")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "LastEntered",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("git.md: a fresh object starts elsewhere, but the constant load default is what a save genuinely omitting the field resolves to")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "LastLeft",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("git.md: a fresh object starts elsewhere, but the constant load default is what a save genuinely omitting the field resolves to")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Duration",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("git.md: the area-of-effect table gives this field's load default directly")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "DurationType",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("git.md: a fresh object starts elsewhere, but the constant load default is what a save genuinely omitting the field resolves to")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "LastHrtbtDay",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("git.md: the area-of-effect table gives this field's load default directly")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "LastHrtbtTime",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("git.md: the area-of-effect table gives this field's load default directly")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnHeartbeat",
        expected_type: GffType::ResRef,
        life: FieldLife::WriteOnlyDead(
            "the save writer emits it and no loader reads it back, so a restored effect never fires this hook again; the 2DA-driven re-derivation exists only on the fresh spell-cast path",
        ),
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("git.md: nothing reads this back, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnUserDefined",
        expected_type: GffType::ResRef,
        life: FieldLife::WriteOnlyDead(
            "no path populates it, fresh creation included, so it is dead in this build regardless of load versus save",
        ),
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("git.md: nothing reads this back, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnObjEnter",
        expected_type: GffType::ResRef,
        life: FieldLife::WriteOnlyDead(
            "the save writer emits it and no loader reads it back, so a restored effect never fires this hook again; the 2DA-driven re-derivation exists only on the fresh spell-cast path",
        ),
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("git.md: nothing reads this back, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnObjExit",
        expected_type: GffType::ResRef,
        life: FieldLife::WriteOnlyDead(
            "the save writer emits it and no loader reads it back, so a restored effect never fires this hook again; the 2DA-driven re-derivation exists only on the fresh spell-cast path",
        ),
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("git.md: nothing reads this back, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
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
        label: "OrientationX",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("git.md: normalized on load, falling back to (0, 1, 0) when the vector's squared magnitude is negligibly small, so the stored component is not what the object keeps"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OrientationY",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("git.md: normalized on load, falling back to (0, 1, 0) when the vector's squared magnitude is negligibly small, so the stored component is not what the object keeps"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OrientationZ",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("git.md: normalized on load, falling back to (0, 1, 0) when the vector's squared magnitude is negligibly small, so the stored component is not what the object keeps"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "PositionX",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("git.md: the area-of-effect table gives this field's load default directly")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "PositionY",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("git.md: the area-of-effect table gives this field's load default directly")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "PositionZ",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("git.md: the area-of-effect table gives this field's load default directly")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];
