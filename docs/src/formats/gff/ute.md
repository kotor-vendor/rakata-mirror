# UTE Format (Encounter Blueprint)

**Description**: The Encounter (`.ute`) blueprint defines interactive spawn points and boundary triggers across a level map. Instead of acting merely as a spatial zone, encounters handle complex difficulty scaling, bubble-sort creature limits, and explicit coordinate vertices to dynamically deploy combatants when a player crosses their geometry bounds.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.ute` |
| **Magic Signature** | `UTE ` / `V3.2` |
| **Type** | Encounter Blueprint |
| **Rust Reference** | [View `rakata_generics::Ute` in Rustdocs](/rakata/api/rakata_generics/ute/) |

### Field Schema

The format's field families, as an orientation before the full list.

| Category | Covers | Representative fields |
|---|---|---|
| **Spawn Population** | The creature blueprints the encounter can spawn | `CreatureList` |
| **Difficulty & Limits** | How many creatures spawn at once and how hard they are relative to the player | `MaxCreatures`, `DifficultyIndex` |
| **Trigger Boundaries** | The coordinates that trace the tripwire that fires the spawn | `Geometry` |
| **Behavioral Hooks** | The scripts that run when a player enters or exits the trigger, or when the spawn pool runs dry | `OnEntered`, `OnExhausted` |

Every label the schema declares, what the engine does with it, and what it holds when a file omits it. Generated from the schema rather than written by hand, which is what makes it worth reading closely.

**Two columns can say NOT EXAMINED, and they mean different things.** In **Engine** it means nobody has established whether the engine reads the field, which is not the same as establishing that it does not. In **When absent** it means nobody has established what the engine holds when the field is missing. Both are gaps stated as gaps rather than rows quietly not appearing.

The **Source** column numbers the finding each answer rests on, with the numbers listed under the table. A number repeated down many rows means one passage is carrying all of them, which is worth knowing before trusting any single row.

{{#include ../../../generated/ute-fields.md}}

### Engine Audits & Decompilation

The following information documents the engine's exact load sequence and field requirements for `.ute` files mapped from `swkotor.exe`. 

*Read from the primary dispatcher `CSWSEncounter::LoadEncounter` at `0x00593830` in `swkotor.exe`. **Provenance: derived, not attested.** The rows below have not been separately re-derived, so they sit on the [reverse-engineering queue](../index.md#provenance).*

#### Structural Load Phasing

The engine processes an Encounter structurally across several chunked subroutines, each responsible for unique spatial and logic bindings. 

| Function | Size | Behavior |
|---|---|---|
| `ReadEncounterFromGff` (`0x00592430`) | 3445 B | The initial pass that sets up the encounter's identity, difficulty limits, and the spawn list. It also reads the runtime spawn-tracking fields, `AreaList`, and `SpawnList` inline -- see "Runtime Fields Are Read on the Blueprint Path Too" below. |
| `ReadEncounterScriptsFromGff` | 567 B | Attaches scripts that trigger when players enter, exit, or exhaust the spawn pool. |
| `LoadEncounterSpawnPoints` (`0x00590410`) | 364 B | Reads the coordinates so the engine knows exactly where to spawn the creatures. Called from inside `ReadEncounterFromGff` itself, gated only on whether the source struct has a non-empty `SpawnPointList`. |
| `LoadEncounterGeometry` | 651 B | Reads the coordinates that trace the trigger's boundaries on the floor. |

`ReadEncounterFromGff` and `ReadEncounterScriptsFromGff` are shared verbatim between two callers: the save-game path reads them straight off the area's GIT struct, while the blueprint/template path reads the same fields off the `.ute` file's own top-level struct. There is no `UseTemplates` branch inside the field readers themselves; the fork only decides which file supplies the struct.

#### Runtime Fields Are Read on the Blueprint Path Too

`NumberSpawned`, `HeartbeatDay`, `HeartbeatTime`, `LastSpawnDay`, `LastSpawnTime`, `LastEntered`, `LastLeft`, `Started`, `Exhausted`, `CurrentSpawns`, `CustomScriptId`, `AreaListMaxSize`, `SpawnPoolActive`, `AreaPoints`, plus the `SpawnPointList`, `AreaList`, and `SpawnList` lists, all read as one contiguous, unconditional block inside `ReadEncounterFromGff`. None of them sit behind a source-type check; the function reads whatever the struct it was handed contains, blueprint or GIT instance alike.

The actual blueprint-versus-instance fork lives two calls up, in `CSWSArea::LoadEncounters` (`0x00505060`): with no template, it calls `CSWSEncounter::LoadEncounter` (`0x00593830`) directly on the GIT instance struct; with a template, it opens the `.ute` named by the instance's `TemplateResRef` and calls `CSWSEncounter::LoadFromTemplate` (`0x00593a90`), which runs `ReadEncounterFromGff` against the blueprint's own struct. Afterward, `LoadEncounters` re-reads position, `Geometry`, and `SpawnPointList` a second time from the GIT instance as overrides -- but the runtime-tracking scalars, `AreaList`, and `SpawnList` are **not** among the re-read fields, so whatever a template supplies for those would stand as read, with no instance-level override mechanism at all.

Practically: the corpus-observed absence of these fields from every vanilla `.ute` is an authoring-tool habit, not an engine restriction. A hand-authored `.ute` carrying them would have every one read and applied on the ordinary template-load path. One authoring hazard worth flagging: `AreaList`'s read allocates its buffer using `AreaListMaxSize`, itself one of the fields read from the same struct just above it -- a file that supplies `AreaList` entries without a large enough `AreaListMaxSize` would size the destination buffer too small, with nothing in the loader stopping the read.

#### Absent-Field Defaults

Every scalar field `ReadEncounterFromGff`/`ReadEncounterScriptsFromGff` reads shares one idiom: the read call's own "default if absent" argument is the field's already-constructed value on the object, and the result is stored back with no visible branch on presence. Functionally this is a carry-over, not a fresh literal stamp, even though the assignment itself always executes -- an absent field always resolves to whatever a freshly constructed `CSWSEncounter` already held for that member:

| Field | Constructed default carried over on absence |
|---|---|
| `LocalizedName` | Empty localized string |
| `Active` | `true` -- the one boolean on this struct that constructs to nonzero; `Reset`/`PlayerOnly`/`Started`/`Exhausted` all construct to `false` |
| `Reset` | `false` |
| `ResetTime` | `60` |
| `Respawns` | `0` |
| `SpawnOption` | `0` |
| `MaxCreatures` | `8` |
| `RecCreatures` | `2` |
| `NumberSpawned` | `0` |
| `HeartbeatDay` | `0` |
| `HeartbeatTime` | `0` |
| `LastSpawnDay` | `0` |
| `LastSpawnTime` | `0` |
| `CurrentSpawns` | `0` |
| `AreaListMaxSize` | `16` |
| `SpawnPoolActive` | `0.0` -- a float, confirmed against both the struct layout and the `ReadFieldFLOAT` call, not the integer its neighbors might suggest |
| `LastEntered` | `0x7F000000` (`OBJECT_INVALID`) |
| `LastLeft` | `0x7F000000` (`OBJECT_INVALID`) |
| `PlayerOnly` | `false` |
| `Faction` | `1` |
| `OnEntered`, `OnExit`, `OnHeartbeat`, `OnExhausted`, `OnUserDefined` | Empty resref/script, all five read in that order with the identical mechanism |

Despite sitting next to `HeartbeatDay`/`LastSpawnDay` in both the struct and the field list, `LastEntered` and `LastLeft` are not calendar-style integers -- they're genuine object-reference fields, confirmed directly against the constructor's own literal writes (`0x7F000000`, not `0`) and against the read call, which pulls them through the same `ReadFieldDWORD` path used for every plain-DWORD field on this struct (GFF has no distinct "object reference" field type; the sentinel value is what marks these as references, not the mechanics of the read). All twelve of the fields traced in this pass are absent from every one of the 133 vanilla `.ute` files in a full install, so these constructed defaults are what every encounter in the shipped game actually runs on.

`XPosition`/`YPosition`/`ZPosition` follow the same self-default read, but with an extra step: the constructor sets the encounter's position to the origin via `SetPosition`, each coordinate is individually read against its own current value, and the assembled vector is then unconditionally passed through `SetPosition` again. So an absent position doesn't just leave the origin untouched in isolation -- it's carried over and then re-stamped, landing on the same origin either way. (This is the read `LoadEncounters`' own instance-level position override, mentioned above, layers on top of.)

#### `CustomScriptId` and `AreaPoints` Default to Uninitialized Memory, Not a Constructed Value

Every other field on this page carries over a genuine, reproducible constructor default when absent. `CustomScriptId` and `AreaPoints` break that pattern: `CSWSEncounter`'s constructor never assigns either member at all, confirmed both in the decompiled constructor and by walking the raw disassembly for a write to either field's struct offset -- neither appears, while every neighboring offset does. The object itself is allocated with a bare, unzeroed allocation and no memset step runs anywhere in construction, so an absent `CustomScriptId` or `AreaPoints` doesn't carry over a stable value the way `LastEntered` or `HeartbeatDay` do -- it carries over whatever garbage happened to already be sitting in that heap memory at allocation time. This is the same "uninitialized memory, not zero" hazard already documented for [six of UTI's `PropertiesList` scalars](uti.md#propertieslist-scalars-six-of-seven-default-to-uninitialized-memory-not-zero), and it applies here for the identical reason: nothing initializes the member before the read's own "default if absent" argument reads it back out.

**The two fields land on opposite sides of "does it matter."** `CustomScriptId` is genuinely consumed: NWScript's `GetUserDefinedEventNumber()` reads this exact member directly off an encounter object, and while `CSWSEncounter::EventHandler` refreshes it with a real value immediately before running the encounter's `OnUserDefined` script (so the value is always correct inside that handler), nothing stops a script from calling `GetUserDefinedEventNumber()` on an encounter *outside* an `OnUserDefined` handler before any such event has fired since the object was constructed or loaded -- a call the engine doesn't prevent. In that case the script reads whatever raw value sits there, GFF-loaded or heap garbage, and that value can flow into arbitrary script comparisons, switches, or indexing. This is a live correctness hazard, not just a documentation nuance. `AreaPoints`, by contrast, is scratch space: `CSWSEncounter::TallyEnemyRadiusPoints` and `CalculateSpawnPool`, both part of the spawn-pool difficulty math, always overwrite it fully before reading it back on every path traced -- a genuine accumulator, not a value meaningfully carried across the load, so garbage-on-absence is inert in practice for this one. One caveat left open rather than papered over: whether `CalculateSpawnPool` can ever run before the encounter has an assigned area (the condition `TallyEnemyRadiusPoints`' own zeroing write is gated on) couldn't be settled from static analysis alone -- if that path exists, `AreaPoints` would read as garbage there too, but it wasn't demonstrated.

#### Core Structural Findings

The engine rigorously evaluates geometric and spatial boundaries. Improper definitions break the spawn mapping algorithm. 

> [!WARNING]
> **Understanding Fatal Log Drops**
> While minor coordinate math errors usually just cause creatures to spawn inside walls, failing strict geometry constraints causes KOTOR to abruptly abort parsing the Encounter. Specifically, if a `.ute` file declares it has geometry boundaries but fails to provide the actual coordinate vertices, the engine dumps a fatal error to its trace log and refuses to spawn the encounter at all.

| Engine Rule | Runtime Behavior |
|---|---|
| **Tag Overrides** | The engine forcefully converts any `Tag` to all-lowercase via `CSWSObject::SetTag`. Any static casing is lost immediately upon load. |
| **Geometry Integrity** | If `Geometry` is explicitly defined but has **0 vertices**, the engine logs a *"has geometry, but no vertices"* error and aborts loading the encounter entirely. |
| **Geometry Synthesis** | If the `Geometry` list is completely omitted from the blueprint, the engine falls back and safely synthesizes a default 4-vertex spatial box. In practice this branch is dead code: it only fires under a spawn-position-override mode that the encounter loader's sole caller never enables, so no real load path can reach it. Every encounter that actually spawns needs genuine, non-empty geometry. |
| **Difficulty Resolution** | The engine prioritizes using `DifficultyIndex` to look up the difficulty in `encdifficulty.2da`. The static `Difficulty` field is read back only if the 2DA table itself fails to load altogether, a rare installation-level failure rather than a per-encounter fallback; a valid table always wins. |
| **Bubble Sorting** | Upon loading the `CreatureList`, the engine runs a Bubble Sort algorithm to firmly re-order the encounter's spawn pool by ascending CR (Challenge Rating), completely overriding any custom static display order. |
| **Area Instantiation** | `AreaList` buffer allocation size is strictly dictated by `AreaListMaxSize`. If the real list exceeds this size, the buffer will silently overrun. |
| **Structural List Omission** | `CreatureList`, `SpawnPointList`, `AreaList`, and `SpawnList` (a pending/scheduled spawn pool distinct from `CreatureList`) are each only reloaded if present and non-empty. Omitting any of them leaves that list exactly as it already was, empty on a freshly built encounter, rather than raising an error. |
| **Spawn Point Orientation** | Each `SpawnPointList` entry stores its facing as a single raw heading float, not a direction vector. The value is stored and reloaded unmodified with no normalization step, unlike vector-based orientation elsewhere in the engine's placement schema. |

#### Legacy & Ignored Data

These are fields the engine does not read. What a *writer* should do with each is a separate question with four possible answers, and "ignored" is not automatically "omittable": see [the engine ignores this is not you may leave it out](../index.md#the-engine-ignores-this-is-not-you-may-leave-it-out).

| Finding Type | Explanation |
|---|---|
| **Passive Legacy Artifacts** | Unused fields left over from older tools or Odyssey branches (e.g., `TemplateResRef`, `Comment`, `PaletteID`) are completely dark. The engine inherently ignores them. |
| **Toolset-Only `Appearance`** | Nearly every `.ute` file carries an `Appearance` INT, but `ReadEncounterFromGff` -- the one function that parses every encounter field, blueprint or GIT instance alike -- never queries a field by that name, and no other function in the binary does either. It's the level editor's own icon/model pick for the encounter's spawn marker in the 3D view, invisible to `swkotor.exe`. Compare [`GIT`'s `Appearance`](git.md#appearance-is-a-real-instance-override-on-doors-and-placeables), which is the same label but a genuinely engine-read field on a different object type. |
| **Superseded Legacy Fields** | The static `Difficulty` field is a completely inactive legacy metric as long as `DifficultyIndex` maps to a valid row inside `encdifficulty.2da`. |


---

### Implemented Linter Rules (Rakata-Lint)

#### Phase 1 (intra-resource, no context)

Implemented under `rakata_lint::rules::ute`.

1. **UTE-001 (Dead Difficulty Traces):** Warns when `Difficulty > 0` while `DifficultyIndex >= 0`; the engine ignores the static `Difficulty` in favor of the 2DA lookup.
2. **UTE-002 (Deficient Spawn Loops):** Warns when an encounter is marked `Active=true` but `CreatureList` is empty.
3. **UTE-003 (Dead Field Evaluation):** Informs when `TemplateResRef`, `Comment`, or `PaletteID` are populated; never read by the K1 engine.
4. **UTE-004 (Geometry Integrity Risk):** Warns when `Geometry` has 0 vertices; an explicitly defined empty geometry array crashes the engine on load.

#### Phase 2 (resource existence, requires `LintContext`)

Implemented under `rakata_lint::rules::ute_range`.

5. **UTE-005 (Resref Existence):** Warns when any of `OnEntered`, `OnExit`, `OnHeartbeat`, `OnExhausted`, or `OnUserDefined` (.ncs) does not resolve, or when any `CreatureList[i].ResRef` (.utc) does not resolve in the configured resource sources.

---

