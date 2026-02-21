//! UTE (Encounter) field schema — 30 scalar + 5 scripts + 5 lists + 3 toolset-only.
//!
//! Source: `CSWSEncounter::ReadEncounterFromGff` (`0x00592430`),
//! `ReadEncounterScriptsFromGff` (`0x00590820`),
//! `LoadEncounterSpawnPoints` (`0x00590410`),
//! `LoadEncounterGeometry` (`0x00590580`), evidence_log.md.
//!
//! Key behavioral quirks:
//! - `Difficulty` is dead data when `encdifficulty.2da` is loaded (engine derives
//!   from `DifficultyIndex` via the 2DA).
//! - `CreatureList` is bubble-sorted by CR ascending after loading.
//! - `Geometry` with 0 vertices → engine error; missing Geometry list + template
//!   path → default 4-vertex box.
//! - `AreaList` capacity allocated from `AreaListMaxSize`, not list count.

use crate::schema::{FieldSchema, GffType};

/// Fields the K1 engine reads from UTE GFF resources.
pub static SCHEMA: &[FieldSchema] = &[
    // --- Identity ---
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "LocalizedName",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    // --- Spawn configuration ---
    FieldSchema {
        label: "Active",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Reset",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "ResetTime",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "Respawns",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "SpawnOption",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "MaxCreatures",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "RecCreatures",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "PlayerOnly",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Faction",
        expected_type: GffType::UInt32,
        required: false,
    },
    // --- Difficulty ---
    FieldSchema {
        label: "DifficultyIndex",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "Difficulty",
        expected_type: GffType::Int32,
        required: false,
    },
    // --- Position ---
    FieldSchema {
        label: "XPosition",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "YPosition",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "ZPosition",
        expected_type: GffType::Single,
        required: false,
    },
    // --- Scripts (5) ---
    FieldSchema {
        label: "OnEntered",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnExit",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnHeartbeat",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnExhausted",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnUserDefined",
        expected_type: GffType::ResRef,
        required: false,
    },
    // --- Runtime state ---
    FieldSchema {
        label: "NumberSpawned",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "HeartbeatDay",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "HeartbeatTime",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "LastSpawnDay",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "LastSpawnTime",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "LastEntered",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "LastLeft",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "Started",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Exhausted",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "CurrentSpawns",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "CustomScriptId",
        expected_type: GffType::Int32,
        required: false,
    },
    // --- Area tracking ---
    FieldSchema {
        label: "AreaListMaxSize",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "SpawnPoolActive",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "AreaPoints",
        expected_type: GffType::Single,
        required: false,
    },
    // --- Engine-read lists ---
    FieldSchema {
        label: "Geometry",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "CreatureList",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "SpawnPointList",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "AreaList",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "SpawnList",
        expected_type: GffType::List,
        required: false,
    },
    // --- Toolset-only fields (not engine-read, but common in files) ---
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Comment",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "PaletteID",
        expected_type: GffType::UInt8,
        required: false,
    },
];

/// Fields the K1 engine reads from UTE `Geometry` list entries.
#[allow(dead_code)]
pub static GEOMETRY_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "X",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Y",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Z",
        expected_type: GffType::Single,
        required: false,
    },
];

/// Fields the K1 engine reads from UTE `CreatureList` entries.
#[allow(dead_code)]
pub static CREATURE_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "ResRef",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "CR",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "SingleSpawn",
        expected_type: GffType::UInt8,
        required: false,
    },
];

/// Fields the K1 engine reads from UTE `SpawnPointList` entries.
#[allow(dead_code)]
pub static SPAWN_POINT_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "X",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Y",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Z",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Orientation",
        expected_type: GffType::Single,
        required: false,
    },
];

/// Fields the K1 engine reads from UTE `AreaList` entries.
#[allow(dead_code)]
pub static AREA_LIST_SCHEMA: &[FieldSchema] = &[FieldSchema {
    label: "AreaObject",
    expected_type: GffType::UInt32,
    required: false,
}];

/// Fields the K1 engine reads from UTE `SpawnList` entries.
#[allow(dead_code)]
pub static SPAWN_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "SpawnResRef",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "SpawnCR",
        expected_type: GffType::Single,
        required: false,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_field_count() {
        // 30 scalar + 5 scripts + 5 lists + 3 toolset = 43
        assert_eq!(SCHEMA.len(), 43);
        assert_eq!(GEOMETRY_SCHEMA.len(), 3);
        assert_eq!(CREATURE_LIST_SCHEMA.len(), 3);
        assert_eq!(SPAWN_POINT_LIST_SCHEMA.len(), 4);
        assert_eq!(AREA_LIST_SCHEMA.len(), 1);
        assert_eq!(SPAWN_LIST_SCHEMA.len(), 2);
    }

    #[test]
    fn no_duplicate_labels() {
        let mut labels: Vec<&str> = SCHEMA.iter().map(|f| f.label).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in UTE SCHEMA");
    }
}
