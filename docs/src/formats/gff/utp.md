# UTP Format (Placeable Blueprint)

**Description**: The Placeable (`.utp`) blueprint dictates the configuration of universally interactive scenery and containers within a map. Ranging from simple locked footlockers to rigged command consoles and explodable starship barricades, `.utp` structs blend physical static properties (like structural HP and lock difficulties) with heavy dynamic script bindings.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.utp` |
| **Magic Signature** | `UTP ` / `V3.2` |
| **Type** | Placeable Blueprint |
| **Rust Reference** | [View `rakata_generics::Utp` in Rustdocs](/rakata/api/rakata_generics/utp/) |

### Data Model Structure

Rakata maps a Placeable into the `rakata_generics::Utp` struct. The struct's Rustdocs document every field's binary schema and GFF mapping; the table below is the high-level anatomy.

| Category | Covers | Representative fields |
|---|---|---|
| **Core Identity & Geometry** | What the placeable looks like, its faction, and the text displayed when targeted | `Appearance`, `TemplateResRef`, `LocName` |
| **Interactive State & Dialogue** | Whether the placeable can be clicked, starts a conversation or computer sequence, or acts as a loot container | `Useable`, `Conversation`, `HasInventory` |
| **Lock & Trap Mechanics** | Whether it is locked, which key opens it, and the rules for attached traps | `Locked`, `KeyName`, `TrapType`, `DisarmDC` |
| **Health & Destruction** | Whether the object can be destroyed and its defensive thresholds | `HP`, `Hardness`, `Static`, `Plot` |
| **Behavioral Hooks** | The scripts that run when a player explores, attacks, or opens the placeable | `OnOpen`, `OnInvDisturbed`, `OnDamaged` |

`rakata-lint` validates these fields against the engine constraints documented below.


### Engine Audits & Decompilation

*(Decompilation logic for this section was entirely audited and verified via native Ghidra pipeline against `swkotor.exe`, explicitly pulling from `CSWSPlaceable::LoadPlaceable` at `0x00585670`.)*

Because Placeables act as physical junctions for event hooking, they expose a massive suite of script triggers natively. 

#### Structural Load Phasing

| Function | Size | Behavior |
|---|---|---|
| `LoadPlaceable` | 5092 B | The primary physical parser evaluating 46 core metrics including health, conversation dialogues, basic trap bindings, and physical alignment states. |
| `ReadScriptsFromGff` | -- | Attaches 16 dedicated script hooks dictating behavior when the placeable is bashed, opened, unlocked, or triggered. |

#### Core Structural Findings

| Engine Rule | Runtime Behavior |
|---|---|
| **Appearance Truncation** | The engine reads `Appearance` as a 32-bit integer but forcefully truncates it to a single byte. Any ID above `255` automatically wraps to `0` and physically breaks the placeable model rendering. |
| **Static vs. Plot Chaining** | Just like Doors, if a Placeable is marked `Static=1`, the engine completely overrides all other behaviors and acts as if `Plot=1` is true, making the placeable totally indestructible even if it has an HP value defined. |
| **Default Usability Check** | If the `Static` toggle is completely missing from the binary file, the engine automatically derives it by actively checking if the Placeable is marked as usable (`!Useable`). |
| **Portrait Shadowing** | If `PortraitId` is `< 0xFFFE`, the engine completely ignores the `Portrait` string ResRef and relies entirely on the ID. Any value in the `Portrait` ResRef field is treated as dead data. |
| **Ground Pile Forcing** | The engine reads whatever value you place in `GroundPile`, but the read result is discarded entirely and the field is unconditionally forced to `1` in memory. It's a pure dead read; native configuration of this field is decorative. |
| **Missing Door Hooks** | Toolsets erroneously expose `OnFailToOpen` for Placeables, but the engine specifically treats this as a Door-exclusive (`.utd`) script hook and completely ignores it here. |
| **Trap Hook Fallback** | If a trap bounds check fails or the `OnTrapTriggered` script is left blank, the engine automatically attempts to read the `traps.2da` table and pulls the default script based on the specific `TrapType`. |
| **Corpse Exclusion Lives at the Area Level** | A placeable's own save routine never skips itself, no matter its corpse state. The "skip corpses" behaviour actually lives one level up, in the area's own placeable-list saver, which omits the entire list entry for any placeable flagged as a corpse before the placeable's save routine is ever invoked. Doors have no equivalent skip: every tracked door is always written to the save. |
| **Empty Inventory Omission** | `ItemList` is only added to the written struct when the placeable's item repository holds at least one item. An empty inventory produces no `ItemList` field at all, not even an empty one. |

#### Legacy & Ignored Data

| Finding Type | Explanation |
|---|---|
| **Legacy Engine Artifacts** | Placeable binaries are littered with legacy metrics from older tools or other Odyssey games (`Comment`, `OpenLockDiff`, `Interruptable`, `Type`, `PaletteID`). The physical KOTOR engine constructor entirely ignores these. |
| **`IsComputer` Doesn't Exist in the Binary** | `IsComputer` appears in a handful of `.utp` files, always `0`. Its field-name string doesn't exist anywhere in `swkotor.exe`, so no code path can read it -- confirmed dead the same way as several unmodeled DLG fields, not merely "always zero in the sample." |


---

### Implemented Linter Rules (Rakata-Lint)

#### Phase 1 (intra-resource, no context)

Implemented under `rakata_lint::rules::utp`.

1. **UTP-001 (Plot Chaining Context):** Warns when `Static=true` but `Plot=false`; the engine forces Plot to true at runtime.
2. **UTP-002 (Ghost Value Detection):** Informs when `GroundPile=false` since the engine immediately overwrites this to true on load.
3. **UTP-003 (Dead Hook Pruning):** Flags `OnFailToOpen` instances because placeables ignore this event hook (it is door-exclusive).
4. **UTP-004 (HP Health Ceiling):** Errors when `CurrentHP > HP`; the engine clamps to `HP` on template load.
5. **UTP-005 (Portrait Shadowing):** Warns when `PortraitId < 0xFFFE` and `Portrait` resref is set; the resref is ignored at runtime.

#### Phase 2 (range / 2DA / resref existence, requires `LintContext`)

Implemented under `rakata_lint::rules::utp_range`.

6. **UTP-006 (Appearance Bounds):** Errors when `Appearance` does not resolve to a row in `placeables.2da`; engine renders missing model.
7. **UTP-007 (Portrait Bounds):** Errors when `PortraitId` (when not the `0xFFFE` "use string Portrait" sentinel) does not resolve to a row in `portraits.2da`.
8. **UTP-008 (Resref Existence):** Warns when `Conversation` (.dlg), `Portrait` (.tga), any of the 16 `On*` script hooks (.ncs), or `ItemList[i].InventoryRes` (.uti) does not resolve in the configured resource sources. `OnFailToOpen` is intentionally NOT included -- UTP-003 already flags it as door-exclusive dead data.

#### Pending

- **Appearance Truncation:** Warns when `Appearance` exceeds 255 (engine truncates to a single byte before lookup, distinct from the row-count check in UTP-006).
- **Animation Conditional Limits:** Verifies that custom `AnimationState` indices are strictly guarded by `Open==0` closures.

---
