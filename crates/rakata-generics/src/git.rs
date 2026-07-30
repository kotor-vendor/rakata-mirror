//! GIT (`.git`) typed generic wrapper.
//!
//! GIT (Game Instance Template) resources are GFF-backed area instance data.
//! Each area has one GIT that holds positioned object instances (creatures,
//! items, doors, placeables, waypoints, sounds, triggers, stores, encounters,
//! area effects), area-level properties (music, ambient sounds, stealth XP),
//! and a camera list.
//!
//! ## Scope
//! - Typed access for all 10 instance list types with position/orientation.
//! - Typed `AreaProperties` with music, ambient sound, and stealth XP fields.
//! - Typed camera list with Position (Vector3) and Orientation (Quaternion).
//! - Full typed roundtrip for all engine-read fields.

use std::io::{Cursor, Read, Write};

use crate::gff_helpers::{
    get_bool, get_f32, get_i32, get_locstring, get_resref, get_string, get_u32, get_u8,
    upsert_field,
};
use crate::saved_creature::SavedCreature;
use crate::saved_door::SavedDoor;
use crate::saved_item::SavedItem;
use crate::saved_placeable::SavedPlaceable;
use crate::saved_sound::SavedSound;
use crate::saved_store::SavedStore;
use crate::saved_trigger::SavedTrigger;
use crate::shared::GitTriggerPoint;
use rakata_core::{ResRef, StrRef};
use rakata_formats::{
    gff_schema::{FieldLife, FieldSchema, GffSchema, GffType},
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffStruct,
    GffValue,
};
use thiserror::Error;

// =========================================================================
// Instance sub-types
// =========================================================================

/// The two forms an object list in a `GIT` can take.
///
/// `UseTemplates` decides which, for every object list at once. A module's
/// static `.git` sets it to `1`: each element is a sparse placement carrying
/// a `TemplateResRef`, and the engine loads the matching blueprint and
/// overlays the instance fields the element holds. A savegame `GIT` leaves it
/// at `0`, and each element is a full self-contained snapshot read field by
/// field, with no template to resolve. A field missing from a saved element
/// falls back to the engine's hardcoded default rather than to a blueprint
/// value.
///
/// The flag is not kept as a separate field on [`Git`], because it describes
/// exactly this choice and storing both would let them disagree.
///
/// # Three lists are not one of these
///
/// Waypoints, because `LoadWaypoints` ignores `UseTemplates` and always
/// reads inline data, so there is nothing to select between. Area effects,
/// because no loader in the binary opens a template for one, so that list is
/// only ever the saved form. Encounters, because their saved field set is
/// not modelled yet; see [`Git::encounters`] for why.
#[derive(Debug, Clone, PartialEq)]
pub enum GitObjects<S, T> {
    /// `UseTemplates = 1`: sparse placements referencing blueprints.
    Static(Vec<S>),
    /// `UseTemplates = 0`: full snapshots, as a savegame stores them.
    Saved(Vec<T>),
}

impl<S, T> Default for GitObjects<S, T> {
    /// Matches the engine's loader default of `0` for an absent
    /// `UseTemplates`.
    fn default() -> Self {
        Self::Saved(Vec::new())
    }
}

impl<S, T> GitObjects<S, T> {
    /// Returns whether this list references blueprints rather than carrying
    /// snapshots, which is what `UseTemplates` records.
    pub fn uses_templates(&self) -> bool {
        matches!(self, Self::Static(_))
    }

    /// Returns the number of entries, whichever form they take.
    pub fn len(&self) -> usize {
        match self {
            Self::Static(entries) => entries.len(),
            Self::Saved(entries) => entries.len(),
        }
    }

    /// Returns whether the list holds no entries.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns the static placements, or `None` when the list is saved content.
    pub fn as_static(&self) -> Option<&[S]> {
        match self {
            Self::Static(entries) => Some(entries),
            Self::Saved(_) => None,
        }
    }

    /// Returns the saved snapshots, or `None` when the list is static content.
    pub fn as_saved(&self) -> Option<&[T]> {
        match self {
            Self::Saved(entries) => Some(entries),
            Self::Static(_) => None,
        }
    }

    /// Mutable view of the static placements, or `None` for saved content.
    pub fn as_static_mut(&mut self) -> Option<&mut Vec<S>> {
        match self {
            Self::Static(entries) => Some(entries),
            Self::Saved(_) => None,
        }
    }

    /// Mutable view of the saved snapshots, or `None` for static content.
    pub fn as_saved_mut(&mut self) -> Option<&mut Vec<T>> {
        match self {
            Self::Saved(entries) => Some(entries),
            Self::Static(_) => None,
        }
    }
}

/// The engine-wide `OBJECT_INVALID` placeholder, which is what an object that
/// has not been assigned a runtime id carries.
///
/// Zero is a perfectly valid object id, so it is the wrong stand-in for
/// "unassigned": defaulting there claims a placement refers to whichever
/// object the engine numbered first.
const OBJECT_INVALID: u32 = 0x7F00_0000;

/// Reads a runtime `ObjectId`, falling back to [`OBJECT_INVALID`].
///
/// Every GIT object type shares this default, and reading it through one
/// helper is what stops the next type added from picking zero again.
///
/// Note that the `Default` impls derived on these types still produce zero for
/// the field, so `T::default()` and `T` read from an empty struct disagree.
/// Nine near-identical hand-written `Default` impls is the wrong way to close
/// that, since `ObjectId` is the most obvious candidate in the file for the
/// shared-block extraction, and a block carries one `Default` for all of them.
fn object_id_or_invalid(s: &GffStruct) -> u32 {
    get_u32(s, "ObjectId").unwrap_or(OBJECT_INVALID)
}

/// A `Creature List` in either of its two forms.
pub type GitCreatures = GitObjects<GitCreature, SavedCreature>;

/// A `Door List` in either of its two forms.
pub type GitDoors = GitObjects<GitDoor, SavedDoor>;

/// A `Placeable List` in either of its two forms.
pub type GitPlaceables = GitObjects<GitPlaceable, SavedPlaceable>;

/// A `List` of loose area items in either of its two forms.
pub type GitItems = GitObjects<GitItem, SavedItem>;

/// A `SoundList` in either of its two forms.
pub type GitSounds = GitObjects<GitSound, SavedSound>;

/// A `StoreList` in either of its two forms.
pub type GitStores = GitObjects<GitStore, SavedStore>;

/// A `TriggerList` in either of its two forms.
pub type GitTriggers = GitObjects<GitTrigger, SavedTrigger>;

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
    /// Runtime object ID (`ObjectId`). Save-game only.
    pub object_id: u32,
}

impl GitCreature {
    fn from_gff_struct(s: &GffStruct) -> Self {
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

    fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(4);
        upsert_field(
            &mut s,
            "TemplateResRef",
            GffValue::ResRef(self.template_resref),
        );
        upsert_field(&mut s, "XPosition", GffValue::Single(self.x_position));
        upsert_field(&mut s, "YPosition", GffValue::Single(self.y_position));
        upsert_field(&mut s, "ZPosition", GffValue::Single(self.z_position));
        upsert_field(&mut s, "XOrientation", GffValue::Single(self.x_orientation));
        upsert_field(&mut s, "YOrientation", GffValue::Single(self.y_orientation));
        upsert_field(&mut s, "ZOrientation", GffValue::Single(self.z_orientation));
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id));
        s
    }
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
    pub object_id: u32,
}

impl GitItem {
    fn from_gff_struct(s: &GffStruct) -> Self {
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

    fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        upsert_field(
            &mut s,
            "TemplateResRef",
            GffValue::ResRef(self.template_resref),
        );
        upsert_field(&mut s, "XPosition", GffValue::Single(self.x_position));
        upsert_field(&mut s, "YPosition", GffValue::Single(self.y_position));
        upsert_field(&mut s, "ZPosition", GffValue::Single(self.z_position));
        upsert_field(&mut s, "XOrientation", GffValue::Single(self.x_orientation));
        upsert_field(&mut s, "YOrientation", GffValue::Single(self.y_orientation));
        upsert_field(&mut s, "ZOrientation", GffValue::Single(self.z_orientation));
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id));
        s
    }
}

/// A door instance placed in the area (struct type 8).
///
/// Doors use `Bearing` for orientation and `X`/`Y`/`Z` for position (not
/// `XPosition`/`YPosition`/`ZPosition`).
///
/// Unlike [`GitWaypoint`], a static door placement genuinely does resolve its
/// `TemplateResRef` against a `.utd` blueprint, and it carries the same
/// transition group a trigger does. This type modelled neither for a while,
/// which meant round-tripping any vanilla module returned doors with no
/// blueprint to instantiate from and no tag to reference. See
/// `docs/src/formats/gff/utd.md`'s "Save versus Template Load Paths".
///
/// ## `Tag` is dead here, and deliberately unmodelled
///
/// Every door placement in a real install carries a `Tag`, with a real value,
/// and the engine does not read it. A templated door takes its tag from the
/// `.utd` blueprint, and there is no overlay: the placement's copy has no way
/// to win. Same label and same concept as the blueprint's live one, which is
/// exactly why it needs saying. A field being read somewhere is not evidence
/// about this copy.
///
/// That makes it a modder trap rather than a harmless leftover. Set it on a
/// placement expecting that door to answer to the new tag and nothing
/// happens, silently. It belongs in a Phase 1 rule on the raw tree, which is
/// where a dead field can be reported instead of quietly dropped.
///
/// A consequence worth its own rule: two placements sharing a blueprint get
/// the same tag, so a tag-based script reference to either breaks. Vanilla
/// gives every door its own blueprint and never trips it. Filed as #46.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitDoor {
    /// Template resref (`TemplateResRef`), resolved against a `.utd`.
    pub template_resref: ResRef,
    /// Facing angle in radians (`Bearing`).
    pub bearing: f32,
    /// X position (`X`).
    pub x: f32,
    /// Y position (`Y`).
    pub y: f32,
    /// Z position (`Z`).
    pub z: f32,
    /// Destination module for a transition door (`LinkedToModule`).
    pub linked_to_module: ResRef,
    /// Destination object tag within that module (`LinkedTo`).
    pub linked_to: String,
    /// What [`Self::linked_to`] names (`LinkedToFlags`).
    pub linked_to_flags: u8,
    /// Player-facing name of the destination (`TransitionDestin`).
    pub transition_destination: GffLocalizedString,
    /// Runtime object ID (`ObjectId`). Save-game only.
    pub object_id: u32,
}

impl GitDoor {
    fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            template_resref: get_resref(s, "TemplateResRef").unwrap_or_default(),
            bearing: get_f32(s, "Bearing").unwrap_or(0.0),
            x: get_f32(s, "X").unwrap_or(0.0),
            y: get_f32(s, "Y").unwrap_or(0.0),
            z: get_f32(s, "Z").unwrap_or(0.0),
            linked_to_module: get_resref(s, "LinkedToModule").unwrap_or_default(),
            linked_to: get_string(s, "LinkedTo").unwrap_or_default(),
            linked_to_flags: get_u8(s, "LinkedToFlags").unwrap_or(0),
            transition_destination: get_locstring(s, "TransitionDestin")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            object_id: object_id_or_invalid(s),
        }
    }

    fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(8);
        upsert_field(
            &mut s,
            "TemplateResRef",
            GffValue::ResRef(self.template_resref),
        );
        upsert_field(&mut s, "Bearing", GffValue::Single(self.bearing));
        upsert_field(&mut s, "X", GffValue::Single(self.x));
        upsert_field(&mut s, "Y", GffValue::Single(self.y));
        upsert_field(&mut s, "Z", GffValue::Single(self.z));
        upsert_field(
            &mut s,
            "LinkedToModule",
            GffValue::ResRef(self.linked_to_module),
        );
        upsert_field(&mut s, "LinkedTo", GffValue::String(self.linked_to.clone()));
        upsert_field(
            &mut s,
            "LinkedToFlags",
            GffValue::UInt8(self.linked_to_flags),
        );
        upsert_field(
            &mut s,
            "TransitionDestin",
            GffValue::LocalizedString(self.transition_destination.clone()),
        );
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id));
        s
    }
}

/// A placeable instance placed in the area (struct type 9).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitPlaceable {
    /// Template resref (`TemplateResRef`).
    pub template_resref: ResRef,
    /// Facing angle in radians (`Bearing`).
    pub bearing: f32,
    /// X position (`X`).
    pub x: f32,
    /// Y position (`Y`).
    pub y: f32,
    /// Z position (`Z`).
    pub z: f32,
    /// Runtime object ID (`ObjectId`). Save-game only.
    pub object_id: u32,
}

impl GitPlaceable {
    fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            template_resref: get_resref(s, "TemplateResRef").unwrap_or_default(),
            bearing: get_f32(s, "Bearing").unwrap_or(0.0),
            x: get_f32(s, "X").unwrap_or(0.0),
            y: get_f32(s, "Y").unwrap_or(0.0),
            z: get_f32(s, "Z").unwrap_or(0.0),
            object_id: object_id_or_invalid(s),
        }
    }

    fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(9);
        upsert_field(
            &mut s,
            "TemplateResRef",
            GffValue::ResRef(self.template_resref),
        );
        upsert_field(&mut s, "Bearing", GffValue::Single(self.bearing));
        upsert_field(&mut s, "X", GffValue::Single(self.x));
        upsert_field(&mut s, "Y", GffValue::Single(self.y));
        upsert_field(&mut s, "Z", GffValue::Single(self.z));
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id));
        s
    }
}

/// A waypoint placed in the area (struct type 5).
///
/// Waypoints are the one object list with a single form. `LoadWaypoints`
/// ignores `UseTemplates` and always reads inline data, so there is no
/// static / saved split here and [`Git::waypoints`] is a plain [`Vec`].
///
/// ## `TemplateResRef` is dead here, and deliberately unmodelled
///
/// Every waypoint in a real install carries a `TemplateResRef`, and nothing
/// reads it. No waypoint load path looks the label up under any name,
/// including the script-spawn fallback, where the resref comes from the
/// script's own `CreateObject` argument rather than from the file. Unlike
/// [`GitDoor`], a waypoint placement never resolves a blueprint.
///
/// Present in every file is not a reason to model it. The projection rule has
/// no prevalence threshold: a field the engine ignores is one the typed view
/// can drop however common it is, and callers needing byte fidelity work with
/// the raw [`Gff`] tree. Modelling it would also invite a resref-existence
/// check on a name nothing opens, which is the concrete cost of treating
/// prevalence as significance.
///
/// ## `LinkedTo` is dead here too
///
/// The transition group belongs to doors and triggers. A waypoint cannot
/// carry the player anywhere, so a destination tag on one names a target for
/// a transition that will never fire. Every waypoint in a real install
/// carries the label and every one of them leaves it empty, which is what a
/// field the toolset writes and nothing consumes looks like.
///
/// `Tag`, in contrast, is live and modelled. A waypoint is always inline with
/// no blueprint behind it, so unlike [`GitDoor`] there is no second copy for
/// the placement's to lose to.
///
/// A map note is one value rather than a flag plus two optionals: across
/// every waypoint in the fixture saves, `HasMapNote` is set exactly when
/// `MapNote` is present, so the states where they disagree cannot occur and
/// are not worth being able to build.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitWaypoint {
    /// Object tag (`Tag`).
    pub tag: String,
    /// Runtime object ID (`ObjectId`).
    pub object_id: u32,
    /// Displayed name (`LocalizedName`).
    pub localized_name: GffLocalizedString,
    /// Accepts scripted commands (`Commandable`).
    pub commandable: bool,
    /// Map note, when this waypoint carries one.
    pub map_note: Option<GitMapNote>,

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

/// The map note a waypoint carries, if it carries one.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitMapNote {
    /// Note text (`MapNote`).
    pub text: GffLocalizedString,
    /// Whether the note shows on the map right now (`MapNoteEnabled`).
    pub enabled: bool,
}

impl GitWaypoint {
    /// Reads one `WaypointList` element.
    pub fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            tag: get_string(s, "Tag").unwrap_or_default(),
            object_id: object_id_or_invalid(s),
            localized_name: get_locstring(s, "LocalizedName")
                .cloned()
                .unwrap_or_default(),
            commandable: get_bool(s, "Commandable").unwrap_or(false),
            // Keyed off the text, not the flag: a waypoint with no MapNote
            // has nothing to show whatever HasMapNote claims.
            map_note: get_locstring(s, "MapNote").cloned().map(|text| GitMapNote {
                text,
                enabled: get_bool(s, "MapNoteEnabled").unwrap_or(false),
            }),

            x_position: get_f32(s, "XPosition").unwrap_or(0.0),
            y_position: get_f32(s, "YPosition").unwrap_or(0.0),
            z_position: get_f32(s, "ZPosition").unwrap_or(0.0),
            x_orientation: get_f32(s, "XOrientation").unwrap_or(0.0),
            y_orientation: get_f32(s, "YOrientation").unwrap_or(0.0),
            z_orientation: get_f32(s, "ZOrientation").unwrap_or(0.0),
        }
    }

    /// Writes this waypoint back into a `WaypointList` element.
    pub fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(5);
        upsert_field(&mut s, "Tag", GffValue::String(self.tag.clone()));
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id));
        upsert_field(
            &mut s,
            "LocalizedName",
            GffValue::LocalizedString(self.localized_name.clone()),
        );
        upsert_field(
            &mut s,
            "Commandable",
            GffValue::UInt8(self.commandable.into()),
        );

        upsert_field(
            &mut s,
            "HasMapNote",
            GffValue::UInt8(self.map_note.is_some().into()),
        );
        if let Some(note) = &self.map_note {
            upsert_field(
                &mut s,
                "MapNote",
                GffValue::LocalizedString(note.text.clone()),
            );
            upsert_field(
                &mut s,
                "MapNoteEnabled",
                GffValue::UInt8(note.enabled.into()),
            );
        }

        upsert_field(&mut s, "XPosition", GffValue::Single(self.x_position));
        upsert_field(&mut s, "YPosition", GffValue::Single(self.y_position));
        upsert_field(&mut s, "ZPosition", GffValue::Single(self.z_position));
        upsert_field(&mut s, "XOrientation", GffValue::Single(self.x_orientation));
        upsert_field(&mut s, "YOrientation", GffValue::Single(self.y_orientation));
        upsert_field(&mut s, "ZOrientation", GffValue::Single(self.z_orientation));
        s
    }
}

/// A sound instance placed in the area (struct type 6).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitSound {
    /// Template resref (`TemplateResRef`).
    pub template_resref: ResRef,
    /// Generated type (`GeneratedType`). Values > 255 are truncated and wrapped to an 8-bit byte on save by the engine.
    pub generated_type: u32,
    /// X position (`XPosition`).
    pub x_position: f32,
    /// Y position (`YPosition`).
    pub y_position: f32,
    /// Z position (`ZPosition`).
    pub z_position: f32,
    /// Runtime object ID (`ObjectId`). Save-game only.
    pub object_id: u32,
}

impl GitSound {
    fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            template_resref: get_resref(s, "TemplateResRef").unwrap_or_default(),
            generated_type: get_u32(s, "GeneratedType").unwrap_or(0),
            x_position: get_f32(s, "XPosition").unwrap_or(0.0),
            y_position: get_f32(s, "YPosition").unwrap_or(0.0),
            z_position: get_f32(s, "ZPosition").unwrap_or(0.0),
            object_id: object_id_or_invalid(s),
        }
    }

    fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(6);
        upsert_field(
            &mut s,
            "TemplateResRef",
            GffValue::ResRef(self.template_resref),
        );
        upsert_field(
            &mut s,
            "GeneratedType",
            GffValue::UInt32(self.generated_type),
        );
        upsert_field(&mut s, "XPosition", GffValue::Single(self.x_position));
        upsert_field(&mut s, "YPosition", GffValue::Single(self.y_position));
        upsert_field(&mut s, "ZPosition", GffValue::Single(self.z_position));
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id));
        s
    }
}

/// A trigger instance placed in the area (struct type 1).
///
/// Triggers carry geometry (vertex polygon) and optional area-transition
/// fields (`LinkedToModule`, `LinkedTo`, `LinkedToFlags`,
/// `TransitionDestination`).
///
/// ## `Tag` is dead here, and deliberately unmodelled
///
/// Every trigger placement that carries a `Tag` carries a real value, and the
/// engine does not read it at this path: a templated trigger takes its tag
/// from the `.utt` blueprint, with no overlay from the placement. Same
/// situation as [`GitDoor`], and the same trap. Setting it on a placement
/// looks like renaming that trigger and changes nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct GitTrigger {
    /// Template resref (`TemplateResRef`).
    pub template_resref: ResRef,
    /// Linked module resref (`LinkedToModule`). Area transition target.
    pub linked_to_module: ResRef,
    /// Transition destination text (`TransitionDestin`, truncated from
    /// `TransitionDestination` by the 16-byte GFF label limit).
    pub transition_destination: GffLocalizedString,
    /// Linked-to tag (`LinkedTo`). Waypoint tag in the target module.
    pub linked_to: String,
    /// Linked-to flags (`LinkedToFlags`).
    pub linked_to_flags: u8,
    /// X position (`XPosition`).
    pub x_position: f32,
    /// Y position (`YPosition`).
    pub y_position: f32,
    /// Z position (`ZPosition`).
    pub z_position: f32,
    /// X orientation (`XOrientation`).
    ///
    /// Every trigger in a retail install leaves the three orientation fields
    /// at zero, which is why they went unnoticed while the other object types
    /// got theirs. A trigger's shape comes from [`Self::geometry`], so
    /// rotating one is not something vanilla content ever needed. That says
    /// nothing about a mod that does.
    pub x_orientation: f32,
    /// Y orientation (`YOrientation`).
    pub y_orientation: f32,
    /// Z orientation (`ZOrientation`).
    pub z_orientation: f32,
    /// Geometry polygon vertices (`Geometry`).
    pub geometry: Vec<GitTriggerPoint>,
    /// Runtime object ID (`ObjectId`). Save-game only.
    pub object_id: u32,
}

impl Default for GitTrigger {
    fn default() -> Self {
        Self {
            template_resref: ResRef::blank(),
            linked_to_module: ResRef::blank(),
            transition_destination: GffLocalizedString::new(StrRef::invalid()),
            linked_to: String::new(),
            linked_to_flags: 0,
            x_position: 0.0,
            y_position: 0.0,
            z_position: 0.0,
            x_orientation: 0.0,
            y_orientation: 0.0,
            z_orientation: 0.0,
            geometry: Vec::new(),
            object_id: 0,
        }
    }
}

impl GitTrigger {
    fn from_gff_struct(s: &GffStruct) -> Self {
        let geometry = match s.field("Geometry") {
            Some(GffValue::List(elements)) => elements
                .iter()
                .map(GitTriggerPoint::from_gff_struct)
                .collect(),
            _ => Vec::new(),
        };

        Self {
            template_resref: get_resref(s, "TemplateResRef").unwrap_or_default(),
            linked_to_module: get_resref(s, "LinkedToModule").unwrap_or_default(),
            transition_destination: get_locstring(s, "TransitionDestin")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            linked_to: get_string(s, "LinkedTo").unwrap_or_default(),
            linked_to_flags: get_u8(s, "LinkedToFlags").unwrap_or(0),
            x_position: get_f32(s, "XPosition").unwrap_or(0.0),
            y_position: get_f32(s, "YPosition").unwrap_or(0.0),
            z_position: get_f32(s, "ZPosition").unwrap_or(0.0),
            x_orientation: get_f32(s, "XOrientation").unwrap_or(0.0),
            y_orientation: get_f32(s, "YOrientation").unwrap_or(0.0),
            z_orientation: get_f32(s, "ZOrientation").unwrap_or(0.0),
            geometry,
            object_id: object_id_or_invalid(s),
        }
    }

    fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(1);
        upsert_field(
            &mut s,
            "TemplateResRef",
            GffValue::ResRef(self.template_resref),
        );
        upsert_field(
            &mut s,
            "LinkedToModule",
            GffValue::ResRef(self.linked_to_module),
        );
        upsert_field(
            &mut s,
            "TransitionDestin",
            GffValue::LocalizedString(self.transition_destination.clone()),
        );
        upsert_field(&mut s, "LinkedTo", GffValue::String(self.linked_to.clone()));
        upsert_field(
            &mut s,
            "LinkedToFlags",
            GffValue::UInt8(self.linked_to_flags),
        );
        upsert_field(&mut s, "XPosition", GffValue::Single(self.x_position));
        upsert_field(&mut s, "YPosition", GffValue::Single(self.y_position));
        upsert_field(&mut s, "ZPosition", GffValue::Single(self.z_position));
        upsert_field(&mut s, "XOrientation", GffValue::Single(self.x_orientation));
        upsert_field(&mut s, "YOrientation", GffValue::Single(self.y_orientation));
        upsert_field(&mut s, "ZOrientation", GffValue::Single(self.z_orientation));
        let geom_structs: Vec<GffStruct> =
            self.geometry.iter().map(|p| p.to_gff_struct()).collect();
        upsert_field(&mut s, "Geometry", GffValue::List(geom_structs));
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id));
        s
    }
}

/// A store instance placed in the area (struct type 0xb).
///
/// Stores use `ResRef` (not `TemplateResRef`) for the template reference.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitStore {
    /// Template resref (`ResRef`). Note the non-standard field name.
    pub resref: ResRef,
    /// X orientation (`XOrientation`).
    pub x_orientation: f32,
    /// Y orientation (`YOrientation`).
    pub y_orientation: f32,
    /// Z orientation (`ZOrientation`).
    pub z_orientation: f32,
    /// X position (`XPosition`).
    pub x_position: f32,
    /// Y position (`YPosition`).
    pub y_position: f32,
    /// Z position (`ZPosition`).
    pub z_position: f32,
    /// Runtime object ID (`ObjectId`). Save-game only.
    pub object_id: u32,
}

impl GitStore {
    fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            resref: get_resref(s, "ResRef").unwrap_or_default(),
            x_orientation: get_f32(s, "XOrientation").unwrap_or(0.0),
            y_orientation: get_f32(s, "YOrientation").unwrap_or(0.0),
            z_orientation: get_f32(s, "ZOrientation").unwrap_or(0.0),
            x_position: get_f32(s, "XPosition").unwrap_or(0.0),
            y_position: get_f32(s, "YPosition").unwrap_or(0.0),
            z_position: get_f32(s, "ZPosition").unwrap_or(0.0),
            object_id: object_id_or_invalid(s),
        }
    }

    fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(11);
        upsert_field(&mut s, "ResRef", GffValue::ResRef(self.resref));
        upsert_field(&mut s, "XOrientation", GffValue::Single(self.x_orientation));
        upsert_field(&mut s, "YOrientation", GffValue::Single(self.y_orientation));
        upsert_field(&mut s, "ZOrientation", GffValue::Single(self.z_orientation));
        upsert_field(&mut s, "XPosition", GffValue::Single(self.x_position));
        upsert_field(&mut s, "YPosition", GffValue::Single(self.y_position));
        upsert_field(&mut s, "ZPosition", GffValue::Single(self.z_position));
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id));
        s
    }
}

/// A vertex in an encounter geometry polygon (`X`/`Y`/`Z`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitEncounterPoint {
    /// X coordinate (`X`).
    pub x: f32,
    /// Y coordinate (`Y`).
    pub y: f32,
    /// Z coordinate (`Z`).
    pub z: f32,
}

impl GitEncounterPoint {
    fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            x: get_f32(s, "X").unwrap_or(0.0),
            y: get_f32(s, "Y").unwrap_or(0.0),
            z: get_f32(s, "Z").unwrap_or(0.0),
        }
    }

    fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        upsert_field(&mut s, "X", GffValue::Single(self.x));
        upsert_field(&mut s, "Y", GffValue::Single(self.y));
        upsert_field(&mut s, "Z", GffValue::Single(self.z));
        s
    }
}

/// A spawn point within an encounter (`X`/`Y`/`Z`/`Orientation`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitSpawnPoint {
    /// X coordinate (`X`).
    pub x: f32,
    /// Y coordinate (`Y`).
    pub y: f32,
    /// Z coordinate (`Z`).
    pub z: f32,
    /// Facing angle (`Orientation`).
    pub orientation: f32,
}

impl GitSpawnPoint {
    fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            x: get_f32(s, "X").unwrap_or(0.0),
            y: get_f32(s, "Y").unwrap_or(0.0),
            z: get_f32(s, "Z").unwrap_or(0.0),
            orientation: get_f32(s, "Orientation").unwrap_or(0.0),
        }
    }

    fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        upsert_field(&mut s, "X", GffValue::Single(self.x));
        upsert_field(&mut s, "Y", GffValue::Single(self.y));
        upsert_field(&mut s, "Z", GffValue::Single(self.z));
        upsert_field(&mut s, "Orientation", GffValue::Single(self.orientation));
        s
    }
}

/// An encounter instance placed in the area (struct type 7).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitEncounter {
    /// Template resref (`TemplateResRef`).
    pub template_resref: ResRef,
    /// X position (`XPosition`).
    pub x_position: f32,
    /// Y position (`YPosition`).
    pub y_position: f32,
    /// Z position (`ZPosition`).
    pub z_position: f32,
    /// Geometry polygon vertices (`Geometry`).
    pub geometry: Vec<GitEncounterPoint>,
    /// Spawn point list (`SpawnPointList`).
    pub spawn_points: Vec<GitSpawnPoint>,
    /// Runtime object ID (`ObjectId`). Save-game only.
    pub object_id: u32,
}

impl GitEncounter {
    fn from_gff_struct(s: &GffStruct) -> Self {
        let geometry = match s.field("Geometry") {
            Some(GffValue::List(elements)) => elements
                .iter()
                .map(GitEncounterPoint::from_gff_struct)
                .collect(),
            _ => Vec::new(),
        };

        let spawn_points = match s.field("SpawnPointList") {
            Some(GffValue::List(elements)) => elements
                .iter()
                .map(GitSpawnPoint::from_gff_struct)
                .collect(),
            _ => Vec::new(),
        };

        Self {
            template_resref: get_resref(s, "TemplateResRef").unwrap_or_default(),
            x_position: get_f32(s, "XPosition").unwrap_or(0.0),
            y_position: get_f32(s, "YPosition").unwrap_or(0.0),
            z_position: get_f32(s, "ZPosition").unwrap_or(0.0),
            geometry,
            spawn_points,
            object_id: object_id_or_invalid(s),
        }
    }

    fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(7);
        upsert_field(
            &mut s,
            "TemplateResRef",
            GffValue::ResRef(self.template_resref),
        );
        upsert_field(&mut s, "XPosition", GffValue::Single(self.x_position));
        upsert_field(&mut s, "YPosition", GffValue::Single(self.y_position));
        upsert_field(&mut s, "ZPosition", GffValue::Single(self.z_position));
        let geom_structs: Vec<GffStruct> =
            self.geometry.iter().map(|p| p.to_gff_struct()).collect();
        upsert_field(&mut s, "Geometry", GffValue::List(geom_structs));
        let spawn_structs: Vec<GffStruct> = self
            .spawn_points
            .iter()
            .map(|sp| sp.to_gff_struct())
            .collect();
        upsert_field(&mut s, "SpawnPointList", GffValue::List(spawn_structs));
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id));
        s
    }
}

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
/// [`Git::area_effects`] is a plain [`Vec`] rather than a [`GitObjects`].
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
    pub object_id: u32,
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
    fn from_gff_struct(s: &GffStruct) -> Self {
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

    fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(13);

        upsert_field(&mut s, "Tag", GffValue::String(self.tag.clone()));
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id));
        upsert_field(&mut s, "AreaEffectId", GffValue::Int32(self.area_effect_id));
        upsert_field(&mut s, "SpellId", GffValue::UInt32(self.spell_id));
        upsert_field(&mut s, "SpellSaveDC", GffValue::Int32(self.spell_save_dc));
        upsert_field(&mut s, "SpellLevel", GffValue::Int32(self.spell_level));
        upsert_field(
            &mut s,
            "MetaMagicType",
            GffValue::UInt8(self.meta_magic_type),
        );

        // Only the fields the loader would read back for this shape. A
        // circle with a Width would be a field the engine never wrote.
        match &self.shape {
            GitAreaEffectShape::Circle { radius } => {
                upsert_field(&mut s, "Shape", GffValue::UInt8(0));
                upsert_field(&mut s, "Radius", GffValue::Single(*radius));
            }
            GitAreaEffectShape::Rectangle { length, width } => {
                upsert_field(&mut s, "Shape", GffValue::UInt8(1));
                upsert_field(&mut s, "Length", GffValue::Single(*length));
                upsert_field(&mut s, "Width", GffValue::Single(*width));
            }
            GitAreaEffectShape::None(raw) => {
                upsert_field(&mut s, "Shape", GffValue::UInt8(*raw));
            }
        }

        upsert_field(&mut s, "CreatorId", GffValue::UInt32(self.creator_id));
        upsert_field(
            &mut s,
            "LinkedToObject",
            GffValue::UInt32(self.linked_to_object),
        );
        upsert_field(&mut s, "LastEntered", GffValue::UInt32(self.last_entered));
        upsert_field(&mut s, "LastLeft", GffValue::UInt32(self.last_left));

        upsert_field(&mut s, "Duration", GffValue::UInt32(self.duration));
        upsert_field(&mut s, "DurationType", GffValue::UInt8(self.duration_type));
        upsert_field(
            &mut s,
            "LastHrtbtDay",
            GffValue::UInt32(self.last_heartbeat_day),
        );
        upsert_field(
            &mut s,
            "LastHrtbtTime",
            GffValue::UInt32(self.last_heartbeat_time),
        );

        upsert_field(&mut s, "PositionX", GffValue::Single(self.position_x));
        upsert_field(&mut s, "PositionY", GffValue::Single(self.position_y));
        upsert_field(&mut s, "PositionZ", GffValue::Single(self.position_z));
        upsert_field(&mut s, "OrientationX", GffValue::Single(self.orientation_x));
        upsert_field(&mut s, "OrientationY", GffValue::Single(self.orientation_y));
        upsert_field(&mut s, "OrientationZ", GffValue::Single(self.orientation_z));

        // The engine writes these four and no loader reads them back, so a
        // restored effect never fires them again. They are written anyway to
        // match what the engine's own writer produces.
        upsert_field(&mut s, "OnHeartbeat", GffValue::ResRef(self.on_heartbeat));
        upsert_field(
            &mut s,
            "OnUserDefined",
            GffValue::ResRef(self.on_user_defined),
        );
        upsert_field(&mut s, "OnObjEnter", GffValue::ResRef(self.on_obj_enter));
        upsert_field(&mut s, "OnObjExit", GffValue::ResRef(self.on_obj_exit));

        s
    }
}

// =========================================================================
// Non-instance sub-types
// =========================================================================

/// Area-level properties (music, ambient sound, stealth XP, fog).
///
/// This is a single `Struct` in the GIT root (field label `AreaProperties`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitAreaProperties {
    /// Unescapable flag (`Unescapable`).
    pub unescapable: bool,
    /// Stealth XP maximum (`StealthXPMax`).
    pub stealth_xp_max: u32,
    /// Current stealth XP count (`StealthXPCurrent`). Save-game state. Natively clamped by the engine to not exceed `StealthXPMax`.
    pub stealth_xp_current: u32,
    /// Stealth XP loss per detection (`StealthXPLoss`).
    pub stealth_xp_loss: u32,
    /// Stealth XP enabled flag (`StealthXPEnabled`).
    pub stealth_xp_enabled: bool,
    /// Transition pending flag (`TransPending`). Save-game state.
    pub trans_pending: bool,
    /// Pending transition next ID (`TransPendNextID`). Save-game state.
    pub trans_pend_next_id: u8,
    /// Pending transition current ID (`TransPendCurrID`). Save-game state.
    pub trans_pend_curr_id: u8,
    /// Sun/fog color packed as RGBA (`SunFogColor`).
    pub sun_fog_color: u32,
    /// Music delay in ms (`MusicDelay`).
    pub music_delay: i32,
    /// Daytime music track ID (`MusicDay`). References ambientmusic.2da.
    pub music_day: i32,
    /// Night-time music track ID (`MusicNight`). References ambientmusic.2da.
    pub music_night: i32,
    /// Battle music track ID (`MusicBattle`). References ambientmusic.2da.
    pub music_battle: i32,
    /// Daytime ambient sound ID (`AmbientSndDay`). References ambientsound.2da.
    pub ambient_snd_day: i32,
    /// Night-time ambient sound ID (`AmbientSndNight`). References ambientsound.2da.
    pub ambient_snd_night: i32,
    /// Daytime ambient sound volume (`AmbientSndDayVol`). Values outside 0-255 are truncated and wrapped to an 8-bit byte.
    pub ambient_snd_day_vol: i32,
    /// Night-time ambient sound volume (`AmbientSndNitVol`). Values outside 0-255 are truncated and wrapped to an 8-bit byte.
    pub ambient_snd_nit_vol: i32,
}

impl GitAreaProperties {
    fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            unescapable: get_bool(s, "Unescapable").unwrap_or(false),
            stealth_xp_max: get_u32(s, "StealthXPMax").unwrap_or(0),
            stealth_xp_current: get_u32(s, "StealthXPCurrent").unwrap_or(0),
            stealth_xp_loss: get_u32(s, "StealthXPLoss").unwrap_or(0),
            stealth_xp_enabled: get_bool(s, "StealthXPEnabled").unwrap_or(false),
            trans_pending: get_bool(s, "TransPending").unwrap_or(false),
            trans_pend_next_id: get_u8(s, "TransPendNextID").unwrap_or(0),
            trans_pend_curr_id: get_u8(s, "TransPendCurrID").unwrap_or(0),
            sun_fog_color: get_u32(s, "SunFogColor").unwrap_or(0),
            music_delay: get_i32(s, "MusicDelay").unwrap_or(0),
            music_day: get_i32(s, "MusicDay").unwrap_or(0),
            music_night: get_i32(s, "MusicNight").unwrap_or(0),
            music_battle: get_i32(s, "MusicBattle").unwrap_or(0),
            ambient_snd_day: get_i32(s, "AmbientSndDay").unwrap_or(0),
            ambient_snd_night: get_i32(s, "AmbientSndNight").unwrap_or(0),
            ambient_snd_day_vol: get_i32(s, "AmbientSndDayVol").unwrap_or(0),
            ambient_snd_nit_vol: get_i32(s, "AmbientSndNitVol").unwrap_or(0),
        }
    }

    fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        upsert_field(
            &mut s,
            "Unescapable",
            GffValue::UInt8(u8::from(self.unescapable)),
        );
        upsert_field(
            &mut s,
            "StealthXPMax",
            GffValue::UInt32(self.stealth_xp_max),
        );
        upsert_field(
            &mut s,
            "StealthXPCurrent",
            GffValue::UInt32(self.stealth_xp_current),
        );
        upsert_field(
            &mut s,
            "StealthXPLoss",
            GffValue::UInt32(self.stealth_xp_loss),
        );
        upsert_field(
            &mut s,
            "StealthXPEnabled",
            GffValue::UInt8(u8::from(self.stealth_xp_enabled)),
        );
        upsert_field(
            &mut s,
            "TransPending",
            GffValue::UInt8(u8::from(self.trans_pending)),
        );
        upsert_field(
            &mut s,
            "TransPendNextID",
            GffValue::UInt8(self.trans_pend_next_id),
        );
        upsert_field(
            &mut s,
            "TransPendCurrID",
            GffValue::UInt8(self.trans_pend_curr_id),
        );
        upsert_field(&mut s, "SunFogColor", GffValue::UInt32(self.sun_fog_color));
        upsert_field(&mut s, "MusicDelay", GffValue::Int32(self.music_delay));
        upsert_field(&mut s, "MusicDay", GffValue::Int32(self.music_day));
        upsert_field(&mut s, "MusicNight", GffValue::Int32(self.music_night));
        upsert_field(&mut s, "MusicBattle", GffValue::Int32(self.music_battle));
        upsert_field(
            &mut s,
            "AmbientSndDay",
            GffValue::Int32(self.ambient_snd_day),
        );
        upsert_field(
            &mut s,
            "AmbientSndNight",
            GffValue::Int32(self.ambient_snd_night),
        );
        upsert_field(
            &mut s,
            "AmbientSndDayVol",
            GffValue::Int32(self.ambient_snd_day_vol),
        );
        upsert_field(
            &mut s,
            "AmbientSndNitVol",
            GffValue::Int32(self.ambient_snd_nit_vol),
        );
        s
    }
}

/// A static camera entry in the area.
///
/// `Position` is a GFF Vector3 and `Orientation` is a GFF Quaternion (Vector4).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitCamera {
    /// Camera ID (`CameraID`).
    pub camera_id: i32,
    /// Position as GFF Vector3 (`Position`).
    pub position: [f32; 3],
    /// Orientation as GFF Quaternion (`Orientation`).
    pub orientation: [f32; 4],
    /// Pitch angle (`Pitch`).
    pub pitch: f32,
    /// Height offset (`Height`).
    pub height: f32,
    /// Field of view (`FieldOfView`, engine default 55.0).
    pub field_of_view: f32,
    /// Microphone range (`MicRange`).
    pub mic_range: f32,
}

impl GitCamera {
    fn from_gff_struct(s: &GffStruct) -> Self {
        let position = match s.field("Position") {
            Some(GffValue::Vector3(v)) => *v,
            _ => [0.0, 0.0, 0.0],
        };
        let orientation = match s.field("Orientation") {
            Some(GffValue::Vector4(v)) => *v,
            _ => [0.0, 0.0, 0.0, 1.0],
        };

        Self {
            camera_id: get_i32(s, "CameraID").unwrap_or(-1),
            position,
            orientation,
            pitch: get_f32(s, "Pitch").unwrap_or(0.0),
            height: get_f32(s, "Height").unwrap_or(0.0),
            field_of_view: get_f32(s, "FieldOfView").unwrap_or(55.0),
            mic_range: get_f32(s, "MicRange").unwrap_or(0.0),
        }
    }

    fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        upsert_field(&mut s, "CameraID", GffValue::Int32(self.camera_id));
        upsert_field(&mut s, "Position", GffValue::Vector3(self.position));
        upsert_field(&mut s, "Orientation", GffValue::Vector4(self.orientation));
        upsert_field(&mut s, "Pitch", GffValue::Single(self.pitch));
        upsert_field(&mut s, "Height", GffValue::Single(self.height));
        upsert_field(&mut s, "FieldOfView", GffValue::Single(self.field_of_view));
        upsert_field(&mut s, "MicRange", GffValue::Single(self.mic_range));
        s
    }
}

// =========================================================================
// Root GIT struct
// =========================================================================

/// Typed GIT model built from/to [`Gff`] data.
///
/// GIT is the area instance container. It places object instances by
/// referencing templates and providing position/orientation data. All
/// engine-read fields are typed; roundtrip is fully lossless for typed
/// fields.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Git {
    // --- Root scalars ---
    /// Current weather (`CurrentWeather`). If area is an interior, engine forcibly overrides to 0xFF.
    pub current_weather: u8,
    /// Weather started flag (`WeatherStarted`). If area is an interior, engine forcibly overrides to 0 (false).
    pub weather_started: bool,
    // --- Object instance lists (10) ---
    /// Creature instances (`Creature List`), in whichever form the file uses.
    ///
    /// The `UseTemplates` discriminator lives here rather than as a separate
    /// flag, so the two cannot disagree about what the list contains.
    pub creatures: GitCreatures,
    /// Item instances (`List`), in whichever form the file uses.
    pub items: GitItems,
    /// Door instances (`Door List`), in whichever form the file uses.
    pub doors: GitDoors,
    /// Placeable instances (`Placeable List`), in whichever form the file uses.
    pub placeables: GitPlaceables,
    /// Waypoint instances (`WaypointList`).
    pub waypoints: Vec<GitWaypoint>,
    /// Sound instances (`SoundList`), in whichever form the file uses.
    pub sounds: GitSounds,
    /// Trigger instances (`TriggerList`), in whichever form the file uses.
    pub triggers: GitTriggers,
    /// Store instances (`StoreList`), in whichever form the file uses.
    pub stores: GitStores,
    /// Encounter instances (`Encounter List`).
    ///
    /// Read as static placements whatever `UseTemplates` says, which is
    /// wrong for a savegame `GIT`: a saved encounter comes back with an
    /// empty `TemplateResRef` rather than its spawned state. Encounters are
    /// the one object list still in that position. They are held back
    /// because there is nothing to model them against: every save in
    /// `fixtures/saves/` has an empty `Encounter List`, and unlike area
    /// effects the engine's saved encounter field set is not written down in
    /// `docs/src/formats/gff/git.md` either. Modelling it from `LoadEncounters`
    /// alone would ship a field set with no way to check it.
    pub encounters: Vec<GitEncounter>,
    /// Area-of-effect instances (`AreaEffectList`).
    pub area_effects: Vec<GitAreaEffect>,

    // --- Nested structs ---
    /// Area-level properties (`AreaProperties`).
    pub area_properties: Option<GitAreaProperties>,

    // --- Camera list ---
    /// Static cameras (`CameraList`). Engine load failure occurs if array contains 51 or more entries.
    pub cameras: Vec<GitCamera>,
}

impl Git {
    /// Creates an empty GIT value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds typed GIT data from a parsed GFF container.
    pub fn from_gff(gff: &Gff) -> Result<Self, GitError> {
        if gff.file_type != *b"GIT " && gff.file_type != *b"GFF " {
            return Err(GitError::UnsupportedFileType(gff.file_type));
        }

        let root = &gff.root;

        fn read_list<T>(root: &GffStruct, label: &str, f: fn(&GffStruct) -> T) -> Vec<T> {
            match root.field(label) {
                Some(GffValue::List(elements)) => elements.iter().map(f).collect(),
                _ => Vec::new(),
            }
        }

        /// Reads one object list in whichever form `UseTemplates` selects.
        fn read_objects<S, T>(
            root: &GffStruct,
            label: &str,
            use_templates: bool,
            read_static: fn(&GffStruct) -> S,
            read_saved: fn(&GffStruct) -> T,
        ) -> GitObjects<S, T> {
            if use_templates {
                GitObjects::Static(read_list(root, label, read_static))
            } else {
                GitObjects::Saved(read_list(root, label, read_saved))
            }
        }

        let use_templates = get_bool(root, "UseTemplates").unwrap_or(false);

        let area_properties = match root.field("AreaProperties") {
            Some(GffValue::Struct(s)) => Some(GitAreaProperties::from_gff_struct(s)),
            _ => None,
        };

        Ok(Self {
            current_weather: get_u8(root, "CurrentWeather").unwrap_or(0),
            weather_started: get_bool(root, "WeatherStarted").unwrap_or(false),

            creatures: if get_bool(root, "UseTemplates").unwrap_or(false) {
                GitCreatures::Static(read_list(
                    root,
                    "Creature List",
                    GitCreature::from_gff_struct,
                ))
            } else {
                GitCreatures::Saved(read_list(root, "Creature List", SavedCreature::from_struct))
            },
            items: read_objects(
                root,
                "List",
                use_templates,
                GitItem::from_gff_struct,
                SavedItem::from_struct,
            ),
            doors: read_objects(
                root,
                "Door List",
                use_templates,
                GitDoor::from_gff_struct,
                SavedDoor::from_struct,
            ),
            placeables: read_objects(
                root,
                "Placeable List",
                use_templates,
                GitPlaceable::from_gff_struct,
                SavedPlaceable::from_struct,
            ),
            waypoints: read_list(root, "WaypointList", GitWaypoint::from_gff_struct),
            sounds: read_objects(
                root,
                "SoundList",
                use_templates,
                GitSound::from_gff_struct,
                SavedSound::from_struct,
            ),
            triggers: read_objects(
                root,
                "TriggerList",
                use_templates,
                GitTrigger::from_gff_struct,
                SavedTrigger::from_struct,
            ),
            stores: read_objects(
                root,
                "StoreList",
                use_templates,
                GitStore::from_gff_struct,
                SavedStore::from_struct,
            ),
            encounters: read_list(root, "Encounter List", GitEncounter::from_gff_struct),
            area_effects: read_list(root, "AreaEffectList", GitAreaEffect::from_gff_struct),

            area_properties,
            cameras: read_list(root, "CameraList", GitCamera::from_gff_struct),
        })
    }

    /// Converts this typed GIT value into a GFF container.
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);

        upsert_field(
            &mut root,
            "CurrentWeather",
            GffValue::UInt8(self.current_weather),
        );
        upsert_field(
            &mut root,
            "WeatherStarted",
            GffValue::UInt8(u8::from(self.weather_started)),
        );
        // A static module `.git` sets the flag; a savegame `GIT` omits it,
        // because `SaveGIT` never writes it and the loader defaults to 0.
        if self.creatures.uses_templates() {
            upsert_field(&mut root, "UseTemplates", GffValue::UInt8(1));
        }

        fn write_list<T>(root: &mut GffStruct, label: &str, items: &[T], f: fn(&T) -> GffStruct) {
            let structs: Vec<GffStruct> = items.iter().map(f).collect();
            upsert_field(root, label, GffValue::List(structs));
        }

        /// Writes one object list back in whichever form it holds.
        fn write_objects<S, T>(
            root: &mut GffStruct,
            label: &str,
            objects: &GitObjects<S, T>,
            write_static: fn(&S) -> GffStruct,
            write_saved: fn(&T, usize) -> GffStruct,
        ) {
            let structs: Vec<GffStruct> = match objects {
                GitObjects::Static(entries) => entries.iter().map(write_static).collect(),
                GitObjects::Saved(entries) => entries
                    .iter()
                    .enumerate()
                    .map(|(index, entry)| write_saved(entry, index))
                    .collect(),
            };
            upsert_field(root, label, GffValue::List(structs));
        }

        write_objects(
            &mut root,
            "Creature List",
            &self.creatures,
            GitCreature::to_gff_struct,
            SavedCreature::to_struct,
        );
        write_objects(
            &mut root,
            "List",
            &self.items,
            GitItem::to_gff_struct,
            SavedItem::to_struct,
        );
        write_objects(
            &mut root,
            "Door List",
            &self.doors,
            GitDoor::to_gff_struct,
            SavedDoor::to_struct,
        );
        write_objects(
            &mut root,
            "Placeable List",
            &self.placeables,
            GitPlaceable::to_gff_struct,
            SavedPlaceable::to_struct,
        );
        write_list(
            &mut root,
            "WaypointList",
            &self.waypoints,
            GitWaypoint::to_gff_struct,
        );
        write_objects(
            &mut root,
            "SoundList",
            &self.sounds,
            GitSound::to_gff_struct,
            SavedSound::to_struct,
        );
        write_objects(
            &mut root,
            "TriggerList",
            &self.triggers,
            GitTrigger::to_gff_struct,
            SavedTrigger::to_struct,
        );
        write_objects(
            &mut root,
            "StoreList",
            &self.stores,
            GitStore::to_gff_struct,
            SavedStore::to_struct,
        );
        write_list(
            &mut root,
            "Encounter List",
            &self.encounters,
            GitEncounter::to_gff_struct,
        );
        write_list(
            &mut root,
            "AreaEffectList",
            &self.area_effects,
            GitAreaEffect::to_gff_struct,
        );

        if let Some(ref ap) = self.area_properties {
            upsert_field(
                &mut root,
                "AreaProperties",
                GffValue::Struct(Box::new(ap.to_gff_struct())),
            );
        }

        write_list(
            &mut root,
            "CameraList",
            &self.cameras,
            GitCamera::to_gff_struct,
        );

        Gff::new(*b"GIT ", root)
    }
}

/// Errors produced while reading or writing typed GIT data.
#[derive(Debug, Error)]
pub enum GitError {
    /// Source file type is not supported by this parser.
    #[error("unsupported GIT file type: {0:?}")]
    UnsupportedFileType([u8; 4]),
    /// Underlying GFF parser/writer error.
    #[error(transparent)]
    Gff(#[from] GffBinaryError),
}

/// Reads typed GIT data from a reader at the current stream position.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_git<R: Read>(reader: &mut R) -> Result<Git, GitError> {
    let gff = read_gff(reader)?;
    Git::from_gff(&gff)
}

/// Reads typed GIT data directly from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_git_from_bytes(bytes: &[u8]) -> Result<Git, GitError> {
    let gff = read_gff_from_bytes(bytes)?;
    Git::from_gff(&gff)
}

/// Writes typed GIT data to an output writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, git))
)]
pub fn write_git<W: Write>(writer: &mut W, git: &Git) -> Result<(), GitError> {
    let gff = git.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Serializes typed GIT data into a byte vector.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(git)))]
pub fn write_git_to_vec(git: &Git) -> Result<Vec<u8>, GitError> {
    let mut cursor = Cursor::new(Vec::new());
    write_git(&mut cursor, git)?;
    Ok(cursor.into_inner())
}

// =========================================================================
// Leaf sub-schemas (no nested children)
// =========================================================================

/// GIT `Creature List` entry child schema (struct type 4).
static CREATURE_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "XPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "YPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ZPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "XOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "YOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ZOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
];

/// GIT `List` (item) entry child schema (struct type 0).
static ITEM_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "XPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "YPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ZPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "XOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "YOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ZOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
];

/// GIT `Door List` entry child schema (struct type 8).
static DOOR_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    // Legitimate content in every vanilla door placement, and read by
    // nothing: the tag comes from the `.utd` blueprint with no overlay.
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        life: FieldLife::ReadOnlyDead(
            "a templated placement takes its tag from the blueprint, which the placement cannot override",
        ),
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LinkedToModule",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LinkedTo",
        expected_type: GffType::String,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LinkedToFlags",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TransitionDestin",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Bearing",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "X",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Y",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Z",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
];

/// GIT `Placeable List` entry child schema (struct type 9).
static PLACEABLE_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Bearing",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "X",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Y",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Z",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
];

/// GIT `WaypointList` entry child schema (struct type 5).
static WAYPOINT_LIST_CHILDREN: &[FieldSchema] = &[
    // Dead: `LoadWaypoint`'s field list has no room for it, and a waypoint
    // has no rendered model to select in the first place. Unrelated to the
    // `Appearance` on a door or placeable despite the shared label.
    FieldSchema {
        label: "Appearance",
        expected_type: GffType::UInt8,
        life: FieldLife::ReadOnlyDead(
            "a waypoint has no rendered model to select, and no waypoint load path reads the field",
        ),
        required: false,
        children: None,
        constraint: None,
    },
    // Dead, and not for the reason a door's or placeable's is. Those have a
    // blueprint that carries the real value and an instance copy that goes
    // unread. A waypoint resolves no `TemplateResRef` at all, so this value
    // has no source anywhere rather than a source that loses.
    FieldSchema {
        label: "Description",
        expected_type: GffType::LocalizedString,
        life: FieldLife::ReadOnlyDead(
            "a waypoint resolves no template, so this value has no source anywhere rather than one that goes unread",
        ),
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LocalizedName",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Commandable",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "HasMapNote",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "MapNote",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "MapNoteEnabled",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "XOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "YOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ZOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    // Legitimate content, and meaningless here: waypoints have no transition
    // capability, so a destination tag on one names a target for a transition
    // that cannot fire. Empty in every vanilla waypoint.
    FieldSchema {
        label: "LinkedTo",
        expected_type: GffType::String,
        life: FieldLife::ReadOnlyDead(
            "a waypoint has no transition capability, so there is nothing for a destination tag to name",
        ),
        required: false,
        children: None,
        constraint: None,
    },
    // Present in every vanilla waypoint and read by no load path, including
    // the script-spawn fallback, where the resref comes from the script's own
    // CreateObject argument rather than from the file.
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        life: FieldLife::ReadOnlyDead(
            "no waypoint load path reads it, including the script-spawn fallback, where the resref comes from the script call",
        ),
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "XPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "YPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ZPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
];

/// GIT `SoundList` entry child schema (struct type 6).
static SOUND_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "GeneratedType",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "XPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "YPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ZPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
];

/// GIT `TriggerList` geometry entry child schema (PointX/PointY/PointZ).
static TRIGGER_GEOMETRY_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "PointX",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "PointY",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "PointZ",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
];

/// GIT `TriggerList` entry child schema (struct type 1).
static TRIGGER_LIST_CHILDREN: &[FieldSchema] = &[
    // Legitimate content, and read by nothing: a templated trigger takes its
    // tag from the `.utt` blueprint with no overlay, same as a door.
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        life: FieldLife::ReadOnlyDead(
            "a templated placement takes its tag from the blueprint, which the placement cannot override",
        ),
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "XOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "YOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ZOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LinkedToModule",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TransitionDestin",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LinkedTo",
        expected_type: GffType::String,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LinkedToFlags",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "XPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "YPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ZPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Geometry",
        expected_type: GffType::List,
        life: FieldLife::Live,
        required: false,
        children: Some(TRIGGER_GEOMETRY_CHILDREN),
        constraint: None,
    },
];

/// GIT `StoreList` entry child schema (struct type 0xb).
static STORE_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ResRef",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "XOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "YOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ZOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "XPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "YPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ZPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
];

/// GIT `Encounter List` geometry entry child schema (X/Y/Z).
static ENCOUNTER_GEOMETRY_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "X",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Y",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Z",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
];

/// GIT `Encounter List` spawn point entry child schema (X/Y/Z/Orientation).
static ENCOUNTER_SPAWN_POINT_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "X",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Y",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Z",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Orientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
];

/// GIT `Encounter List` entry child schema (struct type 7).
static ENCOUNTER_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "XPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "YPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ZPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Geometry",
        expected_type: GffType::List,
        life: FieldLife::Live,
        required: false,
        children: Some(ENCOUNTER_GEOMETRY_CHILDREN),
        constraint: None,
    },
    FieldSchema {
        label: "SpawnPointList",
        expected_type: GffType::List,
        life: FieldLife::Live,
        required: false,
        children: Some(ENCOUNTER_SPAWN_POINT_CHILDREN),
        constraint: None,
    },
];

/// GIT `AreaEffectList` entry child schema (struct type 0xd).
static AREA_EFFECT_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "AreaEffectId",
        expected_type: GffType::Int32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "SpellId",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "SpellSaveDC",
        expected_type: GffType::Int32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "SpellLevel",
        expected_type: GffType::Int32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "MetaMagicType",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Shape",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Radius",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Length",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Width",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "CreatorId",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LinkedToObject",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LastEntered",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LastLeft",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Duration",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "DurationType",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LastHrtbtDay",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LastHrtbtTime",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnHeartbeat",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnUserDefined",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnObjEnter",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OnObjExit",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OrientationX",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OrientationY",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "OrientationZ",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "PositionX",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "PositionY",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "PositionZ",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
];

/// GIT `AreaProperties` struct child schema.
static AREA_PROPERTIES_CHILDREN: &[FieldSchema] = &[
    // Dead, and the strongest negative in the GIT set. Not "no reader was
    // found" but "there is nowhere else it could be read from": the
    // "EnvAudio" string occurs once in the executable with one
    // cross-reference, and that reference is ARE's per-room reader. A
    // different field that happens to share the label, not this one.
    FieldSchema {
        label: "EnvAudio",
        expected_type: GffType::Int32,
        life: FieldLife::ReadOnlyDead(
            "the only EnvAudio the engine reads is the ARE per-room field, a different field sharing the label",
        ),
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Unescapable",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "StealthXPMax",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "StealthXPCurrent",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "StealthXPLoss",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "StealthXPEnabled",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TransPending",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TransPendNextID",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TransPendCurrID",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "SunFogColor",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    // --- Ambient sound fields (CSWSAmbientSound::Load) ---
    FieldSchema {
        label: "MusicDelay",
        expected_type: GffType::Int32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "MusicDay",
        expected_type: GffType::Int32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "MusicNight",
        expected_type: GffType::Int32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "MusicBattle",
        expected_type: GffType::Int32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "AmbientSndDay",
        expected_type: GffType::Int32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "AmbientSndNight",
        expected_type: GffType::Int32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "AmbientSndDayVol",
        expected_type: GffType::Int32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "AmbientSndNitVol",
        expected_type: GffType::Int32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
];

/// GIT `AreaMap` struct child schema. Save-game only.
static AREA_MAP_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "AreaMapResX",
        expected_type: GffType::Int32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "AreaMapResY",
        expected_type: GffType::Int32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "AreaMapDataSize",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "AreaMapData",
        expected_type: GffType::Binary,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
];

/// GIT `CameraList` entry child schema. Client-side only. Max 50 entries.
static CAMERA_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "CameraID",
        expected_type: GffType::Int32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Position",
        expected_type: GffType::Vector3,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Orientation",
        expected_type: GffType::Vector4,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Pitch",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Height",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "FieldOfView",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "MicRange",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
];

impl GffSchema for Git {
    fn schema() -> &'static [FieldSchema] {
        static SCHEMA: &[FieldSchema] = &[
            // --- Root scalars ---
            FieldSchema {
                label: "CurrentWeather",
                expected_type: GffType::UInt8,
                life: FieldLife::Live,
                required: false,
                children: None,
                constraint: None,
            },
            FieldSchema {
                label: "WeatherStarted",
                expected_type: GffType::UInt8,
                life: FieldLife::Live,
                required: false,
                children: None,
                constraint: None,
            },
            FieldSchema {
                label: "UseTemplates",
                expected_type: GffType::UInt8,
                life: FieldLife::Live,
                required: false,
                children: None,
                constraint: None,
            },
            // --- Object instance lists (10) ---
            FieldSchema {
                label: "Creature List",
                expected_type: GffType::List,
                life: FieldLife::Live,
                required: false,
                children: Some(CREATURE_LIST_CHILDREN),
                constraint: None,
            },
            FieldSchema {
                label: "List",
                expected_type: GffType::List,
                life: FieldLife::Live,
                required: false,
                children: Some(ITEM_LIST_CHILDREN),
                constraint: None,
            },
            FieldSchema {
                label: "Door List",
                expected_type: GffType::List,
                life: FieldLife::Live,
                required: false,
                children: Some(DOOR_LIST_CHILDREN),
                constraint: None,
            },
            FieldSchema {
                label: "Placeable List",
                expected_type: GffType::List,
                life: FieldLife::Live,
                required: false,
                children: Some(PLACEABLE_LIST_CHILDREN),
                constraint: None,
            },
            FieldSchema {
                label: "WaypointList",
                expected_type: GffType::List,
                life: FieldLife::Live,
                required: false,
                children: Some(WAYPOINT_LIST_CHILDREN),
                constraint: None,
            },
            FieldSchema {
                label: "SoundList",
                expected_type: GffType::List,
                life: FieldLife::Live,
                required: false,
                children: Some(SOUND_LIST_CHILDREN),
                constraint: None,
            },
            FieldSchema {
                label: "TriggerList",
                expected_type: GffType::List,
                life: FieldLife::Live,
                required: false,
                children: Some(TRIGGER_LIST_CHILDREN),
                constraint: None,
            },
            FieldSchema {
                label: "StoreList",
                expected_type: GffType::List,
                life: FieldLife::Live,
                required: false,
                children: Some(STORE_LIST_CHILDREN),
                constraint: None,
            },
            FieldSchema {
                label: "Encounter List",
                expected_type: GffType::List,
                life: FieldLife::Live,
                required: false,
                children: Some(ENCOUNTER_LIST_CHILDREN),
                constraint: None,
            },
            FieldSchema {
                label: "AreaEffectList",
                expected_type: GffType::List,
                life: FieldLife::Live,
                required: false,
                children: Some(AREA_EFFECT_LIST_CHILDREN),
                constraint: None,
            },
            // --- Nested structs (2) ---
            FieldSchema {
                label: "AreaProperties",
                expected_type: GffType::Struct,
                life: FieldLife::Live,
                required: false,
                children: Some(AREA_PROPERTIES_CHILDREN),
                constraint: None,
            },
            FieldSchema {
                label: "AreaMap",
                expected_type: GffType::Struct,
                life: FieldLife::Live,
                required: false,
                children: Some(AREA_MAP_CHILDREN),
                constraint: None,
            },
            // --- Camera list ---
            FieldSchema {
                label: "CameraList",
                expected_type: GffType::List,
                life: FieldLife::Live,
                required: false,
                children: Some(CAMERA_LIST_CHILDREN),
                constraint: None,
            },
            // --- Variable table ---
            FieldSchema {
                label: "VarTable",
                expected_type: GffType::List,
                life: FieldLife::Live,
                required: false,
                children: None,
                constraint: None,
            },
        ];
        SCHEMA
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a minimal GIT GFF for testing.
    fn make_test_git_gff() -> Gff {
        let mut root = GffStruct::new(-1);
        root.push_field("CurrentWeather", GffValue::UInt8(0));
        root.push_field("WeatherStarted", GffValue::UInt8(0));
        root.push_field("UseTemplates", GffValue::UInt8(1));

        // One creature.
        let mut creature = GffStruct::new(4);
        creature.push_field("TemplateResRef", GffValue::resref_lit("n_darthbandon"));
        creature.push_field("XPosition", GffValue::Single(10.0));
        creature.push_field("YPosition", GffValue::Single(20.0));
        creature.push_field("ZPosition", GffValue::Single(0.5));
        creature.push_field("XOrientation", GffValue::Single(0.0));
        creature.push_field("YOrientation", GffValue::Single(1.0));
        creature.push_field("ZOrientation", GffValue::Single(0.0));
        creature.push_field("ObjectId", GffValue::UInt32(0));
        root.push_field("Creature List", GffValue::List(vec![creature]));

        // One placeable.
        let mut placeable = GffStruct::new(9);
        placeable.push_field("TemplateResRef", GffValue::resref_lit("plc_footlkr"));
        placeable.push_field("Bearing", GffValue::Single(1.57));
        placeable.push_field("X", GffValue::Single(15.0));
        placeable.push_field("Y", GffValue::Single(25.0));
        placeable.push_field("Z", GffValue::Single(0.0));
        placeable.push_field("ObjectId", GffValue::UInt32(0));
        root.push_field("Placeable List", GffValue::List(vec![placeable]));

        // One trigger with geometry.
        let mut trigger = GffStruct::new(1);
        trigger.push_field("TemplateResRef", GffValue::resref_lit("newtransition9"));
        trigger.push_field("LinkedToModule", GffValue::resref_lit("tar_m02aa"));
        trigger.push_field(
            "TransitionDestin",
            GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(12345))),
        );
        trigger.push_field("LinkedTo", GffValue::String("wp_target".into()));
        trigger.push_field("LinkedToFlags", GffValue::UInt8(2));
        trigger.push_field("XPosition", GffValue::Single(5.0));
        trigger.push_field("YPosition", GffValue::Single(5.0));
        trigger.push_field("ZPosition", GffValue::Single(0.0));
        let mut pt0 = GffStruct::new(0);
        pt0.push_field("PointX", GffValue::Single(0.0));
        pt0.push_field("PointY", GffValue::Single(0.0));
        pt0.push_field("PointZ", GffValue::Single(0.0));
        let mut pt1 = GffStruct::new(0);
        pt1.push_field("PointX", GffValue::Single(5.0));
        pt1.push_field("PointY", GffValue::Single(0.0));
        pt1.push_field("PointZ", GffValue::Single(0.0));
        let mut pt2 = GffStruct::new(0);
        pt2.push_field("PointX", GffValue::Single(5.0));
        pt2.push_field("PointY", GffValue::Single(5.0));
        pt2.push_field("PointZ", GffValue::Single(0.0));
        trigger.push_field("Geometry", GffValue::List(vec![pt0, pt1, pt2]));
        trigger.push_field("ObjectId", GffValue::UInt32(0));
        root.push_field("TriggerList", GffValue::List(vec![trigger]));

        // AreaProperties.
        let mut props = GffStruct::new(0);
        props.push_field("Unescapable", GffValue::UInt8(0));
        props.push_field("StealthXPMax", GffValue::UInt32(100));
        props.push_field("StealthXPCurrent", GffValue::UInt32(0));
        props.push_field("StealthXPLoss", GffValue::UInt32(10));
        props.push_field("StealthXPEnabled", GffValue::UInt8(1));
        props.push_field("TransPending", GffValue::UInt8(0));
        props.push_field("TransPendNextID", GffValue::UInt8(0));
        props.push_field("TransPendCurrID", GffValue::UInt8(0));
        props.push_field("SunFogColor", GffValue::UInt32(0x00ABCDEF));
        props.push_field("MusicDelay", GffValue::Int32(6000));
        props.push_field("MusicDay", GffValue::Int32(48));
        props.push_field("MusicNight", GffValue::Int32(49));
        props.push_field("MusicBattle", GffValue::Int32(25));
        props.push_field("AmbientSndDay", GffValue::Int32(12));
        props.push_field("AmbientSndNight", GffValue::Int32(13));
        props.push_field("AmbientSndDayVol", GffValue::Int32(50));
        props.push_field("AmbientSndNitVol", GffValue::Int32(40));
        root.push_field("AreaProperties", GffValue::Struct(Box::new(props)));

        // Empty lists for remaining types.
        root.push_field("List", GffValue::List(vec![]));
        root.push_field("Door List", GffValue::List(vec![]));
        root.push_field("WaypointList", GffValue::List(vec![]));
        root.push_field("SoundList", GffValue::List(vec![]));
        root.push_field("StoreList", GffValue::List(vec![]));
        root.push_field("Encounter List", GffValue::List(vec![]));
        root.push_field("AreaEffectList", GffValue::List(vec![]));
        root.push_field("CameraList", GffValue::List(vec![]));

        Gff::new(*b"GIT ", root)
    }

    #[test]
    fn reads_root_scalars() {
        let gff = make_test_git_gff();
        let git = Git::from_gff(&gff).expect("valid GIT GFF must parse");

        assert_eq!(git.current_weather, 0);
        assert!(!git.weather_started);
        assert!(git.creatures.uses_templates());
    }

    #[test]
    fn reads_creature_list() {
        let gff = make_test_git_gff();
        let git = Git::from_gff(&gff).expect("valid GIT GFF must parse");

        assert_eq!(git.creatures.len(), 1);
        let statics = git
            .creatures
            .as_static()
            .expect("the fixture sets UseTemplates = 1");
        let c = &statics[0];
        assert_eq!(c.template_resref, "n_darthbandon");
        assert!((c.x_position - 10.0).abs() < f32::EPSILON);
        assert!((c.y_position - 20.0).abs() < f32::EPSILON);
        assert!((c.y_orientation - 1.0).abs() < f32::EPSILON);
    }

    fn sample_area_effect() -> GitAreaEffect {
        GitAreaEffect {
            tag: "aoe_stasis".to_string(),
            object_id: 0x7F00_0000,
            area_effect_id: 12,
            spell_id: 44,
            spell_save_dc: 18,
            spell_level: 3,
            shape: GitAreaEffectShape::Circle { radius: 5.0 },
            duration: 30_000,
            duration_type: 2,
            position_x: 1.5,
            orientation_y: 1.0,
            ..GitAreaEffect::default()
        }
    }

    #[test]
    fn area_effect_round_trips_through_a_list_element() {
        let effect = sample_area_effect();

        let parsed = GitAreaEffect::from_gff_struct(&effect.to_gff_struct());

        assert_eq!(parsed, effect);
    }

    #[test]
    fn an_area_effect_writes_only_the_dimensions_its_shape_uses() {
        // The loader reads Radius only for shape 0 and Length/Width only for
        // shape 1, so writing the other pair puts fields on the object the
        // engine would never read back.
        let circle = sample_area_effect().to_gff_struct();
        assert!(circle.field("Radius").is_some());
        assert!(circle.field("Length").is_none());
        assert!(circle.field("Width").is_none());

        let rectangle = GitAreaEffect {
            shape: GitAreaEffectShape::Rectangle {
                length: 4.0,
                width: 2.0,
            },
            ..sample_area_effect()
        }
        .to_gff_struct();
        assert!(rectangle.field("Radius").is_none());
        assert!(rectangle.field("Length").is_some());
        assert!(rectangle.field("Width").is_some());

        let shapeless = GitAreaEffect {
            shape: GitAreaEffectShape::None(7),
            ..sample_area_effect()
        }
        .to_gff_struct();
        assert!(shapeless.field("Radius").is_none());
        assert!(shapeless.field("Length").is_none());
        assert_eq!(shapeless.field("Shape"), Some(&GffValue::UInt8(7)));
    }

    #[test]
    fn a_door_placement_keeps_its_blueprint_and_transition() {
        // The view modelled position and bearing only, so a vanilla door
        // round-tripped into a placement with nothing to instantiate from
        // and no transition. Both are set in vanilla modules.
        let mut door = GffStruct::new(8);
        door.push_field(
            "TemplateResRef",
            GffValue::ResRef(ResRef::new("m13aa_door01").expect("valid test resref")),
        );
        door.push_field("Tag", GffValue::String("EnclaveDoor".into()));
        door.push_field("Bearing", GffValue::Single(1.57));
        door.push_field(
            "LinkedToModule",
            GffValue::ResRef(ResRef::new("danm14aa").expect("valid test resref")),
        );
        door.push_field("LinkedTo", GffValue::String("from_courtyard".into()));
        door.push_field("LinkedToFlags", GffValue::UInt8(2));
        door.push_field(
            "TransitionDestin",
            GffValue::LocalizedString(GffLocalizedString::new(
                StrRef::from_index(31982).expect("valid test strref"),
            )),
        );

        let parsed = GitDoor::from_gff_struct(&door);
        assert_eq!(parsed.template_resref, "m13aa_door01");
        assert_eq!(parsed.linked_to_module, "danm14aa");
        assert_eq!(parsed.linked_to, "from_courtyard");
        assert_eq!(parsed.linked_to_flags, 2);
        assert_eq!(
            parsed.transition_destination.string_ref,
            StrRef::from_index(31982).expect("valid test strref")
        );

        let written = parsed.to_gff_struct();
        for label in [
            "TemplateResRef",
            "LinkedToModule",
            "LinkedTo",
            "LinkedToFlags",
            "TransitionDestin",
        ] {
            assert_eq!(
                written.field(label),
                door.field(label),
                "{label} must survive the round-trip unchanged"
            );
        }

        // `Tag` is the one label here the engine does not read at this path:
        // a templated door takes its tag from the blueprint with no overlay.
        // Modelling it would hand callers a field that looks settable and
        // does nothing, so the view drops it and a raw-tree rule reports it.
        assert!(
            written.field("Tag").is_none(),
            "the placement's Tag is dead and must not be written back"
        );
    }

    #[test]
    fn an_absent_object_id_is_the_invalid_placeholder_on_every_type() {
        // Zero is a valid object id, so defaulting there claims an unplaced
        // object refers to whichever object the engine numbered first. Only
        // the area effect got this right; every other type read zero. No
        // vanilla static GIT carries ObjectId at all, so every one of them
        // was affected.
        let empty = GffStruct::new(0);

        assert_eq!(
            GitCreature::from_gff_struct(&empty).object_id,
            OBJECT_INVALID
        );
        assert_eq!(GitItem::from_gff_struct(&empty).object_id, OBJECT_INVALID);
        assert_eq!(GitDoor::from_gff_struct(&empty).object_id, OBJECT_INVALID);
        assert_eq!(
            GitPlaceable::from_gff_struct(&empty).object_id,
            OBJECT_INVALID
        );
        assert_eq!(
            GitWaypoint::from_gff_struct(&empty).object_id,
            OBJECT_INVALID
        );
        assert_eq!(GitSound::from_gff_struct(&empty).object_id, OBJECT_INVALID);
        assert_eq!(
            GitTrigger::from_gff_struct(&empty).object_id,
            OBJECT_INVALID
        );
        assert_eq!(GitStore::from_gff_struct(&empty).object_id, OBJECT_INVALID);
        assert_eq!(
            GitEncounter::from_gff_struct(&empty).object_id,
            OBJECT_INVALID
        );
        assert_eq!(
            GitAreaEffect::from_gff_struct(&GffStruct::new(13)).object_id,
            OBJECT_INVALID
        );
    }

    #[test]
    fn reads_placeable_list() {
        let gff = make_test_git_gff();
        let git = Git::from_gff(&gff).expect("valid GIT GFF must parse");

        assert_eq!(git.placeables.len(), 1);
        let statics = git
            .placeables
            .as_static()
            .expect("the fixture sets UseTemplates = 1");
        let p = &statics[0];
        assert_eq!(p.template_resref, "plc_footlkr");
        assert!((p.bearing - 1.57).abs() < 0.01);
        assert!((p.x - 15.0).abs() < f32::EPSILON);
    }

    #[test]
    fn reads_trigger_with_geometry() {
        let gff = make_test_git_gff();
        let git = Git::from_gff(&gff).expect("valid GIT GFF must parse");

        assert_eq!(git.triggers.len(), 1);
        let statics = git
            .triggers
            .as_static()
            .expect("the fixture sets UseTemplates = 1");
        let t = &statics[0];
        assert_eq!(t.template_resref, "newtransition9");
        assert_eq!(t.linked_to_module, "tar_m02aa");
        assert_eq!(t.linked_to, "wp_target");
        assert_eq!(t.linked_to_flags, 2);
        assert_eq!(t.geometry.len(), 3);
        assert!((t.geometry[1].point_x - 5.0).abs() < f32::EPSILON);
    }

    #[test]
    fn reads_area_properties() {
        let gff = make_test_git_gff();
        let git = Git::from_gff(&gff).expect("valid GIT GFF must parse");

        let ap = git
            .area_properties
            .as_ref()
            .expect("test GFF includes AreaProperties");
        assert!(!ap.unescapable);
        assert_eq!(ap.stealth_xp_max, 100);
        assert!(ap.stealth_xp_enabled);
        assert_eq!(ap.music_day, 48);
        assert_eq!(ap.music_night, 49);
        assert_eq!(ap.music_battle, 25);
        assert_eq!(ap.ambient_snd_day_vol, 50);
        assert_eq!(ap.ambient_snd_nit_vol, 40);
    }

    #[test]
    fn all_fields_survive_synthetic_roundtrip() {
        let gff = make_test_git_gff();
        let git = Git::from_gff(&gff).expect("valid GIT GFF must parse");
        let bytes = write_git_to_vec(&git).expect("write succeeds");
        let reparsed = read_git_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(reparsed, git);
    }

    #[test]
    fn typed_edits_roundtrip_through_gff_writer() {
        let gff = make_test_git_gff();
        let mut git = Git::from_gff(&gff).expect("valid GIT GFF must parse");
        let statics = git
            .creatures
            .as_static_mut()
            .expect("the fixture sets UseTemplates = 1");
        statics[0].template_resref = ResRef::new("n_sithsoldier").expect("valid test resref");
        statics[0].x_position = 100.0;
        git.area_properties
            .as_mut()
            .expect("test GFF includes AreaProperties")
            .music_day = 99;

        let bytes = write_git_to_vec(&git).expect("write succeeds");
        let reparsed = read_git_from_bytes(&bytes).expect("reparse succeeds");

        let reparsed_statics = reparsed
            .creatures
            .as_static()
            .expect("round-trip keeps UseTemplates = 1");
        assert_eq!(reparsed_statics[0].template_resref, "n_sithsoldier");
        assert!((reparsed_statics[0].x_position - 100.0).abs() < f32::EPSILON);
        assert_eq!(
            reparsed
                .area_properties
                .as_ref()
                .expect("roundtripped GIT must have AreaProperties")
                .music_day,
            99
        );
    }

    #[test]
    fn read_git_from_reader_matches_bytes_path() {
        let gff = make_test_git_gff();
        let bytes = {
            let mut c = Cursor::new(Vec::new());
            write_gff(&mut c, &gff).expect("GFF write to cursor always succeeds");
            c.into_inner()
        };

        let mut cursor = Cursor::new(&bytes);
        let via_reader = read_git(&mut cursor).expect("reader parse succeeds");
        let via_bytes = read_git_from_bytes(&bytes).expect("bytes parse succeeds");

        assert_eq!(via_reader, via_bytes);
    }

    #[test]
    fn rejects_non_git_file_type() {
        let mut gff = make_test_git_gff();
        gff.file_type = *b"UTW ";

        let err = Git::from_gff(&gff).expect_err("UTW must be rejected as GIT input");
        assert!(matches!(
            err,
            GitError::UnsupportedFileType(ft) if ft == *b"UTW "
        ));
    }

    #[test]
    fn write_git_matches_direct_gff_writer() {
        let gff = make_test_git_gff();
        let git = Git::from_gff(&gff).expect("valid GIT GFF must parse");

        let via_typed = write_git_to_vec(&git).expect("typed write succeeds");

        let mut direct = Cursor::new(Vec::new());
        write_gff(&mut direct, &git.to_gff()).expect("direct write succeeds");

        assert_eq!(via_typed, direct.into_inner());
    }

    // --- Fixture tests ---

    const TEST_GIT: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.git"
    ));
    const K1_GIT: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/k1_same_git_test.git"
    ));

    #[test]
    fn parses_test_git_fixture() {
        let git = read_git_from_bytes(TEST_GIT).expect("test.git must parse");
        // Should have at least some instance data.
        let total = git.creatures.len()
            + git.items.len()
            + git.doors.len()
            + git.placeables.len()
            + git.waypoints.len()
            + git.sounds.len()
            + git.triggers.len()
            + git.stores.len()
            + git.encounters.len()
            + git.area_effects.len();
        assert!(total > 0, "fixture should have some instance data");
    }

    #[test]
    fn parses_k1_git_fixture() {
        let git = read_git_from_bytes(K1_GIT).expect("k1 GIT must parse");
        let total = git.creatures.len()
            + git.items.len()
            + git.doors.len()
            + git.placeables.len()
            + git.waypoints.len()
            + git.sounds.len()
            + git.triggers.len()
            + git.stores.len()
            + git.encounters.len()
            + git.area_effects.len();
        assert!(total > 0, "K1 fixture should have some instance data");
    }

    #[test]
    fn all_fields_survive_typed_roundtrip() {
        let git = read_git_from_bytes(TEST_GIT).expect("test.git must parse");
        let bytes = write_git_to_vec(&git).expect("write succeeds");
        let reparsed = read_git_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(reparsed, git);
    }

    #[test]
    fn all_fields_survive_typed_roundtrip_k1() {
        let git = read_git_from_bytes(K1_GIT).expect("k1 GIT must parse");
        let bytes = write_git_to_vec(&git).expect("write succeeds");
        let reparsed = read_git_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(reparsed, git);
    }

    // --- Schema tests ---

    #[test]
    fn schema_field_count() {
        assert_eq!(Git::schema().len(), 17);
    }

    #[test]
    fn schema_no_duplicate_labels() {
        let schema = Git::schema();
        let mut labels: Vec<&str> = schema.iter().map(|f| f.label).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in GIT schema");
    }

    #[test]
    fn schema_sub_schema_field_counts() {
        let schema = Git::schema();

        let creature = schema
            .iter()
            .find(|f| f.label == "Creature List")
            .expect("schema must contain Creature List");
        assert_eq!(
            creature.children.expect("Creature List has children").len(),
            8
        );

        let item = schema
            .iter()
            .find(|f| f.label == "List")
            .expect("schema must contain List");
        assert_eq!(item.children.expect("List has children").len(), 8);

        let door = schema
            .iter()
            .find(|f| f.label == "Door List")
            .expect("schema must contain Door List");
        assert_eq!(door.children.expect("Door List has children").len(), 11);

        let placeable = schema
            .iter()
            .find(|f| f.label == "Placeable List")
            .expect("schema must contain Placeable List");
        assert_eq!(
            placeable
                .children
                .expect("Placeable List has children")
                .len(),
            6
        );

        let waypoint = schema
            .iter()
            .find(|f| f.label == "WaypointList")
            .expect("schema must contain WaypointList");
        assert_eq!(
            waypoint.children.expect("WaypointList has children").len(),
            17
        );

        let sound = schema
            .iter()
            .find(|f| f.label == "SoundList")
            .expect("schema must contain SoundList");
        assert_eq!(sound.children.expect("SoundList has children").len(), 6);

        let trigger = schema
            .iter()
            .find(|f| f.label == "TriggerList")
            .expect("schema must contain TriggerList");
        assert_eq!(
            trigger.children.expect("TriggerList has children").len(),
            14
        );

        let store = schema
            .iter()
            .find(|f| f.label == "StoreList")
            .expect("schema must contain StoreList");
        assert_eq!(store.children.expect("StoreList has children").len(), 8);

        let encounter = schema
            .iter()
            .find(|f| f.label == "Encounter List")
            .expect("schema must contain Encounter List");
        assert_eq!(
            encounter
                .children
                .expect("Encounter List has children")
                .len(),
            7
        );

        let area_effect = schema
            .iter()
            .find(|f| f.label == "AreaEffectList")
            .expect("schema must contain AreaEffectList");
        assert_eq!(
            area_effect
                .children
                .expect("AreaEffectList has children")
                .len(),
            29
        );

        let area_props = schema
            .iter()
            .find(|f| f.label == "AreaProperties")
            .expect("schema must contain AreaProperties");
        assert_eq!(
            area_props
                .children
                .expect("AreaProperties has children")
                .len(),
            18
        );

        let area_map = schema
            .iter()
            .find(|f| f.label == "AreaMap")
            .expect("schema must contain AreaMap");
        assert_eq!(area_map.children.expect("AreaMap has children").len(), 4);

        let camera = schema
            .iter()
            .find(|f| f.label == "CameraList")
            .expect("schema must contain CameraList");
        assert_eq!(camera.children.expect("CameraList has children").len(), 7);
    }

    #[test]
    fn schema_trigger_geometry_has_children() {
        let schema = Git::schema();
        let trigger = schema
            .iter()
            .find(|f| f.label == "TriggerList")
            .expect("schema must contain TriggerList");
        let trigger_children = trigger.children.expect("TriggerList has children");
        let geometry = trigger_children
            .iter()
            .find(|f| f.label == "Geometry")
            .expect("TriggerList must contain Geometry");
        assert_eq!(geometry.children.expect("Geometry has children").len(), 3);
    }

    #[test]
    fn schema_encounter_nested_lists_have_children() {
        let schema = Git::schema();
        let encounter = schema
            .iter()
            .find(|f| f.label == "Encounter List")
            .expect("schema must contain Encounter List");
        let encounter_children = encounter.children.expect("Encounter List has children");

        let geometry = encounter_children
            .iter()
            .find(|f| f.label == "Geometry")
            .expect("Encounter List must contain Geometry");
        assert_eq!(geometry.children.expect("Geometry has children").len(), 3);

        let spawn_points = encounter_children
            .iter()
            .find(|f| f.label == "SpawnPointList")
            .expect("Encounter List must contain SpawnPointList");
        assert_eq!(
            spawn_points
                .children
                .expect("SpawnPointList has children")
                .len(),
            4
        );
    }

    #[test]
    fn schema_var_table_has_no_children() {
        let schema = Git::schema();
        let var_table = schema
            .iter()
            .find(|f| f.label == "VarTable")
            .expect("schema must contain VarTable");
        assert!(var_table.children.is_none());
    }
}
