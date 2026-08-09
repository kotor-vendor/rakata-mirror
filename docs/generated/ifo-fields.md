<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `Creature List` | List | reads it \[1\] | not one constant \[2\] |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `Mod_ID` | VOID | **NOT EXAMINED** |
| `Mod_Creator_ID` | INT | **NOT EXAMINED** |
| `Mod_Version` | DWORD | **NOT EXAMINED** |
| `Mod_Name` | CExoLocString | **NOT EXAMINED** |
| `Mod_Description` | CExoLocString | **NOT EXAMINED** |
| `Mod_Tag` | CExoString | stamps `""` \[3\] |
| `Mod_IsSaveGame` | BYTE | keeps `0` \[4\] |
| `Mod_IsNWMFile` | BYTE | keeps `0` \[4\] |
| `Mod_NWMResName` | CExoString | keeps `""` \[5\] |
| `Mod_StartMovie` | CResRef | stamps `""` \[6\] |
| `Mod_Entry_Area` | CResRef | **NOT EXAMINED** |
| `Mod_Entry_X` | FLOAT | **NOT EXAMINED** |
| `Mod_Entry_Y` | FLOAT | **NOT EXAMINED** |
| `Mod_Entry_Z` | FLOAT | **NOT EXAMINED** |
| `Mod_Entry_Dir_X` | FLOAT | not one constant \[7\] |
| `Mod_Entry_Dir_Y` | FLOAT | not one constant \[7\] |
| `Mod_MinPerHour` | BYTE | stamps `0` \[8\] |
| `Mod_DawnHour` | BYTE | stamps `0` \[8\] |
| `Mod_DuskHour` | BYTE | stamps `0` \[8\] |
| `Mod_XPScale` | BYTE | stamps `10` \[9\] |
| `Mod_StartYear` | DWORD | stamps `1340` \[10\] |
| `Mod_StartMonth` | BYTE | stamps `6` \[10\] |
| `Mod_StartDay` | BYTE | stamps `1` \[10\] |
| `Mod_StartHour` | BYTE | stamps `23` \[10\] |
| `Mod_Transition` | DWORD | stamps `0` \[10\] |
| `Mod_StartMinute` | WORD | stamps `0` \[10\] |
| `Mod_StartSecond` | WORD | stamps `0` \[10\] |
| `Mod_StartMiliSec` | WORD | stamps `0` \[10\] |
| `Mod_PauseTime` | DWORD | stamps `0` \[10\] |
| `Mod_PauseDay` | DWORD | stamps `0` \[10\] |
| `Mod_Effect_NxtId` | DWORD64 | stamps `0` \[11\] |
| `Mod_NextCharId0` | DWORD | stamps `0` \[12\] |
| `Mod_NextCharId1` | DWORD | stamps `0` \[12\] |
| `Mod_NextObjId0` | DWORD | stamps `0` \[12\] |
| `Mod_NextObjId1` | DWORD | stamps `0` \[12\] |
| `Mod_Hak` | CExoString | **NOT EXAMINED** |
| `Mod_OnHeartbeat` | CResRef | stamps `""` \[13\] |
| `Mod_OnUsrDefined` | CResRef | stamps `""` \[13\] |
| `Mod_OnModLoad` | CResRef | stamps `""` \[13\] |
| `Mod_OnModStart` | CResRef | stamps `""` \[13\] |
| `Mod_OnClientEntr` | CResRef | stamps `""` \[13\] |
| `Mod_OnClientLeav` | CResRef | stamps `""` \[13\] |
| `Mod_OnActvtItem` | CResRef | stamps `""` \[13\] |
| `Mod_OnAcquirItem` | CResRef | stamps `""` \[13\] |
| `Mod_OnUnAqreItem` | CResRef | stamps `""` \[13\] |
| `Mod_OnPlrDeath` | CResRef | stamps `""` \[13\] |
| `Mod_OnPlrDying` | CResRef | stamps `""` \[13\] |
| `Mod_OnSpawnBtnDn` | CResRef | stamps `""` \[13\] |
| `Mod_OnPlrRest` | CResRef | stamps `""` \[13\] |
| `Mod_OnPlrLvlUp` | CResRef | stamps `""` \[13\] |
| `Mod_OnEquipItem` | CResRef | stamps `""` \[13\] |
| `Mod_Expan_List` | List | **NOT EXAMINED** |
| `Mod_Expan_List.Expansion_Name` | CExoLocString | stamps `empty` \[14\] |
| `Mod_Expan_List.Expansion_ID` | INT | stamps `0` \[14\] |
| `Mod_CutSceneList` | List | the page does not say \[15\] |
| `Mod_CutSceneList.CutScene_Name` | CResRef | stamps `""` \[14\] |
| `Mod_CutSceneList.CutScene_ID` | DWORD | stamps `0` \[14\] |
| `Mod_Area_list` | List | the page does not say \[15\] |
| `Mod_Area_list.Area_Name` | CResRef | stamps `""` \[16\] |
| `Mod_Area_list.ObjectId` | DWORD | stamps `2130706432` \[17\] |
| `Mod_PlayerList` | List | not one constant \[18\] |
| `Mod_PlayerList.Mod_CommntyName` | CExoString | stamps `""` \[14\] |
| `Mod_PlayerList.Mod_FirstName` | CExoLocString | stamps `empty` \[14\] |
| `Mod_PlayerList.Mod_LastName` | CExoLocString | stamps `empty` \[14\] |
| `Mod_PlayerList.Mod_IsPrimaryPlr` | BYTE | stamps `0` \[14\] |
| `Mod_Tokens` | List | not one constant \[19\] |
| `Mod_Tokens.Mod_TokensNumber` | DWORD | stamps `0` \[14\] |
| `Mod_Tokens.Mod_TokensValue` | CExoString | stamps `""` \[14\] |
| `SWVarTable` | Struct | not one constant \[20\] |
| `VarTable` | List | not one constant \[21\] |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. [ifo.md](ifo.md#limbo-creatures): SaveLimboCreatures serializes the party members not in the active area here, and the load path reads the list on every module load rather than under the save-game gate
2. [ifo.md](ifo.md#limbo-creatures): the read is gated on the list being found, so an omitted list carries no limbo creatures forward rather than resolving a value, the same pure-skip shape GIT's own placement lists have
3. [ifo.md](ifo.md): Mod_Tag defaults to a literal empty string if missing, not carried over, and the result passes through SetTag which lowercases it
4. [ifo.md](ifo.md): carried over from the object's own constructed value, which the constructor sets to 0 immediately before the read runs
5. [ifo.md](ifo.md): only read at all when the resolved Mod_IsNWMFile is true, and when the gate is open and the field absent it carries over the constructed empty string
6. [ifo.md](ifo.md): read on module load with a constant empty-ResRef default; the only reference to the label in the engine is that read
7. [ifo.md](ifo.md): an absent Mod_Entry_Dir_Y makes the engine force a fallback facing of (X=1.0, Y=0.0), so neither component resolves independently of its sibling
8. [ifo.md](ifo.md): each defaults to a literal 0 when absent, confirmed directly against the read call for all three, not the plausible-looking 2, 6 and 18
9. [ifo.md](ifo.md): module XP scale, default 10; the engine reads and rewrites it but never consumes it
10. [ifo.md](ifo.md): on a genuine save-game load all ten calendar fields read with their own literal defaults, unconditional; on an ordinary module transition none of them are read from the GFF at all and the live clock is carried forward instead
11. [ifo.md](ifo.md): all five id counters read with a literal 0 default when absent, not carried over; this one writes a genuine global symbol rather than a per-module field
12. [ifo.md](ifo.md): all five id counters read with a literal 0 default when absent, not carried over, and they write into the engine's shared allocator rather than the module
13. [ifo.md](ifo.md): every script hook reads with a locally-constructed empty resref as the default and is unconditionally stamped into the module's script table, no presence check consulted afterward
14. [ifo.md](ifo.md#save-only-state): no list in this format drops a partially-specified entry; each missing field is independently defaulted to a literal, never carried over
15. [ifo.md](ifo.md#save-only-state): no list in this format drops a partially-specified entry, and the page gives each entry field's literal without stating what an omitted list itself leaves behind
16. [ifo.md](ifo.md): the loader takes element 0 and reads Area_Name directly with an unconditional empty-ResRef default
17. [ifo.md](ifo.md): the ObjectId inside Mod_Area_list defaults to 0x7F000000 when absent, the same engine-wide default used everywhere else ObjectId is read
18. [ifo.md](ifo.md#save-only-state): no list in this format drops a partially-specified entry, and an omitted list yields no roster rather than a value
19. [ifo.md](ifo.md#save-only-state): no list in this format drops a partially-specified entry, and an omitted list installs no custom tokens rather than resolving a value
20. [ifo.md](ifo.md): a distinct nested struct holding two capped lists, BitArray at three entries and ByteArray at eight, so its absence is structural
21. [ifo.md](ifo.md): read inside the is_save_game block, and an omitted table simply supplies no variables rather than resolving a value
