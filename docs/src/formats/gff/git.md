# GIT Format (Game Instance Template)

**Description**: The Game Instance Template (`.git`) orchestrates the exact placement of every single entity within an environment. If the `.are` file is the underlying "stage", the `.git` file acts as the blueprint for its "actors"--defining exactly where creatures initially spawn, where placeables sit, the physical rotation of doors, and the bounds of any active sound emitters.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.git` |
| **Magic Signature** | `GIT ` / `V3.2` |
| **Type** | Instance Blueprint |
| **Rust Reference** | [View `rakata_generics::Git` in Rustdocs](/rakata/api/rakata_generics/git/) |

### Data Model Structure

Rakata parses the raw GFF structure into the `rakata_generics::Git` struct.
- **Typestate Extraction:** By extracting the loosely-typed GFF binary into a strict Rust struct, Rakata inherently standardizes all 13 object sub-lists, creating deterministic representations of `GitCreature`, `GitDoor`, `GitPlaceable`, etc.
- *(Note: `rakata-lint` does not currently implement behavioral validation for `.git` formats.)*


### Engine Audits & Decompilation

The following documents the engine's exact load sequence and field requirements for `.git` files mapped from `swkotor.exe`.

*(Decompilation logic for this section was entirely audited and verified via native Ghidra pipeline against `swkotor.exe`, explicitly pulling from `CSWSArea::LoadGIT` at `0x0050dd80`.)*

The `LoadGIT` subroutine is a massive dispatcher. It evaluates 3 immediate root scalars before handing off evaluation to 13 distinct object-list loaders mapping entities. Crucially, the flag `UseTemplates` dominates this process by dictating whether these lists refer to external files or contain fully inline entity data.

#### Root Behavior Properties

| Field | Type | Engine Evaluation |
|---|---|---|
| `UseTemplates` | `BYTE` | Controls whether object arrays read `TemplateResRef` to construct entities, or fall back to inline evaluation. |
| `CurrentWeather` | `BYTE` | Standard `BYTE`. **Zeroed to `0xFF` on Interior Areas.** |
| `WeatherStarted` | `BYTE` | Standard `BYTE`. **Zeroed to `0` on Interior Areas.** |

*(The engine validates weather fields against the `.are` properties immediately during load).*

#### Field Naming Inconsistencies

Due to legacy asset sprawl, the engine evaluates vectors explicitly according to vastly different naming conventions depending entirely on the entity class. This is hardcoded into `swkotor.exe`.

| Target Lists | Position Paradigm | Orientation Paradigm |
|---|---|---|
| **Creatures, Items, Waypoints, Stores** | `XPosition`, `YPosition`, `ZPosition` | `XOrientation`, `YOrientation`, `ZOrientation` |
| **Doors, Placeables** | `X`, `Y`, `Z` | **`Bearing`** (Float angle) |
| **Area Effects** | `PositionX`, `PositionY`, `PositionZ` | `OrientationX`, `OrientationY`, `OrientationZ` |

> [!WARNING]
> **Orientation Normalization**
> The engine strictly evaluates 3D orientation logic. If a normalized orientation vector (like in `StoreList` or `AreaEffectList`) inadvertently resolves to `0.0` unconditionally, the engine catches the math fault and applies a hard fallback vector to `(0, 1, 0)`.

#### Standard Instance Arrays
Standard loaders evaluate the generic `ObjectId`, process the localized position/orientation floats, and dispatch behavior mapping logic.

| List Name | Struct Target | Engine Triggers & Fallbacks |
|---|---|---|
| **Creature List** | `LoadCreatures` | Positions are explicitly validated defensively through `ComputeSafeLocation` bounds. |
| **Door List** | `LoadDoors` | Save states trigger `LoadObjectState`. External templates dynamically route to `LoadDoorExternal`. |
| **WaypointList** | `LoadWaypoints` | Completely ignores `UseTemplates`--it solely relies on inline data! Z-height is shifted dynamically via `ComputeHeight`. |
| **TriggerList** | `LoadTriggers` | Geometry properties reuse native `UTT` formatting. Contains unique linkage arrays: `LinkedToModule`, `TransitionDestination`, `LinkedTo`. |

#### Specialized Struct Parsings

| Engine Dispatch Target | Description & Findings |
|---|---|
| `LoadSounds` (`0x00505560`) | Discard logic: Translates `GeneratedType` via DWord, but physically truncates it to an 8-bit byte on save, silently discarding the upper 24 bits! |
| `LoadEncounters` (`0x00505060`) | Highly nested structural array reusing both `Geometry` and `SpawnPointList` formats natively built for UTE boundaries. |
| `LoadPlaceableCameras` (`0x00505eb0`) | Client-side only struct that reads composite GFF spatial types correctly natively! **Camera Limit**: If it hits `51` camera entries, the loader formally rejects it. |
| **"List"** (Items) (`0x00504de0`) | Bizarrely, the generic parent entity list `List` is used specifically to orchestrate Item instances! |

#### Singular Structs

- **AreaProperties:** Orchestrates stealth behavior state tracking and dynamic audio states. It physically reads `AmbientSndDayVol` / `AmbientSndNitVol` and explicitly truncates their `INT` declarations into a single native runtime byte value.
- **AreaMap:** Strict binary blobs evaluating rendering properties (`AreaMapData`). It is absolutely bypassed during fresh loads, only executed conditionally during save-game states.


---

### Proposed Linter Rules (Rakata-Lint)

The `rakata-lint` engine hasn't implemented `git.rs` validations yet. However, the exact engine behaviors discovered during decompilation dictate these static constraints:

1. **Weather Zeroing:** If `CurrentWeather` or `WeatherStarted` are configured on an area interior, the engine forcibly zeroes them immediately on load.
2. **Camera Array Bounds:** If a `CameraList` contains 51 or more entries, it triggers an immediate engine-level loader failure. 
3. **Stealth Clamping Constraint:** The engine triggers hard integer clamping on `StealthXPCurrent` against the `StealthXPMax` bounds thresholds during evaluation.
4. **Volume Sub-Type Truncation:** If `AmbientSndDayVol` or `GeneratedType` exceed 255, the engine natively wraps the integer into an 8-bit byte value, resulting in immediate data wrapping/corruption.

---

