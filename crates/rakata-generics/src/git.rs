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

use crate::git::creature::SavedCreature;
use crate::git::door::SavedDoor;
use crate::git::item::SavedItem;
use crate::git::placeable::SavedPlaceable;
use crate::git::sound::SavedSound;
use crate::git::store::SavedStore;
use crate::git::trigger::SavedTrigger;
use crate::shared::ObjectId;
use rakata_formats::gff::GffLabel;
use rakata_formats::gff::{get_bool, get_u32, get_u8, upsert_field};
use rakata_formats::gff_label;
use rakata_formats::{
    gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffSchema, GffType,
        ReaderSubstitute,
    },
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffStruct, GffValue,
};
use thiserror::Error;

pub mod area_effect;
pub mod area_properties;
pub mod camera;
pub mod creature;
pub mod door;
pub mod encounter;
pub mod item;
pub mod placeable;
pub mod sound;
pub mod store;
pub mod trigger;
pub mod waypoint;

pub use area_effect::{GitAreaEffect, GitAreaEffectShape};
pub use area_properties::GitAreaProperties;
pub use camera::GitCamera;
pub use creature::GitCreature;
pub use door::GitDoor;
pub use encounter::{GitEncounter, GitEncounterPoint, GitSpawnPoint};
pub use item::GitItem;
pub use placeable::GitPlaceable;
pub use sound::GitSound;
pub use store::GitStore;
pub use trigger::GitTrigger;
pub use waypoint::{GitMapNote, GitWaypoint};

// =========================================================================
// Instance sub-types
// =========================================================================

/// The two forms an object list in a `GIT` can take.
///
/// `UseTemplates` decides which, for every object list at once: `1` in a
/// module's static `.git`, `0` inside a save. What each setting changes about
/// how an element is read, and what a missing field falls back to, is in
/// `docs/src/formats/save/index.md`.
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

/// Reads a runtime `ObjectId`, falling back to [`ObjectId::INVALID`].
///
/// Every GIT object type shares this default, and reading it through one
/// helper is what stops the next type added from picking zero again.
///
/// The `Default` impls derived on these types still produce zero for the
/// field, so `T::default()` and `T` read from an empty struct disagree. The
/// fix is a newtype whose own `Default` is the placeholder, which lets every
/// type keep its derive.
pub(crate) fn object_id_or_invalid(s: &GffStruct) -> ObjectId {
    get_u32(s, "ObjectId").map_or(ObjectId::INVALID, ObjectId::new)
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

// =========================================================================
// Non-instance sub-types
// =========================================================================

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
            gff_label!("CurrentWeather"),
            GffValue::UInt8(self.current_weather),
        );
        upsert_field(
            &mut root,
            gff_label!("WeatherStarted"),
            GffValue::UInt8(u8::from(self.weather_started)),
        );
        // A static module `.git` sets the flag; a savegame `GIT` omits it,
        // because `SaveGIT` never writes it and the loader defaults to 0.
        if self.creatures.uses_templates() {
            upsert_field(&mut root, gff_label!("UseTemplates"), GffValue::UInt8(1));
        }

        fn write_list<T>(
            root: &mut GffStruct,
            label: GffLabel,
            items: &[T],
            f: fn(&T) -> GffStruct,
        ) {
            let structs: Vec<GffStruct> = items.iter().map(f).collect();
            upsert_field(root, label, GffValue::List(structs));
        }

        /// Writes one object list back in whichever form it holds.
        fn write_objects<S, T>(
            root: &mut GffStruct,
            label: GffLabel,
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
            gff_label!("Creature List"),
            &self.creatures,
            GitCreature::to_gff_struct,
            SavedCreature::to_struct,
        );
        write_objects(
            &mut root,
            gff_label!("List"),
            &self.items,
            GitItem::to_gff_struct,
            SavedItem::to_struct,
        );
        write_objects(
            &mut root,
            gff_label!("Door List"),
            &self.doors,
            GitDoor::to_gff_struct,
            SavedDoor::to_struct,
        );
        write_objects(
            &mut root,
            gff_label!("Placeable List"),
            &self.placeables,
            GitPlaceable::to_gff_struct,
            SavedPlaceable::to_struct,
        );
        write_list(
            &mut root,
            gff_label!("WaypointList"),
            &self.waypoints,
            GitWaypoint::to_gff_struct,
        );
        write_objects(
            &mut root,
            gff_label!("SoundList"),
            &self.sounds,
            GitSound::to_gff_struct,
            SavedSound::to_struct,
        );
        write_objects(
            &mut root,
            gff_label!("TriggerList"),
            &self.triggers,
            GitTrigger::to_gff_struct,
            SavedTrigger::to_struct,
        );
        write_objects(
            &mut root,
            gff_label!("StoreList"),
            &self.stores,
            GitStore::to_gff_struct,
            SavedStore::to_struct,
        );
        write_list(
            &mut root,
            gff_label!("Encounter List"),
            &self.encounters,
            GitEncounter::to_gff_struct,
        );
        write_list(
            &mut root,
            gff_label!("AreaEffectList"),
            &self.area_effects,
            GitAreaEffect::to_gff_struct,
        );

        if let Some(ref ap) = self.area_properties {
            upsert_field(
                &mut root,
                gff_label!("AreaProperties"),
                GffValue::Struct(Box::new(ap.to_gff_struct())),
            );
        }

        write_list(
            &mut root,
            gff_label!("CameraList"),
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

impl GffSchema for Git {
    fn schema() -> &'static [FieldSchema] {
        static SCHEMA: &[FieldSchema] = &[
            // --- Root scalars ---
            FieldSchema {
                label: "CurrentWeather",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "WeatherStarted",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "UseTemplates",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(
                    DefaultValue::UInt8(0),
                    DocCitation::new("git.md: SaveGIT never emits this field, confirmed by inspecting a real \
save file's GIT struct directly; every save relies entirely on the loader's own hardcoded \
default of 0"),
                ),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Object instance lists (10) ---
            FieldSchema {
                label: "Creature List",
                expected_type: GffType::List,
                life: FieldLife::Live(
                    DocCitation::new("git.md#each-object-list-has-its-own-struct-id: CSWSArea::LoadCreatures walks this list, gating each element on struct id 4 and building a creature from the ones that match"),
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first"), ReaderSubstitute::NotDerived),
                children: Some(creature::CREATURE_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "List",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first"), ReaderSubstitute::NotDerived),
                children: Some(item::ITEM_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Door List",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first"), ReaderSubstitute::NotDerived),
                children: Some(door::DOOR_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Placeable List",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first"), ReaderSubstitute::NotDerived),
                children: Some(placeable::PLACEABLE_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "WaypointList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first"), ReaderSubstitute::NotDerived),
                children: Some(waypoint::WAYPOINT_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "SoundList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first"), ReaderSubstitute::NotDerived),
                children: Some(sound::SOUND_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "TriggerList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first"), ReaderSubstitute::NotDerived),
                children: Some(trigger::TRIGGER_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "StoreList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first"), ReaderSubstitute::NotDerived),
                children: Some(store::STORE_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Encounter List",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first"), ReaderSubstitute::NotDerived),
                children: Some(encounter::ENCOUNTER_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "AreaEffectList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first"), ReaderSubstitute::NotDerived),
                children: Some(area_effect::AREA_EFFECT_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            // --- Nested structs (2) ---
            FieldSchema {
                label: "AreaProperties",
                expected_type: GffType::Struct,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: Some(area_properties::AREA_PROPERTIES_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "AreaMap",
                expected_type: GffType::Struct,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: Some(area_properties::AREA_MAP_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            // --- Camera list ---
            FieldSchema {
                label: "CameraList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("git.md:114: LoadPlaceableCameras is the one dispatcher that skips the success-flag check, but what it overwrites unconditionally is a client-side camera counter rather than the list, and no per-camera data reaches anything because SetPlaceableCamera never runs at a count of zero; an absent CameraList is still a no-op for a file projection"), ReaderSubstitute::NotDerived),
                children: Some(camera::CAMERA_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            // --- Variable table ---
            FieldSchema {
                label: "VarTable",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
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

    use rakata_core::{ResRef, StrRef};
    use rakata_formats::GffLocalizedString;

    /// Build a minimal GIT GFF for testing.
    fn make_test_git_gff() -> Gff {
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("CurrentWeather"), GffValue::UInt8(0));
        root.push_field(gff_label!("WeatherStarted"), GffValue::UInt8(0));
        root.push_field(gff_label!("UseTemplates"), GffValue::UInt8(1));

        // One creature.
        let mut creature = GffStruct::new(4);
        creature.push_field(
            gff_label!("TemplateResRef"),
            GffValue::resref_lit("n_darthbandon"),
        );
        creature.push_field(gff_label!("XPosition"), GffValue::Single(10.0));
        creature.push_field(gff_label!("YPosition"), GffValue::Single(20.0));
        creature.push_field(gff_label!("ZPosition"), GffValue::Single(0.5));
        creature.push_field(gff_label!("XOrientation"), GffValue::Single(0.0));
        creature.push_field(gff_label!("YOrientation"), GffValue::Single(1.0));
        creature.push_field(gff_label!("ZOrientation"), GffValue::Single(0.0));
        creature.push_field(gff_label!("ObjectId"), GffValue::UInt32(0));
        root.push_field(gff_label!("Creature List"), GffValue::List(vec![creature]));

        // One placeable.
        let mut placeable = GffStruct::new(9);
        placeable.push_field(
            gff_label!("TemplateResRef"),
            GffValue::resref_lit("plc_footlkr"),
        );
        placeable.push_field(gff_label!("Bearing"), GffValue::Single(1.57));
        placeable.push_field(gff_label!("X"), GffValue::Single(15.0));
        placeable.push_field(gff_label!("Y"), GffValue::Single(25.0));
        placeable.push_field(gff_label!("Z"), GffValue::Single(0.0));
        placeable.push_field(gff_label!("ObjectId"), GffValue::UInt32(0));
        root.push_field(
            gff_label!("Placeable List"),
            GffValue::List(vec![placeable]),
        );

        // One trigger with geometry.
        let mut trigger = GffStruct::new(1);
        trigger.push_field(
            gff_label!("TemplateResRef"),
            GffValue::resref_lit("newtransition9"),
        );
        trigger.push_field(
            gff_label!("LinkedToModule"),
            GffValue::resref_lit("tar_m02aa"),
        );
        trigger.push_field(
            gff_label!("TransitionDestin"),
            GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(12345))),
        );
        trigger.push_field(gff_label!("LinkedTo"), GffValue::String("wp_target".into()));
        trigger.push_field(gff_label!("LinkedToFlags"), GffValue::UInt8(2));
        trigger.push_field(gff_label!("XPosition"), GffValue::Single(5.0));
        trigger.push_field(gff_label!("YPosition"), GffValue::Single(5.0));
        trigger.push_field(gff_label!("ZPosition"), GffValue::Single(0.0));
        let mut pt0 = GffStruct::new(0);
        pt0.push_field(gff_label!("PointX"), GffValue::Single(0.0));
        pt0.push_field(gff_label!("PointY"), GffValue::Single(0.0));
        pt0.push_field(gff_label!("PointZ"), GffValue::Single(0.0));
        let mut pt1 = GffStruct::new(0);
        pt1.push_field(gff_label!("PointX"), GffValue::Single(5.0));
        pt1.push_field(gff_label!("PointY"), GffValue::Single(0.0));
        pt1.push_field(gff_label!("PointZ"), GffValue::Single(0.0));
        let mut pt2 = GffStruct::new(0);
        pt2.push_field(gff_label!("PointX"), GffValue::Single(5.0));
        pt2.push_field(gff_label!("PointY"), GffValue::Single(5.0));
        pt2.push_field(gff_label!("PointZ"), GffValue::Single(0.0));
        trigger.push_field(gff_label!("Geometry"), GffValue::List(vec![pt0, pt1, pt2]));
        trigger.push_field(gff_label!("ObjectId"), GffValue::UInt32(0));
        root.push_field(gff_label!("TriggerList"), GffValue::List(vec![trigger]));

        // AreaProperties.
        let mut props = GffStruct::new(0);
        props.push_field(gff_label!("Unescapable"), GffValue::UInt8(0));
        props.push_field(gff_label!("StealthXPMax"), GffValue::UInt32(100));
        props.push_field(gff_label!("StealthXPCurrent"), GffValue::UInt32(0));
        props.push_field(gff_label!("StealthXPLoss"), GffValue::UInt32(10));
        props.push_field(gff_label!("StealthXPEnabled"), GffValue::UInt8(1));
        props.push_field(gff_label!("TransPending"), GffValue::UInt8(0));
        props.push_field(gff_label!("TransPendNextID"), GffValue::UInt8(0));
        props.push_field(gff_label!("TransPendCurrID"), GffValue::UInt8(0));
        props.push_field(gff_label!("SunFogColor"), GffValue::UInt32(0x00ABCDEF));
        props.push_field(gff_label!("MusicDelay"), GffValue::Int32(6000));
        props.push_field(gff_label!("MusicDay"), GffValue::Int32(48));
        props.push_field(gff_label!("MusicNight"), GffValue::Int32(49));
        props.push_field(gff_label!("MusicBattle"), GffValue::Int32(25));
        props.push_field(gff_label!("AmbientSndDay"), GffValue::Int32(12));
        props.push_field(gff_label!("AmbientSndNight"), GffValue::Int32(13));
        props.push_field(gff_label!("AmbientSndDayVol"), GffValue::Int32(50));
        props.push_field(gff_label!("AmbientSndNitVol"), GffValue::Int32(40));
        root.push_field(
            gff_label!("AreaProperties"),
            GffValue::Struct(Box::new(props)),
        );

        // Empty lists for remaining types.
        root.push_field(gff_label!("List"), GffValue::List(vec![]));
        root.push_field(gff_label!("Door List"), GffValue::List(vec![]));
        root.push_field(gff_label!("WaypointList"), GffValue::List(vec![]));
        root.push_field(gff_label!("SoundList"), GffValue::List(vec![]));
        root.push_field(gff_label!("StoreList"), GffValue::List(vec![]));
        root.push_field(gff_label!("Encounter List"), GffValue::List(vec![]));
        root.push_field(gff_label!("AreaEffectList"), GffValue::List(vec![]));
        root.push_field(gff_label!("CameraList"), GffValue::List(vec![]));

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
            object_id: ObjectId::INVALID,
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
            gff_label!("TemplateResRef"),
            GffValue::ResRef(ResRef::new("m13aa_door01").expect("valid test resref")),
        );
        door.push_field(gff_label!("Tag"), GffValue::String("EnclaveDoor".into()));
        door.push_field(gff_label!("Bearing"), GffValue::Single(1.57));
        door.push_field(
            gff_label!("LinkedToModule"),
            GffValue::ResRef(ResRef::new("danm14aa").expect("valid test resref")),
        );
        door.push_field(
            gff_label!("LinkedTo"),
            GffValue::String("from_courtyard".into()),
        );
        door.push_field(gff_label!("LinkedToFlags"), GffValue::UInt8(2));
        door.push_field(
            gff_label!("TransitionDestin"),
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

        // No `GitCreature` here: the static creature path never reads the
        // label, so the type does not model it. See `git/creature.rs`.
        assert_eq!(
            GitItem::from_gff_struct(&empty).object_id,
            ObjectId::INVALID
        );
        assert_eq!(
            GitDoor::from_gff_struct(&empty).object_id,
            ObjectId::INVALID
        );
        assert_eq!(
            GitPlaceable::from_gff_struct(&empty).object_id,
            ObjectId::INVALID
        );
        assert_eq!(
            GitWaypoint::from_gff_struct(&empty).object_id,
            ObjectId::INVALID
        );
        assert_eq!(
            GitSound::from_gff_struct(&empty).object_id,
            ObjectId::INVALID
        );
        assert_eq!(
            GitTrigger::from_gff_struct(&empty).object_id,
            ObjectId::INVALID
        );
        assert_eq!(
            GitStore::from_gff_struct(&empty).object_id,
            ObjectId::INVALID
        );
        assert_eq!(
            GitEncounter::from_gff_struct(&empty).object_id,
            ObjectId::INVALID
        );
        assert_eq!(
            GitAreaEffect::from_gff_struct(&GffStruct::new(13)).object_id,
            ObjectId::INVALID
        );

        // The saved forms read the same label through the same instruction,
        // which runs before the static-versus-save branch, so they cannot
        // legitimately differ from the placements above. They defaulted to
        // zero until this was checked rather than assumed.
        assert_eq!(
            crate::git::creature::SavedCreature::from_struct(&empty).object_id,
            ObjectId::INVALID
        );
        assert_eq!(
            crate::git::door::SavedDoor::from_struct(&empty).object_id,
            ObjectId::INVALID
        );
        assert_eq!(
            crate::git::item::SavedItem::from_struct(&empty).object_id,
            ObjectId::INVALID
        );
        assert_eq!(
            crate::git::placeable::SavedPlaceable::from_struct(&empty).object_id,
            ObjectId::INVALID
        );
        assert_eq!(
            crate::git::sound::SavedSound::from_struct(&empty).object_id,
            ObjectId::INVALID
        );
        assert_eq!(
            crate::git::store::SavedStore::from_struct(&empty).object_id,
            ObjectId::INVALID
        );
        assert_eq!(
            crate::git::trigger::SavedTrigger::from_struct(&empty).object_id,
            ObjectId::INVALID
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
        assert!((p.placement.bearing - 1.57).abs() < 0.01);
        assert!((p.placement.x - 15.0).abs() < f32::EPSILON);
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

    /// Each GIT list declares at least the children it declared before.
    ///
    /// A floor rather than an exact count. The exact form asserted numbers
    /// that were only ever a snapshot, so declaring the saved forms' labels
    /// broke it without anything being wrong; a floor still catches the case
    /// that matters, which is a child table losing entries and taking the
    /// coverage check's reach down with it.
    #[test]
    fn every_list_declares_at_least_the_children_it_had() {
        const FLOOR: &[(&str, usize)] = &[
            ("Creature List", 104),
            ("List", 29),
            ("Door List", 60),
            ("Placeable List", 65),
            ("WaypointList", 17),
            ("SoundList", 27),
            ("TriggerList", 37),
            ("StoreList", 16),
            ("Encounter List", 7),
        ];
        let schema = Git::schema();
        for (label, floor) in FLOOR {
            let entry = schema
                .iter()
                .find(|f| f.label == *label)
                .unwrap_or_else(|| panic!("schema must contain {label}"));
            let children = entry
                .children
                .unwrap_or_else(|| panic!("{label} has children"));
            assert!(
                children.len() >= *floor,
                "{label} declares {} children, down from {floor}",
                children.len()
            );
        }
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
