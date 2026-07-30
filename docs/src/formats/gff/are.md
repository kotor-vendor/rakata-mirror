# ARE Format (Area Static Blueprint)

The Area (`.are`) blueprint format operates as the static environmental foundation of any game module. It establishes the rigid, overarching properties of a level, orchestrating the terrain's grass rendering definitions, dynamic sunlight and fog constraints, ambient audio scale, and the primary interior/exterior state configurations. It effectively constructs the structural 'stage' that dynamic entities (like creatures and doors) populate later on.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.are` |
| **Magic Signature** | `ARE ` / `V3.2` |
| **Type** | Area Static Blueprint |
| **Rust Reference** | [View `rakata_generics::Are` in Rustdocs](/rakata/api/rakata_generics/are/) |

### Data Model Structure

Rakata maps an Area into the `rakata_generics::Are` struct. The struct's Rustdocs document every field's binary schema and GFF mapping; the table below is the high-level anatomy.

| Category | Covers | Representative fields |
|---|---|---|
| **Core Identity & State** | The area's tag, localized name, and interior/exterior state flags | `Tag`, `Name`, `Flags`, `RestrictMode` |
| **Weather & Terrain** | Rain, snow, and lightning chances, wind strength, and grass rendering | `ChanceRain`, `WindPower`, `Grass_TexName` |
| **Lighting & Fog** | Separate sun and moon ambient/diffuse tints, fog ranges, and shadow limits | `SunAmbientColor`, `MoonFogNear`, `ShadowOpacity` |
| **Stealth XP** | The stealth-run XP pool an area can award | `StealthXPMax`, `StealthXPCurrent`, `StealthXPLoss` |
| **Event Hooks** | The area-level event scripts | `OnEnter`, `OnExit`, `OnHeartbeat`, `OnUserDefined` |
| **Map & Rooms** | Minimap projection data and the per-room sound list | `Map`, `Rooms` |
| **Minigame** | The optional nested swoop or turret minigame configuration | `MiniGame` |

`rakata-lint` validates these fields against the engine constraints documented below.

> [!NOTE]
> **The ARE never gets re-saved -- it gets re-copied.**
> When a module is saved, the engine doesn't parse or rewrite a single ARE field. `CSWSModule::SaveModuleFinish` hands the area's static `ARE ` resource to a generic "copy this resource type verbatim" helper, which looks up whatever ARE the resource manager currently has bound for that area and copies it byte-for-byte into the save archive. Every engine rule and clamping behaviour documented on this page (weather truncation, fog clamping, tag lowercasing, and so on) applies only to the initial parse when a module is freshly loaded, never to the save/resume cycle.
>
> The area's actual dynamic, session-changeable state -- weather, stealth XP, map exploration, cameras, transition flags -- lives entirely in the module's [GIT resource](git.md) instead, not in a re-saved ARE. If you're building a save-editing tool, patch the GIT; don't expect to patch an ARE inside a save archive.

### Engine Audits & Decompilation

The following documents the engine's exact load sequence and field requirements for `.are` files mapped from `swkotor.exe`.

*(Decompilation logic for this section was entirely audited and verified via native Ghidra pipeline against `swkotor.exe`, explicitly pulling from `CSWSArea::LoadArea` at `0x0050e190`.)*

The initial `LoadArea` dispatch branches out to parse the `.are` GFF, `.lyt` layout, `.git` instance tracking, and `.pth` bounds. The engine processes roughly 61 scalar fields, 4 scripts, 3 lists, and a nested minigame struct natively within the `LoadAreaHeader` subroutine.

#### Core Environmental Identity

| Field Category | Engine Property & Behavioral Quirk |
|---|---|
| **Identity** | `Name` (LocString), `Comments` (String), `ID` (Int) -> Standard definition strings. |
| **Identity** | `Tag` (String) -> **Lowercased on load** (via `CExoString::LowerCase`). The only tag to behave this way! |
| **Scripts** | `OnHeartbeat`, `OnUserDefined`, `...` -> `CResRef` script payloads. |
| **State Flags** | `Flags` (DWord) -> `Bit 0` explicitly marks an `Interior` environment. |
| **State Flags** | `RestrictMode` (Byte) -> **Hardcoded Event:** Changing this to a non-zero value during gameplay forces `CSWPartyTable::UnstealthParty`. |

> [!NOTE]
> **Internal Weather Truncation**
> If `Flags` (`Bit 0`) marks the area as an interior space, the engine zeros out all weather properties upon load, actively discarding any prior weather assignments.

#### Weather & Terrain Generation

| Field | Type | Engine Evaluation |
|---|---|---|
| `ChanceFog` | `INT` | Stored persistently as an integer. |
| `ChanceRain`, `ChanceSnow`, `ChanceLightning`, `WindPower` | `INT` | **Warning:** The engine explicitly truncates these INT properties to 8-bit bytes at runtime. Values over 255 silently wrap around. |
| `Grass_TexName` | `ResRef` | If empty or invalid, the engine forces a hard fallback to `"grass"`. |
| `AlphaTest` | `FLOAT` | Defaults to `0.2` (older tools commonly assume `0.0`). |

#### Area Lighting & Sun/Moon Tracking

KOTOR handles dynamic sunlight constraints separately between Sun and Moon.

| Property Groups | Type | Engine Evaluation |
|---|---|---|
| Fog Ranges (`MoonFogNear/Far`, `SunFogNear/Far`) | `FLOAT` | Defaults to an immense distance of `10000.0`. The engine aggressively clamps values to be `≥0.0`. |
| Tints (`*AmbientColor`, `*DiffuseColor`, `*FogColor`) | `DWORD` | Processed seamlessly as standard `DWORD` color masks. |
| Environment Shadows (`ShadowOpacity`, `*Shadows`) | `BYTE` | Basic toggles and opacities orchestrating render limits. |

#### Map Transitions & Saving states

| Feature Category | Engine Evaluation & Triggers |
|---|---|
| **Minimap Logic** | Geographic vectors (`MapResX`, spatial coordinate structs like `WorldPt1X`) are only loaded if an actual Minimap TGA/TPC asset matching the level name exists on disk! |
| **Parsing Type** | If read, the engine parses `MapPt` along a dual-path logic checking if it is formally a `FLOAT` or `INT` type. |
| **Zoom Bias** | Area maps evaluate `MapZoom` to a default scaling scalar of `1`, not `0`! |
| **Stealth Save-States** | The stealth framework leverages the `.are` struct to snapshot `.StealthXPMax` and `.StealthXPCurrent` directly as `DWORD`s when parsing the layout. |

#### Per-Room `EnvAudio`

Each entry in the `Rooms` list carries its own `EnvAudio` INT, read by `LoadAreaHeader` alongside that room's `AmbientScale`, defaulting to `0` when absent. It's a genuine per-room reverb/environment-audio zone selector, not inert data: `CSWRoom::SetRoomEnvAudioProps` matches each room by name and copies its `EnvAudio`/`AmbientScale` pair into the client-side audio setup that runs when an area loads. (The exact downstream reverb table or effect it selects wasn't traced past that per-room handoff.)

Don't confuse this with a same-named field on the GIT's own area-level `AreaProperties` struct (see [GIT's `AreaProperties.EnvAudio`](git.md#areapropertiesenvaudio-is-toolset-only-duplication)) -- that one is a different struct entirely, and unlike this per-room field, it's never read by anything.

#### The Minigame Struct 
*Read via `CSWMiniGame::Load` (`0x006723d0`)*. If a minigame context triggers, the `.are` reads the nested `Type` (`DWORD` mapping `1=Swoop`, `2=Turret`). It injects highly specialized float properties modifying basic terrain speeds:

| Field | Injection Default / Constraint |
|---|---|
| `LateralAccel` | Defaults safely to `60.0`. |
| `MovementPerSec` | Scales to `6.0` (Swoops), `90.0` (Turrets), or `0.0` otherwise! |
| `Bump_Plane` | Bounds are heavily clamped to `0..3`. |
| Nested Arrays | The struct natively requires sub-struct `Player` arrays (Models, Camera, Axes) and `Enemy/Obstacles` lists to operate properly. |

The `Player` struct, each `Enemies` list entry, and each `Obstacles` list entry are three genuinely different shapes, not siblings sharing one flat layout -- `Player` and `Enemies` share a common vehicle base (hitpoints, a nested weapon `Gun_Banks` list, `Scripts`, `Sounds`) with `Player` adding its own movement/track-boundary fields on top, while `Obstacles` are a much lighter leaf with only a `Scripts` struct. See the [Swoop & Turret Minigame Deep Dive](../../internals/minigame_deep_dive.md) for the full field-by-field breakdown and absent-field defaults.


---

### Implemented Linter Rules (Rakata-Lint)

#### Phase 1 (intra-resource, no context)

Implemented under `rakata_lint::rules::are`.

1. **ARE-001 (Context Discards):** Warns when interior areas (`Flags & 1`) carry non-zero `ChanceRain`, `ChanceSnow`, `ChanceLightning`, or `WindPower`; the engine discards weather for interiors.
2. **ARE-002 (Weather Truncation):** Warns when `ChanceRain`, `ChanceSnow`, `ChanceLightning`, or `WindPower` exceed 255; the engine truncates these to bytes at runtime.
3. **ARE-003 (Fog Clamping):** Warns when `MoonFogNear/Far` or `SunFogNear/Far` are negative; the engine clamps fog distances to >= 0.0.
4. **ARE-004 (Tag Lowercasing):** Warns when `Tag` contains uppercase characters; the engine lowercases area tags on load.
5. **ARE-005 (Toolset Fields):** Informs when `DisableTransit`, `NoHangBack`, `PlayerOnly`, or `PlayerVsPlayer` are set; never read by the K1 engine.

#### Phase 2 (resource existence, requires `LintContext`)

Implemented under `rakata_lint::rules::are_range`.

6. **ARE-006 (Resref Existence):** Warns when any of `OnEnter`, `OnExit`, `OnHeartbeat`, or `OnUserDefined` (.ncs) does not resolve, or when any `Rooms[i].PartSounds[j].Sound` (.wav) does not resolve in the configured resource sources.

#### Pending

- **Grass Texture Fallback:** Informs when `Grass_TexName` is empty; the engine treats this as the literal string `"grass"`.
- **Texture / MiniGame Resref Existence:** `DefaultEnvMap`, `Grass_TexName`, and the nested MiniGame model / track / music graph -- ResourceTypeCode mapping for engine-specific texture and model packs is still being audited.

---
