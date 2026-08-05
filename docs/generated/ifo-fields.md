<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `Mod_ID` | VOID | reads it | **NOT EXAMINED** |  |
| `Mod_Creator_ID` | INT | reads it | **NOT EXAMINED** |  |
| `Mod_Version` | DWORD | reads it | **NOT EXAMINED** |  |
| `Mod_Name` | CExoLocString | reads it | **NOT EXAMINED** |  |
| `Mod_Description` | CExoLocString | reads it | **NOT EXAMINED** |  |
| `Mod_Tag` | CExoString | reads it | stamps `""` | [1] |
| `Mod_IsSaveGame` | BYTE | reads it | keeps `0` | [2] |
| `Mod_IsNWMFile` | BYTE | reads it | keeps `0` | [2] |
| `Mod_NWMResName` | CExoString | reads it | keeps `""` | [3] |
| `Mod_StartMovie` | CResRef | reads it | stamps `""` | [4] |
| `Mod_Entry_Area` | CResRef | reads it | **NOT EXAMINED** |  |
| `Mod_Entry_X` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Mod_Entry_Y` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Mod_Entry_Z` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Mod_Entry_Dir_X` | FLOAT | reads it | not one constant | [5] |
| `Mod_Entry_Dir_Y` | FLOAT | reads it | not one constant | [5] |
| `Mod_MinPerHour` | BYTE | reads it | stamps `0` | [6] |
| `Mod_DawnHour` | BYTE | reads it | stamps `0` | [6] |
| `Mod_DuskHour` | BYTE | reads it | stamps `0` | [6] |
| `Mod_XPScale` | BYTE | reads it | stamps `10` | [7] |
| `Mod_StartYear` | DWORD | reads it | stamps `1340` | [8] |
| `Mod_StartMonth` | BYTE | reads it | stamps `6` | [8] |
| `Mod_StartDay` | BYTE | reads it | stamps `1` | [8] |
| `Mod_StartHour` | BYTE | reads it | stamps `23` | [8] |
| `Mod_Transition` | DWORD | reads it | stamps `0` | [8] |
| `Mod_StartMinute` | WORD | reads it | stamps `0` | [8] |
| `Mod_StartSecond` | WORD | reads it | stamps `0` | [8] |
| `Mod_StartMiliSec` | WORD | reads it | stamps `0` | [8] |
| `Mod_PauseTime` | DWORD | reads it | stamps `0` | [8] |
| `Mod_PauseDay` | DWORD | reads it | stamps `0` | [8] |
| `Mod_Effect_NxtId` | DWORD64 | reads it | stamps `0` | [9] |
| `Mod_NextCharId0` | DWORD | reads it | stamps `0` | [10] |
| `Mod_NextCharId1` | DWORD | reads it | stamps `0` | [10] |
| `Mod_NextObjId0` | DWORD | reads it | stamps `0` | [10] |
| `Mod_NextObjId1` | DWORD | reads it | stamps `0` | [10] |
| `Mod_Hak` | CExoString | reads it | **NOT EXAMINED** |  |
| `Mod_OnHeartbeat` | CResRef | reads it | stamps `""` | [11] |
| `Mod_OnUsrDefined` | CResRef | reads it | stamps `""` | [11] |
| `Mod_OnModLoad` | CResRef | reads it | stamps `""` | [11] |
| `Mod_OnModStart` | CResRef | reads it | stamps `""` | [11] |
| `Mod_OnClientEntr` | CResRef | reads it | stamps `""` | [11] |
| `Mod_OnClientLeav` | CResRef | reads it | stamps `""` | [11] |
| `Mod_OnActvtItem` | CResRef | reads it | stamps `""` | [11] |
| `Mod_OnAcquirItem` | CResRef | reads it | stamps `""` | [11] |
| `Mod_OnUnAqreItem` | CResRef | reads it | stamps `""` | [11] |
| `Mod_OnPlrDeath` | CResRef | reads it | stamps `""` | [11] |
| `Mod_OnPlrDying` | CResRef | reads it | stamps `""` | [11] |
| `Mod_OnSpawnBtnDn` | CResRef | reads it | stamps `""` | [11] |
| `Mod_OnPlrRest` | CResRef | reads it | stamps `""` | [11] |
| `Mod_OnPlrLvlUp` | CResRef | reads it | stamps `""` | [11] |
| `Mod_OnEquipItem` | CResRef | reads it | stamps `""` | [11] |
| `Mod_Expan_List` | List | reads it | **NOT EXAMINED** |  |
| `Mod_Expan_List.Expansion_Name` | CExoLocString | reads it | stamps `empty` | [12] |
| `Mod_Expan_List.Expansion_ID` | INT | reads it | stamps `0` | [12] |
| `Mod_CutSceneList` | List | reads it | the page does not say | [13] |
| `Mod_CutSceneList.CutScene_Name` | CResRef | reads it | stamps `""` | [12] |
| `Mod_CutSceneList.CutScene_ID` | DWORD | reads it | stamps `0` | [12] |
| `Mod_Area_list` | List | reads it | the page does not say | [13] |
| `Mod_Area_list.Area_Name` | CResRef | reads it | stamps `""` | [14] |
| `Mod_Area_list.ObjectId` | DWORD | reads it | stamps `2130706432` | [15] |
| `Mod_PlayerList` | List | reads it | not one constant | [16] |
| `Mod_PlayerList.Mod_CommntyName` | CExoString | reads it | stamps `""` | [12] |
| `Mod_PlayerList.Mod_FirstName` | CExoLocString | reads it | stamps `empty` | [12] |
| `Mod_PlayerList.Mod_LastName` | CExoLocString | reads it | stamps `empty` | [12] |
| `Mod_PlayerList.Mod_IsPrimaryPlr` | BYTE | reads it | stamps `0` | [12] |
| `Mod_Tokens` | List | reads it | not one constant | [17] |
| `Mod_Tokens.Mod_TokensNumber` | DWORD | reads it | stamps `0` | [12] |
| `Mod_Tokens.Mod_TokensValue` | CExoString | reads it | stamps `""` | [12] |
| `SWVarTable` | Struct | reads it | not one constant | [18] |
| `VarTable` | List | reads it | not one constant | [19] |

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
