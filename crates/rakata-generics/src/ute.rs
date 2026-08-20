//! UTE (`.ute`) typed generic wrapper.
//!
//! UTE resources are GFF-backed encounter templates that define what creatures
//! spawn, how many, and under what conditions.
//!
//! ## Scope
//! - Typed access for encounter identity, spawn config, difficulty, and scripts.
//! - Typed creature list (`CreatureList`) with per-entry template, CR, and
//!   single-spawn flag.
//! - Position, runtime state, area tracking, geometry, spawn points, area list,
//!   and spawn list are all fully modeled.
//!
//! ## Field Layout
//! ```text
//! UTE root struct
//! +-- TemplateResRef / Tag / LocalizedName / Comment / PaletteID
//! +-- Active / Reset / ResetTime / Respawns / SpawnOption
//! +-- MaxCreatures / RecCreatures / PlayerOnly / Faction
//! +-- DifficultyIndex / Difficulty
//! +-- XPosition / YPosition / ZPosition
//! +-- OnEntered / OnExit / OnHeartbeat / OnExhausted / OnUserDefined
//! +-- NumberSpawned / HeartbeatDay / HeartbeatTime / LastSpawnDay
//! +-- LastSpawnTime / LastEntered / LastLeft / Started / Exhausted
//! +-- CurrentSpawns / CustomScriptId
//! +-- AreaListMaxSize / SpawnPoolActive / AreaPoints
//! +-- CreatureList[]
//! |   +-- ResRef / CR / SingleSpawn
//! +-- Geometry[]
//! |   +-- X / Y / Z
//! +-- SpawnPointList[]
//! |   +-- X / Y / Z / Orientation
//! +-- AreaList[]
//! |   +-- AreaObject
//! +-- SpawnList[]
//!     +-- SpawnResRef / SpawnCR
//! ```

use std::io::{Cursor, Read, Write};

use crate::shared::ObjectId;
use rakata_core::{ResRef, StrRef};
use rakata_formats::gff::{
    get_bool, get_f32, get_i32, get_locstring, get_resref, get_string, get_u32, get_u8,
    upsert_field,
};
use rakata_formats::gff::{upsert_unless_default, upsert_unless_empty};
use rakata_formats::{
    gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffSchema, GffType,
        OmitAtDefault, OmitWhen, ReaderSubstitute,
    },
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffStruct,
    GffValue,
};
use thiserror::Error;

// ---------------------------------------------------------------------------
// Sub-struct types
// ---------------------------------------------------------------------------

/// A single vertex in the encounter's boundary geometry (`Geometry` list).
#[derive(Debug, Clone, PartialEq)]
pub struct UteGeometryVertex {
    /// X coordinate.
    pub x: f32,
    /// Y coordinate.
    pub y: f32,
    /// Z coordinate.
    pub z: f32,
}

impl UteGeometryVertex {
    fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            x: get_f32(s, "X").unwrap_or(0.0),
            y: get_f32(s, "Y").unwrap_or(0.0),
            z: get_f32(s, "Z").unwrap_or(0.0),
        }
    }

    fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        s.push_field("X", GffValue::Single(self.x));
        s.push_field("Y", GffValue::Single(self.y));
        s.push_field("Z", GffValue::Single(self.z));
        s
    }
}

/// A spawn point in the encounter (`SpawnPointList` list).
#[derive(Debug, Clone, PartialEq)]
pub struct UteSpawnPoint {
    /// X coordinate.
    pub x: f32,
    /// Y coordinate.
    pub y: f32,
    /// Z coordinate.
    pub z: f32,
    /// Facing orientation in radians.
    pub orientation: f32,
}

impl UteSpawnPoint {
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
        s.push_field("X", GffValue::Single(self.x));
        s.push_field("Y", GffValue::Single(self.y));
        s.push_field("Z", GffValue::Single(self.z));
        s.push_field("Orientation", GffValue::Single(self.orientation));
        s
    }
}

/// An entry in the encounter's area tracking list (`AreaList` list).
#[derive(Debug, Clone, PartialEq)]
pub struct UteAreaEntry {
    /// Area object identifier (`AreaObject`).
    pub area_object: u32,
}

impl UteAreaEntry {
    fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            area_object: get_u32(s, "AreaObject").unwrap_or(0),
        }
    }

    fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        s.push_field("AreaObject", GffValue::UInt32(self.area_object));
        s
    }
}

/// An entry in the encounter's spawn resource list (`SpawnList` list).
#[derive(Debug, Clone, PartialEq)]
pub struct UteSpawnEntry {
    /// Spawn creature resref (`SpawnResRef`).
    pub spawn_resref: ResRef,
    /// Spawn challenge rating (`SpawnCR`).
    pub spawn_cr: f32,
}

impl UteSpawnEntry {
    fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            spawn_resref: get_resref(s, "SpawnResRef").unwrap_or_default(),
            spawn_cr: get_f32(s, "SpawnCR").unwrap_or(0.0),
        }
    }

    fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        s.push_field("SpawnResRef", GffValue::ResRef(self.spawn_resref));
        s.push_field("SpawnCR", GffValue::Single(self.spawn_cr));
        s
    }
}

// ---------------------------------------------------------------------------
// UteCreature
// ---------------------------------------------------------------------------

/// A single entry in the encounter's creature table.
#[derive(Debug, Clone, PartialEq)]
pub struct UteCreature {
    /// Creature template resref (`ResRef`).
    pub resref: ResRef,
    /// Challenge rating (`CR`).
    pub cr: f32,
    /// Single-spawn flag (`SingleSpawn`).
    pub single_spawn: bool,
}

impl Default for UteCreature {
    fn default() -> Self {
        Self {
            resref: ResRef::blank(),
            cr: 0.0,
            single_spawn: false,
        }
    }
}

impl UteCreature {
    fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            resref: get_resref(s, "ResRef").unwrap_or_default(),
            cr: get_f32(s, "CR").unwrap_or(0.0),
            single_spawn: get_bool(s, "SingleSpawn").unwrap_or(false),
        }
    }

    fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        s.push_field("ResRef", GffValue::ResRef(self.resref));
        s.push_field("CR", GffValue::Single(self.cr));
        s.push_field("SingleSpawn", GffValue::UInt8(u8::from(self.single_spawn)));
        s
    }
}

// ---------------------------------------------------------------------------
// Ute
// ---------------------------------------------------------------------------

/// Typed UTE model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq)]
pub struct Ute {
    // --- Identity ---
    /// Encounter template resref (`TemplateResRef`). Legacy artifact completely ignored by the engine.
    pub template_resref: ResRef,
    /// Encounter tag (`Tag`).
    pub tag: String,
    /// Localized encounter name (`LocalizedName`).
    pub name: GffLocalizedString,
    /// Toolset comment (`Comment`). Legacy artifact completely ignored by the engine.
    pub comment: String,
    /// Palette ID (`PaletteID`). Legacy artifact completely ignored by the engine.
    pub palette_id: u8,

    // --- Spawn configuration ---
    /// Whether the encounter is active (`Active`). Encounter must contain at least one creature if active.
    pub active: bool,
    /// Whether the encounter resets (`Reset`).
    pub reset: bool,
    /// Reset time in seconds (`ResetTime`).
    pub reset_time: i32,
    /// Number of respawns (`Respawns`).
    pub respawns: i32,
    /// Spawn option flag (`SpawnOption`).
    pub spawn_option: i32,
    /// Maximum creatures (`MaxCreatures`).
    pub max_creatures: i32,
    /// Recommended creatures (`RecCreatures`).
    pub rec_creatures: i32,
    /// Player-only flag (`PlayerOnly`).
    pub player_only: bool,
    /// Faction identifier (`Faction`).
    pub faction_id: u32,

    // --- Difficulty ---
    /// Difficulty index (`DifficultyIndex`).
    pub difficulty_index: i32,
    /// Difficulty value (`Difficulty`). Ignored by the engine in favor of `difficulty_index` when statically defined.
    pub difficulty: i32,

    // --- Position ---
    /// X position in area (`XPosition`).
    pub x_position: f32,
    /// Y position in area (`YPosition`).
    pub y_position: f32,
    /// Z position in area (`ZPosition`).
    pub z_position: f32,

    // --- Scripts ---
    /// On-entered script (`OnEntered`).
    pub on_entered: ResRef,
    /// On-exit script (`OnExit`).
    pub on_exit: ResRef,
    /// On-heartbeat script (`OnHeartbeat`).
    pub on_heartbeat: ResRef,
    /// On-exhausted script (`OnExhausted`).
    pub on_exhausted: ResRef,
    /// On-user-defined script (`OnUserDefined`).
    pub on_user_defined: ResRef,

    // --- Runtime state ---
    /// Number of creatures spawned so far (`NumberSpawned`).
    pub number_spawned: i32,
    /// Heartbeat day counter (`HeartbeatDay`).
    pub heartbeat_day: u32,
    /// Heartbeat time counter (`HeartbeatTime`).
    pub heartbeat_time: u32,
    /// Day of last spawn (`LastSpawnDay`).
    pub last_spawn_day: u32,
    /// Time of last spawn (`LastSpawnTime`).
    pub last_spawn_time: u32,
    /// Last-entered object ID (`LastEntered`).
    pub last_entered: u32,
    /// Last-left object ID (`LastLeft`).
    pub last_left: u32,
    /// Whether the encounter has started (`Started`).
    pub started: bool,
    /// Whether the encounter is exhausted (`Exhausted`).
    pub exhausted: bool,
    /// Current live spawn count (`CurrentSpawns`).
    pub current_spawns: i32,
    /// Custom script identifier (`CustomScriptId`).
    pub custom_script_id: i32,

    // --- Area tracking ---
    /// Maximum size of the area list (`AreaListMaxSize`).
    pub area_list_max_size: i32,
    /// Active spawn pool value (`SpawnPoolActive`).
    pub spawn_pool_active: f32,
    /// Area points value (`AreaPoints`).
    pub area_points: f32,

    // --- Creature list ---
    /// Creatures that can spawn in this encounter (`CreatureList`).
    pub creatures: Vec<UteCreature>,

    // --- Geometry ---
    /// Boundary geometry vertices (`Geometry`). If an empty list is explicitly present in the data, the engine will crash on load.
    pub geometry: Vec<UteGeometryVertex>,

    // --- Spawn points ---
    /// Spawn point positions (`SpawnPointList`).
    pub spawn_points: Vec<UteSpawnPoint>,

    // --- Area list ---
    /// Area tracking entries (`AreaList`).
    pub area_list: Vec<UteAreaEntry>,

    // --- Spawn list ---
    /// Spawn resource entries (`SpawnList`).
    pub spawn_list: Vec<UteSpawnEntry>,
}

impl Default for Ute {
    fn default() -> Self {
        Self {
            template_resref: ResRef::blank(),
            tag: String::new(),
            name: GffLocalizedString::new(StrRef::invalid()),
            comment: String::new(),
            palette_id: 0,
            active: true,
            reset: false,
            reset_time: 60,
            respawns: 0,
            spawn_option: 0,
            max_creatures: 8,
            rec_creatures: 2,
            player_only: false,
            faction_id: 1,
            difficulty_index: 0,
            difficulty: 0,
            x_position: 0.0,
            y_position: 0.0,
            z_position: 0.0,
            on_entered: ResRef::blank(),
            on_exit: ResRef::blank(),
            on_heartbeat: ResRef::blank(),
            on_exhausted: ResRef::blank(),
            on_user_defined: ResRef::blank(),
            number_spawned: 0,
            heartbeat_day: 0,
            heartbeat_time: 0,
            last_spawn_day: 0,
            last_spawn_time: 0,
            // Object references, not calendar integers: the constructor
            // writes OBJECT_INVALID literally.
            last_entered: ObjectId::INVALID.get(),
            last_left: ObjectId::INVALID.get(),
            started: false,
            exhausted: false,
            current_spawns: 0,
            custom_script_id: 0,
            area_list_max_size: 16,
            spawn_pool_active: 0.0,
            area_points: 0.0,
            creatures: Vec::new(),
            geometry: Vec::new(),
            spawn_points: Vec::new(),
            area_list: Vec::new(),
            spawn_list: Vec::new(),
        }
    }
}

impl Ute {
    /// Creates an empty UTE value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds typed UTE data from a parsed GFF container.
    pub fn from_gff(gff: &Gff) -> Result<Self, UteError> {
        if gff.file_type != *b"UTE " && gff.file_type != *b"GFF " {
            return Err(UteError::UnsupportedFileType(gff.file_type));
        }

        let root = &gff.root;

        if matches!(root.field("LocalizedName"), Some(value) if !matches!(value, GffValue::LocalizedString(_)))
        {
            return Err(UteError::TypeMismatch {
                field: "LocalizedName",
                expected: "LocalizedString",
            });
        }

        let creatures = match root.field("CreatureList") {
            Some(GffValue::List(elements)) => {
                elements.iter().map(UteCreature::from_gff_struct).collect()
            }
            _ => Vec::new(),
        };

        let geometry = match root.field("Geometry") {
            Some(GffValue::List(structs)) => structs
                .iter()
                .map(UteGeometryVertex::from_gff_struct)
                .collect(),
            _ => Vec::new(),
        };

        let spawn_points = match root.field("SpawnPointList") {
            Some(GffValue::List(structs)) => {
                structs.iter().map(UteSpawnPoint::from_gff_struct).collect()
            }
            _ => Vec::new(),
        };

        let area_list = match root.field("AreaList") {
            Some(GffValue::List(structs)) => {
                structs.iter().map(UteAreaEntry::from_gff_struct).collect()
            }
            _ => Vec::new(),
        };

        let spawn_list = match root.field("SpawnList") {
            Some(GffValue::List(structs)) => {
                structs.iter().map(UteSpawnEntry::from_gff_struct).collect()
            }
            _ => Vec::new(),
        };

        Ok(Self {
            template_resref: get_resref(root, "TemplateResRef").unwrap_or_default(),
            tag: get_string(root, "Tag").unwrap_or_default(),
            name: get_locstring(root, "LocalizedName")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            comment: get_string(root, "Comment").unwrap_or_default(),
            palette_id: get_u8(root, "PaletteID").unwrap_or(0),
            active: get_bool(root, "Active").unwrap_or(true),
            reset: get_bool(root, "Reset").unwrap_or(false),
            reset_time: get_i32(root, "ResetTime").unwrap_or(60),
            respawns: get_i32(root, "Respawns").unwrap_or(0),
            spawn_option: get_i32(root, "SpawnOption").unwrap_or(0),
            max_creatures: get_i32(root, "MaxCreatures").unwrap_or(8),
            rec_creatures: get_i32(root, "RecCreatures").unwrap_or(2),
            player_only: get_bool(root, "PlayerOnly").unwrap_or(false),
            faction_id: get_u32(root, "Faction").unwrap_or(1),
            difficulty_index: get_i32(root, "DifficultyIndex").unwrap_or(0),
            difficulty: get_i32(root, "Difficulty").unwrap_or(0),
            x_position: get_f32(root, "XPosition").unwrap_or(0.0),
            y_position: get_f32(root, "YPosition").unwrap_or(0.0),
            z_position: get_f32(root, "ZPosition").unwrap_or(0.0),
            on_entered: get_resref(root, "OnEntered").unwrap_or_default(),
            on_exit: get_resref(root, "OnExit").unwrap_or_default(),
            on_heartbeat: get_resref(root, "OnHeartbeat").unwrap_or_default(),
            on_exhausted: get_resref(root, "OnExhausted").unwrap_or_default(),
            on_user_defined: get_resref(root, "OnUserDefined").unwrap_or_default(),
            number_spawned: get_i32(root, "NumberSpawned").unwrap_or(0),
            heartbeat_day: get_u32(root, "HeartbeatDay").unwrap_or(0),
            heartbeat_time: get_u32(root, "HeartbeatTime").unwrap_or(0),
            last_spawn_day: get_u32(root, "LastSpawnDay").unwrap_or(0),
            last_spawn_time: get_u32(root, "LastSpawnTime").unwrap_or(0),
            last_entered: get_u32(root, "LastEntered").unwrap_or(ObjectId::INVALID.get()),
            last_left: get_u32(root, "LastLeft").unwrap_or(ObjectId::INVALID.get()),
            started: get_bool(root, "Started").unwrap_or(false),
            exhausted: get_bool(root, "Exhausted").unwrap_or(false),
            current_spawns: get_i32(root, "CurrentSpawns").unwrap_or(0),
            custom_script_id: get_i32(root, "CustomScriptId").unwrap_or(0),
            area_list_max_size: get_i32(root, "AreaListMaxSize").unwrap_or(16),
            spawn_pool_active: get_f32(root, "SpawnPoolActive").unwrap_or(0.0),
            area_points: get_f32(root, "AreaPoints").unwrap_or(0.0),
            creatures,
            geometry,
            spawn_points,
            area_list,
            spawn_list,
        })
    }

    /// Converts this typed UTE value into a GFF container.
    ///
    /// All fields are written from scratch - no source template is retained.
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);

        upsert_field(
            &mut root,
            "TemplateResRef",
            GffValue::ResRef(self.template_resref),
        );
        upsert_field(&mut root, "Tag", GffValue::String(self.tag.clone()));
        upsert_field(
            &mut root,
            "LocalizedName",
            GffValue::LocalizedString(self.name.clone()),
        );
        upsert_field(&mut root, "Comment", GffValue::String(self.comment.clone()));
        upsert_field(&mut root, "PaletteID", GffValue::UInt8(self.palette_id));

        upsert_field(&mut root, "Active", GffValue::UInt8(u8::from(self.active)));
        upsert_field(&mut root, "Reset", GffValue::UInt8(u8::from(self.reset)));
        upsert_field(&mut root, "ResetTime", GffValue::Int32(self.reset_time));
        upsert_field(&mut root, "Respawns", GffValue::Int32(self.respawns));
        upsert_field(&mut root, "SpawnOption", GffValue::Int32(self.spawn_option));
        upsert_field(
            &mut root,
            "MaxCreatures",
            GffValue::Int32(self.max_creatures),
        );
        upsert_field(
            &mut root,
            "RecCreatures",
            GffValue::Int32(self.rec_creatures),
        );
        upsert_field(
            &mut root,
            "PlayerOnly",
            GffValue::UInt8(u8::from(self.player_only)),
        );
        upsert_field(&mut root, "Faction", GffValue::UInt32(self.faction_id));

        upsert_field(
            &mut root,
            "DifficultyIndex",
            GffValue::Int32(self.difficulty_index),
        );
        upsert_field(&mut root, "Difficulty", GffValue::Int32(self.difficulty));

        upsert_unless_default(
            &mut root,
            Self::schema(),
            "XPosition",
            GffValue::Single(self.x_position),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "YPosition",
            GffValue::Single(self.y_position),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "ZPosition",
            GffValue::Single(self.z_position),
        );

        upsert_field(&mut root, "OnEntered", GffValue::ResRef(self.on_entered));
        upsert_field(&mut root, "OnExit", GffValue::ResRef(self.on_exit));
        upsert_field(
            &mut root,
            "OnHeartbeat",
            GffValue::ResRef(self.on_heartbeat),
        );
        upsert_field(
            &mut root,
            "OnExhausted",
            GffValue::ResRef(self.on_exhausted),
        );
        upsert_field(
            &mut root,
            "OnUserDefined",
            GffValue::ResRef(self.on_user_defined),
        );

        upsert_unless_default(
            &mut root,
            Self::schema(),
            "NumberSpawned",
            GffValue::Int32(self.number_spawned),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "HeartbeatDay",
            GffValue::UInt32(self.heartbeat_day),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "HeartbeatTime",
            GffValue::UInt32(self.heartbeat_time),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "LastSpawnDay",
            GffValue::UInt32(self.last_spawn_day),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "LastSpawnTime",
            GffValue::UInt32(self.last_spawn_time),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "LastEntered",
            GffValue::UInt32(self.last_entered),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "LastLeft",
            GffValue::UInt32(self.last_left),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "Started",
            GffValue::UInt8(u8::from(self.started)),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "Exhausted",
            GffValue::UInt8(u8::from(self.exhausted)),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "CurrentSpawns",
            GffValue::Int32(self.current_spawns),
        );
        upsert_field(
            &mut root,
            // Written unconditionally, and this one is protective rather
            // than merely redundant. `ute.md` records the member as never
            // assigned by the constructor and the object allocated unzeroed,
            // so an absent field leaves whatever was in that memory, and
            // `GetUserDefinedEventNumber()` reads it directly. A script can
            // call that before any event has fired and get heap garbage. The
            // page calls it a live correctness hazard, so writing a
            // deterministic value is better than matching vanilla here.
            "CustomScriptId",
            GffValue::Int32(self.custom_script_id),
        );

        upsert_unless_default(
            &mut root,
            Self::schema(),
            "AreaListMaxSize",
            GffValue::Int32(self.area_list_max_size),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "SpawnPoolActive",
            GffValue::Single(self.spawn_pool_active),
        );
        // Written unconditionally, for the same unzeroed-memory reason as
        // `CustomScriptId` above, though the consequence differs. `ute.md`
        // has the spawn-pool maths overwriting this fully before reading it
        // back on every path traced, so garbage is inert there. It stops
        // short of settling whether `CalculateSpawnPool` can run before the
        // encounter has an assigned area, which is the path that would make
        // it bite, so "inert on every path traced" is the claim rather than
        // "inert".
        upsert_field(&mut root, "AreaPoints", GffValue::Single(self.area_points));

        let creature_structs: Vec<GffStruct> =
            self.creatures.iter().map(|c| c.to_gff_struct()).collect();
        upsert_field(&mut root, "CreatureList", GffValue::List(creature_structs));

        // The one list here whose empty form is not the same as its absence.
        // A present `Geometry` holding zero vertices makes the engine log
        // "has geometry, but no vertices" and abort the encounter's load
        // outright; omitting the field skips the read instead. Writing the
        // empty list turned a loadable encounter into an unloadable one, and
        // no vanilla `.ute` carries the field at all.
        //
        // Deliberately not on the omit list, whose rows mean "no real file
        // carries this and the value is redundant". This one is a crash to
        // avoid, and filing it under redundancy would lose that.
        if !self.geometry.is_empty() {
            let geometry_structs: Vec<GffStruct> =
                self.geometry.iter().map(|v| v.to_gff_struct()).collect();
            upsert_field(&mut root, "Geometry", GffValue::List(geometry_structs));
        }

        let spawn_point_structs: Vec<GffStruct> = self
            .spawn_points
            .iter()
            .map(|p| p.to_gff_struct())
            .collect();
        upsert_unless_empty(
            &mut root,
            Self::schema(),
            "SpawnPointList",
            spawn_point_structs,
        );

        let area_list_structs: Vec<GffStruct> =
            self.area_list.iter().map(|a| a.to_gff_struct()).collect();
        upsert_unless_empty(&mut root, Self::schema(), "AreaList", area_list_structs);

        let spawn_list_structs: Vec<GffStruct> =
            self.spawn_list.iter().map(|e| e.to_gff_struct()).collect();
        upsert_unless_empty(&mut root, Self::schema(), "SpawnList", spawn_list_structs);

        Gff::new(*b"UTE ", root)
    }
}

/// Errors produced while reading or writing typed UTE data.
#[derive(Debug, Error)]
pub enum UteError {
    /// Source file type is not supported by this parser.
    #[error("unsupported UTE file type: {0:?}")]
    UnsupportedFileType([u8; 4]),
    /// A required container field had an unexpected runtime type.
    #[error("UTE field `{field}` has incompatible type (expected {expected})")]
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

/// Reads typed UTE data from a reader at the current stream position.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_ute<R: Read>(reader: &mut R) -> Result<Ute, UteError> {
    let gff = read_gff(reader)?;
    Ute::from_gff(&gff)
}

/// Reads typed UTE data directly from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_ute_from_bytes(bytes: &[u8]) -> Result<Ute, UteError> {
    let gff = read_gff_from_bytes(bytes)?;
    Ute::from_gff(&gff)
}

/// Writes typed UTE data to an output writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, ute))
)]
pub fn write_ute<W: Write>(writer: &mut W, ute: &Ute) -> Result<(), UteError> {
    let gff = ute.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Serializes typed UTE data into a byte vector.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(ute)))]
pub fn write_ute_to_vec(ute: &Ute) -> Result<Vec<u8>, UteError> {
    let mut cursor = Cursor::new(Vec::new());
    write_ute(&mut cursor, ute)?;
    Ok(cursor.into_inner())
}

/// UTE `Geometry` list entry child schema.
static GEOMETRY_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "X",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Y",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Z",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

/// UTE `CreatureList` list entry child schema.
static CREATURE_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "ResRef",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "CR",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "SingleSpawn",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

/// UTE `SpawnPointList` list entry child schema.
static SPAWN_POINT_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "X",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Y",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Z",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Orientation",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

/// UTE `AreaList` list entry child schema.
static AREA_LIST_CHILDREN: &[FieldSchema] = &[FieldSchema {
    label: "AreaObject",
    expected_type: GffType::UInt32,
    life: FieldLife::Unexamined,
    required: false,
    absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
    children: None,
    constraint: None,
    omit_at_default: None,
}];

/// UTE `SpawnList` list entry child schema.
static SPAWN_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "SpawnResRef",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "SpawnCR",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

impl GffSchema for Ute {
    fn schema() -> &'static [FieldSchema] {
        static SCHEMA: &[FieldSchema] = &[
            // --- Identity ---
            FieldSchema {
                label: "Tag",
                expected_type: GffType::String,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unanswered(DocCitation::new("ute.md#absent-field-defaults: Tag is not among the fields the constructor table names, and the page's carry-over statement covers the scalars it tabulates rather than this one"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "LocalizedName",
                expected_type: GffType::LocalizedString,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::EmptyLocalizedString, DocCitation::new("ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Spawn configuration ---
            FieldSchema {
                label: "Active",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(1), DocCitation::new("ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held; Active is the one boolean on this struct that constructs to nonzero")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Reset",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ResetTime",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Int32(60), DocCitation::new("ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Respawns",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Int32(0), DocCitation::new("ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "SpawnOption",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Int32(0), DocCitation::new("ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "MaxCreatures",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Int32(8), DocCitation::new("ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "RecCreatures",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Int32(2), DocCitation::new("ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "PlayerOnly",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Faction",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt32(1), DocCitation::new("ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Difficulty ---
            FieldSchema {
                label: "DifficultyIndex",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unanswered(DocCitation::new("ute.md#absent-field-defaults: shares the reader's carry-over idiom, so the value is whatever the constructor left; the page names the constructed value for the fields it tabulates and not for this one"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Difficulty",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unanswered(DocCitation::new("ute.md#absent-field-defaults: shares the reader's carry-over idiom, so the value is whatever the constructor left; the page names the constructed value for the fields it tabulates and not for this one"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Position ---
            FieldSchema {
                label: "XPosition",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Single(0.0), DocCitation::new("ute.md: each coordinate is read against its own current value and the assembled vector is passed through SetPosition again, so an absent position carries over the origin and is then re-stamped onto it")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 133,
            }),
            },
            FieldSchema {
                label: "YPosition",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Single(0.0), DocCitation::new("ute.md: each coordinate is read against its own current value and the assembled vector is passed through SetPosition again, so an absent position carries over the origin and is then re-stamped onto it")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 133,
            }),
            },
            FieldSchema {
                label: "ZPosition",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Single(0.0), DocCitation::new("ute.md: each coordinate is read against its own current value and the assembled vector is passed through SetPosition again, so an absent position carries over the origin and is then re-stamped onto it")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 133,
            }),
            },
            // --- Scripts (5) ---
            FieldSchema {
                label: "OnEntered",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text(""), DocCitation::new("ute.md: the five script slots are read in order with the identical carry-over mechanism, all from an empty constructed resref")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnExit",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text(""), DocCitation::new("ute.md: the five script slots are read in order with the identical carry-over mechanism, all from an empty constructed resref")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnHeartbeat",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text(""), DocCitation::new("ute.md: the five script slots are read in order with the identical carry-over mechanism, all from an empty constructed resref")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnExhausted",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text(""), DocCitation::new("ute.md: the five script slots are read in order with the identical carry-over mechanism, all from an empty constructed resref")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnUserDefined",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text(""), DocCitation::new("ute.md: the five script slots are read in order with the identical carry-over mechanism, all from an empty constructed resref")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Runtime state ---
            FieldSchema {
                label: "NumberSpawned",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Int32(0), DocCitation::new("ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 133,
            }),
            },
            FieldSchema {
                label: "HeartbeatDay",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt32(0), DocCitation::new("ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 133,
            }),
            },
            FieldSchema {
                label: "HeartbeatTime",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt32(0), DocCitation::new("ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 133,
            }),
            },
            FieldSchema {
                label: "LastSpawnDay",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt32(0), DocCitation::new("ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 133,
            }),
            },
            FieldSchema {
                label: "LastSpawnTime",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt32(0), DocCitation::new("ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 133,
            }),
            },
            FieldSchema {
                label: "LastEntered",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt32(0x7F00_0000), DocCitation::new("ute.md: LastEntered and LastLeft are genuine object references despite sitting beside the calendar integers; the constructor writes 0x7F000000 literally, not 0")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 133,
            }),
            },
            FieldSchema {
                label: "LastLeft",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt32(0x7F00_0000), DocCitation::new("ute.md: LastEntered and LastLeft are genuine object references despite sitting beside the calendar integers; the constructor writes 0x7F000000 literally, not 0")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 133,
            }),
            },
            FieldSchema {
                label: "Started",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held; Started and Exhausted both construct to false")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 133,
            }),
            },
            FieldSchema {
                label: "Exhausted",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held; Started and Exhausted both construct to false")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 133,
            }),
            },
            FieldSchema {
                label: "CurrentSpawns",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Int32(0), DocCitation::new("ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 133,
            }),
            },
            FieldSchema {
                label: "CustomScriptId",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Undefined(DocCitation::new("ute.md: the constructor never assigns this member and the object is allocated unzeroed with no memset, so an absent field carries over whatever heap garbage was there rather than a stable value"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Area tracking ---
            FieldSchema {
                label: "AreaListMaxSize",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Int32(16), DocCitation::new("ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 133,
            }),
            },
            FieldSchema {
                label: "SpawnPoolActive",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Single(0.0), DocCitation::new("ute.md: SpawnPoolActive is a float, confirmed against both the struct layout and the ReadFieldFLOAT call, not the integer its neighbours suggest")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 133,
            }),
            },
            FieldSchema {
                label: "AreaPoints",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Undefined(DocCitation::new("ute.md: the constructor never assigns this member and the object is allocated unzeroed with no memset, so an absent field carries over whatever heap garbage was there rather than a stable value"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Engine-read lists ---
            FieldSchema {
                label: "Geometry",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("ute.md: the geometry fallback that synthesises a four-vertex box only fires under a spawn-position-override mode the encounter loader's sole caller never enables, so no real load path reaches it and an omitted list stays as already built"), ReaderSubstitute::NotDerived),
                children: Some(GEOMETRY_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "CreatureList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("ute.md: each list is only reloaded if present and non-empty, so omitting it leaves that list exactly as already built, empty on a fresh encounter"), ReaderSubstitute::NotDerived),
                children: Some(CREATURE_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "SpawnPointList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("ute.md: each list is only reloaded if present and non-empty, so omitting it leaves that list exactly as already built, empty on a fresh encounter"), ReaderSubstitute::NotDerived),
                children: Some(SPAWN_POINT_LIST_CHILDREN),
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::Empty,
                files: 133,
            }),
            },
            FieldSchema {
                label: "AreaList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("ute.md: each list is only reloaded if present and non-empty, so omitting it leaves that list exactly as already built, empty on a fresh encounter"), ReaderSubstitute::NotDerived),
                children: Some(AREA_LIST_CHILDREN),
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::Empty,
                files: 133,
            }),
            },
            FieldSchema {
                label: "SpawnList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("ute.md: each list is only reloaded if present and non-empty, so omitting it leaves that list exactly as already built, empty on a fresh encounter"), ReaderSubstitute::NotDerived),
                children: Some(SPAWN_LIST_CHILDREN),
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::Empty,
                files: 133,
            }),
            },
            // --- Toolset-only fields ---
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
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "PaletteID",
                expected_type: GffType::UInt8,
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

    #[test]
    fn empty_geometry_is_omitted_and_a_real_boundary_is_written() {
        // The only guard on this. A write-site conditional has nothing
        // covering it the way a schema entry's omit opt-in does,
        // and the corpus measurement that would catch a regression only runs
        // by hand against a real install.
        //
        // Both directions, because each failure is different. Writing the
        // empty list puts a field on the file that aborts the encounter's
        // load; dropping a real boundary loses the encounter's shape.
        let empty = Ute::default();
        assert!(empty.geometry.is_empty());
        assert!(empty.to_gff().root.field("Geometry").is_none());

        let bounded = Ute {
            geometry: vec![UteGeometryVertex {
                x: 1.0,
                y: 2.0,
                z: 3.0,
            }],
            ..Ute::default()
        };
        let written = bounded.to_gff();
        let Some(GffValue::List(vertices)) = written.root.field("Geometry") else {
            panic!("a non-empty boundary must be written");
        };
        assert_eq!(vertices.len(), 1);
    }

    /// Build a minimal UTE GFF for testing.
    fn make_test_ute_gff() -> Gff {
        let mut root = GffStruct::new(-1);
        root.push_field("Tag", GffValue::String("TestEncounter".into()));
        root.push_field("TemplateResRef", GffValue::resref_lit("enc_test001"));
        root.push_field(
            "LocalizedName",
            GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(12345))),
        );
        root.push_field("Comment", GffValue::String("test comment".into()));
        root.push_field("PaletteID", GffValue::UInt8(3));
        root.push_field("Active", GffValue::UInt8(1));
        root.push_field("Reset", GffValue::UInt8(1));
        root.push_field("ResetTime", GffValue::Int32(120));
        root.push_field("Respawns", GffValue::Int32(-1));
        root.push_field("SpawnOption", GffValue::Int32(1));
        root.push_field("MaxCreatures", GffValue::Int32(4));
        root.push_field("RecCreatures", GffValue::Int32(2));
        root.push_field("PlayerOnly", GffValue::UInt8(0));
        root.push_field("Faction", GffValue::UInt32(1));
        root.push_field("DifficultyIndex", GffValue::Int32(3));
        root.push_field("Difficulty", GffValue::Int32(2));
        root.push_field("OnEntered", GffValue::resref_lit("k_enc_enter"));
        root.push_field("OnExit", GffValue::resref_lit("k_enc_exit"));
        root.push_field("OnHeartbeat", GffValue::resref_lit(""));
        root.push_field("OnExhausted", GffValue::resref_lit("k_enc_exhaust"));
        root.push_field("OnUserDefined", GffValue::resref_lit(""));

        // Creature list with two entries.
        let mut c1 = GffStruct::new(0);
        c1.push_field("ResRef", GffValue::resref_lit("k_def_yourpaty"));
        c1.push_field("CR", GffValue::Single(3.0));
        c1.push_field("SingleSpawn", GffValue::UInt8(0));

        let mut c2 = GffStruct::new(0);
        c2.push_field("ResRef", GffValue::resref_lit("k_def_darkjedi"));
        c2.push_field("CR", GffValue::Single(5.5));
        c2.push_field("SingleSpawn", GffValue::UInt8(1));

        root.push_field("CreatureList", GffValue::List(vec![c1, c2]));

        Gff::new(*b"UTE ", root)
    }

    /// Build a fully-populated UTE GFF with all typed fields for roundtrip testing.
    fn make_full_ute_gff() -> Gff {
        let mut root = GffStruct::new(-1);

        // Identity
        root.push_field("Tag", GffValue::String("FullEncounter".into()));
        root.push_field("TemplateResRef", GffValue::resref_lit("enc_full001"));
        root.push_field(
            "LocalizedName",
            GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(99999))),
        );
        root.push_field("Comment", GffValue::String("full test".into()));
        root.push_field("PaletteID", GffValue::UInt8(7));

        // Spawn config
        root.push_field("Active", GffValue::UInt8(1));
        root.push_field("Reset", GffValue::UInt8(0));
        root.push_field("ResetTime", GffValue::Int32(60));
        root.push_field("Respawns", GffValue::Int32(3));
        root.push_field("SpawnOption", GffValue::Int32(2));
        root.push_field("MaxCreatures", GffValue::Int32(6));
        root.push_field("RecCreatures", GffValue::Int32(3));
        root.push_field("PlayerOnly", GffValue::UInt8(1));
        root.push_field("Faction", GffValue::UInt32(42));

        // Difficulty
        root.push_field("DifficultyIndex", GffValue::Int32(5));
        root.push_field("Difficulty", GffValue::Int32(4));

        // Position
        root.push_field("XPosition", GffValue::Single(10.5));
        root.push_field("YPosition", GffValue::Single(20.25));
        root.push_field("ZPosition", GffValue::Single(-3.0));

        // Scripts
        root.push_field("OnEntered", GffValue::resref_lit("s_enter"));
        root.push_field("OnExit", GffValue::resref_lit("s_exit"));
        root.push_field("OnHeartbeat", GffValue::resref_lit("s_hb"));
        root.push_field("OnExhausted", GffValue::resref_lit("s_exhaust"));
        root.push_field("OnUserDefined", GffValue::resref_lit("s_ud"));

        // Runtime state
        root.push_field("NumberSpawned", GffValue::Int32(12));
        root.push_field("HeartbeatDay", GffValue::UInt32(100));
        root.push_field("HeartbeatTime", GffValue::UInt32(200));
        root.push_field("LastSpawnDay", GffValue::UInt32(101));
        root.push_field("LastSpawnTime", GffValue::UInt32(201));
        root.push_field("LastEntered", GffValue::UInt32(555));
        root.push_field("LastLeft", GffValue::UInt32(444));
        root.push_field("Started", GffValue::UInt8(1));
        root.push_field("Exhausted", GffValue::UInt8(0));
        root.push_field("CurrentSpawns", GffValue::Int32(3));
        root.push_field("CustomScriptId", GffValue::Int32(77));

        // Area tracking
        root.push_field("AreaListMaxSize", GffValue::Int32(10));
        root.push_field("SpawnPoolActive", GffValue::Single(1.5));
        root.push_field("AreaPoints", GffValue::Single(2.75));

        // Creature list
        let mut c1 = GffStruct::new(0);
        c1.push_field("ResRef", GffValue::resref_lit("cr_sith01"));
        c1.push_field("CR", GffValue::Single(4.0));
        c1.push_field("SingleSpawn", GffValue::UInt8(1));
        root.push_field("CreatureList", GffValue::List(vec![c1]));

        // Geometry
        let mut g1 = GffStruct::new(0);
        g1.push_field("X", GffValue::Single(1.0));
        g1.push_field("Y", GffValue::Single(2.0));
        g1.push_field("Z", GffValue::Single(3.0));
        let mut g2 = GffStruct::new(0);
        g2.push_field("X", GffValue::Single(4.0));
        g2.push_field("Y", GffValue::Single(5.0));
        g2.push_field("Z", GffValue::Single(6.0));
        root.push_field("Geometry", GffValue::List(vec![g1, g2]));

        // SpawnPointList
        let mut sp = GffStruct::new(0);
        sp.push_field("X", GffValue::Single(11.0));
        sp.push_field("Y", GffValue::Single(22.0));
        sp.push_field("Z", GffValue::Single(33.0));
        sp.push_field("Orientation", GffValue::Single(1.57));
        root.push_field("SpawnPointList", GffValue::List(vec![sp]));

        // AreaList
        let mut ae = GffStruct::new(0);
        ae.push_field("AreaObject", GffValue::UInt32(9001));
        root.push_field("AreaList", GffValue::List(vec![ae]));

        // SpawnList
        let mut se = GffStruct::new(0);
        se.push_field("SpawnResRef", GffValue::resref_lit("sp_ref01"));
        se.push_field("SpawnCR", GffValue::Single(2.5));
        root.push_field("SpawnList", GffValue::List(vec![se]));

        Gff::new(*b"UTE ", root)
    }

    #[test]
    fn reads_core_ute_fields() {
        let gff = make_test_ute_gff();
        let ute = Ute::from_gff(&gff).expect("must parse");

        assert_eq!(ute.tag, "TestEncounter");
        assert_eq!(ute.template_resref, "enc_test001");
        assert_eq!(ute.name.string_ref.raw(), 12345);
        assert_eq!(ute.comment, "test comment");
        assert_eq!(ute.palette_id, 3);
        assert!(ute.active);
        assert!(ute.reset);
        assert_eq!(ute.reset_time, 120);
        assert_eq!(ute.respawns, -1);
        assert_eq!(ute.spawn_option, 1);
        assert_eq!(ute.max_creatures, 4);
        assert_eq!(ute.rec_creatures, 2);
        assert!(!ute.player_only);
        assert_eq!(ute.faction_id, 1);
        assert_eq!(ute.difficulty_index, 3);
        assert_eq!(ute.difficulty, 2);
        assert_eq!(ute.on_entered, "k_enc_enter");
        assert_eq!(ute.on_exit, "k_enc_exit");
        assert_eq!(ute.on_heartbeat, "");
        assert_eq!(ute.on_exhausted, "k_enc_exhaust");
        assert_eq!(ute.on_user_defined, "");
    }

    #[test]
    fn reads_creature_list() {
        let gff = make_test_ute_gff();
        let ute = Ute::from_gff(&gff).expect("must parse");

        assert_eq!(ute.creatures.len(), 2);
        assert_eq!(ute.creatures[0].resref, "k_def_yourpaty");
        assert_eq!(ute.creatures[0].cr, 3.0);
        assert!(!ute.creatures[0].single_spawn);
        assert_eq!(ute.creatures[1].resref, "k_def_darkjedi");
        assert_eq!(ute.creatures[1].cr, 5.5);
        assert!(ute.creatures[1].single_spawn);
    }

    #[test]
    fn all_fields_survive_typed_roundtrip() {
        let gff = make_full_ute_gff();
        let ute = Ute::from_gff(&gff).expect("must parse full GFF");

        // Verify all scalar fields read correctly.
        assert_eq!(ute.tag, "FullEncounter");
        assert_eq!(ute.template_resref, "enc_full001");
        assert_eq!(ute.name.string_ref.raw(), 99999);
        assert_eq!(ute.comment, "full test");
        assert_eq!(ute.palette_id, 7);
        assert!(ute.active);
        assert!(!ute.reset);
        assert_eq!(ute.reset_time, 60);
        assert_eq!(ute.respawns, 3);
        assert_eq!(ute.spawn_option, 2);
        assert_eq!(ute.max_creatures, 6);
        assert_eq!(ute.rec_creatures, 3);
        assert!(ute.player_only);
        assert_eq!(ute.faction_id, 42);
        assert_eq!(ute.difficulty_index, 5);
        assert_eq!(ute.difficulty, 4);
        assert_eq!(ute.x_position, 10.5);
        assert_eq!(ute.y_position, 20.25);
        assert_eq!(ute.z_position, -3.0);
        assert_eq!(ute.on_entered, "s_enter");
        assert_eq!(ute.on_exit, "s_exit");
        assert_eq!(ute.on_heartbeat, "s_hb");
        assert_eq!(ute.on_exhausted, "s_exhaust");
        assert_eq!(ute.on_user_defined, "s_ud");
        assert_eq!(ute.number_spawned, 12);
        assert_eq!(ute.heartbeat_day, 100);
        assert_eq!(ute.heartbeat_time, 200);
        assert_eq!(ute.last_spawn_day, 101);
        assert_eq!(ute.last_spawn_time, 201);
        assert_eq!(ute.last_entered, 555);
        assert_eq!(ute.last_left, 444);
        assert!(ute.started);
        assert!(!ute.exhausted);
        assert_eq!(ute.current_spawns, 3);
        assert_eq!(ute.custom_script_id, 77);
        assert_eq!(ute.area_list_max_size, 10);
        assert_eq!(ute.spawn_pool_active, 1.5);
        assert_eq!(ute.area_points, 2.75);

        // Verify lists.
        assert_eq!(ute.creatures.len(), 1);
        assert_eq!(ute.creatures[0].resref, "cr_sith01");
        assert_eq!(ute.creatures[0].cr, 4.0);
        assert!(ute.creatures[0].single_spawn);

        assert_eq!(ute.geometry.len(), 2);
        assert_eq!(ute.geometry[0].x, 1.0);
        assert_eq!(ute.geometry[1].y, 5.0);

        assert_eq!(ute.spawn_points.len(), 1);
        assert_eq!(ute.spawn_points[0].x, 11.0);
        assert_eq!(ute.spawn_points[0].orientation, 1.57);

        assert_eq!(ute.area_list.len(), 1);
        assert_eq!(ute.area_list[0].area_object, 9001);

        assert_eq!(ute.spawn_list.len(), 1);
        assert_eq!(ute.spawn_list[0].spawn_resref, "sp_ref01");
        assert_eq!(ute.spawn_list[0].spawn_cr, 2.5);

        // Write and re-read - all typed fields must survive.
        let bytes = write_ute_to_vec(&ute).expect("write succeeds");
        let reparsed = read_ute_from_bytes(&bytes).expect("reparse succeeds");
        assert_eq!(ute, reparsed);
    }

    #[test]
    fn typed_edits_roundtrip_through_gff_writer() {
        let gff = make_test_ute_gff();
        let mut ute = Ute::from_gff(&gff).expect("must parse");
        ute.tag = "EditedEncounter".into();
        ute.max_creatures = 8;
        ute.on_entered = ResRef::new("rust_on_enter").expect("valid test resref");
        ute.creatures[0].resref = ResRef::new("k_new_creature").expect("valid test resref");

        let bytes = write_ute_to_vec(&ute).expect("write succeeds");
        let reparsed = read_ute_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(reparsed.tag, "EditedEncounter");
        assert_eq!(reparsed.max_creatures, 8);
        assert_eq!(reparsed.on_entered, "rust_on_enter");
        assert_eq!(reparsed.creatures[0].resref, "k_new_creature");
    }

    #[test]
    fn read_ute_from_reader_matches_bytes_path() {
        let gff = make_test_ute_gff();
        let bytes = {
            let mut c = Cursor::new(Vec::new());
            write_gff(&mut c, &gff).expect("test fixture must be valid");
            c.into_inner()
        };

        let mut cursor = Cursor::new(&bytes);
        let via_reader = read_ute(&mut cursor).expect("reader parse succeeds");
        let via_bytes = read_ute_from_bytes(&bytes).expect("bytes parse succeeds");

        assert_eq!(via_reader, via_bytes);
    }

    #[test]
    fn rejects_non_ute_file_type() {
        let mut gff = make_test_ute_gff();
        gff.file_type = *b"UTT ";

        let err = Ute::from_gff(&gff).expect_err("UTT must be rejected as UTE input");
        assert!(matches!(
            err,
            UteError::UnsupportedFileType(file_type) if file_type == *b"UTT "
        ));
    }

    #[test]
    fn type_mismatch_on_localized_name_is_error() {
        let mut gff = make_test_ute_gff();
        gff.root
            .fields
            .retain(|field| field.label != "LocalizedName");
        gff.root.push_field("LocalizedName", GffValue::UInt32(5));

        let err = Ute::from_gff(&gff).expect_err("type mismatch must be rejected");
        assert!(matches!(
            err,
            UteError::TypeMismatch {
                field: "LocalizedName",
                expected: "LocalizedString",
            }
        ));
    }

    #[test]
    fn write_ute_matches_direct_gff_writer() {
        let gff = make_test_ute_gff();
        let ute = Ute::from_gff(&gff).expect("must parse");

        let via_typed = write_ute_to_vec(&ute).expect("typed write succeeds");

        let mut direct = Cursor::new(Vec::new());
        write_gff(&mut direct, &ute.to_gff()).expect("direct write succeeds");

        assert_eq!(via_typed, direct.into_inner());
    }

    #[test]
    fn empty_creature_list_ok() {
        let mut gff = make_test_ute_gff();
        gff.root.fields.retain(|f| f.label != "CreatureList");

        let ute = Ute::from_gff(&gff).expect("must parse");
        assert!(ute.creatures.is_empty());
    }

    #[test]
    fn schema_field_count() {
        assert_eq!(Ute::schema().len(), 43);
    }

    #[test]
    fn schema_no_duplicate_labels() {
        let schema = Ute::schema();
        let mut labels: Vec<&str> = schema.iter().map(|f| f.label).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in UTE schema");
    }

    #[test]
    fn schema_lists_have_children() {
        let schema = Ute::schema();
        let geometry = schema
            .iter()
            .find(|f| f.label == "Geometry")
            .expect("test fixture must be valid");
        assert_eq!(
            geometry.children.expect("test fixture must be valid").len(),
            3
        );
        let creatures = schema
            .iter()
            .find(|f| f.label == "CreatureList")
            .expect("test fixture must be valid");
        assert_eq!(
            creatures
                .children
                .expect("test fixture must be valid")
                .len(),
            3
        );
        let spawn_points = schema
            .iter()
            .find(|f| f.label == "SpawnPointList")
            .expect("test fixture must be valid");
        assert_eq!(
            spawn_points
                .children
                .expect("test fixture must be valid")
                .len(),
            4
        );
        let area_list = schema
            .iter()
            .find(|f| f.label == "AreaList")
            .expect("test fixture must be valid");
        assert_eq!(
            area_list
                .children
                .expect("test fixture must be valid")
                .len(),
            1
        );
        let spawn_list = schema
            .iter()
            .find(|f| f.label == "SpawnList")
            .expect("test fixture must be valid");
        assert_eq!(
            spawn_list
                .children
                .expect("test fixture must be valid")
                .len(),
            2
        );
    }
}
