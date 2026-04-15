# IFO — Module Info (`module.ifo`)

**Binary**: `k1_win_gog_swkotor.exe` (GOG Windows)

#### Decompiled Functions

| Function | Address | Size | Notes |
|---|---|---|---|
| `CSWSModule::LoadModuleStart` | 0x4c9050 | 5666 B | Main IFO loader (696 decompiled lines) |
| `CSWSModule::SaveModuleIFOStart` | 0x4c7050 | 2066 B | IFO saver (cross-reference) |
| `CSWSModule::LoadModuleInProgress` | 0x4c5720 | 347 B | Area creation, no GFF reads |
| `CSWSModule::LoadModuleFinish` | 0x4c5880 | 245 B | Event dispatch, no GFF reads |

#### Root Fields (always read)

| Field | GFF Type | Default | Notes |
|---|---|---|---|
| `Mod_IsSaveGame` | BYTE | current value | Self-defaulting |
| `Mod_IsNWMFile` | BYTE | current value | Self-defaulting |
| `Mod_NWMResName` | String | current value | Only read when IsNWMFile == 1 |
| `Mod_ID` | VOID(32) | null | 32-byte module ID blob |
| `Mod_Creator_ID` | INT | 0 | Stored at id_+0x20 |
| `Mod_Version` | DWORD | 0 | Stored at id_+0x24 |
| `Mod_Name` | LocString | empty | Module display name |
| `Mod_Description` | LocString | empty | Module description |
| `Mod_StartMovie` | ResRef | "" | Played on module load |
| `Mod_Tag` | String | "" | Module tag |
| `Mod_Entry_Area` | ResRef | "" | Starting area resref |
| `Mod_Entry_X` | FLOAT | 0.0 | Entry position X |
| `Mod_Entry_Y` | FLOAT | 0.0 | Entry position Y |
| `Mod_Entry_Z` | FLOAT | 0.0 | Entry position Z |
| `Mod_Entry_Dir_X` | FLOAT | 0.0 | Entry direction X |
| `Mod_Entry_Dir_Y` | FLOAT | 0.0 | Entry direction Y |
| `Mod_MinPerHour` | BYTE | 0 | Minutes per game hour |
| `Mod_DawnHour` | BYTE | 0 | Dawn hour |
| `Mod_DuskHour` | BYTE | 0 | Dusk hour |
| `Mod_XPScale` | BYTE | 10 | XP scaling factor |

#### Save-Game-Only Root Fields (isLoadGame != 0)

| Field | GFF Type | Default | Notes |
|---|---|---|---|
| `Mod_StartYear` | DWORD | 1340 (0x53C) | Game calendar year |
| `Mod_StartMonth` | BYTE | 6 | Calendar month |
| `Mod_StartDay` | BYTE | 1 | Calendar day |
| `Mod_StartHour` | BYTE | 23 | Calendar hour |
| `Mod_Transition` | DWORD | 0 | Transition state |
| `Mod_StartMinute` | WORD | 0 | Calendar minute |
| `Mod_StartSecond` | WORD | 0 | Calendar second |
| `Mod_StartMiliSec` | WORD | 0 | Calendar millisecond |
| `Mod_PauseTime` | DWORD | 0 | Paused time-of-day (ms) |
| `Mod_PauseDay` | DWORD | 0 | Paused calendar day |
| `Mod_Effect_NxtId` | DWORD64 | 0 | Next effect ID counter |
| `Mod_NextCharId0` | DWORD | 0 | Next character ID (low) |
| `Mod_NextCharId1` | DWORD | 0 | Next character ID (high) |
| `Mod_NextObjId0` | DWORD | 0 | Next object ID (low) |
| `Mod_NextObjId1` | DWORD | 0 | Next object ID (high) |

#### Scripts (always read, all ResRef, default "")

`Mod_OnHeartbeat` (scripts[0]), `Mod_OnUsrDefined` (scripts[1]),
`Mod_OnModLoad` (scripts[2]), `Mod_OnModStart` (scripts[3]),
`Mod_OnClientEntr` (scripts[4]), `Mod_OnClientLeav` (scripts[5]),
`Mod_OnActvtItem` (scripts[6]), `Mod_OnAcquirItem` (scripts[7]),
`Mod_OnUnAqreItem` (scripts[8]), `Mod_OnPlrDeath` (scripts[9]),
`Mod_OnPlrDying` (scripts[10]), `Mod_OnSpawnBtnDn` (scripts[11]),
`Mod_OnPlrRest` (scripts[12]), `Mod_OnPlrLvlUp` (scripts[13]),
`Mod_OnEquipItem` (scripts[14])

Note: `Mod_OnEquipItem` is read in LoadModuleStart but NOT written by SaveModuleIFOStart.

#### Lists

| List Label | Struct Type | Fields |
|---|---|---|
| `Mod_Expan_List` | 0 | Expansion_Name (LocString), Expansion_ID (INT) |
| `Mod_CutSceneList` | 1 | CutScene_Name (ResRef), CutScene_ID (DWORD) |
| `Mod_Area_list` | 6 | Area_Name (ResRef), ObjectId (DWORD, save-only) |
| `Mod_PlayerList` | save-only | Mod_CommntyName (String), Mod_FirstName (LocString), Mod_LastName (LocString), Mod_IsPrimaryPlr (BYTE) |
| `Mod_Tokens` | 7 | Mod_TokensNumber (DWORD), Mod_TokensValue (String) |

#### Behavioral Findings

- **Entry direction fallback**: If `Mod_Entry_Dir_Y` field not found (local_bc==0), engine forces Dir_X=1.0 and Dir_Y=0.0 (facing east).
- **Day/night state**: Computed from dawn_hour, dusk_hour, current_hour. Determines field67_0x1bc (1=day, 2=night, 3=dawn, 4=dusk).
- **Mod_Hak**: Written by Save but NOT read by Load. Save-only field.
- **Mod_OnEquipItem**: Read by Load (scripts[14]) but NOT written by Save. Load-only field.
- **Mod_NWMResName**: Conditionally read only when Mod_IsNWMFile == 1.
- **Mod_Area_list**: Only first element is used (single area per module in K1). ObjectId only read for save games.
- **Mod_PlayerList, Mod_Tokens, VarTable, EventQueue**: Only read for save games (inside is_save_game block).
- **REPUTE.fac**: Loaded separately from FAC file, not from IFO GFF. Not part of IFO schema.

#### Linter Rules

1. `Mod_Entry_Dir_X`/`Mod_Entry_Dir_Y` both 0.0 -> engine fallback to (1.0, 0.0), suspicious (info)
2. `Mod_XPScale` default is 10; value of 0 would disable XP (warn)
3. `Mod_DawnHour` == `Mod_DuskHour` -> always daytime (info)
4. `Mod_Area_list` empty -> no area to load (error)
5. `Mod_IsNWMFile` == 1 but `Mod_NWMResName` missing -> conditional field expected (warn)

