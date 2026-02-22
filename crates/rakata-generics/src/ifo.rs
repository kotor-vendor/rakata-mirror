//! IFO (`.ifo`) schema-only stub.
//!
//! IFO resources are GFF-backed module info files. A full typed model is
//! deferred; this module provides the engine-derived [`GffSchema`] for
//! validation.

use rakata_formats::gff_schema::{FieldSchema, GffSchema, GffType};

/// Stub IFO type — schema only, full typed model deferred.
pub struct Ifo {
    _private: (),
}

/// IFO `Mod_Expan_List` list entry child schema.
static EXPANSION_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Expansion_Name",
        expected_type: GffType::LocalizedString,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Expansion_ID",
        expected_type: GffType::Int32,
        required: false,
        children: None,
    },
];

/// IFO `Mod_CutSceneList` list entry child schema.
static CUTSCENE_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "CutScene_Name",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "CutScene_ID",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
];

/// IFO `Mod_Area_list` list entry child schema.
static AREA_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Area_Name",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
];

/// IFO `Mod_PlayerList` list entry child schema.
static PLAYER_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Mod_CommntyName",
        expected_type: GffType::String,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Mod_FirstName",
        expected_type: GffType::LocalizedString,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Mod_LastName",
        expected_type: GffType::LocalizedString,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Mod_IsPrimaryPlr",
        expected_type: GffType::UInt8,
        required: false,
        children: None,
    },
];

/// IFO `Mod_Tokens` list entry child schema.
static TOKENS_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Mod_TokensNumber",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Mod_TokensValue",
        expected_type: GffType::String,
        required: false,
        children: None,
    },
];

impl GffSchema for Ifo {
    fn schema() -> &'static [FieldSchema] {
        static SCHEMA: &[FieldSchema] = &[
            // --- Module identity ---
            FieldSchema {
                label: "Mod_ID",
                expected_type: GffType::Binary,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Creator_ID",
                expected_type: GffType::Int32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Version",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Name",
                expected_type: GffType::LocalizedString,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Description",
                expected_type: GffType::LocalizedString,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Tag",
                expected_type: GffType::String,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_IsSaveGame",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_IsNWMFile",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_NWMResName",
                expected_type: GffType::String,
                required: false,
                children: None,
            },
            // --- Entry point ---
            FieldSchema {
                label: "Mod_StartMovie",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Entry_Area",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Entry_X",
                expected_type: GffType::Single,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Entry_Y",
                expected_type: GffType::Single,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Entry_Z",
                expected_type: GffType::Single,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Entry_Dir_X",
                expected_type: GffType::Single,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Entry_Dir_Y",
                expected_type: GffType::Single,
                required: false,
                children: None,
            },
            // --- Time / day-night ---
            FieldSchema {
                label: "Mod_MinPerHour",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_DawnHour",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_DuskHour",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_XPScale",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            // --- Save-game-only: calendar state ---
            FieldSchema {
                label: "Mod_StartYear",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_StartMonth",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_StartDay",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_StartHour",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Transition",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_StartMinute",
                expected_type: GffType::UInt16,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_StartSecond",
                expected_type: GffType::UInt16,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_StartMiliSec",
                expected_type: GffType::UInt16,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_PauseTime",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_PauseDay",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            // --- Save-game-only: ID counters ---
            FieldSchema {
                label: "Mod_Effect_NxtId",
                expected_type: GffType::UInt64,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_NextCharId0",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_NextCharId1",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_NextObjId0",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_NextObjId1",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            // --- Save-game-only: Mod_Hak (written by Save, not read by Load) ---
            FieldSchema {
                label: "Mod_Hak",
                expected_type: GffType::String,
                required: false,
                children: None,
            },
            // --- Scripts (15 total, all ResRef) ---
            FieldSchema {
                label: "Mod_OnHeartbeat",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnUsrDefined",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnModLoad",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnModStart",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnClientEntr",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnClientLeav",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnActvtItem",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnAcquirItem",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnUnAqreItem",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnPlrDeath",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnPlrDying",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnSpawnBtnDn",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnPlrRest",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnPlrLvlUp",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnEquipItem",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            // --- Lists ---
            FieldSchema {
                label: "Mod_Expan_List",
                expected_type: GffType::List,
                required: false,
                children: Some(EXPANSION_LIST_CHILDREN),
            },
            FieldSchema {
                label: "Mod_CutSceneList",
                expected_type: GffType::List,
                required: false,
                children: Some(CUTSCENE_LIST_CHILDREN),
            },
            FieldSchema {
                label: "Mod_Area_list",
                expected_type: GffType::List,
                required: false,
                children: Some(AREA_LIST_CHILDREN),
            },
            FieldSchema {
                label: "Mod_PlayerList",
                expected_type: GffType::List,
                required: false,
                children: Some(PLAYER_LIST_CHILDREN),
            },
            FieldSchema {
                label: "Mod_Tokens",
                expected_type: GffType::List,
                required: false,
                children: Some(TOKENS_LIST_CHILDREN),
            },
            // --- Variable tables (save-game-only, standard pattern) ---
            FieldSchema {
                label: "SWVarTable",
                expected_type: GffType::Struct,
                required: false,
                children: None,
            },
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
        assert_eq!(Ifo::schema().len(), 58);
    }

    #[test]
    fn schema_no_duplicate_labels() {
        let schema = Ifo::schema();
        let mut labels: Vec<&str> = schema.iter().map(|f| f.label).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in IFO schema");
    }

    #[test]
    fn schema_lists_have_children() {
        let schema = Ifo::schema();
        let expan = schema.iter().find(|f| f.label == "Mod_Expan_List").unwrap();
        assert_eq!(expan.children.unwrap().len(), 2);
        let cutscene = schema
            .iter()
            .find(|f| f.label == "Mod_CutSceneList")
            .unwrap();
        assert_eq!(cutscene.children.unwrap().len(), 2);
        let area = schema.iter().find(|f| f.label == "Mod_Area_list").unwrap();
        assert_eq!(area.children.unwrap().len(), 2);
        let player = schema.iter().find(|f| f.label == "Mod_PlayerList").unwrap();
        assert_eq!(player.children.unwrap().len(), 4);
        let tokens = schema.iter().find(|f| f.label == "Mod_Tokens").unwrap();
        assert_eq!(tokens.children.unwrap().len(), 2);
    }
}
