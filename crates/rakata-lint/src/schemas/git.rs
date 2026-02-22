//! GIT (Game Instance Template) field schema — 3 root scalars + 10 object lists
//! + 2 nested structs + 1 camera list.
//!
//! Source: `CSWSArea::LoadGIT` (`0x0050dd80`), 13 list/struct loaders, and
//! `CSWSAmbientSound::Load` (`0x005c95f0`). See evidence_log.md.
//!
//! The GIT places object instances within an area. Each list entry contains
//! GIT-specific placement fields (position, orientation, ObjectId) wrapping
//! template data already audited per-type in Phase 0.
//!
//! Key behavioral quirks:
//! - `CurrentWeather`/`WeatherStarted` zeroed on interior areas (dead data).
//! - `UseTemplates` controls template-reference vs inline-data loading.
//! - Field naming is **inconsistent** across lists: position may be
//!   "XPosition", "X", or "PositionX"; orientation may be "XOrientation",
//!   "Bearing", or "OrientationX".
//! - StoreList uses "ResRef" not "TemplateResRef" for template reference.
//! - Item list uses the bare label "List" instead of a type-prefixed name.
//! - CameraList max 50 entries; ≥ 51 → loader returns failure.

use crate::schema::{FieldSchema, GffType};

/// Root fields the K1 engine reads from GIT GFF resources.
pub static SCHEMA: &[FieldSchema] = &[
    // --- Root scalars ---
    FieldSchema {
        label: "CurrentWeather",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "WeatherStarted",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "UseTemplates",
        expected_type: GffType::UInt8,
        required: false,
    },
    // --- Object instance lists (10) ---
    FieldSchema {
        label: "Creature List",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "List",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "Door List",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "Placeable List",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "WaypointList",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "SoundList",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "TriggerList",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "StoreList",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "Encounter List",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "AreaEffectList",
        expected_type: GffType::List,
        required: false,
    },
    // --- Nested structs (2) ---
    FieldSchema {
        label: "AreaProperties",
        expected_type: GffType::Struct,
        required: false,
    },
    FieldSchema {
        label: "AreaMap",
        expected_type: GffType::Struct,
        required: false,
    },
    // --- Camera list ---
    FieldSchema {
        label: "CameraList",
        expected_type: GffType::List,
        required: false,
    },
    // --- Variable table ---
    FieldSchema {
        label: "VarTable",
        expected_type: GffType::List,
        required: false,
    },
];

// =========================================================================
// Object instance list entry sub-schemas
// =========================================================================

/// GIT "Creature List" entry fields (struct type 4).
#[allow(dead_code)]
pub static CREATURE_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        required: false,
    },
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
    FieldSchema {
        label: "XOrientation",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "YOrientation",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "ZOrientation",
        expected_type: GffType::Single,
        required: false,
    },
];

/// GIT "List" (item) entry fields (struct type 0).
#[allow(dead_code)]
pub static ITEM_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        required: false,
    },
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
    FieldSchema {
        label: "XOrientation",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "YOrientation",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "ZOrientation",
        expected_type: GffType::Single,
        required: false,
    },
];

/// GIT "Door List" entry fields (struct type 8).
#[allow(dead_code)]
pub static DOOR_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "Bearing",
        expected_type: GffType::Single,
        required: false,
    },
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

/// GIT "Placeable List" entry fields (struct type 9).
#[allow(dead_code)]
pub static PLACEABLE_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Bearing",
        expected_type: GffType::Single,
        required: false,
    },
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

/// GIT "WaypointList" entry fields (struct type 5).
#[allow(dead_code)]
pub static WAYPOINT_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
    },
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
];

/// GIT "SoundList" entry fields (struct type 6).
#[allow(dead_code)]
pub static SOUND_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "GeneratedType",
        expected_type: GffType::UInt32,
        required: false,
    },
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
];

/// GIT "TriggerList" entry fields (struct type 1).
#[allow(dead_code)]
pub static TRIGGER_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "LinkedToModule",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "TransitionDestination",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "LinkedTo",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "LinkedToFlags",
        expected_type: GffType::UInt8,
        required: false,
    },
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
    FieldSchema {
        label: "Geometry",
        expected_type: GffType::List,
        required: false,
    },
];

/// GIT "StoreList" entry fields (struct type 0xb).
#[allow(dead_code)]
pub static STORE_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "ResRef",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "XOrientation",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "YOrientation",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "ZOrientation",
        expected_type: GffType::Single,
        required: false,
    },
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
];

/// GIT "Encounter List" entry fields (struct type 7).
#[allow(dead_code)]
pub static ENCOUNTER_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        required: false,
    },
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
    FieldSchema {
        label: "Geometry",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "SpawnPointList",
        expected_type: GffType::List,
        required: false,
    },
];

/// GIT "AreaEffectList" entry fields (struct type 0xd).
#[allow(dead_code)]
pub static AREA_EFFECT_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "OrientationX",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "OrientationY",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "OrientationZ",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "PositionX",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "PositionY",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "PositionZ",
        expected_type: GffType::Single,
        required: false,
    },
];

// =========================================================================
// Nested struct sub-schemas
// =========================================================================

/// GIT "AreaProperties" struct fields.
///
/// Note: `RestrictMode` is read from the ARE file within `LoadProperties`,
/// not from the GIT. It is NOT part of this schema.
#[allow(dead_code)]
pub static AREA_PROPERTIES_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "Unescapable",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "StealthXPMax",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "StealthXPCurrent",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "StealthXPLoss",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "StealthXPEnabled",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "TransPending",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "TransPendNextID",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "TransPendCurrID",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "SunFogColor",
        expected_type: GffType::UInt32,
        required: false,
    },
    // --- Ambient sound fields (CSWSAmbientSound::Load) ---
    FieldSchema {
        label: "MusicDelay",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "MusicDay",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "MusicNight",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "MusicBattle",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "AmbientSndDay",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "AmbientSndNight",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "AmbientSndDayVol",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "AmbientSndNitVol",
        expected_type: GffType::Int32,
        required: false,
    },
];

/// GIT "AreaMap" struct fields. Save-game only.
#[allow(dead_code)]
pub static AREA_MAP_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "AreaMapResX",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "AreaMapResY",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "AreaMapDataSize",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "AreaMapData",
        expected_type: GffType::Binary,
        required: false,
    },
];

// =========================================================================
// Camera list sub-schema
// =========================================================================

/// GIT "CameraList" entry fields. Client-side only. Max 50 entries.
///
/// Note: `Position` uses GFF Vector type (ReadFieldVector) and `Orientation`
/// uses GFF Quaternion type (ReadFieldQuaternion). These are composite types
/// stored as Struct in the GFF binary format. Our lint type system currently
/// maps Vector3/Vector4 to Binary; the expected type here reflects what
/// rakata-formats produces when parsing these fields.
#[allow(dead_code)]
pub static CAMERA_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "CameraID",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "Position",
        expected_type: GffType::Struct,
        required: false,
    },
    FieldSchema {
        label: "Orientation",
        expected_type: GffType::Struct,
        required: false,
    },
    FieldSchema {
        label: "Pitch",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Height",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "FieldOfView",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "MicRange",
        expected_type: GffType::Single,
        required: false,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_field_count() {
        // 3 root scalars + 10 object lists + 2 structs + 1 camera list + 1 VarTable = 17
        assert_eq!(SCHEMA.len(), 17);
    }

    #[test]
    fn sub_schema_field_counts() {
        assert_eq!(CREATURE_LIST_SCHEMA.len(), 8);
        assert_eq!(ITEM_LIST_SCHEMA.len(), 8);
        assert_eq!(DOOR_LIST_SCHEMA.len(), 5);
        assert_eq!(PLACEABLE_LIST_SCHEMA.len(), 6);
        assert_eq!(WAYPOINT_LIST_SCHEMA.len(), 4);
        assert_eq!(SOUND_LIST_SCHEMA.len(), 6);
        assert_eq!(TRIGGER_LIST_SCHEMA.len(), 10);
        assert_eq!(STORE_LIST_SCHEMA.len(), 8);
        assert_eq!(ENCOUNTER_LIST_SCHEMA.len(), 7);
        assert_eq!(AREA_EFFECT_LIST_SCHEMA.len(), 7);
        assert_eq!(AREA_PROPERTIES_SCHEMA.len(), 17);
        assert_eq!(AREA_MAP_SCHEMA.len(), 4);
        assert_eq!(CAMERA_LIST_SCHEMA.len(), 7);
    }

    #[test]
    fn no_duplicate_labels() {
        let mut labels: Vec<&str> = SCHEMA.iter().map(|f| f.label).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in GIT SCHEMA");
    }

    #[test]
    fn no_duplicate_sub_schema_labels() {
        let schemas: &[(&str, &[FieldSchema])] = &[
            ("CREATURE_LIST", CREATURE_LIST_SCHEMA),
            ("ITEM_LIST", ITEM_LIST_SCHEMA),
            ("DOOR_LIST", DOOR_LIST_SCHEMA),
            ("PLACEABLE_LIST", PLACEABLE_LIST_SCHEMA),
            ("WAYPOINT_LIST", WAYPOINT_LIST_SCHEMA),
            ("SOUND_LIST", SOUND_LIST_SCHEMA),
            ("TRIGGER_LIST", TRIGGER_LIST_SCHEMA),
            ("STORE_LIST", STORE_LIST_SCHEMA),
            ("ENCOUNTER_LIST", ENCOUNTER_LIST_SCHEMA),
            ("AREA_EFFECT_LIST", AREA_EFFECT_LIST_SCHEMA),
            ("AREA_PROPERTIES", AREA_PROPERTIES_SCHEMA),
            ("AREA_MAP", AREA_MAP_SCHEMA),
            ("CAMERA_LIST", CAMERA_LIST_SCHEMA),
        ];
        for (name, schema) in schemas {
            let mut labels: Vec<&str> = schema.iter().map(|f| f.label).collect();
            labels.sort();
            let before = labels.len();
            labels.dedup();
            assert_eq!(before, labels.len(), "duplicate labels in GIT {name}");
        }
    }
}
