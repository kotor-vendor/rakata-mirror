//! UTE (`.ute`) schema-only stub.
//!
//! UTE resources are GFF-backed encounter templates. A full typed model is
//! deferred; this module provides the engine-derived [`GffSchema`] for
//! validation.

use rakata_formats::gff_schema::{FieldSchema, GffSchema, GffType};

/// Stub UTE type — schema only, full typed model deferred.
pub struct Ute {
    _private: (),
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
