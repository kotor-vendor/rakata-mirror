<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `Mod_ID` | VOID | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Mod_Creator_ID` | INT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Mod_Version` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Mod_Name` | CExoLocString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Mod_Description` | CExoLocString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Mod_Tag` | CExoString | **NOT EXAMINED** | stamps `""` | [1] |
| `Mod_IsSaveGame` | BYTE | **NOT EXAMINED** | keeps `0` | [2] |
| `Mod_IsNWMFile` | BYTE | **NOT EXAMINED** | keeps `0` | [2] |
| `Mod_NWMResName` | CExoString | **NOT EXAMINED** | keeps `""` | [3] |
| `Mod_StartMovie` | CResRef | **NOT EXAMINED** | stamps `""` | [4] |
| `Mod_Entry_Area` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Mod_Entry_X` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Mod_Entry_Y` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Mod_Entry_Z` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Mod_Entry_Dir_X` | FLOAT | **NOT EXAMINED** | not one constant | [5] |
| `Mod_Entry_Dir_Y` | FLOAT | **NOT EXAMINED** | not one constant | [5] |
| `Mod_MinPerHour` | BYTE | **NOT EXAMINED** | stamps `0` | [6] |
| `Mod_DawnHour` | BYTE | **NOT EXAMINED** | stamps `0` | [6] |
| `Mod_DuskHour` | BYTE | **NOT EXAMINED** | stamps `0` | [6] |
| `Mod_XPScale` | BYTE | **NOT EXAMINED** | stamps `10` | [7] |
| `Mod_StartYear` | DWORD | **NOT EXAMINED** | stamps `1340` | [8] |
| `Mod_StartMonth` | BYTE | **NOT EXAMINED** | stamps `6` | [8] |
| `Mod_StartDay` | BYTE | **NOT EXAMINED** | stamps `1` | [8] |
| `Mod_StartHour` | BYTE | **NOT EXAMINED** | stamps `23` | [8] |
| `Mod_Transition` | DWORD | **NOT EXAMINED** | stamps `0` | [8] |
| `Mod_StartMinute` | WORD | **NOT EXAMINED** | stamps `0` | [8] |
| `Mod_StartSecond` | WORD | **NOT EXAMINED** | stamps `0` | [8] |
| `Mod_StartMiliSec` | WORD | **NOT EXAMINED** | stamps `0` | [8] |
| `Mod_PauseTime` | DWORD | **NOT EXAMINED** | stamps `0` | [8] |
| `Mod_PauseDay` | DWORD | **NOT EXAMINED** | stamps `0` | [8] |
| `Mod_Effect_NxtId` | DWORD64 | **NOT EXAMINED** | stamps `0` | [9] |
| `Mod_NextCharId0` | DWORD | **NOT EXAMINED** | stamps `0` | [10] |
| `Mod_NextCharId1` | DWORD | **NOT EXAMINED** | stamps `0` | [10] |
| `Mod_NextObjId0` | DWORD | **NOT EXAMINED** | stamps `0` | [10] |
| `Mod_NextObjId1` | DWORD | **NOT EXAMINED** | stamps `0` | [10] |
| `Mod_Hak` | CExoString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Mod_OnHeartbeat` | CResRef | **NOT EXAMINED** | stamps `""` | [11] |
| `Mod_OnUsrDefined` | CResRef | **NOT EXAMINED** | stamps `""` | [11] |
| `Mod_OnModLoad` | CResRef | **NOT EXAMINED** | stamps `""` | [11] |
| `Mod_OnModStart` | CResRef | **NOT EXAMINED** | stamps `""` | [11] |
| `Mod_OnClientEntr` | CResRef | **NOT EXAMINED** | stamps `""` | [11] |
| `Mod_OnClientLeav` | CResRef | **NOT EXAMINED** | stamps `""` | [11] |
| `Mod_OnActvtItem` | CResRef | **NOT EXAMINED** | stamps `""` | [11] |
| `Mod_OnAcquirItem` | CResRef | **NOT EXAMINED** | stamps `""` | [11] |
| `Mod_OnUnAqreItem` | CResRef | **NOT EXAMINED** | stamps `""` | [11] |
| `Mod_OnPlrDeath` | CResRef | **NOT EXAMINED** | stamps `""` | [11] |
| `Mod_OnPlrDying` | CResRef | **NOT EXAMINED** | stamps `""` | [11] |
| `Mod_OnSpawnBtnDn` | CResRef | **NOT EXAMINED** | stamps `""` | [11] |
| `Mod_OnPlrRest` | CResRef | **NOT EXAMINED** | stamps `""` | [11] |
| `Mod_OnPlrLvlUp` | CResRef | **NOT EXAMINED** | stamps `""` | [11] |
| `Mod_OnEquipItem` | CResRef | **NOT EXAMINED** | stamps `""` | [11] |
| `Mod_Expan_List` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Mod_Expan_List.Expansion_Name` | CExoLocString | **NOT EXAMINED** | stamps `empty` | [12] |
| `Mod_Expan_List.Expansion_ID` | INT | **NOT EXAMINED** | stamps `0` | [12] |
| `Mod_CutSceneList` | List | **NOT EXAMINED** | the page does not say | [13] |
| `Mod_CutSceneList.CutScene_Name` | CResRef | **NOT EXAMINED** | stamps `""` | [12] |
| `Mod_CutSceneList.CutScene_ID` | DWORD | **NOT EXAMINED** | stamps `0` | [12] |
| `Mod_Area_list` | List | **NOT EXAMINED** | the page does not say | [13] |
| `Mod_Area_list.Area_Name` | CResRef | **NOT EXAMINED** | stamps `""` | [14] |
| `Mod_Area_list.ObjectId` | DWORD | **NOT EXAMINED** | stamps `2130706432` | [15] |
| `Mod_PlayerList` | List | **NOT EXAMINED** | not one constant | [16] |
| `Mod_PlayerList.Mod_CommntyName` | CExoString | **NOT EXAMINED** | stamps `""` | [12] |
| `Mod_PlayerList.Mod_FirstName` | CExoLocString | **NOT EXAMINED** | stamps `empty` | [12] |
| `Mod_PlayerList.Mod_LastName` | CExoLocString | **NOT EXAMINED** | stamps `empty` | [12] |
| `Mod_PlayerList.Mod_IsPrimaryPlr` | BYTE | **NOT EXAMINED** | stamps `0` | [12] |
| `Mod_Tokens` | List | **NOT EXAMINED** | not one constant | [17] |
| `Mod_Tokens.Mod_TokensNumber` | DWORD | **NOT EXAMINED** | stamps `0` | [12] |
| `Mod_Tokens.Mod_TokensValue` | CExoString | **NOT EXAMINED** | stamps `""` | [12] |
| `SWVarTable` | Struct | **NOT EXAMINED** | not one constant | [18] |
| `VarTable` | List | **NOT EXAMINED** | not one constant | [19] |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. ifo.md: Mod_Tag defaults to a literal empty string if missing, not carried over, and the result passes through SetTag which lowercases it
2. ifo.md: carried over from the object's own constructed value, which the constructor sets to 0 immediately before the read runs
3. ifo.md: only read at all when the resolved Mod_IsNWMFile is true, and when the gate is open and the field absent it carries over the constructed empty string
4. ifo.md: read on module load with a constant empty-ResRef default; the only reference to the label in the engine is that read
5. ifo.md: an absent Mod_Entry_Dir_Y makes the engine force a fallback facing of (X=1.0, Y=0.0), so neither component resolves independently of its sibling
6. ifo.md: each defaults to a literal 0 when absent, confirmed directly against the read call for all three, not the plausible-looking 2, 6 and 18
7. ifo.md: module XP scale, default 10; the engine reads and rewrites it but never consumes it
8. ifo.md: on a genuine save-game load all ten calendar fields read with their own literal defaults, unconditional; on an ordinary module transition none of them are read from the GFF at all and the live clock is carried forward instead
9. ifo.md: all five id counters read with a literal 0 default when absent, not carried over; this one writes a genuine global symbol rather than a per-module field
10. ifo.md: all five id counters read with a literal 0 default when absent, not carried over, and they write into the engine's shared allocator rather than the module
11. ifo.md: every script hook reads with a locally-constructed empty resref as the default and is unconditionally stamped into the module's script table, no presence check consulted afterward
12. ifo.md: no list in this format drops a partially-specified entry; each missing field is independently defaulted to a literal, never carried over
13. ifo.md: no list in this format drops a partially-specified entry, and the page gives each entry field's literal without stating what an omitted list itself leaves behind
14. ifo.md: the loader takes element 0 and reads Area_Name directly with an unconditional empty-ResRef default
15. ifo.md: the ObjectId inside Mod_Area_list defaults to 0x7F000000 when absent, the same engine-wide default used everywhere else ObjectId is read
16. ifo.md: no list in this format drops a partially-specified entry, and an omitted list yields no roster rather than a value
17. ifo.md: no list in this format drops a partially-specified entry, and an omitted list installs no custom tokens rather than resolving a value
18. ifo.md: a distinct nested struct holding two capped lists, BitArray at three entries and ByteArray at eight, so its absence is structural
19. ifo.md: read inside the is_save_game block, and an omitted table simply supplies no variables rather than resolving a value
