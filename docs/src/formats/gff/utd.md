# UTD Format (Door Blueprint)

**Description**: The Door (`.utd`) blueprint defines interactive pathways on a level map. Beyond acting as physical barriers or transitions between areas, doors house lock mechanics, trap configurations, script hooks, and basic visual states (open, destroyed, jammed).

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.utd` |
| **Magic Signature** | `UTD ` / `V3.2` |
| **Type** | Door Blueprint |
| **Rust Reference** | [View `rakata_generics::Utd` in Rustdocs](/rakata/api/rakata_generics/utd/) |

### Data Model Structure

Rakata maps a Door into the `rakata_generics::Utd` struct. The struct's Rustdocs document every field's binary schema and GFF mapping; the table below is the high-level anatomy.

| Category | Covers | Representative fields |
|---|---|---|
| **Core Identity & Geometry** | What the door looks like, its faction, and the text displayed when targeted | `Appearance`, `TemplateResRef`, `LocName` |
| **Lock & Trap Mechanics** | Whether the door is locked, which key opens it, and the rules for attached traps | `Locked`, `KeyName`, `TrapType`, `DisarmDC` |
| **Transition Pathways** | The linked destination used when the door acts as a loading zone to another area | `LinkedTo`, `LinkedToFlags` |
| **Behavioral Hooks** | The scripts that run when a player opens, destroys, or fails to unlock the door | `OnOpen`, `OnFailToOpen`, `OnMeleeAttacked` |

`rakata-lint` validates these fields against the engine constraints documented below.


### Engine Audits & Decompilation

The following information documents the engine's exact load sequence and field requirements for `.utd` files mapped from `swkotor.exe`. 

*(Decompilation logic for this section was entirely audited and verified via native Ghidra pipeline against `swkotor.exe`, explicitly pulling from the primary dispatcher `CSWSDoor::LoadDoor` at `0x0058a1f0`.)*

#### Structural Load Phasing

The engine processes a Door structurally by mapping its sub-fields into distinct operational constraints.
| Domain | Sub-fields Evaluated | Purpose |
|---|---|---|
| **Scales & State** | 22 | Reads the physical health, visual appearance, and base traits determining whether the door is locked or indestructible. |
| **Hooks** | 15 | Attaches custom event scripts that fire when the door is opened, forced, unlocked, or trapped. |
| **Mechanical** | 9 | Configures the lock difficulty tiers and the specific skill hurdles required to detect and disarm any attached traps. |
| **Transitions** | 4 | Links the door strictly to another area (`.are`), turning it into a physical loading screen transition node. |

#### Save versus Template Load Paths

A single `UseTemplates` flag, forwarded down from the area loader, decides how a door's fields get populated on load. When the flag is clear, the engine reads the door's full instance snapshot directly out of the savegame; every field is already sitting in that struct. When the flag is set, the engine instead reads `TemplateResRef` and opens the referenced `.utd` blueprint, loading the door fresh from that blueprint struct. Because a blueprint has no idea which specific instance it belongs to, four instance-only fields -- `TransitionDestination`, `LinkedTo`, `LinkedToFlags`, and `LinkedToModule` -- are overlaid back onto the freshly-loaded door from the original save instance immediately afterward.

#### Core Structural Findings
The `CSWSDoor` parser natively guarantees strict state adjustments upon parsing. 

| Engine Rule | Runtime Behavior |
|---|---|
| **Appearance Truncation** | The engine reads `Appearance` as a 32-bit integer but forcefully truncates it to a single byte. Any ID above `255` automatically wraps to 0 and breaks the physical door model. |
| **Static Enforcement** | If the door is marked `Static`, the engine automatically forces `plot = 1`. This safely guarantees that static level architecture cannot be destroyed by players. |
| **Portrait Shadowing** | If `PortraitId` is `0`, the engine hardcodes it to `0x22E`. If `PortraitId` is `< 0xFFFE`, the engine completely ignores the `Portrait` string ResRef and relies entirely on the ID. Any value in the `Portrait` ResRef field is treated as dead data. |
| **Trap Hook Fallback** | If the `OnTrapTriggered` script is left empty, set to null, or literally named `"default"`, the engine pulls the default standard script from `traps.2da` instead. |
| **HP Synchronization** | `CurrentHP` is clamped against the door's maximum `HP`, but only on the template load path. A direct savegame load takes the raw saved `CurrentHP` value with no clamp applied. |
| **No Other Omissions** | Aside from the Portrait/PortraitId fork above, the save routine writes every door field unconditionally. No other door field is ever left out of a vanilla save. |

#### Legacy & Ignored Data

| Finding Type | Explanation |
|---|---|
| **Legacy Engine Artifacts** | 7 explicitly mapped template structures (like `AnimationState`, `NotBlastable`, `OpenLockDiff`) are *Neverwinter Nights* legacy dependencies inherently ignored by the K1 parser. |


---

### Implemented Linter Rules (Rakata-Lint)

#### Phase 1 (intra-resource, no context)

Implemented under `rakata_lint::rules::utd`.

1. **UTD-001 (Static Parity):** Warns when `Static=true` but `Plot=false`; the engine forces Plot to true at runtime.
2. **UTD-002 (HP Bounds):** Errors when `CurrentHP > HP`; the engine clamps to `HP` on template load.
3. **UTD-003 (Portrait Shadowing):** Warns when `PortraitId < 0xFFFE` and `Portrait` resref is set; the resref is ignored at runtime.

#### Phase 2 (range / 2DA / resref existence, requires `LintContext`)

Implemented under `rakata_lint::rules::utd_range`.

4. **UTD-004 (Generic Door Type Bounds):** Errors when `GenericType` does not resolve to a row in `genericdoors.2da`; engine renders missing model.
5. **UTD-005 (Portrait Bounds):** Errors when `PortraitId` (when not the `0xFFFE` "use string Portrait" sentinel) does not resolve to a row in `portraits.2da`.
6. **UTD-006 (Resref Existence):** Warns when `Conversation` (.dlg), `Portrait` (.tga), or any of the 15 `On*` script hooks (.ncs) does not resolve in the configured resource sources. `LinkedToModule` (area transition) is deferred to Phase 3.

#### Pending

- **Appearance Truncation:** Flags legacy `Appearance` (u32) values above 255 (engine truncates to a single byte).
- **Trap Hook Fallback Detection:** Scans for empty / null / literally-named `"default"` `OnTrapTriggered` references that silently invoke the `traps.2da` fallback.
- **Portrait Zero Hardcode:** Detects `PortraitId == 0` mappings since the engine hardcodes lookup to `0x22E`.

---

