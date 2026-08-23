//! Area-of-effect objects, which savegame GITs carry and module GITs do not.

use rakata_core::ResRef;
use rakata_formats::gff::{get_f32, get_u8, upsert_field};
use rakata_formats::gff_label;
use rakata_formats::{GffModel, GffStruct, GffValue};

use crate::shared::ObjectId;
/// The dimensions an area-of-effect object covers.
///
/// `Shape` decides which dimension fields the loader reads at all: `0` reads
/// `Radius` and nothing else, `1` reads `Length` and `Width` and nothing
/// else, and any other value reads neither, leaving the effect with no
/// geometry. Modelling that as one value keeps a circle from carrying a width
/// and a rectangle from carrying a radius.
/// The four labels an area effect's footprint spans.
///
/// Declared apart from [`GitAreaEffectShape`] for the same reason the
/// portrait's are: one value, several labels, and which of them get written
/// depends on the variant.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(Shape, wire = u8, stamped)]
#[gff_entry(Radius, wire = f32, not_a_constant)]
#[gff_entry(Length, wire = f32, not_a_constant)]
#[gff_entry(Width, wire = f32, not_a_constant)]
pub struct GitAreaEffectShapeLabels {}

/// The footprint an area effect covers, as one value across four labels.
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
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(Shape, wire = u8, stamped)]
#[gff_entry(Radius, wire = f32, not_a_constant)]
#[gff_entry(Length, wire = f32, not_a_constant)]
pub struct GitAreaEffect {
    /// The effect's footprint, as whichever shape the file describes.
    #[gff(flatten = GitAreaEffectShapeLabels, manual_read, manual_write)]
    pub shape: GitAreaEffectShape,
    /// Object tag (`Tag`).
    #[gff(Tag, stamped)]
    pub tag: String,
    /// Effect row (`AreaEffectId`), into `vfx_persistent.2da`.
    #[gff(AreaEffectId, stamped)]
    pub area_effect_id: i32,
    /// Originating spell (`SpellId`).
    #[gff(SpellId, stamped)]
    pub spell_id: u32,
    /// Save DC of the originating spell (`SpellSaveDC`).
    #[gff(SpellSaveDC, stamped)]
    pub spell_save_dc: i32,
    /// Level of the originating spell (`SpellLevel`).
    #[gff(SpellLevel, stamped)]
    pub spell_level: i32,
    /// Metamagic applied to the originating spell (`MetaMagicType`).
    #[gff(MetaMagicType, stamped)]
    pub meta_magic_type: u8,
    /// Object that created the effect (`CreatorId`).
    #[gff(CreatorId, stamped)]
    pub creator_id: u32,
    /// Object the effect is attached to (`LinkedToObject`).
    #[gff(LinkedToObject, stamped)]
    pub linked_to_object: u32,
    /// Last object to enter the effect (`LastEntered`).
    #[gff(LastEntered, stamped)]
    pub last_entered: u32,
    /// Last object to leave the effect (`LastLeft`).
    #[gff(LastLeft, stamped)]
    pub last_left: u32,
    /// Remaining duration (`Duration`).
    #[gff(Duration, stamped)]
    pub duration: u32,
    /// How the duration is counted (`DurationType`).
    #[gff(DurationType, stamped)]
    pub duration_type: u8,
    /// Day of the last heartbeat (`LastHrtbtDay`).
    #[gff(LastHrtbtDay, stamped)]
    pub last_heartbeat_day: u32,
    /// Time of the last heartbeat (`LastHrtbtTime`).
    #[gff(LastHrtbtTime, stamped)]
    pub last_heartbeat_time: u32,
    /// `OnHeartbeat`. Written by the engine, never read back.
    #[gff(
        OnHeartbeat,
        write_only_dead = "the save writer emits it and no loader reads it back, so a restored effect never fires this hook again; the 2DA-driven re-derivation exists only on the fresh spell-cast path",
        not_a_constant
    )]
    pub on_heartbeat: ResRef,
    /// `OnUserDefined`. Written by the engine, never read back.
    #[gff(
        OnUserDefined,
        write_only_dead = "no path populates it, fresh creation included, so it is dead in this build regardless of load versus save",
        not_a_constant
    )]
    pub on_user_defined: ResRef,
    /// `OnObjEnter`. Written by the engine, never read back.
    #[gff(
        OnObjEnter,
        write_only_dead = "the save writer emits it and no loader reads it back, so a restored effect never fires this hook again; the 2DA-driven re-derivation exists only on the fresh spell-cast path",
        not_a_constant
    )]
    pub on_obj_enter: ResRef,
    /// `OnObjExit`. Written by the engine, never read back.
    #[gff(
        OnObjExit,
        write_only_dead = "the save writer emits it and no loader reads it back, so a restored effect never fires this hook again; the 2DA-driven re-derivation exists only on the fresh spell-cast path",
        not_a_constant
    )]
    pub on_obj_exit: ResRef,
    /// Runtime object id (`ObjectId`).
    ///
    /// Defaults to the engine-wide `OBJECT_INVALID` placeholder rather than
    /// zero, which is what a freshly constructed object carries.
    #[gff(ObjectId, stamped = ObjectId::INVALID)]
    pub object_id: ObjectId,
    /// X orientation (`OrientationX`).
    #[gff(OrientationX, not_a_constant)]
    pub orientation_x: f32,
    /// Y orientation (`OrientationY`).
    #[gff(OrientationY, not_a_constant)]
    pub orientation_y: f32,
    /// Z orientation (`OrientationZ`).
    #[gff(OrientationZ, not_a_constant)]
    pub orientation_z: f32,
    /// X position (`PositionX`).
    #[gff(PositionX, stamped)]
    pub position_x: f32,
    /// Y position (`PositionY`).
    #[gff(PositionY, stamped)]
    pub position_y: f32,
    /// Z position (`PositionZ`).
    #[gff(PositionZ, stamped)]
    pub position_z: f32,
}

impl GitAreaEffect {
    /// Reads one `AreaEffectList` element, resolving the shape's four labels.
    pub fn read_element(structure: &GffStruct) -> Self {
        let shape = match get_u8(structure, "Shape").unwrap_or(0) {
            0 => GitAreaEffectShape::Circle {
                radius: get_f32(structure, "Radius").unwrap_or(0.0),
            },
            1 => GitAreaEffectShape::Rectangle {
                length: get_f32(structure, "Length").unwrap_or(0.0),
                width: get_f32(structure, "Width").unwrap_or(0.0),
            },
            other => GitAreaEffectShape::None(other),
        };
        Self {
            shape,
            ..Self::read_declared(structure)
        }
    }

    /// Writes one element, emitting only the dimensions its shape uses.
    ///
    /// A circle carrying a `Width` would be a field the engine never wrote.
    pub fn write_element(&self, structure: &mut GffStruct) {
        self.write_declared(structure);
        match &self.shape {
            GitAreaEffectShape::Circle { radius } => {
                upsert_field(structure, gff_label!("Shape"), GffValue::UInt8(0));
                upsert_field(structure, gff_label!("Radius"), GffValue::Single(*radius));
            }
            GitAreaEffectShape::Rectangle { length, width } => {
                upsert_field(structure, gff_label!("Shape"), GffValue::UInt8(1));
                upsert_field(structure, gff_label!("Length"), GffValue::Single(*length));
                upsert_field(structure, gff_label!("Width"), GffValue::Single(*width));
            }
            GitAreaEffectShape::None(other) => {
                upsert_field(structure, gff_label!("Shape"), GffValue::UInt8(*other));
            }
        }
    }
}
