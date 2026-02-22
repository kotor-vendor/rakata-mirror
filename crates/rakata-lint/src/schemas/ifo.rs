//! IFO (Module Info) field schema — 20 always-read scalars + 15 scripts +
//! 10 save-game-only scalars + 5 save-game-only ID counters + 5 lists.
//!
//! Source: `CSWSModule::LoadModuleStart` (`0x004c9050`),
//! `CSWSModule::SaveModuleIFOStart` (`0x004c7050`), evidence_log.md.
//!
//! Key behavioral quirks:
//! - `Mod_Entry_Dir_Y` missing → engine forces Dir_X=1.0, Dir_Y=0.0 (face east).
//! - `Mod_NWMResName` only read when `Mod_IsNWMFile` == 1.
//! - `Mod_OnEquipItem` is read by Load but NOT written by Save.
//! - `Mod_Hak` is written by Save but NOT read by Load (save-only field).
//! - Save-game fields (time, IDs, PlayerList, Tokens, VarTable) only read
//!   when `isLoadGame != 0`.
//! - `Mod_Area_list` only uses first element (K1 is single-area per module).

use crate::schema::{FieldSchema, GffType};

/// Fields the K1 engine reads from IFO GFF resources.
pub static SCHEMA: &[FieldSchema] = &[
    // --- Module identity ---
    FieldSchema {
        label: "Mod_ID",
        expected_type: GffType::Binary,
        required: false,
    },
    FieldSchema {
        label: "Mod_Creator_ID",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "Mod_Version",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "Mod_Name",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "Mod_Description",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "Mod_Tag",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "Mod_IsSaveGame",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Mod_IsNWMFile",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Mod_NWMResName",
        expected_type: GffType::String,
        required: false,
    },
    // --- Entry point ---
    FieldSchema {
        label: "Mod_StartMovie",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Mod_Entry_Area",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Mod_Entry_X",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Mod_Entry_Y",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Mod_Entry_Z",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Mod_Entry_Dir_X",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Mod_Entry_Dir_Y",
        expected_type: GffType::Single,
        required: false,
    },
    // --- Time / day-night ---
    FieldSchema {
        label: "Mod_MinPerHour",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Mod_DawnHour",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Mod_DuskHour",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Mod_XPScale",
        expected_type: GffType::UInt8,
        required: false,
    },
    // --- Save-game-only: calendar state ---
    FieldSchema {
        label: "Mod_StartYear",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "Mod_StartMonth",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Mod_StartDay",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Mod_StartHour",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Mod_Transition",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "Mod_StartMinute",
        expected_type: GffType::UInt16,
        required: false,
    },
    FieldSchema {
        label: "Mod_StartSecond",
        expected_type: GffType::UInt16,
        required: false,
    },
    FieldSchema {
        label: "Mod_StartMiliSec",
        expected_type: GffType::UInt16,
        required: false,
    },
    FieldSchema {
        label: "Mod_PauseTime",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "Mod_PauseDay",
        expected_type: GffType::UInt32,
        required: false,
    },
    // --- Save-game-only: ID counters ---
    FieldSchema {
        label: "Mod_Effect_NxtId",
        expected_type: GffType::UInt64,
        required: false,
    },
    FieldSchema {
        label: "Mod_NextCharId0",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "Mod_NextCharId1",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "Mod_NextObjId0",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "Mod_NextObjId1",
        expected_type: GffType::UInt32,
        required: false,
    },
    // --- Save-game-only: Mod_Hak (written by Save, not read by Load) ---
    FieldSchema {
        label: "Mod_Hak",
        expected_type: GffType::String,
        required: false,
    },
    // --- Scripts (15 total, all ResRef, default "") ---
    FieldSchema {
        label: "Mod_OnHeartbeat",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Mod_OnUsrDefined",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Mod_OnModLoad",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Mod_OnModStart",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Mod_OnClientEntr",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Mod_OnClientLeav",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Mod_OnActvtItem",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Mod_OnAcquirItem",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Mod_OnUnAqreItem",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Mod_OnPlrDeath",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Mod_OnPlrDying",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Mod_OnSpawnBtnDn",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Mod_OnPlrRest",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Mod_OnPlrLvlUp",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Mod_OnEquipItem",
        expected_type: GffType::ResRef,
        required: false,
    },
    // --- Lists ---
    FieldSchema {
        label: "Mod_Expan_List",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "Mod_CutSceneList",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "Mod_Area_list",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "Mod_PlayerList",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "Mod_Tokens",
        expected_type: GffType::List,
        required: false,
    },
    // --- Variable tables (save-game-only, standard pattern) ---
    FieldSchema {
        label: "SWVarTable",
        expected_type: GffType::Struct,
        required: false,
    },
    FieldSchema {
        label: "VarTable",
        expected_type: GffType::List,
        required: false,
    },
];

// --- Sub-list schemas (wired in Phase 2) ---

/// Mod_Expan_List entry: expansion pack info.
#[allow(dead_code)]
pub static EXPANSION_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "Expansion_Name",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "Expansion_ID",
        expected_type: GffType::Int32,
        required: false,
    },
];

/// Mod_CutSceneList entry: cutscene reference.
#[allow(dead_code)]
pub static CUTSCENE_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "CutScene_Name",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "CutScene_ID",
        expected_type: GffType::UInt32,
        required: false,
    },
];

/// Mod_Area_list entry: area reference (single area in K1).
#[allow(dead_code)]
pub static AREA_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "Area_Name",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
    },
];

/// Mod_PlayerList entry (save-game-only): player character info.
#[allow(dead_code)]
pub static PLAYER_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "Mod_CommntyName",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "Mod_FirstName",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "Mod_LastName",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "Mod_IsPrimaryPlr",
        expected_type: GffType::UInt8,
        required: false,
    },
];

/// Mod_Tokens entry (save-game-only): custom TLK token.
#[allow(dead_code)]
pub static TOKENS_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "Mod_TokensNumber",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "Mod_TokensValue",
        expected_type: GffType::String,
        required: false,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn schema_field_count() {
        // 20 always-read scalars + 15 save-game scalars/IDs + 1 save-only (Hak)
        // + 15 scripts + 5 lists + 2 var tables = 58
        assert_eq!(SCHEMA.len(), 58);
    }

    #[test]
    fn sub_schema_field_counts() {
        assert_eq!(EXPANSION_LIST_SCHEMA.len(), 2);
        assert_eq!(CUTSCENE_LIST_SCHEMA.len(), 2);
        assert_eq!(AREA_LIST_SCHEMA.len(), 2);
        assert_eq!(PLAYER_LIST_SCHEMA.len(), 4);
        assert_eq!(TOKENS_LIST_SCHEMA.len(), 2);
    }

    #[test]
    fn no_duplicate_labels() {
        let schemas: &[(&str, &[FieldSchema])] = &[
            ("SCHEMA", SCHEMA),
            ("EXPANSION_LIST_SCHEMA", EXPANSION_LIST_SCHEMA),
            ("CUTSCENE_LIST_SCHEMA", CUTSCENE_LIST_SCHEMA),
            ("AREA_LIST_SCHEMA", AREA_LIST_SCHEMA),
            ("PLAYER_LIST_SCHEMA", PLAYER_LIST_SCHEMA),
            ("TOKENS_LIST_SCHEMA", TOKENS_LIST_SCHEMA),
        ];
        for (name, schema) in schemas {
            let mut seen = HashSet::new();
            for f in *schema {
                assert!(
                    seen.insert(f.label),
                    "Duplicate label '{}' in {name}",
                    f.label
                );
            }
        }
    }
}
