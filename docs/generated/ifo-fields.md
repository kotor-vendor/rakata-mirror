<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `Creature List` | List | reads it | not one constant; we substitute `container` |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `Mod_ID` | VOID | **NOT EXAMINED**; we substitute ```` |
| `Mod_Creator_ID` | INT | **NOT EXAMINED**; we substitute `0` |
| `Mod_Version` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `Mod_Name` | CExoLocString | **NOT EXAMINED**; we substitute `empty` |
| `Mod_Description` | CExoLocString | **NOT EXAMINED**; we substitute `empty` |
| `Mod_Tag` | CExoString | stamps `""` |
| `Mod_IsSaveGame` | BYTE | keeps `0` |
| `Mod_IsNWMFile` | BYTE | keeps `0` |
| `Mod_NWMResName` | CExoString | keeps `""` |
| `Mod_StartMovie` | CResRef | stamps `""` |
| `Mod_Entry_Area` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Mod_Entry_X` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Mod_Entry_Y` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Mod_Entry_Z` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Mod_Entry_Dir_X` | FLOAT | not one constant; we substitute `0.0` |
| `Mod_Entry_Dir_Y` | FLOAT | not one constant; we substitute `0.0` |
| `Mod_MinPerHour` | BYTE | stamps `0` |
| `Mod_DawnHour` | BYTE | stamps `0` |
| `Mod_DuskHour` | BYTE | stamps `0` |
| `Mod_XPScale` | BYTE | stamps `10` |
| `Mod_StartYear` | DWORD | stamps `1340` |
| `Mod_StartMonth` | BYTE | stamps `6` |
| `Mod_StartDay` | BYTE | stamps `1` |
| `Mod_StartHour` | BYTE | stamps `23` |
| `Mod_Transition` | DWORD | stamps `0` |
| `Mod_StartMinute` | WORD | stamps `0` |
| `Mod_StartSecond` | WORD | stamps `0` |
| `Mod_StartMiliSec` | WORD | stamps `0` |
| `Mod_PauseTime` | DWORD | stamps `0` |
| `Mod_PauseDay` | DWORD | stamps `0` |
| `Mod_Effect_NxtId` | DWORD64 | stamps `0` |
| `Mod_NextCharId0` | DWORD | stamps `0` |
| `Mod_NextCharId1` | DWORD | stamps `0` |
| `Mod_NextObjId0` | DWORD | stamps `0` |
| `Mod_NextObjId1` | DWORD | stamps `0` |
| `Mod_Hak` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `Mod_OnHeartbeat` | CResRef | stamps `""` |
| `Mod_OnUsrDefined` | CResRef | stamps `""` |
| `Mod_OnModLoad` | CResRef | stamps `""` |
| `Mod_OnModStart` | CResRef | stamps `""` |
| `Mod_OnClientEntr` | CResRef | stamps `""` |
| `Mod_OnClientLeav` | CResRef | stamps `""` |
| `Mod_OnActvtItem` | CResRef | stamps `""` |
| `Mod_OnAcquirItem` | CResRef | stamps `""` |
| `Mod_OnUnAqreItem` | CResRef | stamps `""` |
| `Mod_OnPlrDeath` | CResRef | stamps `""` |
| `Mod_OnPlrDying` | CResRef | stamps `""` |
| `Mod_OnSpawnBtnDn` | CResRef | stamps `""` |
| `Mod_OnPlrRest` | CResRef | stamps `""` |
| `Mod_OnPlrLvlUp` | CResRef | stamps `""` |
| `Mod_OnEquipItem` | CResRef | stamps `""` |
| `Mod_Expan_List` | List | **NOT EXAMINED**; we substitute `container` |
| `Mod_Expan_List[].Expansion_Name` | CExoLocString | stamps `empty` |
| `Mod_Expan_List[].Expansion_ID` | INT | stamps `0` |
| `Mod_CutSceneList` | List | the page does not say; we substitute `container` |
| `Mod_CutSceneList[].CutScene_Name` | CResRef | stamps `""` |
| `Mod_CutSceneList[].CutScene_ID` | DWORD | stamps `0` |
| `Mod_Area_list` | List | the page does not say; we substitute `container` |
| `Mod_Area_list[].Area_Name` | CResRef | stamps `""` |
| `Mod_Area_list[].ObjectId` | DWORD | stamps `2130706432` |
| `Mod_PlayerList` | List | not one constant; we substitute `container` |
| `Mod_PlayerList[].Mod_CommntyName` | CExoString | stamps `""` |
| `Mod_PlayerList[].Mod_FirstName` | CExoLocString | stamps `empty` |
| `Mod_PlayerList[].Mod_LastName` | CExoLocString | stamps `empty` |
| `Mod_PlayerList[].Mod_IsPrimaryPlr` | BYTE | stamps `0` |
| `Mod_Tokens` | List | not one constant; we substitute `container` |
| `Mod_Tokens[].Mod_TokensNumber` | DWORD | stamps `0` |
| `Mod_Tokens[].Mod_TokensValue` | CExoString | stamps `""` |
| `SWVarTable` | Struct | not one constant; we substitute `container` |
| `VarTable` | List | not one constant; we substitute `container` |

