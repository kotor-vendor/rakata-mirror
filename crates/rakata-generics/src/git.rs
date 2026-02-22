//! GIT (`.git`) schema-only stub.
//!
//! GIT (Game Instance Template) resources are GFF-backed area instance data.
//! A full typed model is deferred; this module provides the engine-derived
//! [`GffSchema`] for validation.

use rakata_formats::gff_schema::{FieldSchema, GffSchema, GffType};

/// Stub GIT type — schema only, full typed model deferred.
pub struct Git {
    _private: (),
}

/// GIT `Creature List` entry child schema (struct type 4).
static CREATURE_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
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
    FieldSchema {
        label: "XOrientation",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "YOrientation",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "ZOrientation",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
];

/// GIT `List` (item) entry child schema (struct type 0).
static ITEM_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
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
    FieldSchema {
        label: "XOrientation",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "YOrientation",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "ZOrientation",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
];

/// GIT `Door List` entry child schema (struct type 8).
static DOOR_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Bearing",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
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

/// GIT `Placeable List` entry child schema (struct type 9).
static PLACEABLE_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Bearing",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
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

/// GIT `WaypointList` entry child schema (struct type 5).
static WAYPOINT_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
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
];

/// GIT `SoundList` entry child schema (struct type 6).
static SOUND_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "GeneratedType",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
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
];

/// GIT `TriggerList` geometry entry child schema (PointX/PointY/PointZ).
static TRIGGER_GEOMETRY_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "PointX",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "PointY",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "PointZ",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
];

/// GIT `TriggerList` entry child schema (struct type 1).
static TRIGGER_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "LinkedToModule",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "TransitionDestination",
        expected_type: GffType::LocalizedString,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "LinkedTo",
        expected_type: GffType::String,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "LinkedToFlags",
        expected_type: GffType::UInt8,
        required: false,
        children: None,
    },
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
    FieldSchema {
        label: "Geometry",
        expected_type: GffType::List,
        required: false,
        children: Some(TRIGGER_GEOMETRY_CHILDREN),
    },
];

/// GIT `StoreList` entry child schema (struct type 0xb).
static STORE_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "ResRef",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "XOrientation",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "YOrientation",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "ZOrientation",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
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
];

/// GIT `Encounter List` geometry entry child schema (X/Y/Z).
static ENCOUNTER_GEOMETRY_CHILDREN: &[FieldSchema] = &[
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

/// GIT `Encounter List` spawn point entry child schema (X/Y/Z/Orientation).
static ENCOUNTER_SPAWN_POINT_CHILDREN: &[FieldSchema] = &[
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

/// GIT `Encounter List` entry child schema (struct type 7).
static ENCOUNTER_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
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
    FieldSchema {
        label: "Geometry",
        expected_type: GffType::List,
        required: false,
        children: Some(ENCOUNTER_GEOMETRY_CHILDREN),
    },
    FieldSchema {
        label: "SpawnPointList",
        expected_type: GffType::List,
        required: false,
        children: Some(ENCOUNTER_SPAWN_POINT_CHILDREN),
    },
];

/// GIT `AreaEffectList` entry child schema (struct type 0xd).
static AREA_EFFECT_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "OrientationX",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "OrientationY",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "OrientationZ",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "PositionX",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "PositionY",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "PositionZ",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
];

/// GIT `AreaProperties` struct child schema.
static AREA_PROPERTIES_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Unescapable",
        expected_type: GffType::UInt8,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "StealthXPMax",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "StealthXPCurrent",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "StealthXPLoss",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "StealthXPEnabled",
        expected_type: GffType::UInt8,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "TransPending",
        expected_type: GffType::UInt8,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "TransPendNextID",
        expected_type: GffType::UInt8,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "TransPendCurrID",
        expected_type: GffType::UInt8,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "SunFogColor",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    // --- Ambient sound fields (CSWSAmbientSound::Load) ---
    FieldSchema {
        label: "MusicDelay",
        expected_type: GffType::Int32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "MusicDay",
        expected_type: GffType::Int32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "MusicNight",
        expected_type: GffType::Int32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "MusicBattle",
        expected_type: GffType::Int32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "AmbientSndDay",
        expected_type: GffType::Int32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "AmbientSndNight",
        expected_type: GffType::Int32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "AmbientSndDayVol",
        expected_type: GffType::Int32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "AmbientSndNitVol",
        expected_type: GffType::Int32,
        required: false,
        children: None,
    },
];

/// GIT `AreaMap` struct child schema. Save-game only.
static AREA_MAP_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "AreaMapResX",
        expected_type: GffType::Int32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "AreaMapResY",
        expected_type: GffType::Int32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "AreaMapDataSize",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "AreaMapData",
        expected_type: GffType::Binary,
        required: false,
        children: None,
    },
];

/// GIT `CameraList` entry child schema. Client-side only. Max 50 entries.
static CAMERA_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "CameraID",
        expected_type: GffType::Int32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Position",
        expected_type: GffType::Struct,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Orientation",
        expected_type: GffType::Struct,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Pitch",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Height",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "FieldOfView",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "MicRange",
        expected_type: GffType::Single,
        required: false,
        children: None,
    },
];

impl GffSchema for Git {
    fn schema() -> &'static [FieldSchema] {
        static SCHEMA: &[FieldSchema] = &[
            // --- Root scalars ---
            FieldSchema {
                label: "CurrentWeather",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "WeatherStarted",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "UseTemplates",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            // --- Object instance lists (10) ---
            FieldSchema {
                label: "Creature List",
                expected_type: GffType::List,
                required: false,
                children: Some(CREATURE_LIST_CHILDREN),
            },
            FieldSchema {
                label: "List",
                expected_type: GffType::List,
                required: false,
                children: Some(ITEM_LIST_CHILDREN),
            },
            FieldSchema {
                label: "Door List",
                expected_type: GffType::List,
                required: false,
                children: Some(DOOR_LIST_CHILDREN),
            },
            FieldSchema {
                label: "Placeable List",
                expected_type: GffType::List,
                required: false,
                children: Some(PLACEABLE_LIST_CHILDREN),
            },
            FieldSchema {
                label: "WaypointList",
                expected_type: GffType::List,
                required: false,
                children: Some(WAYPOINT_LIST_CHILDREN),
            },
            FieldSchema {
                label: "SoundList",
                expected_type: GffType::List,
                required: false,
                children: Some(SOUND_LIST_CHILDREN),
            },
            FieldSchema {
                label: "TriggerList",
                expected_type: GffType::List,
                required: false,
                children: Some(TRIGGER_LIST_CHILDREN),
            },
            FieldSchema {
                label: "StoreList",
                expected_type: GffType::List,
                required: false,
                children: Some(STORE_LIST_CHILDREN),
            },
            FieldSchema {
                label: "Encounter List",
                expected_type: GffType::List,
                required: false,
                children: Some(ENCOUNTER_LIST_CHILDREN),
            },
            FieldSchema {
                label: "AreaEffectList",
                expected_type: GffType::List,
                required: false,
                children: Some(AREA_EFFECT_LIST_CHILDREN),
            },
            // --- Nested structs (2) ---
            FieldSchema {
                label: "AreaProperties",
                expected_type: GffType::Struct,
                required: false,
                children: Some(AREA_PROPERTIES_CHILDREN),
            },
            FieldSchema {
                label: "AreaMap",
                expected_type: GffType::Struct,
                required: false,
                children: Some(AREA_MAP_CHILDREN),
            },
            // --- Camera list ---
            FieldSchema {
                label: "CameraList",
                expected_type: GffType::List,
                required: false,
                children: Some(CAMERA_LIST_CHILDREN),
            },
            // --- Variable table ---
            FieldSchema {
                label: "VarTable",
                expected_type: GffType::List,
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

        let creature = schema.iter().find(|f| f.label == "Creature List").unwrap();
        assert_eq!(creature.children.unwrap().len(), 8);

        let item = schema.iter().find(|f| f.label == "List").unwrap();
        assert_eq!(item.children.unwrap().len(), 8);

        let door = schema.iter().find(|f| f.label == "Door List").unwrap();
        assert_eq!(door.children.unwrap().len(), 5);

        let placeable = schema.iter().find(|f| f.label == "Placeable List").unwrap();
        assert_eq!(placeable.children.unwrap().len(), 6);

        let waypoint = schema.iter().find(|f| f.label == "WaypointList").unwrap();
        assert_eq!(waypoint.children.unwrap().len(), 4);

        let sound = schema.iter().find(|f| f.label == "SoundList").unwrap();
        assert_eq!(sound.children.unwrap().len(), 6);

        let trigger = schema.iter().find(|f| f.label == "TriggerList").unwrap();
        assert_eq!(trigger.children.unwrap().len(), 10);

        let store = schema.iter().find(|f| f.label == "StoreList").unwrap();
        assert_eq!(store.children.unwrap().len(), 8);

        let encounter = schema.iter().find(|f| f.label == "Encounter List").unwrap();
        assert_eq!(encounter.children.unwrap().len(), 7);

        let area_effect = schema.iter().find(|f| f.label == "AreaEffectList").unwrap();
        assert_eq!(area_effect.children.unwrap().len(), 7);

        let area_props = schema.iter().find(|f| f.label == "AreaProperties").unwrap();
        assert_eq!(area_props.children.unwrap().len(), 17);

        let area_map = schema.iter().find(|f| f.label == "AreaMap").unwrap();
        assert_eq!(area_map.children.unwrap().len(), 4);

        let camera = schema.iter().find(|f| f.label == "CameraList").unwrap();
        assert_eq!(camera.children.unwrap().len(), 7);
    }

    #[test]
    fn schema_trigger_geometry_has_children() {
        let schema = Git::schema();
        let trigger = schema.iter().find(|f| f.label == "TriggerList").unwrap();
        let trigger_children = trigger.children.unwrap();
        let geometry = trigger_children
            .iter()
            .find(|f| f.label == "Geometry")
            .unwrap();
        assert_eq!(geometry.children.unwrap().len(), 3);
    }

    #[test]
    fn schema_encounter_nested_lists_have_children() {
        let schema = Git::schema();
        let encounter = schema.iter().find(|f| f.label == "Encounter List").unwrap();
        let encounter_children = encounter.children.unwrap();

        let geometry = encounter_children
            .iter()
            .find(|f| f.label == "Geometry")
            .unwrap();
        assert_eq!(geometry.children.unwrap().len(), 3);

        let spawn_points = encounter_children
            .iter()
            .find(|f| f.label == "SpawnPointList")
            .unwrap();
        assert_eq!(spawn_points.children.unwrap().len(), 4);
    }

    #[test]
    fn schema_var_table_has_no_children() {
        let schema = Git::schema();
        let var_table = schema.iter().find(|f| f.label == "VarTable").unwrap();
        assert!(var_table.children.is_none());
    }
}
