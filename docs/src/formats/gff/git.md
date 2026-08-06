# GIT Format (Game Instance Template)

**Description**: The Game Instance Template (`.git`) orchestrates the exact placement of every single entity within an environment. If the `.are` file is the underlying "stage", the `.git` file acts as the blueprint for its "actors"--defining exactly where creatures initially spawn, where placeables sit, the physical rotation of doors, and the bounds of any active sound emitters.

> This page documents GIT's dual role -- the same schema serving a static module's sparse, template-referencing placements and a savegame's full inline snapshots -- and each dispatcher's absent-field defaults. Evidence is drawn from Ghidra decompilation of `swkotor.exe` (K1 GOG build), cross-checked against a full K1 install's vanilla `.git` corpus and a corpus of real save games. The tables below are lookup surfaces, meant to be searched rather than read start to end.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.git` |
| **Magic Signature** | `GIT ` / `V3.2` |
| **Type** | Instance Blueprint |
| **Rust Reference** | [View `rakata_generics::Git` in Rustdocs](/rakata/api/rakata_generics/git/) |

### Field Schema

The format's field families, as an orientation before the full list.

| Category | Covers | Representative fields |
|---|---|---|
| **Root Behavior** | Template-versus-inline loading mode and the live weather state | `UseTemplates`, `CurrentWeather`, `WeatherStarted` |
| **Object Instance Lists** | One list per entity class, placing creatures, doors, placeables, triggers, sounds, encounters, waypoints, stores, items, cameras, and area effects | `Creature List`, `Door List`, `TriggerList`, `SoundList` |
| **Per-Instance Placement** | Each element's template reference, position, and orientation (field naming varies by entity class; see below) | `TemplateResRef`, `XPosition`, `Bearing`, `ObjectId` |
| **Saved Snapshots** | The full inline object each list holds instead when `UseTemplates = 0`, as a savegame GIT stores it | `SavedCreature`, `SavedDoor`, `SavedPlaceable`, `SavedTrigger` |
| **Area Singletons** | The stealth and ambient-audio state struct, plus the save-only minimap exploration blob | `AreaProperties`, `AreaMap` |

Every label the schema declares, what the engine does with it, and what it holds when a file omits it. Generated from the schema rather than written by hand, which is what makes it worth reading closely.

**Two columns can say NOT EXAMINED, and they mean different things.** In **Engine** it means nobody has established whether the engine reads the field, which is not the same as establishing that it does not. In **When absent** it means nobody has established what the engine holds when the field is missing. Both are gaps stated as gaps rather than rows quietly not appearing.

The **Source** column numbers the finding each answer rests on, with the numbers listed under the table. A number repeated down many rows means one passage is carrying all of them, which is worth knowing before trusting any single row.

{{#include ../../../generated/git-fields.md}}

### Engine Audits & Decompilation

The following documents the engine's exact load sequence and field requirements for `.git` files mapped from `swkotor.exe`.

*Read from `CSWSArea::LoadGIT` at `0x0050dd80` in `swkotor.exe`. **Provenance: derived, not attested.** The rows below have not been separately re-derived, so they sit on the [reverse-engineering queue](../index.md#provenance).*

The `LoadGIT` subroutine is a massive dispatcher. It evaluates 3 immediate root scalars before handing off evaluation to 13 distinct object-list loaders mapping entities. Crucially, the flag `UseTemplates` dominates this process by dictating whether these lists refer to external files or contain fully inline entity data.

#### Root Behavior Properties

| Field | Type | Engine Evaluation |
|---|---|---|
| `UseTemplates` | `BYTE` | Controls whether object arrays read `TemplateResRef` to construct entities, or fall back to inline evaluation. |
| `CurrentWeather` | `BYTE` | Standard `BYTE`. **Zeroed to `0xFF` on Interior Areas.** Absent-field default (before that interior override runs) is a fresh literal `0`, unconditional -- it overwrites whatever the object held, not a carry-over. |
| `WeatherStarted` | `BYTE` | Standard `BYTE`. **Zeroed to `0` on Interior Areas.** Same mechanism as `CurrentWeather`: absent-field default is a fresh literal `0`, unconditional, applied before the interior override. |

*(The engine validates weather fields against the `.are` properties immediately during load).*

Notably, `UseTemplates` itself has no save-writer path at all: `SaveGIT` never emits this field, confirmed by inspecting a real save file's `GIT` struct directly (no `UseTemplates` field present) -- present in all 117 static `.git` files from a retail install, absent from all 940 saved GIT structs across a corpus of real saves. Every save relies entirely on the loader's own hardcoded default of `0`.

> [!IMPORTANT]
> **This is the highest-stakes absent-field question on this page, and it's now traced directly rather than inferred.** `LoadGIT` passes a literal `0` as the default argument at the `UseTemplates` read call site itself -- not a value carried over from a constructed field, and not a local seeded earlier in the function. `CResGFF::ReadFieldBYTE` confirms the general contract this implies: on an absent, wrongly-typed, or otherwise unresolvable field, it returns the caller's default argument verbatim, unmodified. That resolved `0` is then widened and forwarded into each of the ten list loaders that take it (creatures, items, doors, triggers, encounters, waypoints, sounds, placeables, stores, area effects; properties, maps, and placeable cameras don't take it -- they're always inline). Every dispatch site checked branches on an `== 0` test selecting the inline/full-snapshot path, with the `else` -- any nonzero byte, not specifically `1` -- selecting the template path. So the natural inference (saved GITs carry inline data and load successfully, therefore an absent flag must resolve to the inline branch) is **confirmed**, and confirmed by mechanism: the literal is `0`, the inline branch's own test is `== 0`, and the two line up exactly, not merely well enough to work by coincidence. Worth flagging precisely because the dispatch is `== 0` rather than `!= 1`: any nonzero absent-default would also have landed on the template branch, so this isn't a case where the exact value was interchangeable with other choices -- it happens to be the one value that also matches the general "absent BYTE defaults to 0" convention this loader uses elsewhere in the same function (`CurrentWeather`, `WeatherStarted`).

> [!NOTE]
> **The same schema serves two roles, and `UseTemplates` is the discriminator.**
> A module's static `.git` sets `UseTemplates = 1`: each object element is a *sparse* placement that carries a `TemplateResRef`, and the engine loads the matching blueprint (`.utc`/`.utd`/`.utp`/`.utt`/...) and overlays the few instance fields the element holds. A **savegame** GIT (bundled inside `SAVEGAME.sav`) instead sets `UseTemplates = 0`: each element is a *full self-contained snapshot* read field by field, with no `TemplateResRef` and no blueprint load. A field missing from a `UseTemplates = 0` element resolves to the engine's hardcoded default, not to a blueprint. See the [Save Game Deep Dive](../../internals/save_deep_dive.md) for how savegames bundle and read these GITs.
>
> One object type is effectively savegame-only: area-of-effect objects (`AreaEffectList`) are runtime spell/ability effects with no template (note their absence from the GIT-006 `TemplateResRef` set below), so they appear in savegame GITs rather than static module layouts.

#### Saved-Form Absent-Field Fallbacks: The Complete Set

Across a corpus of 940 saved GIT structs from real save games, every reader fallback fires uniformly except for eight fields -- the only saved-form paths where a corpus scan actually caught the absent case in the wild. `UseTemplates` above is the highest-stakes of the eight. The rest are traced and settled on their own format pages, listed here so the full set is visible from one place:

- `WaypointList.MapNote` / `MapNoteEnabled` -- both fall under the same two-gate mechanism: an absent `MapNote` silently discards the whole `HasMapNote`/`MapNoteEnabled`/`MapNote` trio, leaving the waypoint at its constructed defaults. See [UTW's "Map Note Two-Gate Pattern"](utw.md#core-structural-findings).
- `Creature List.ClassList.KnownList0` -- an absent or empty list simply leaves that class with zero known powers, no abort; within a present list, a power that itself resolves to the `0xFFFF` [sentinel](../sentinels.md) is dropped entirely rather than stored as a zero power. See [UTC's per-class powers finding](utc.md#core-structural-findings).
- `Creature List.ClassList.SpellsPerDayList` -- an absent list is a soft no-op, and only the first entry of a present list is ever applied. Same section as `KnownList0` above.
- `Creature List.FeatList` -- an absent `Feat` on a present entry contributes nothing at all; a presence-chain abort scoped to that single list position, not a defaulted `0` feat. Same section as `KnownList0` above.
- `TriggerList.PortraitId` -- an unconditional literal `0xFFFF`, routing to the string-`Portrait` branch. See [UTT's `PortraitId` finding](utt.md#core-structural-findings).
- `Encounter List.SpawnPointList` -- only reloaded if present and non-empty; an absent list leaves the encounter's spawn points exactly as already built (empty, on a fresh encounter). See [UTE's "Structural List Omission"](ute.md#core-structural-findings).

`Placeable List.PortraitId` was the one true gap among the eight (UTP's page never stated the field's own absent default, unlike its UTC/UTT siblings) -- now traced and closed, see [UTP's `PortraitId` finding](utp.md#core-structural-findings): the identical `0xFFFF` literal, same branch, same conclusion as Trigger.

#### How Rakata Models the Two Forms

Each dispatching list is a `GitObjects<Static, Saved>`: `Static` for `UseTemplates = 1` placements, `Saved` for `UseTemplates = 0` snapshots. The flag is not kept as a separate field on `Git`, because the enum already records the choice and storing both would let them disagree.

| List | Static form | Saved form |
|---|---|---|
| `Creature List` | `GitCreature` | `SavedCreature` |
| `Door List` | `GitDoor` | `SavedDoor` |
| `Placeable List` | `GitPlaceable` | `SavedPlaceable` |
| `TriggerList` | `GitTrigger` | `SavedTrigger` |
| `StoreList` | `GitStore` | `SavedStore` |
| `SoundList` | `GitSound` | `SavedSound` |
| `List` (items) | `GitItem` | `SavedItem` |

Three lists sit outside that shape:

*   **`WaypointList`** is a plain `Vec<GitWaypoint>`, because `LoadWaypoints` ignores the flag entirely and there is only ever one form to read.
*   **`AreaEffectList`** is a plain `Vec<GitAreaEffect>`, because these objects have no blueprint at all, so the saved form is the only form.
*   **`Encounter List`** is still read as static placements whatever the flag says, which is wrong for a savegame GIT. It is the one list whose saved field set is not modelled: no save in the fixture corpus carries an encounter, and unlike area effects its saved layout is not written down here either, so there would be nothing to check a model against.

Saved snapshots are checked against the fixture save corpus rather than synthetic fixtures: every object of every modelled type is parsed, written back, and compared field by field against what the engine originally wrote. `AreaEffectList` is the exception, since no fixture save has one; its field set comes from the load and save behaviour documented below, and a test asserts the list is still empty so a corpus that grows one does not go unchecked.

#### Field Naming Inconsistencies

Due to legacy asset sprawl, the engine evaluates vectors explicitly according to vastly different naming conventions depending entirely on the entity class. This is hardcoded into `swkotor.exe`.

| Target Lists | Position Paradigm | Orientation Paradigm |
|---|---|---|
| **Creatures, Triggers, Items, Waypoints, Stores** | `XPosition`, `YPosition`, `ZPosition` | `XOrientation`, `YOrientation`, `ZOrientation` (vector) |
| **Doors, Placeables** | `X`, `Y`, `Z` | **`Bearing`** (single float angle) |
| **Area Effects** | `PositionX`, `PositionY`, `PositionZ` | `OrientationX`, `OrientationY`, `OrientationZ` (vector) |
| **Sounds, Encounters** | `XPosition`, `YPosition`, `ZPosition` | *(none at the object level)* |

`Bearing` does not mean the same thing for the two classes that use it: a door stores its scalar bearing verbatim, while a placeable derives `Bearing` from the yaw of its orientation at save time (lossy). Encounter spawn points (inside `SpawnPointList`) carry a single-float `Orientation` per point, distinct from both the `Bearing` scalar and the orientation vector. Sounds have no orientation at all; they use `Positional` / `RandomPosition` flags plus `RandomRangeX` / `RandomRangeY` instead.

> [!WARNING]
> **Orientation Normalization**
> The engine strictly evaluates 3D orientation logic. If a normalized orientation vector (like in `StoreList` or `AreaEffectList`) inadvertently resolves to `0.0` unconditionally, the engine catches the math fault and applies a hard fallback vector to `(0, 1, 0)`.

#### Each object list has its own struct id

An element's kind is not carried by a field. It is the GFF [`struct_id`](index.md) on the element record itself, and each list uses exactly one value. Measured across every static GIT in the module RIM archives, with no list mixing ids and no id shared between lists:

| List | `struct_id` |
|---|---|
| `TriggerList` | `1` |
| `Creature List` | `4` |
| `WaypointList` | `5` |
| `SoundList` | `6` |
| `Encounter List` | `7` |
| `Door List` | `8` |
| `Placeable List` | `9` |
| `StoreList` | `11` |
| `CameraList` | `14` |
| `List` (item instances) | `0` |

A writer that leaves these at a default emits a file the container reads without complaint and the engine populates wrongly, since nothing in the element names its own type. Note that item instances legitimately use `0`, so "unset" and "an item" are the same value.

#### Standard Instance Arrays
Standard loaders evaluate the generic `ObjectId`, process the localized position/orientation floats, and dispatch behavior mapping logic.

Confirmed uniformly across all ten `CSWSArea::Load*` dispatchers on this page (`LoadCreatures`, `LoadDoors`, `LoadPlaceables`, `LoadTriggers`, `LoadSounds`, `LoadWaypoints`, `LoadStores`, `LoadItems`, `LoadEncounters`, `LoadAreaEffects`): an entirely absent list field is a pure skip, not a clear. Each gates its whole per-entry body on the list actually being found; when it's absent, that whole block never runs and execution falls straight through, with no separate call anywhere that clears, deallocates, or resets the area's existing object collection first. `LoadPlaceableCameras` is the sole exception -- see the `CameraList` warning below.

| List Name | Struct Target | Engine Triggers & Fallbacks |
|---|---|---|
| **Creature List** | `LoadCreatures` | Positions are explicitly validated defensively through `ComputeSafeLocation` bounds. |
| **Door List** | `LoadDoors` | Save states trigger `LoadObjectState`. External templates dynamically route to `LoadDoorExternal`. |
| **WaypointList** | `LoadWaypoints` | Completely ignores `UseTemplates`--it solely relies on inline data! Z-height is shifted dynamically via `ComputeHeight`. |
| **TriggerList** | `LoadTriggers` | Geometry properties reuse native `UTT` formatting. Contains unique linkage arrays: `LinkedToModule`, `TransitionDestination`, `LinkedTo`. |

#### `ObjectId` Has One Default Across Every List, Static or Saved

`ObjectId` isn't read by any of the per-type field loaders (`LoadDoor`, `LoadPlaceable`, `LoadTrigger`, the sound/store/encounter/item loaders, `LoadWaypoint`). It's read exactly once per element, by the *area-level list dispatcher* (`CSWSArea::LoadDoors`, `LoadPlaceables`, `LoadTriggers`, `LoadSounds`, `LoadStores`, `LoadEncounters`, `LoadItems`, `LoadWaypoints`, `LoadAreaEffects`), before that dispatcher branches into the static-template path or the full-instance path. Every one of these nine dispatchers uses the identical default: `0x7F000000` (`OBJECT_INVALID`). Since the read happens once, ahead of the branch, and both branches receive the same already-assigned id, there is no static-versus-saved distinction for this field anywhere in the engine -- one default covers every list, in both forms.

**Creature is a structural exception, and on the static path the field is dead, not defaulted.** `CSWSArea::LoadCreatures` branches on `UseTemplates` *before* touching `ObjectId`, not after. The full/save branch reads `ObjectId` the same way as every other type -- `CResGFF::ReadFieldDWORD(..., "ObjectId", ..., 0x7F000000)` -- so that branch genuinely defaults an absent field, same as everywhere else. The static/template branch is different in kind, not just mechanism: confirmed by decompilation, it never issues a `ReadField*` call against `"ObjectId"` at all, anywhere in the branch. `0x7F000000` reaches the `CSWSCreature` constructor as a bare literal, not a value derived from any read. Both branches land on the same number, but only one of them is "defaulting an absent field" -- the static branch never looks at the field to begin with. Per this codebase's modeling rule (model a field only where the engine reads it at that path), `ObjectId` is genuinely dead on a static creature placement, not merely defaulted: whatever a static `.git` creature entry carries there has zero effect, the same "never looked up" status already established for other confirmed-dead fields like `.utc`'s `Tail`/`Wings`. This is specific to Creature -- the other nine dispatchers read `ObjectId` once, ahead of their own static/save branch, so the field is genuinely read-with-default on both of *their* paths.

The field-level default documented for `AreaEffectList` below isn't a special case, it's the general rule: `ObjectId` defaults to `0x7F000000` (`OBJECT_INVALID`) uniformly across every one of the thirteen list types, static and saved forms alike, with no per-type divergence. [`module.ifo`'s `Mod_Area_list`](ifo.md#module-identity--structural-rosters) follows the identical rule -- its `ObjectId` read (gated behind the save-game flag, confirming the existing "only read inside a save state flow" note) also defaults to `0x7F000000`.

#### `Appearance` Is a Real Instance Override on Doors and Placeables

Both `CSWSDoor::LoadDoor` and `CSWSPlaceable::LoadPlaceable` read a field literally named `Appearance` as a DWORD and truncate it to a single byte -- the same truncation pattern already documented for the `.utd`/`.utp` blueprint reads. For doors, the resolved byte immediately keys `doortypes.2da`'s `Model`/`VisibleModel` columns to pick the door's mesh, so this is a genuine "which visual model represents this object" field, not inert data, and it shares that meaning with the blueprint-level `Appearance` documented on [UTD](utd.md)/[UTP](utp.md). It defaults to `0` when absent (a hardcoded literal on the placeable path; the door struct's own zero-initialized member on the door path).

`LoadDoor`/`LoadPlaceable` are the same shared field readers regardless of which path calls them, so a sparse, template-referencing door or placeable placement (`UseTemplates = 1`) that also carries its own `Appearance` value would have that value read as an override on top of whatever the referenced blueprint supplies -- `Appearance` is a live field on the static/template form, not exclusive to the full-snapshot save form, even though a static placement only sparsely carries `Bearing`/position/`ObjectId` by convention.

Compare [UTE's `Appearance`](ute.md#legacy--ignored-data), which shares the label but is never read by the engine at all -- confirming the two are unrelated despite the shared name. A placed `WaypointList[].Appearance` follows the same dead pattern as UTE's, not Door/Placeable's: `LoadWaypoint`'s fully-decompiled field list has no room for it, confirmed directly (see [UTW's Core Structural Findings](utw.md#core-structural-findings)). A waypoint has no rendered model to select in the first place, so this is the expected outcome, not a surprising one.

#### `Description` in a GIT Struct Is Toolset Residue, Not an Override

`Description` is the opposite case from `Appearance`: it's a real, blueprint-level field on both [UTD](utd.md) and [UTP](utp.md), but the area loader never reads it back out of a placed instance's own GIT entry. Traced through both `CSWSDoor::LoadDoorExternal` and `CSWSArea::LoadPlaceables`: the ordinary GIT-instance path resolves `Description` (and every other non-instance field) entirely from the referenced `.utd`/`.utp` blueprint via `LoadFromTemplate`, and the four-field door overlay (`TransitionDestin`/`LinkedTo`/`LinkedToFlags`/`LinkedToModule`, see [UTD](utd.md#save-versus-template-load-paths)) doesn't include `Description`. A `Description` value sitting in a GIT file's own Door or Placeable entry is written by the toolset but never consulted at load time -- consistent with the corpus finding that 99 files carry the field and only one holds a non-empty value. It also isn't area-level metadata: `CSWSArea::LoadProperties`, the function that reads the GIT's own `AreaProperties` struct, has no `Description` field at all.

This was confirmed for Door and Placeable entries specifically; Creature, Item/Store, Trigger, Encounter, Sound, and Camera entries weren't individually checked, so treat the same conclusion as likely but unproven for those list types. Waypoints are a related but distinct case, not just an unchecked one -- see [UTW's Core Structural Findings](utw.md#core-structural-findings), where a placed waypoint's `Description` isn't toolset residue with a source that goes unread, it has no source at all, because waypoints never resolve a `TemplateResRef` in the first place.

#### `AreaProperties.EnvAudio` Is Toolset-Only Duplication

The GIT's own `AreaProperties` struct carries an `EnvAudio` INT in most vanilla files (present with a real value in 99 of 117 GIT files in a full install), but it's a different field entirely from [ARE's per-room `EnvAudio`](are.md#per-room-envaudio) -- same name, different struct, and this one has no engine consumer at all. `CSWSArea::LoadProperties` (the function that reads GIT's `AreaProperties`) and its ambient-sound delegate, `CSWSAmbientSound::Load` (which reads the already-modeled `MusicDelay`/`MusicDay`/`MusicNight`/`MusicBattle`/`AmbientSndDay`/`AmbientSndNight`/`AmbientSndDayVol`/`AmbientSndNitVol` off that same struct), read neither field named `EnvAudio` between them. A binary-wide check confirms this isn't a missed function: the `"EnvAudio"` string exists exactly once in the whole executable, with exactly one cross-reference, and that one reference is the ARE per-room reader, not anything reachable from `AreaProperties`.

So a GIT-level `EnvAudio` value has zero engine consumers, full stop. It's plausibly a toolset habit -- the area's default or primary room `EnvAudio` value duplicated onto `AreaProperties` by the editor UI, never kept in sync with the real per-room values and never read back by the engine -- but that's the strongest claim the evidence supports, not a confirmed mechanism. There is no absent-field default to report, since nothing ever looks for the field in the first place.

#### The Blueprint's `Tag` Always Wins

[UTD's "Save versus Template Load Paths"](utd.md#save-versus-template-load-paths) documents that a templated door's `Tag` comes from its `.utd` blueprint, with no per-instance overlay -- so two doors sharing one blueprint would share one tag. That turns out to be general engine behavior, not a door-specific gap: every templated GIT object type follows the identical pattern. Confirmed directly for Placeable, Trigger, Sound, Store, and Encounter, and for Creature and Item as time allowed:

- **Placeable, Sound, Encounter, Creature, Item**: the shared field-reading routine (`LoadPlaceable`, `CSWSSoundObject::Load`, `ReadEncounterFromGff`, the `LoadCreature`/`LoadFromTemplate` pair via `ReadStatsFromGff`, `LoadDataFromGff`) reads `Tag` unconditionally from whichever struct it's handed -- the placed instance's own struct on a direct load, the blueprint's top-level struct on a template load. The area-level dispatcher's post-template overlay, where one exists at all, only ever covers position/orientation/geometry -- never `Tag`.
- **Trigger**: same pattern, and `Tag` sits in the identical family as the door overlay -- `CSWSArea::LoadTriggers` overlays `TransitionDestination`/`LinkedTo`/`LinkedToModule`/`LinkedToFlags` plus position/geometry back from the GIT instance after a template load, but `Tag` is conspicuously not among them.
- **Store**: uses `ResRef` rather than `TemplateResRef` for templating (already documented elsewhere on this page), but does carry a genuine, separate `Tag` field, read unconditionally by `LoadStore` the same way. `LoadStores`' post-template overlay covers only orientation and position.

Worth pairing with a corpus figure, because the dead copy is not a rarity a reader can dismiss: **every door placement in a full install carries a `Tag` holding a real, non-empty value**. It is not stale padding on a few assets, it is a field the toolset writes on every placement and the engine reads on none of them, which is exactly what makes it a trap rather than clutter.

So there's no engine-side protection anywhere against two placements that share one blueprint ending up with the same `Tag` -- for any templated object type, not just doors. Vanilla avoids the collision purely by authoring convention (effectively one blueprint per placed instance), the same workaround already documented for doors. A lint rule for this should be written generically across every templating GIT object type, not scoped to doors.

#### Specialized Struct Parsings

| Engine Dispatch Target | Description & Findings |
|---|---|
| `LoadSounds` (`0x00505560`) | Discard logic: Translates `GeneratedType` via DWord, but physically truncates it to an 8-bit byte on save, silently discarding the upper 24 bits! |
| `LoadEncounters` (`0x00505060`) | Highly nested structural array reusing both `Geometry` and `SpawnPointList` formats natively built for UTE boundaries. |
| `LoadPlaceableCameras` (`0x00505eb0`) | Client-side only struct that reads composite GFF spatial types correctly natively! **Camera Limit**: If it hits `51` camera entries, the loader formally rejects it. |
| **"List"** (Items) (`0x00504de0`) | Bizarrely, the generic parent entity list `List` is used specifically to orchestrate Item instances! |

#### Area-of-Effect Objects (Save-Only)

`AreaEffectList` holds runtime spell/ability effect objects (`CSWSAreaOfEffectObject`). As noted above, these have no blueprint file of their own -- no loader anywhere in the binary ever opens a template for one, so every field is read straight off the GIT struct itself. Elements must carry struct type id `13` or the loader skips them; `ObjectId` defaults to the engine-wide `0x7F000000` (OBJECT_INVALID) placeholder -- see [above](#objectid-has-one-default-across-every-list-static-or-saved) for why this is the general rule across every list, not a special case for area effects.

| Field | Type | Default | Engine Evaluation |
|---|---|---|---|
| `Tag` | `CExoString` | `""` | |
| `AreaEffectId` | `INT` | `0` | A freshly constructed object leaves this member uninitialized; the constant load default masks that gap. |
| `SpellId` | `DWORD` | `0` | A fresh object uses an internal `0xFFFFFFFF` sentinel, and the writer emits the value through an accessor rather than the raw member -- but a field genuinely missing from a save still resolves to `0` on load. |
| `Shape` | `BYTE` | `0` | `0` = circle, `1` = rectangle. Any other value skips both dimension fields entirely, so the effect gets no shape geometry at all. |
| `MetaMagicType` | `BYTE` | `0` | |
| `SpellSaveDC` | `INT` | `0` | Fresh objects start at `14`; the `0` default only applies when a save's GFF genuinely omits the field. |
| `SpellLevel` | `INT` | `0` | |
| `Radius` | `FLOAT` | `0.0` | Only read/written when `Shape == 0`. |
| `Length` / `Width` | `FLOAT` | `0.0` each | Only read/written when `Shape == 1`; the pair round-trips symmetrically (the same members map to the same labels on both load and save). |
| `CreatorId` / `LinkedToObject` / `LastEntered` / `LastLeft` | `DWORD` | `0` each | Fresh objects use the `0x7F000000` placeholder instead; `0` is only the fallback for a field genuinely absent from the save. |
| `Duration` | `DWORD` | `0` | |
| `DurationType` | `BYTE` | `0` | Fresh objects start at `2`. |
| `LastHrtbtDay` / `LastHrtbtTime` | `DWORD` | `0` each | |
| `PositionX` / `PositionY` / `PositionZ` | `FLOAT` | `0.0` each | Read last, by the area-effect list loader, and passed straight into placement. |
| `OrientationX` / `OrientationY` / `OrientationZ` | `FLOAT` | `0.0` each | Normalized on load; if the vector's squared magnitude is negligibly small (`<= 0.0001`) it falls back to `(0, 1, 0)`. |

> [!NOTE]
> **Write-only script fields, confirmed dead on restore.**
> `OnHeartbeat`, `OnUserDefined`, `OnObjEnter`, and `OnObjExit` are written by the save writer but never read back by any loader in the binary. A restored area-of-effect object genuinely never fires these four events again: nothing re-derives them from `AreaEffectId` or `SpellId` on the load path. That 2DA-driven derivation *does* exist (`vfx_persistent.2da`, keyed by `AreaEffectId`, supplying `OnHeartbeat`/`OnObjEnter`/`OnObjExit` script resrefs plus shape/size defaults), but it's wired exclusively into the fresh spell-cast creation path, not into loading a save. The GIT loader has no equivalent "look this back up" step. `OnUserDefined` goes further still: it's never populated by any path, including fresh creation, so it's effectively dead in this engine build regardless of load versus save.
>
> This doesn't mean a restored effect goes inert, though: duration countdown, position tracking, and collision-based area membership all keep working after a reload, since those run off the object's own stored data (`Duration`, `DurationType`, position) rather than off scripts. It's specifically the four scripted event hooks that go silent.

#### Singular Structs

- **AreaProperties:** Orchestrates stealth behavior state tracking and dynamic audio states. It physically reads `AmbientSndDayVol` / `AmbientSndNitVol` and explicitly truncates their `INT` declarations into a single native runtime byte value. The loader and the save writer disagree on where several of these fields actually live: the writer nests `RestrictMode`, `StealthXPMax`, `StealthXPCurrent`, `StealthXPLoss`, `StealthXPEnabled`, and `SunFogColor` inside the `AreaProperties` struct, but the reader actually pulls those specific fields from the GIT's top level instead -- only `Unescapable` is genuinely read from inside `AreaProperties`. The practical effect: those six fields are permanently dead in every save this engine's own writer produces. They're always written to a location the reader never checks, so they always resolve to whatever value the object already had in memory. `TransPending` / `TransPendNextID` / `TransPendCurrID` are written in both places (the GIT top level directly, and a redundant copy inside `AreaProperties`), but only the top-level copy is ever consulted, so the `AreaProperties` copy is a harmless duplicate. This finding is grounded directly in decompiled code with reasonably high confidence, though it's inferred from variable-usage patterns rather than a byte-level disassembly proof. Its `MusicDelay`/`MusicDay`/`MusicNight`/`MusicBattle`/`AmbientSndDay`/`AmbientSndNight`/`AmbientSndDayVol`/`AmbientSndNitVol` fields (read by the ambient-sound delegate, `CSWSAmbientSound::Load`) each carry over their constructor's pre-armed value when absent -- confirmed as a genuine carry-over with no divergence between the constructed value and the read's own fallback, unlike the constructor/literal-default mismatches found elsewhere in this codebase's format audits. Absent defaults: `MusicDelay` `5000`, `MusicDay` `2`, `MusicNight` `3`, `MusicBattle` `1`, `AmbientSndDay` `1`, `AmbientSndNight` `2`, `AmbientSndDayVol`/`AmbientSndNitVol` `0` each.
- **AreaMap:** The minimap exploration state, bypassed entirely on a fresh load and read only from a save. Its blob is a bit-per-cell bitmap whose layout is set out in full below, along with the one property of it that files cannot settle.
- **`CameraList` (`GitCamera` entries):** Read by `LoadPlaceableCameras` (already documented above for its 51-entry rejection limit). `Position` defaults to the literal zero vector `(0, 0, 0)` and `Orientation` to the literal identity quaternion (`w=1, x=0, y=0, z=0` -- see [Vector4's on-disk component order](index.md) for which array slot `w` actually occupies), both unconditional -- the read helpers always populate the field from either the GFF data or the supplied default, and the loader never branches on which one it got. Absence of either field doesn't drop the camera entry; it's always kept and registered, with each field defaulting independently. No presence-chain abort exists in this loop beyond the already-documented 51-entry count cap. The remaining fields on this struct follow the identical unconditional-literal mechanism, each independently defaulted at its own read site with no carry-over and no derivation from a sibling: `CameraID` to `-1` (confirmed directly against the read call, not a plausible guess -- an entry left at `-1` isn't treated as a sentinel by any comparison, it's simply unreachable by the script-side camera-id lookup, which only matches real, positive ids a script explicitly requests) and `FieldOfView` to `55.0` (also confirmed directly against the read call). `Pitch`, `Height`, and `MicRange` each default to `0.0`.

> [!WARNING]
> **`LoadPlaceableCameras` is the one dispatcher on this page that resets state on an entirely absent list, not a pure skip.** Every other `CSWSArea::Load*` list dispatcher (`LoadCreatures`, `LoadDoors`, `LoadPlaceables`, `LoadTriggers`, `LoadSounds`, `LoadWaypoints`, `LoadStores`, `LoadItems`, `LoadEncounters`, `LoadAreaEffects`) gates its entire per-entry body on the list actually being found, so an absent list is a pure no-op that leaves whatever the object already held untouched -- confirmed independently for all ten. `LoadPlaceableCameras` never checks that success flag at all: it unconditionally passes the resolved entry count (`0` when `CameraList` is absent, since the count helper independently re-resolves the field and returns `0` on failure) into `CGuiInGame::InitializePlaceableCameras`, which does a bare, unconditional overwrite of the client-side camera counter -- discarding whatever count a previous area load left there, every single call, field present or not. The blast radius is narrow: this resets a transient, session-scoped UI counter on the `CGuiInGame` singleton, not a persistent per-object list the way `CreatureList`/`FeatList` are, and no per-camera data (positions, orientations) is exposed by the reset since the per-entry `SetPlaceableCamera` calls simply never run when the count is `0`. But the mechanism itself is genuinely different from every other dispatcher on this page, and it's worth knowing if you're reasoning about what "absent list" means across GIT's loaders -- it isn't uniform.

#### The `AreaMap` exploration bitmap

The minimap's explored-so-far state. It is the one struct here a save editor has to author rather than carry across, so the layout is given in full, along with the one thing about it that is still open.

The measurements below come from the `AreaMap` structs in a save corpus of the committed fixture folders plus a local backup set, read with a GFF navigator written for the purpose. The install is modded, so nothing here describes BioWare's own content -- but every result is structural or arithmetic and transfers regardless.

**Size.** `AreaMapDataSize` carries no information the other two fields do not:

```text
size_in_bytes = 4 * ceil( (ResX + 1) * (ResY + 1) / 32 )
```

That reproduces the declared size in all 962 instances across all ten resolution pairs present, and the declared size equals the blob's actual length in every one. The four nearest alternative formulas were run on the same data as controls and matched five, three, one and one of the ten pairs, so this is not a formula that fits because many would.

**Grid.** The cells are **`(ResX + 1)` by `(ResY + 1)`**, one bit each. The two fields are not the cell counts, and a reader sizing from `ResX * ResY` is short by a full row and a full column and mis-indexes everything after the first row. Three independent things say so: the size formula above, the fact that 397 partly-explored blobs carry set bits past index `ResX * ResY` while **none** carries one past `(ResX+1) * (ResY+1)`, and the degenerate `1x1` areas, where four declared cells sit in thirty-two bits of storage and every non-saturated value puts all its set bits inside the low four positions.

**Bit order and axis.** Bit `n` is `blob[n >> 3] >> (n & 7) & 1`, and cell `(col, row)` is bit `row * (ResX + 1) + col`. Byte-sequential, least significant bit first, row-major.

That is settled by geometry rather than by arithmetic. Reshaping a partly-explored map row-major produces a single connected region, a corridor opening into a chamber; column-major produces noise with no connected structure. The strongest single case is a one-bit difference between two consecutive saves of the same area, which lands exactly on the ragged edge of the already-explored region and fills a one-cell notch. Under any other reading that bit falls in open space away from the frontier. Most-significant-bit-first was tested too and is worse rather than better, pushing more blobs past the cell count.

Exploration is append-only: no consecutive pair of saves in the same area anywhere in the corpus loses a set bit, and the pairs that differ at all only ever gain them.

> [!NOTE]
> **Bits past the last cell are saturation, not layout**
> The padding at the end of the allocation is the thing most likely to make a reader doubt the layout above, so it is worth stating what it is. 161 blobs carry a set bit at or past the cell count. **Every one of those is fully saturated** -- every bit in the allocation set, padding included -- and no blob that is not saturated carries a single bit out there.
>
> So a fully explored map is written as an all-ones fill across the whole allocation, which necessarily runs past the last cell. Nothing sits selectively in the padding.
>
> A reader should mask to `(ResX+1) * (ResY+1)` and ignore the tail. A writer filling a map may set the padding or not; the engine's own output sets it.

> [!IMPORTANT]
> **What is still open is the origin corner, and two routes to it are untried**
> Which corner of the in-game minimap holds bit `0`, and whether the row index grows toward the top or the bottom of the player's map. **Everything measured above is invariant under reflection in either axis**, so the saves cannot tell the four possibilities apart however many of them are read. That bounds what this corpus can settle; it does not bound the question.
>
> Two things outside the bitmaps bear on it, and neither has been tried. The game's own minimap art ships in the GUI texture pack, `swpc_tex_gui.erf`, as one `lbl_map<area>` texture per area, so a rendered blob can be laid against the picture the player actually sees. And the area's own [`Map` sub-struct](are.md#map-transitions--saving-states) carries `NorthAxis`, `MapPt1X`/`MapPt2X`, `WorldPt1X`/`WorldPt2X` and `MapResX`, which between them are the world-to-map transform this question is asking about.
>
> The art is not indexed by `chitin.key`, so searching the KEY file and the module archives for it comes back empty and reads as an absence. [The texture packs](../textures/tpc.md) are the family that search walks past.
>
> **What that leaves a tool able to do.** Author a map, not merely preserve one: size it, set arbitrary cells, and produce a blob the engine accepts and renders as a coherent region. What it cannot guarantee is that the region lands where the author intended rather than mirrored, flipped, or both. For "reveal the whole map", which is the common editor feature, the origin does not matter at all -- saturation is what the engine itself writes, and the corpus confirms it round-trips.
>
> **A save pair closes it outright, if the routes above fall short.** Load an area with a large, mostly unexplored map and save. Walk into one identifiable region only, something describable as "the corridor along the west wall", without fighting or looting. Save to a different slot. Diff the two, reshape the newly set bits row-major, and compare where the patch sits against where the region appeared on the minimap. That fixes the origin and both axis directions at once, and a second pair is needed only if the first region turns out symmetric in one axis.

A GIT-placed store's own inventory reduces to this same question by identity, not analogy: `StoreList`'s per-instance field reader is `CSWSStore::LoadStore`, the identical function [UTM's own `.utm` load path](utm.md#core-structural-findings) already confirms treats an absent `ItemList` as a pure skip -- there's no separate GIT-side `ItemList` read or clear step layered on top for a placed store instance.


---

### Implemented Linter Rules (Rakata-Lint)

#### Phase 1 (intra-resource, no context)

Implemented under `rakata_lint::rules::git`.

1. **GIT-001 (Weather Zeroing):** Informs when `CurrentWeather != 0xFF` or `WeatherStarted=true` is configured; if the area is an interior, the engine forcibly zeros these on load.
2. **GIT-002 (Camera Array Bounds):** Errors when `CameraList` contains 51 or more entries; triggers an immediate engine-level loader failure.
3. **GIT-003 (Stealth Clamping):** Warns when `StealthXPCurrent > StealthXPMax`; the engine clamps on evaluation.
4. **GIT-004 (Ambient Volume Truncation):** Warns when `AmbientSndDayVol` or `AmbientSndNitVol` are outside `0..=255`; the engine truncates to an 8-bit byte.
5. **GIT-005 (Sound GeneratedType Truncation):** Warns when any sound's `GeneratedType` exceeds 255; the engine truncates to an 8-bit byte on save. Both forms of `SoundList` carry the field, so this one applies to savegame content as well as static.

#### Phase 2 (resource existence, requires `LintContext`)

Implemented under `rakata_lint::rules::git_range`.

6. **GIT-006 (Template Resref Existence):** Warns when any per-instance `TemplateResRef` does not resolve to its expected typed template file: `CreatureList[].TemplateResRef` (.utc), `List[].TemplateResRef` (.uti, item instances), `Door List[].TemplateResRef` (.utd), `Placeable List[].TemplateResRef` (.utp), `SoundList[].TemplateResRef` (.uts), `TriggerList[].TemplateResRef` (.utt), `StoreList[].ResRef` (.utm), and `Encounter List[].TemplateResRef` (.ute). Waypoint instances are genuinely inlined and have no template -- confirmed by decompilation, `LoadWaypoint` never reads a field named `TemplateResRef` under any circumstance. **Doors are not**: a static (`UseTemplates = 1`) door placement resolves `TemplateResRef` against a `.utd` blueprint exactly like a creature or placeable does (see [UTD's "Save versus Template Load Paths"](utd.md#save-versus-template-load-paths)), so `GitDoor` carries the field and the rule checks it. Trigger `LinkedToModule` is deferred to Phase 3 cross-resource checks. The rule only looks at the static form of each list, since a `UseTemplates = 0` snapshot has no resref to resolve in the first place.

---

