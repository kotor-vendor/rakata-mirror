<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `Mod_ID` | VOID | reads it | **NOT EXAMINED** |  |
| `Mod_Creator_ID` | INT | reads it | **NOT EXAMINED** |  |
| `Mod_Version` | DWORD | reads it | **NOT EXAMINED** |  |
| `Mod_Name` | CExoLocString | reads it | **NOT EXAMINED** |  |
| `Mod_Description` | CExoLocString | reads it | **NOT EXAMINED** |  |
| `Mod_Tag` | CExoString | reads it | stamps `""` | ifo.md: Mod_Tag defaults to a literal empty string if missing, not carried over, and the result passes through SetTag which lowercases it |
| `Mod_IsSaveGame` | BYTE | reads it | keeps `0` | ifo.md: carried over from the object's own constructed value, which the constructor sets to 0 immediately before the read runs |
| `Mod_IsNWMFile` | BYTE | reads it | keeps `0` | ifo.md: carried over from the object's own constructed value, which the constructor sets to 0 immediately before the read runs |
| `Mod_NWMResName` | CExoString | reads it | keeps `""` | ifo.md: only read at all when the resolved Mod_IsNWMFile is true, and when the gate is open and the field absent it carries over the constructed empty string |
| `Mod_StartMovie` | CResRef | reads it | stamps `""` | ifo.md: read on module load with a constant empty-ResRef default; the only reference to the label in the engine is that read |
| `Mod_Entry_Area` | CResRef | reads it | **NOT EXAMINED** |  |
| `Mod_Entry_X` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Mod_Entry_Y` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Mod_Entry_Z` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Mod_Entry_Dir_X` | FLOAT | reads it | not one constant | ifo.md: an absent Mod_Entry_Dir_Y makes the engine force a fallback facing of (X=1.0, Y=0.0), so neither component resolves independently of its sibling |
| `Mod_Entry_Dir_Y` | FLOAT | reads it | not one constant | ifo.md: an absent Mod_Entry_Dir_Y makes the engine force a fallback facing of (X=1.0, Y=0.0), so neither component resolves independently of its sibling |
| `Mod_MinPerHour` | BYTE | reads it | stamps `0` | ifo.md: each defaults to a literal 0 when absent, confirmed directly against the read call for all three, not the plausible-looking 2, 6 and 18 |
| `Mod_DawnHour` | BYTE | reads it | stamps `0` | ifo.md: each defaults to a literal 0 when absent, confirmed directly against the read call for all three, not the plausible-looking 2, 6 and 18 |
| `Mod_DuskHour` | BYTE | reads it | stamps `0` | ifo.md: each defaults to a literal 0 when absent, confirmed directly against the read call for all three, not the plausible-looking 2, 6 and 18 |
| `Mod_XPScale` | BYTE | reads it | stamps `10` | ifo.md: module XP scale, default 10; the engine reads and rewrites it but never consumes it |
| `Mod_StartYear` | DWORD | reads it | stamps `1340` | ifo.md: on a genuine save-game load all ten calendar fields read with their own literal defaults, unconditional; on an ordinary module transition none of them are read from the GFF at all and the live clock is carried forward instead |
| `Mod_StartMonth` | BYTE | reads it | stamps `6` | ifo.md: on a genuine save-game load all ten calendar fields read with their own literal defaults, unconditional; on an ordinary module transition none of them are read from the GFF at all and the live clock is carried forward instead |
| `Mod_StartDay` | BYTE | reads it | stamps `1` | ifo.md: on a genuine save-game load all ten calendar fields read with their own literal defaults, unconditional; on an ordinary module transition none of them are read from the GFF at all and the live clock is carried forward instead |
| `Mod_StartHour` | BYTE | reads it | stamps `23` | ifo.md: on a genuine save-game load all ten calendar fields read with their own literal defaults, unconditional; on an ordinary module transition none of them are read from the GFF at all and the live clock is carried forward instead |
| `Mod_Transition` | DWORD | reads it | stamps `0` | ifo.md: on a genuine save-game load all ten calendar fields read with their own literal defaults, unconditional; on an ordinary module transition none of them are read from the GFF at all and the live clock is carried forward instead |
| `Mod_StartMinute` | WORD | reads it | stamps `0` | ifo.md: on a genuine save-game load all ten calendar fields read with their own literal defaults, unconditional; on an ordinary module transition none of them are read from the GFF at all and the live clock is carried forward instead |
| `Mod_StartSecond` | WORD | reads it | stamps `0` | ifo.md: on a genuine save-game load all ten calendar fields read with their own literal defaults, unconditional; on an ordinary module transition none of them are read from the GFF at all and the live clock is carried forward instead |
| `Mod_StartMiliSec` | WORD | reads it | stamps `0` | ifo.md: on a genuine save-game load all ten calendar fields read with their own literal defaults, unconditional; on an ordinary module transition none of them are read from the GFF at all and the live clock is carried forward instead |
| `Mod_PauseTime` | DWORD | reads it | stamps `0` | ifo.md: on a genuine save-game load all ten calendar fields read with their own literal defaults, unconditional; on an ordinary module transition none of them are read from the GFF at all and the live clock is carried forward instead |
| `Mod_PauseDay` | DWORD | reads it | stamps `0` | ifo.md: on a genuine save-game load all ten calendar fields read with their own literal defaults, unconditional; on an ordinary module transition none of them are read from the GFF at all and the live clock is carried forward instead |
| `Mod_Effect_NxtId` | DWORD64 | reads it | stamps `0` | ifo.md: all five id counters read with a literal 0 default when absent, not carried over; this one writes a genuine global symbol rather than a per-module field |
| `Mod_NextCharId0` | DWORD | reads it | stamps `0` | ifo.md: all five id counters read with a literal 0 default when absent, not carried over, and they write into the engine's shared allocator rather than the module |
| `Mod_NextCharId1` | DWORD | reads it | stamps `0` | ifo.md: all five id counters read with a literal 0 default when absent, not carried over, and they write into the engine's shared allocator rather than the module |
| `Mod_NextObjId0` | DWORD | reads it | stamps `0` | ifo.md: all five id counters read with a literal 0 default when absent, not carried over, and they write into the engine's shared allocator rather than the module |
| `Mod_NextObjId1` | DWORD | reads it | stamps `0` | ifo.md: all five id counters read with a literal 0 default when absent, not carried over, and they write into the engine's shared allocator rather than the module |
| `Mod_Hak` | CExoString | reads it | **NOT EXAMINED** |  |
| `Mod_OnHeartbeat` | CResRef | reads it | stamps `""` | ifo.md: every script hook reads with a locally-constructed empty resref as the default and is unconditionally stamped into the module's script table, no presence check consulted afterward |
| `Mod_OnUsrDefined` | CResRef | reads it | stamps `""` | ifo.md: every script hook reads with a locally-constructed empty resref as the default and is unconditionally stamped into the module's script table, no presence check consulted afterward |
| `Mod_OnModLoad` | CResRef | reads it | stamps `""` | ifo.md: every script hook reads with a locally-constructed empty resref as the default and is unconditionally stamped into the module's script table, no presence check consulted afterward |
| `Mod_OnModStart` | CResRef | reads it | stamps `""` | ifo.md: every script hook reads with a locally-constructed empty resref as the default and is unconditionally stamped into the module's script table, no presence check consulted afterward |
| `Mod_OnClientEntr` | CResRef | reads it | stamps `""` | ifo.md: every script hook reads with a locally-constructed empty resref as the default and is unconditionally stamped into the module's script table, no presence check consulted afterward |
| `Mod_OnClientLeav` | CResRef | reads it | stamps `""` | ifo.md: every script hook reads with a locally-constructed empty resref as the default and is unconditionally stamped into the module's script table, no presence check consulted afterward |
| `Mod_OnActvtItem` | CResRef | reads it | stamps `""` | ifo.md: every script hook reads with a locally-constructed empty resref as the default and is unconditionally stamped into the module's script table, no presence check consulted afterward |
| `Mod_OnAcquirItem` | CResRef | reads it | stamps `""` | ifo.md: every script hook reads with a locally-constructed empty resref as the default and is unconditionally stamped into the module's script table, no presence check consulted afterward |
| `Mod_OnUnAqreItem` | CResRef | reads it | stamps `""` | ifo.md: every script hook reads with a locally-constructed empty resref as the default and is unconditionally stamped into the module's script table, no presence check consulted afterward |
| `Mod_OnPlrDeath` | CResRef | reads it | stamps `""` | ifo.md: every script hook reads with a locally-constructed empty resref as the default and is unconditionally stamped into the module's script table, no presence check consulted afterward |
| `Mod_OnPlrDying` | CResRef | reads it | stamps `""` | ifo.md: every script hook reads with a locally-constructed empty resref as the default and is unconditionally stamped into the module's script table, no presence check consulted afterward |
| `Mod_OnSpawnBtnDn` | CResRef | reads it | stamps `""` | ifo.md: every script hook reads with a locally-constructed empty resref as the default and is unconditionally stamped into the module's script table, no presence check consulted afterward |
| `Mod_OnPlrRest` | CResRef | reads it | stamps `""` | ifo.md: every script hook reads with a locally-constructed empty resref as the default and is unconditionally stamped into the module's script table, no presence check consulted afterward |
| `Mod_OnPlrLvlUp` | CResRef | reads it | stamps `""` | ifo.md: every script hook reads with a locally-constructed empty resref as the default and is unconditionally stamped into the module's script table, no presence check consulted afterward |
| `Mod_OnEquipItem` | CResRef | reads it | stamps `""` | ifo.md: every script hook reads with a locally-constructed empty resref as the default and is unconditionally stamped into the module's script table, no presence check consulted afterward |
| `Mod_Expan_List` | List | reads it | **NOT EXAMINED** |  |
| `Mod_Expan_List.Expansion_Name` | CExoLocString | reads it | stamps `empty` | ifo.md: no list in this format drops a partially-specified entry; each missing field is independently defaulted to a literal, never carried over |
| `Mod_Expan_List.Expansion_ID` | INT | reads it | stamps `0` | ifo.md: no list in this format drops a partially-specified entry; each missing field is independently defaulted to a literal, never carried over |
| `Mod_CutSceneList` | List | reads it | the page does not say | ifo.md: no list in this format drops a partially-specified entry, and the page gives each entry field's literal without stating what an omitted list itself leaves behind |
| `Mod_CutSceneList.CutScene_Name` | CResRef | reads it | stamps `""` | ifo.md: no list in this format drops a partially-specified entry; each missing field is independently defaulted to a literal, never carried over |
| `Mod_CutSceneList.CutScene_ID` | DWORD | reads it | stamps `0` | ifo.md: no list in this format drops a partially-specified entry; each missing field is independently defaulted to a literal, never carried over |
| `Mod_Area_list` | List | reads it | the page does not say | ifo.md: no list in this format drops a partially-specified entry, and the page gives each entry field's literal without stating what an omitted list itself leaves behind |
| `Mod_Area_list.Area_Name` | CResRef | reads it | stamps `""` | ifo.md: the loader takes element 0 and reads Area_Name directly with an unconditional empty-ResRef default |
| `Mod_Area_list.ObjectId` | DWORD | reads it | stamps `2130706432` | ifo.md: the ObjectId inside Mod_Area_list defaults to 0x7F000000 when absent, the same engine-wide default used everywhere else ObjectId is read |
| `Mod_PlayerList` | List | reads it | not one constant | ifo.md: no list in this format drops a partially-specified entry, and an omitted list yields no roster rather than a value |
| `Mod_PlayerList.Mod_CommntyName` | CExoString | reads it | stamps `""` | ifo.md: no list in this format drops a partially-specified entry; each missing field is independently defaulted to a literal, never carried over |
| `Mod_PlayerList.Mod_FirstName` | CExoLocString | reads it | stamps `empty` | ifo.md: no list in this format drops a partially-specified entry; each missing field is independently defaulted to a literal, never carried over |
| `Mod_PlayerList.Mod_LastName` | CExoLocString | reads it | stamps `empty` | ifo.md: no list in this format drops a partially-specified entry; each missing field is independently defaulted to a literal, never carried over |
| `Mod_PlayerList.Mod_IsPrimaryPlr` | BYTE | reads it | stamps `0` | ifo.md: no list in this format drops a partially-specified entry; each missing field is independently defaulted to a literal, never carried over |
| `Mod_Tokens` | List | reads it | not one constant | ifo.md: no list in this format drops a partially-specified entry, and an omitted list installs no custom tokens rather than resolving a value |
| `Mod_Tokens.Mod_TokensNumber` | DWORD | reads it | stamps `0` | ifo.md: no list in this format drops a partially-specified entry; each missing field is independently defaulted to a literal, never carried over |
| `Mod_Tokens.Mod_TokensValue` | CExoString | reads it | stamps `""` | ifo.md: no list in this format drops a partially-specified entry; each missing field is independently defaulted to a literal, never carried over |
| `SWVarTable` | Struct | reads it | not one constant | ifo.md: a distinct nested struct holding two capped lists, BitArray at three entries and ByteArray at eight, so its absence is structural |
| `VarTable` | List | reads it | not one constant | ifo.md: read inside the is_save_game block, and an omitted table simply supplies no variables rather than resolving a value |
