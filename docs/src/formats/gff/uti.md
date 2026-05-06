# UTI Format (Item Blueprint)

The Item (`.uti`) blueprint serves as the central data model for all tangible loot, weapons, armor, and usable gear in the game. It defines how an item physically appears on characters, what custom properties or stat bonuses it applies through specific upgrade hierarchies, its intrinsic monetary cost, and exactly what its runtime state behaves like when dropped into the world map.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.uti` |
| **Magic Signature** | `UTI ` / `V3.2` |
| **Type** | Item Blueprint |
| **Rust Reference** | [View `rakata_generics::Uti` in Rustdocs](/rakata/api/rakata_generics/uti/) |

### Data Model Structure

Rakata maps the Item definition directly into the `rakata_generics::Uti` struct. To view the exhaustive binary schema and strict GFF field mappings, please refer to the Rustdocs for this struct, where each field is explicitly documented.

An Item breaks down into four main categories:
1. **Core Identity**: The basic text strings that provide the item's name and description, including both identified and unidentified states (e.g., `TemplateResRef`, `LocName`, `Description`).
2. **Economic & Charge Mechanics**: The value of the item, and the number of charges left for consumable abilities (e.g., `Cost`, `Charges`).
3. **Visual Geometry (Appearance)**: Setting what the item looks like when dropped on the floor or equipped (e.g., `ModelVariation`, `TextureVar`).
4. **Combat & Upgrade Properties (`PropertiesList`)**: The stat buffs, damage modifiers, and abilities bound to the item, alongside slots for workbench upgrades.

- **Model Validation:** `rakata-lint` checks the data against engine constraints to prevent fatal runtime crashes.


### Engine Audits & Decompilation

The following information documents the engine's exact load sequence and field requirements for `.uti` files mapped from `swkotor.exe`. 

*(Decompilation logic for this section was entirely audited and verified via native Ghidra pipeline against `swkotor.exe`, explicitly pulling from the primary dispatcher `CSWSItem::LoadDataFromGff` at `0x0055fcd0`, the active-property predicate `CSWSItem::IsFriendlyUsableItem` at `0x00553900`, the property-string resolver `CSWSItem::GetPropertyStrings` at `0x00554e00`, and the IPRP table loaders `CTwoDimArrays::LoadIPRPCostTables` at `0x005c4730` / `LoadIPRPParamTables` at `0x005c49c0`.)*

#### Structural Load Phasing

The engine processes an Item structurally across multi-pass capabilities mappings.

| Function | Size | Behavior |
|---|---|---|
| `LoadDataFromGff` | -- | The main parser that sets what the item is, how many charges it holds, and its descriptions. |
| `LoadItemPropertiesFromGff` | -- | Reads the special properties (like energy damage or stat boosts), splitting them into 'useable' abilities versus permanent buffs. |
| `LoadItem` | -- | The constructor that decides whether to load the item onto a character or leave it idle in an inventory. |
| `LoadFromTemplate` | -- | A fallback used when spawning an item dynamically from a script instead of off a character. |
| `SaveItem` / `SaveItemProperties` | -- | The opposite pipeline that writes the item into a save game, which notoriously forces the item to always be flagged as "Identified". |

#### Core Structural Findings

The engine rigorously evaluates base-item mapping constraints from 2DA arrays and aggressively overrides improperly defined models.

| Engine Rule | Runtime Behavior |
|---|---|
| **Description Cross-Swap** | If either `Description` or `DescIdentified` is missing, the engine automatically duplicates the provided string into the missing field so item identification mechanics never crash the game. |
| **Model Truncation** | If an older tool incorrectly configures `ModelVariation` to `0`, the engine forcefully bumps it to `1` upon load, ensuring the item always has visible geometry instead of rendering an invisible weapon or armor piece. |
| **Model & Body Variation Hooks** | The engine completely ignores the `.uti`'s `BodyVariation` field, opting instead to enforce the exact `body_var` value predefined in `baseitems.2da`. Additionally, `TextureVar` is unconditionally bypassed unless the item's base type is strictly configured as Model Type 1. |
| **Cost Generation Fallback** | The physical `Cost` integer provided in the file is dead data. The engine strictly computes economic value actively via `GetCost()` calculations based on its properties, completely ignoring your defined value. |
| **Identifier Enforcement** | During explicit serializing via `SaveItem` (when the player creates a save game), the engine actively forces and hardcodes `Identified` to `1` unconditionally. |
| **Property Capabilities** | Item properties are structurally split into Active and Passive memory tables at load. The engine evaluates every `PropertyName` index: any ID strictly mapping to `10`, `37`, `46`, or `53` (e.g., Cast Power, Trap) is actively hooked as a usable player ability, while all other integers are silently applied as passive stat modifiers. |
| **Data-Driven Property Kinds** | The engine does **not** hardcode a "PropertyName N -> semantic kind" table. Property-kind classification (Damage Bonus, Ability Bonus, Save Bonus, etc.) is resolved entirely by reading the `Label` column of `itempropdef.2da` at the row indexed by `PropertyName`. Mods that add new rows surface as new property kinds without engine changes. |
| **Property Field Defaults** | When a `PropertiesList` entry omits a field, the engine fills it from a fixed table: `Useable=1` for active properties (`PropertyName` 10/37/46/53), `Useable=0` for passive ones; `UsesPerDay=0xFF` and `UpgradeType=0xFF` -- both `0xFF` values function as "not set" sentinels rather than valid row indices. |
| **Bit Flags Application** | The `Dropable` boolean explicitly sets bit 3 of the item's internal memory flags, while `Pickpocketable` sets bit 4. Missing fields safely default to `0`. |

#### Property Table Dispatch

A `UtiProperty` carries three indices that point through three separate registry-of-registries chains. The engine holds no hardcoded mapping for any of them; every dispatch is a 2DA cell read, so mods that extend the underlying tables surface without engine modification.

**Per-property subtype dispatch** (resolved at display time inside `GetPropertyStrings` at `0x00554e00`):

| Step | 2DA | Indexed By | Column Read | Purpose |
|---|---|---|---|---|
| 1 | `itempropdef.2da` | `PropertyName` | `Name` (INT) | TLK strref for the property's display name (e.g. "Damage Bonus"). |
| 2 | `itempropdef.2da` | `PropertyName` | `SubTypeResRef` (string) | Resref of the per-property subtype 2DA (e.g. `iprp_damagecost`). Empty/missing means the property has no subtype dimension. |
| 3 | *(subtype 2DA from step 2)* | `Subtype` | `Name` (INT) | TLK strref for the subtype's display name (e.g. "Acid"). |

**Cost-table dispatch** (resolved eagerly at startup inside `LoadIPRPCostTables` at `0x005c4730`):

| Step | 2DA | Indexed By | Column Read | Purpose |
|---|---|---|---|---|
| 1 | `iprp_costtable.2da` | `CostTable` | `Name` (string) | Resref of the cost-specific 2DA (e.g. `iprp_meleecost`). Used as a resref despite the column name suggesting a label. |
| 2 | `iprp_costtable.2da` | `CostTable` | `ClientLoad` (INT, optional) | When set and the engine is running in client mode, the loader skips loading this row's cost 2DA. Treated as server-only. |
| 3 | *(cost 2DA from step 1)* | `CostValue` | *(table-specific)* | The row at `CostValue` carries the cost effect for this property; column layout varies per cost table. |

**Param-table dispatch** (resolved eagerly at startup inside `LoadIPRPParamTables` at `0x005c49c0`):

| Step | 2DA | Indexed By | Column Read | Purpose |
|---|---|---|---|---|
| 1 | `iprp_paramtable.2da` | `Param1` | `TableResRef` (string) | Resref of the param-specific 2DA. |
| 2 | *(param 2DA from step 1)* | `Param1Value` | *(table-specific)* | The row at `Param1Value` carries the parameter value for this property; column layout varies per param table. |

**Engine constraints:**

- Both `iprp_costtable.2da` and `iprp_paramtable.2da` row counts are stored as `byte` (`u8`) in `CTwoDimArrays`. Rows past index 255 are silently truncated by the loader and the affected per-property tables never get loaded into memory.
- Column-name lookups in 2DAs are **case-sensitive** at the engine API (`C2DA::GetINTEntry` / `GetCExoStringEntry` compare verbatim). The exact spellings the engine uses are `Name`, `SubTypeResRef`, `TableResRef`, `Label`, and `ClientLoad`.
- The subtype 2DA listed in `SubTypeResRef` is loaded **lazily on display** via `GetPropertyStrings`, not eagerly at startup. A missing subtype 2DA fails only the call that needs it, not the whole game load.
- The `Name` column on every level of the dispatch is a TLK strref. The `Label` column on the same row holds a developer-readable identifier (e.g. `Damage_Bonus`) that does not require talktable resolution.

#### Legacy & Ignored Data

| Finding Type | Explanation |
|---|---|
| **Superseded Legacy Fields** | Directly supplying static `Cost` or `BodyVariation` values is a byproduct of older file versions; these remain inherently unused overhead compared to the physical runtime 2DA evaluation. |
| **Passive Legacy Artifacts** | General nodes left over from older tools (like `TemplateResRef`, `Comment`, `PaletteID`, and explicitly `UpgradeLevel`) are bypassed on load entirely. |

### Implemented Linter Rules (Rakata-Lint)

#### Phase 1 (intra-resource, no context)

Implemented under `rakata_lint::rules::uti`.

1. **UTI-001 (Model Truncation Safety):** Warns when `ModelVariation == 0`; the engine forces this to 1 at runtime.
2. **UTI-002 (Dead Cost Fields):** Informs when `Cost` is set; the engine ignores this and computes item cost dynamically.
3. **UTI-003 (Dead Body Overrides):** Informs when `BodyVariation` is set; the engine queries `baseitems.2da` instead.
4. **UTI-004 (Toolset-Only Fields):** Informs when any of `TemplateResRef`, `Comment`, `PaletteID`, or `UpgradeLevel` are set; never read by the K1 engine.
5. **UTI-005 (Conditional TextureVar):** Informs when `TextureVar` is set; only evaluated if the base item's 2DA `model_type` is exactly 1.

#### Phase 2 (range / 2DA, requires `LintContext`)

Implemented under `rakata_lint::rules::uti_range`.

6. **UTI-006 (Base Item Bounds):** Errors when `BaseItem` does not resolve to a row in `baseitems.2da` (or is negative); the engine indexes the table directly to look up model type, equip slot, and weapon class -- an invalid id either crashes the load or produces a corrupt item.

#### Pending

- **Valid Capability Bounds:** Scans `PropertiesList` entries to ensure `PropertyName`, `UpgradeType` (`0xFF` sentinel), and `UsesPerDay` (`0xFF` sentinel) meet operational targets.
- **Resref Existence:** UTI's only ResRef field is the toolset-only `TemplateResRef` (never read by the engine), so the per-format resref-existence rule from B6 was deliberately omitted.


---

