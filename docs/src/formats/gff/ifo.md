# IFO Format (Module Info Blueprint)

**Description**: The Module Info (`.ifo`) is the absolute root metadata file for any environment. It dictates global module behavior, handling everything from the starting spawn location, to the local calendar and time-of-day progression, to script execution for global module events.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.ifo` |
| **Magic Signature** | `IFO ` / `V3.2` |
| **Type** | Module Blueprint |
| **Rust Reference** | [View `rakata_generics::Ifo` in Rustdocs](/rakata/api/rakata_generics/ifo/) |

### Data Model Structure

Rakata maps a Module Info into the `rakata_generics::Ifo` struct. The struct's Rustdocs document every field's binary schema and GFF mapping; the table below is the high-level anatomy.

| Category | Covers | Representative fields |
|---|---|---|
| **Module Identity** | The module's tag, localized name, and description | `Mod_Tag`, `Mod_Name`, `Mod_Description` |
| **Entry Point** | The spawn area, position, and facing used on module entry | `Mod_Entry_Area`, `Mod_Entry_X`, `Mod_Entry_Dir_X` |
| **Time & Calendar** | Day/night pacing and the module's starting clock | `Mod_MinPerHour`, `Mod_DawnHour`, `Mod_StartYear` |
| **Global Event Scripts** | The 15 module-wide event hooks | `Mod_OnModLoad`, `Mod_OnClientEntr`, `Mod_OnHeartbeat` |
| **Area & Cutscene Rosters** | The areas belonging to the module, plus cutscene and expansion metadata | `Mod_Area_list`, `Mod_CutSceneList` |
| **Save-Only State** | The runtime snapshot a save adds: party roster, tokens, id allocators, and the live clock | `Mod_PlayerList`, `Mod_Tokens`, `Mod_NextObjId0` |

`rakata-lint` validates these fields against the engine constraints documented below.


### Engine Audits & Decompilation

The following documents the engine's exact load sequence and field requirements for `.ifo` files mapped from `swkotor.exe`.

*(Documented from Ghidra decompilation of `swkotor.exe`. Load path: `CSWSModule::LoadModuleStart` (`0x004c9050`). Save-side writers referenced below: `SaveModuleFinish` (`0x004ca680`), `SavePlayers` (`0x004c7870`), `SaveLimboCreatures` (`0x004c5bb0`).)*

#### Module Identity & Structural Rosters

These fields are written on every module save regardless of save-vs-fresh state -- they aren't part of the save-only state covered further down.

| Field | Type | Engine Evaluation |
|---|---|---|
| `Mod_ID` | `VOID` (32 bytes) | Opaque module identity blob. Written unconditionally on every save, whether resuming or freshly starting a module. |
| `Mod_Creator_ID` | `INT` | Written unconditionally alongside `Mod_ID`. |
| `Mod_Version` | `DWORD` | Written unconditionally alongside `Mod_Creator_ID`. |
| `Mod_Expan_List` | List of Struct | Expansion pack metadata (`Expansion_Name`, `Expansion_ID` per entry). Always written, though the list may legitimately be empty. |
| `Mod_CutSceneList` | List of Struct | Cutscene name/id pairs (`CutScene_Name`, `CutScene_ID` per entry). Always written, though the list may legitimately be empty. |

#### Global State Configurations

| Field | Type | Engine Evaluation |
|---|---|---|
| `Mod_Entry_Area` | `ResRef` | The primary spawning area ResRef. |
| `Mod_Entry_X` / `Mod_Entry_Y` / `Mod_Entry_Z` | `FLOAT` | Exact spawning XYZ coordinates. |
| `Mod_Entry_Dir_X` / `Mod_Entry_Dir_Y` | `FLOAT` | **Entry Direction Fallback:** If `Mod_Entry_Dir_Y` is absent from the GFF, the engine forces a fallback facing of `(X=1.0, Y=0.0)`. |
| `Mod_XPScale` | `BYTE` | Module XP scale, default `10`. The K1 engine reads this field and writes it back on save, but never consumes it: nothing in the XP award path multiplies by it. It is inert in `swkotor.exe`. |
| `Mod_StartMovie` | `ResRef` | Read on module load with a constant empty-`ResRef` default. No corresponding write was found anywhere in the module-save code path audited, so it appears to be load-only in this engine build. This wasn't a binary-wide exhaustive check, so treat it as a lead rather than a settled fact. |

#### Time & Cycle Management

| Field | Type | Description |
|---|---|---|
| `Mod_DawnHour` | `BYTE` | Dawn hour integer marker. |
| `Mod_DuskHour` | `BYTE` | Dusk hour integer marker. |
| `Mod_MinPerHour` | `BYTE` | Configuration for exactly how many real-time active gameplay minutes constitute a module hour limit. |

> [!NOTE]
> **Day/Night Cycle Computations**
> The engine continuously computes localized day/night phases explicitly against `Mod_DawnHour`, `Mod_DuskHour`, and the `current_hour`. This dynamically updates an internal state flag denoting: `1`=Day, `2`=Night, `3`=Dawn, `4`=Dusk.

#### Global Event Scripts

Each event is a single `ResRef` field naming a compiled script (`.ncs`) the engine fires when that event occurs. K1 defines **15** module events:

| Field | Fires when |
|---|---|
| `Mod_OnModLoad` | the module is loaded |
| `Mod_OnModStart` | the module starts (first client entry) |
| `Mod_OnClientEntr` | a player enters the module |
| `Mod_OnClientLeav` | a player leaves the module |
| `Mod_OnHeartbeat` | the module heartbeat ticks |
| `Mod_OnUsrDefined` | a user-defined event is signalled |
| `Mod_OnAcquirItem` | an item is acquired |
| `Mod_OnUnAqreItem` | an item is unacquired (dropped or removed) |
| `Mod_OnActvtItem` | an item is activated |
| `Mod_OnEquipItem` | an item is equipped |
| `Mod_OnPlrDeath` | a player dies |
| `Mod_OnPlrDying` | a player drops to dying |
| `Mod_OnPlrLvlUp` | a player levels up |
| `Mod_OnPlrRest` | a player rests |
| `Mod_OnSpawnBtnDn` | a respawn is requested (a multiplayer-era Aurora event) |

- **Asymmetric I/O (equipping).** `Mod_OnEquipItem` is read during module startup (`LoadModuleStart`), but `SaveModuleIFOStart` never writes it back out, so a save-game round-trip silently drops it. In the binary its label sits apart from the other fourteen (which are stored contiguously), matching the one-off handling.

> [!NOTE]
> **NWM = NeverWinter Module.** `Mod_IsNWMFile` marks a module as a `.nwm`-type module, a format the Odyssey engine inherited from BioWare's Aurora engine (the one behind Neverwinter Nights). When the flag is set, the engine pairs it with `Mod_NWMResName` and skips re-saving the area `ARE ` static into the module's save ERF. The skip is narrow: `SaveModuleFinish` gates the `ARE ` static write behind `is_nwm_file == 0`, while the `GIT` is written unconditionally in `SaveModuleInProgress`. So an NWM save still gets its dynamic `GIT`, just not a re-copied static `ARE `.

#### Safe-State Injection (Save Games Only)
Certain blocks of data inside the `.ifo` are deliberately evaluated *only* when the engine is mounting a module directly from a loaded `.sav` archive block.

| Engine Target | Description |
|---|---|
| **Player / Mod Variables** | Structures like `Mod_PlayerList`, `Mod_Tokens`, `VarTable`, and the `EventQueue` are strictly bypassed unless natively evaluated under `is_save_game` conditions. |
| **Player List Structure** | `Mod_PlayerList` (written by `SavePlayers`) holds one struct per party member: `Mod_CommntyName`, `Mod_IsPrimaryPlr` (BYTE), `Mod_FirstName` / `Mod_LastName` (localized), `ObjectId`, plus the member's full creature serialization (`SaveCreature`). Members not present in the active area are carried forward from the previous module's `Mod_PlayerList` rather than re-derived, so the roster persists across module transitions. |
| **Area Overrides** | The `Mod_Area_list` technically supports arrays (for NWN legacy), but KOTOR strictly enforces a single active area boundary. The secondary `ObjectId` within this specific array is only ever read natively inside a save state flow. |
| **Legacy Hak De-sync** | "Hak Packs" are custom override archives natively used in *Neverwinter Nights* (the engine's predecessor). While KOTOR's save routine (`SaveModuleIFOStart`) blindly writes a `Mod_Hak` string into save-games as leftover legacy behavior, the actual load cycle (`LoadModuleStart`) completely ignores it. Modders cannot use this field to hook custom archives. |
| **Runtime ID Counters** | A save persists the engine's id allocators so a resumed session keeps handing out fresh ids without collision: `Mod_NextCharId0` / `Mod_NextCharId1`, `Mod_NextObjId0` / `Mod_NextObjId1`, and `Mod_Effect_NxtId`. These are meaningless in a static module and are written only by `SaveModuleIFOStart`. |
| **Live Clock Snapshot** | Beyond the authored `Mod_StartYear` / `Month` / `Day` / `Hour`, a save records the exact live time of day (`Mod_StartMinute`, `Mod_StartSecond`, `Mod_StartMiliSec`), the paused world clock (`Mod_PauseDay`, `Mod_PauseTime`), and `Mod_Transition`, so the world time resumes where it left off rather than at the module's start time. |
| **Start Time Naming Asymmetry** | `Mod_StartMonth`, `Mod_StartDay`, and `Mod_StartHour` have a reader/writer naming mismatch: the save writer sources these values from wherever gameplay time currently stands (the module's "current" month/day/hour), while the loader treats them as "start" values on the next load. Not a bug, just an asymmetric naming convention worth knowing if you're implementing a compatible writer. |
| **Custom TLK Tokens** | `Mod_Tokens` holds runtime overrides for custom TLK string tokens. Only entries with a token index greater than 9 are ever written back out -- indices 0-9 are reserved/built-in and never re-emitted. Each entry carries `Mod_TokensNumber` (the token index) and `Mod_TokensValue` (the replacement string). |
| **Limbo Creatures** | Creatures held in limbo (party members not in the active area) are serialized by a separate pass (`SaveLimboCreatures`) into the module `IFO` itself, each as an `ObjectId` plus a full `SaveCreature` blob. This list reuses the label `Creature List`, the same label the `GIT` uses for area creatures, so the two share a name but live in different containers (the `IFO` top level versus the area `GIT`). |


---

### Implemented Linter Rules (Rakata-Lint)

#### Phase 1 (intra-resource, no context)

Implemented under `rakata_lint::rules::ifo`.

1. **IFO-001 (Direction Fallback):** Warns when `Mod_Entry_Dir_X` and `Mod_Entry_Dir_Y` are both `0.0`. The engine substitutes a hard fallback heading of `(1.0, 0.0)` only when `Mod_Entry_Dir_Y` is *absent* from the GFF; a value that is present but `(0.0, 0.0)` is left as a degenerate heading with no facing.
2. **IFO-002 (XP Dead-Scaling):** Warns when `Mod_XPScale == 0`. Caveat: a Ghidra trace of K1 shows the engine parses `Mod_XPScale` but never applies it to awarded XP (the field is inert in `swkotor.exe`), so a zero has no in-engine effect in K1. The rule only matters if the value is meaningful to another tool.
3. **IFO-003 (Eternal Day/Night Bounds):** Warns when `Mod_DawnHour == Mod_DuskHour`. When the two are equal the engine skips the entire dawn/dusk/night computation and locks the phase to `1` (Day), so the module is stuck in perpetual daylight.
4. **IFO-004 (Void Area Initialization):** Errors when `Mod_Area_list` is empty; directly faults the load cycle.
5. **IFO-005 (Dangling NWM Structure):** Warns when `Mod_IsNWMFile=true` without `Mod_NWMResName`; evaluates to an unstable execution state.

#### Phase 2 (resource existence, requires `LintContext`)

Implemented under `rakata_lint::rules::ifo_range`.

6. **IFO-006 (Resref Existence):** Warns when `Mod_Entry_Area` (.are), any `Mod_Area_list[i].Area_Name` (.are), or any of the 15 `Mod_On*` script hooks (.ncs) does not resolve in the configured resource sources.

#### Pending

- **Mod_StartMovie (.bik):** No `ResourceTypeCode` variant for the Bink movie format yet.
- **Mod_CutSceneList[i].CutScene_Name:** Engine resolution is .dlg or .bik depending on context (audit deferred).

