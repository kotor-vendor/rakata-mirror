//! UTE (`.ute`) typed generic wrapper.
//!
//! UTE resources are GFF-backed encounter templates that define what creatures
//! spawn, how many, and under what conditions.
//!
//! ## Scope
//! - Typed access for encounter identity, spawn config, difficulty, and scripts.
//! - Typed creature list (`CreatureList`) with per-entry template, CR, and
//!   single-spawn flag.
//! - Loss-aware conversion via `source_root` preserves instance-level fields
//!   (position, geometry, spawn points) and save-game runtime state.
//!
//! ## Field Layout (simplified)
//! ```text
//! UTE root struct
//! +-- TemplateResRef / Tag / LocalizedName / Comment / PaletteID
//! +-- Active / Reset / ResetTime / Respawns / SpawnOption
//! +-- MaxCreatures / RecCreatures / PlayerOnly / Faction
//! +-- DifficultyIndex / Difficulty
//! +-- OnEntered / OnExit / OnHeartbeat / OnExhausted / OnUserDefined
//! +-- CreatureList[]
//! |   +-- ResRef / CR / SingleSpawn
//! `-- additional fields preserved via source template
//! ```

use std::io::{Cursor, Read, Write};

use crate::gff_helpers::{
    get_bool, get_f32, get_i32, get_locstring, get_resref, get_string, get_u32, get_u8,
    upsert_field,
};
use rakata_core::StrRef;
use rakata_formats::{
    gff_schema::{FieldSchema, GffSchema, GffType},
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffStruct,
    GffValue,
};
use thiserror::Error;

/// A single entry in the encounter's creature table.
#[derive(Debug, Clone, PartialEq)]
pub struct UteCreature {
    /// Creature template resref (`ResRef`).
    pub resref: String,
    /// Challenge rating (`CR`).
    pub cr: f32,
    /// Single-spawn flag (`SingleSpawn`).
    pub single_spawn: bool,
    source_struct: Option<GffStruct>,
}

impl Default for UteCreature {
    fn default() -> Self {
        Self {
            resref: String::new(),
            cr: 0.0,
            single_spawn: false,
            source_struct: None,
        }
    }
}

impl UteCreature {
    fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            resref: get_resref(s, "ResRef").unwrap_or_default(),
            cr: get_f32(s, "CR").unwrap_or(0.0),
            single_spawn: get_bool(s, "SingleSpawn").unwrap_or(false),
            source_struct: Some(s.clone()),
        }
    }

    fn to_gff_struct(&self) -> GffStruct {
        let mut s = self
            .source_struct
            .clone()
            .unwrap_or_else(|| GffStruct::new(0));
        upsert_field(&mut s, "ResRef", GffValue::ResRef(self.resref.clone()));
        upsert_field(&mut s, "CR", GffValue::Single(self.cr));
        upsert_field(
            &mut s,
            "SingleSpawn",
            GffValue::UInt8(u8::from(self.single_spawn)),
        );
        s
    }
}

/// Typed UTE model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq)]
pub struct Ute {
    // --- Identity ---
    /// Encounter template resref (`TemplateResRef`).
    pub template_resref: String,
    /// Encounter tag (`Tag`).
    pub tag: String,
    /// Localized encounter name (`LocalizedName`).
    pub name: GffLocalizedString,
    /// Toolset comment (`Comment`).
    pub comment: String,
    /// Palette ID (`PaletteID`).
    pub palette_id: u8,

    // --- Spawn configuration ---
    /// Whether the encounter is active (`Active`).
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
    /// Difficulty value (`Difficulty`).
    pub difficulty: i32,

    // --- Scripts ---
    /// On-entered script (`OnEntered`).
    pub on_entered: String,
    /// On-exit script (`OnExit`).
    pub on_exit: String,
    /// On-heartbeat script (`OnHeartbeat`).
    pub on_heartbeat: String,
    /// On-exhausted script (`OnExhausted`).
    pub on_exhausted: String,
    /// On-user-defined script (`OnUserDefined`).
    pub on_user_defined: String,

    // --- Creature list ---
    /// Creatures that can spawn in this encounter (`CreatureList`).
    pub creatures: Vec<UteCreature>,

    source_root: Option<GffStruct>,
}

impl Default for Ute {
    fn default() -> Self {
        Self {
            template_resref: String::new(),
            tag: String::new(),
            name: GffLocalizedString::new(StrRef::invalid()),
            comment: String::new(),
            palette_id: 0,
            active: true,
            reset: false,
            reset_time: 0,
            respawns: 0,
            spawn_option: 0,
            max_creatures: 0,
            rec_creatures: 0,
            player_only: false,
            faction_id: 0,
            difficulty_index: 0,
            difficulty: 0,
            on_entered: String::new(),
            on_exit: String::new(),
            on_heartbeat: String::new(),
            on_exhausted: String::new(),
            on_user_defined: String::new(),
            creatures: Vec::new(),
            source_root: None,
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
            reset_time: get_i32(root, "ResetTime").unwrap_or(0),
            respawns: get_i32(root, "Respawns").unwrap_or(0),
            spawn_option: get_i32(root, "SpawnOption").unwrap_or(0),
            max_creatures: get_i32(root, "MaxCreatures").unwrap_or(0),
            rec_creatures: get_i32(root, "RecCreatures").unwrap_or(0),
            player_only: get_bool(root, "PlayerOnly").unwrap_or(false),
            faction_id: get_u32(root, "Faction").unwrap_or(0),
            difficulty_index: get_i32(root, "DifficultyIndex").unwrap_or(0),
            difficulty: get_i32(root, "Difficulty").unwrap_or(0),
            on_entered: get_resref(root, "OnEntered").unwrap_or_default(),
            on_exit: get_resref(root, "OnExit").unwrap_or_default(),
            on_heartbeat: get_resref(root, "OnHeartbeat").unwrap_or_default(),
            on_exhausted: get_resref(root, "OnExhausted").unwrap_or_default(),
            on_user_defined: get_resref(root, "OnUserDefined").unwrap_or_default(),
            creatures,
            source_root: Some(root.clone()),
        })
    }

    /// Converts this typed UTE value into a GFF container.
    ///
    /// If this value originated from [`Self::from_gff`], unmodeled fields are
    /// preserved by mutating a cloned source template.
    pub fn to_gff(&self) -> Gff {
        let mut root = self
            .source_root
            .clone()
            .unwrap_or_else(|| GffStruct::new(-1));

        upsert_field(
            &mut root,
            "TemplateResRef",
            GffValue::ResRef(self.template_resref.clone()),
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

        upsert_field(
            &mut root,
            "OnEntered",
            GffValue::ResRef(self.on_entered.clone()),
        );
        upsert_field(&mut root, "OnExit", GffValue::ResRef(self.on_exit.clone()));
        upsert_field(
            &mut root,
            "OnHeartbeat",
            GffValue::ResRef(self.on_heartbeat.clone()),
        );
        upsert_field(
            &mut root,
            "OnExhausted",
            GffValue::ResRef(self.on_exhausted.clone()),
        );
        upsert_field(
            &mut root,
            "OnUserDefined",
            GffValue::ResRef(self.on_user_defined.clone()),
        );

        let creature_structs: Vec<GffStruct> =
            self.creatures.iter().map(|c| c.to_gff_struct()).collect();
        upsert_field(&mut root, "CreatureList", GffValue::List(creature_structs));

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
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Y",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Z",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
];

/// UTE `CreatureList` list entry child schema.
static CREATURE_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "ResRef",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "CR",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "SingleSpawn",
        expected_type: GffType::UInt8,
        required: false,
        children: None,
    },
];

/// UTE `SpawnPointList` list entry child schema.
static SPAWN_POINT_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "X",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Y",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Z",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Orientation",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
];

/// UTE `AreaList` list entry child schema.
static AREA_LIST_CHILDREN: &[FieldSchema] = &[FieldSchema {
    label: "AreaObject",
    expected_type: GffType::UInt32,
    required: false,
    children: None,
}];

/// UTE `SpawnList` list entry child schema.
static SPAWN_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "SpawnResRef",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "SpawnCR",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
];

impl GffSchema for Ute {
    fn schema() -> &'static [FieldSchema] {
        static SCHEMA: &[FieldSchema] = &[
            // --- Identity ---
            FieldSchema {
                label: "Tag",
                expected_type: GffType::String,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "LocalizedName",
                expected_type: GffType::LocalizedString,
                required: false,
                children: None,
            },
            // --- Spawn configuration ---
            FieldSchema {
                label: "Active",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Reset",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "ResetTime",
                expected_type: GffType::Int32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Respawns",
                expected_type: GffType::Int32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "SpawnOption",
                expected_type: GffType::Int32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "MaxCreatures",
                expected_type: GffType::Int32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "RecCreatures",
                expected_type: GffType::Int32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "PlayerOnly",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Faction",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            // --- Difficulty ---
            FieldSchema {
                label: "DifficultyIndex",
                expected_type: GffType::Int32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Difficulty",
                expected_type: GffType::Int32,
                required: false,
                children: None,
            },
            // --- Position ---
            FieldSchema {
                label: "XPosition",
                expected_type: GffType::Single,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "YPosition",
                expected_type: GffType::Single,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "ZPosition",
                expected_type: GffType::Single,
                required: false,
                children: None,
            },
            // --- Scripts (5) ---
            FieldSchema {
                label: "OnEntered",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "OnExit",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "OnHeartbeat",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "OnExhausted",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "OnUserDefined",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            // --- Runtime state ---
            FieldSchema {
                label: "NumberSpawned",
                expected_type: GffType::Int32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "HeartbeatDay",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "HeartbeatTime",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "LastSpawnDay",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "LastSpawnTime",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "LastEntered",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "LastLeft",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Started",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Exhausted",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "CurrentSpawns",
                expected_type: GffType::Int32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "CustomScriptId",
                expected_type: GffType::Int32,
                required: false,
                children: None,
            },
            // --- Area tracking ---
            FieldSchema {
                label: "AreaListMaxSize",
                expected_type: GffType::Int32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "SpawnPoolActive",
                expected_type: GffType::Single,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "AreaPoints",
                expected_type: GffType::Single,
                required: false,
                children: None,
            },
            // --- Engine-read lists ---
            FieldSchema {
                label: "Geometry",
                expected_type: GffType::List,
                required: false,
                children: Some(GEOMETRY_CHILDREN),
            },
            FieldSchema {
                label: "CreatureList",
                expected_type: GffType::List,
                required: false,
                children: Some(CREATURE_LIST_CHILDREN),
            },
            FieldSchema {
                label: "SpawnPointList",
                expected_type: GffType::List,
                required: false,
                children: Some(SPAWN_POINT_LIST_CHILDREN),
            },
            FieldSchema {
                label: "AreaList",
                expected_type: GffType::List,
                required: false,
                children: Some(AREA_LIST_CHILDREN),
            },
            FieldSchema {
                label: "SpawnList",
                expected_type: GffType::List,
                required: false,
                children: Some(SPAWN_LIST_CHILDREN),
            },
            // --- Toolset-only fields ---
            FieldSchema {
                label: "TemplateResRef",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Comment",
                expected_type: GffType::String,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "PaletteID",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
        ];
        SCHEMA
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a minimal UTE GFF for testing.
    fn make_test_ute_gff() -> Gff {
        let mut root = GffStruct::new(-1);
        root.push_field("Tag", GffValue::String("TestEncounter".into()));
        root.push_field("TemplateResRef", GffValue::ResRef("enc_test001".into()));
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
        root.push_field("OnEntered", GffValue::ResRef("k_enc_enter".into()));
        root.push_field("OnExit", GffValue::ResRef("k_enc_exit".into()));
        root.push_field("OnHeartbeat", GffValue::ResRef("".into()));
        root.push_field("OnExhausted", GffValue::ResRef("k_enc_exhaust".into()));
        root.push_field("OnUserDefined", GffValue::ResRef("".into()));

        // Creature list with two entries.
        let mut c1 = GffStruct::new(0);
        c1.push_field("ResRef", GffValue::ResRef("k_def_yourpaty".into()));
        c1.push_field("CR", GffValue::Single(3.0));
        c1.push_field("SingleSpawn", GffValue::UInt8(0));

        let mut c2 = GffStruct::new(0);
        c2.push_field("ResRef", GffValue::ResRef("k_def_darkjedi".into()));
        c2.push_field("CR", GffValue::Single(5.5));
        c2.push_field("SingleSpawn", GffValue::UInt8(1));

        root.push_field("CreatureList", GffValue::List(vec![c1, c2]));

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
    fn preserves_unmodeled_fields_when_rebuilding_gff() {
        let mut gff = make_test_ute_gff();
        gff.root
            .push_field("RustUnmodeledField", GffValue::UInt32(999_888));

        let ute = Ute::from_gff(&gff).expect("typed parse");
        let rebuilt = ute.to_gff();

        let extra = rebuilt
            .root
            .field("RustUnmodeledField")
            .expect("unmodeled field must remain");
        assert_eq!(extra, &GffValue::UInt32(999_888));
    }

    #[test]
    fn typed_edits_roundtrip_through_gff_writer() {
        let gff = make_test_ute_gff();
        let mut ute = Ute::from_gff(&gff).expect("must parse");
        ute.tag = "EditedEncounter".to_string();
        ute.max_creatures = 8;
        ute.on_entered = "rust_on_enter".to_string();
        ute.creatures[0].resref = "k_new_creature".to_string();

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
            write_gff(&mut c, &gff).unwrap();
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
    fn creature_source_struct_preserved() {
        let mut gff = make_test_ute_gff();
        // Add an unmodeled field to a creature entry.
        if let Some(GffValue::List(ref mut elements)) = gff
            .root
            .fields
            .iter_mut()
            .find(|f| f.label == "CreatureList")
            .map(|f| &mut f.value)
        {
            elements[0].push_field("ExtraCreatureField", GffValue::UInt32(777));
        }

        let ute = Ute::from_gff(&gff).expect("must parse");
        let rebuilt = ute.to_gff();

        if let Some(GffValue::List(elements)) = rebuilt.root.field("CreatureList") {
            let extra = elements[0]
                .field("ExtraCreatureField")
                .expect("unmodeled creature field must remain");
            assert_eq!(extra, &GffValue::UInt32(777));
        } else {
            panic!("CreatureList missing from rebuilt GFF");
        }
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
        let geometry = schema.iter().find(|f| f.label == "Geometry").unwrap();
        assert_eq!(geometry.children.unwrap().len(), 3);
        let creatures = schema.iter().find(|f| f.label == "CreatureList").unwrap();
        assert_eq!(creatures.children.unwrap().len(), 3);
        let spawn_points = schema.iter().find(|f| f.label == "SpawnPointList").unwrap();
        assert_eq!(spawn_points.children.unwrap().len(), 4);
        let area_list = schema.iter().find(|f| f.label == "AreaList").unwrap();
        assert_eq!(area_list.children.unwrap().len(), 1);
        let spawn_list = schema.iter().find(|f| f.label == "SpawnList").unwrap();
        assert_eq!(spawn_list.children.unwrap().len(), 2);
    }
}
