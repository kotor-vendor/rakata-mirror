# UTD Format (Door Blueprint)

**Description**: The Door (`.utd`) blueprint defines interactive pathways on a level map. Beyond acting as physical barriers or transitions between areas, doors house lock mechanics, trap configurations, script hooks, and basic visual states (open, destroyed, jammed).

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.utd` |
| **Magic Signature** | `UTD ` / `V3.2` |
| **Type** | Door Blueprint |
| **Rust Reference** | [View `rakata_generics::Utd` in Rustdocs](/rakata/api/rakata_generics/utd/) |

### Field Schema

The format's field families, as an orientation before the full list.

| Category | Covers | Representative fields |
|---|---|---|
| **Core Identity & Geometry** | What the door looks like, its faction, and the text displayed when targeted | `Appearance`, `TemplateResRef`, `LocName` |
| **Lock & Trap Mechanics** | Whether the door is locked, which key opens it, and the rules for attached traps | `Locked`, `KeyName`, `TrapType`, `DisarmDC` |
| **Transition Pathways** | The linked destination used when the door acts as a loading zone to another area | `LinkedTo`, `LinkedToFlags` |
| **Behavioral Hooks** | The scripts that run when a player opens, destroys, or fails to unlock the door | `OnOpen`, `OnFailToOpen`, `OnMeleeAttacked` |

Every label the schema declares is tabulated at [the end of this page](#every-label-the-schema-declares), generated from the schema rather than written by hand.

### Engine Audits & Decompilation

The following information documents the engine's exact load sequence and field requirements for `.utd` files mapped from `swkotor.exe`. 

*Read from the shared field-reading routine `CSWSDoor::LoadDoor` at `0x0058a1f0`; see "Save versus Template Load Paths" below for the actual top-level dispatcher in `swkotor.exe`. **Provenance: derived, not attested.** The rows below have not been separately re-derived, so they sit on the [reverse-engineering queue](../index.md#provenance).*

#### The load path
The engine processes a Door structurally by mapping its sub-fields into distinct operational constraints.
| Domain | Sub-fields Evaluated | Purpose |
|---|---|---|
| **Scales & State** | 22 | Reads the physical health, visual appearance, and base traits determining whether the door is locked or indestructible. |
| **Hooks** | 15 | Attaches custom event scripts that fire when the door is opened, forced, unlocked, or trapped. |
| **Mechanical** | 9 | Configures the lock difficulty tiers and the specific skill hurdles required to detect and disarm any attached traps. |
| **Transitions** | 4 | Links the door strictly to another area (`.are`), turning it into a physical loading screen transition node. |

#### Save versus Template Load Paths

A single `UseTemplates` flag, forwarded from the area loader, decides how a door's fields are populated. The branch point is `CSWSDoor::LoadDoorExternal` (`0x0058c5f0`); `LoadDoor` (`0x0058a1f0`) is the shared field-reading routine both branches call.

| `UseTemplates` | What happens |
|---|---|
| clear | `LoadDoorExternal` calls `LoadDoor` on the door's full instance snapshot out of the savegame. Every field is already in that struct. |
| set | `LoadDoorExternal` calls `CSWSDoor::LoadFromTemplate` (`0x0058b468`), which reads `TemplateResRef`, opens the blueprint, and calls the same `LoadDoor` against it. |

**Four instance-only fields are overlaid back afterward** on the template path, because a blueprint does not know which instance it belongs to: `TransitionDestin`, `LinkedTo`, `LinkedToFlags` and `LinkedToModule`. (`TransitionDestin` is the on-disk 16-byte-truncated label for what the engine's own source calls `TransitionDestination`.)

The overlay is unconditional whenever the template branch is taken and the blueprint load succeeds. The only way to skip it is for the blueprint load to fail on an empty or unresolvable `TemplateResRef`, which aborts the whole door load rather than just the overlay.

`LoadDoor` makes no distinction between callers, so on a templated door `TransitionDestin` genuinely is read off the blueprint and then immediately overwritten. A hand-authored `.utd` carrying it is read and discarded the same way.

##### Both paths start from the same constructed object

`CSWSArea::LoadDoors` allocates every placed door and runs `CSWSDoor`'s real constructor before it inspects `UseTemplates` at all. There is no lighter-weight allocation for a save-restored door that skips the constructor's seeding.

So **an absent script hook on a save-restored door resolves to `"default"`, and absent trap settings resolve to the constructed values** documented below (`TrapType` `0xFF`, `TrapDetectable`/`TrapDisarmable`/`TrapOneShot` `1`, `TrapFlag`/`TrapDetectDC`/`DisarmDC` `0`) identically on both paths.

##### `Tag` has instance-only stakes and is not overlaid

`LoadDoor` holds the only `Tag` read in the whole door-load call graph, so on a templated door `Tag` comes from the blueprint like `Appearance` or `HP`, and nothing re-reads it from the placed instance.

**That is a real gap in the overlay mechanism.** Several doors sharing one blueprint would share one `Tag`, breaking any script targeting a door by tag.

It does not bite in practice, because the convention works around it: every door instance in a full install carries a distinct `TemplateResRef`, one blueprint per placed door. The mechanism is templated; the authoring is not.

This isn't a door-specific quirk: every templated GIT object type behaves identically. See [GIT's "The Blueprint's `Tag` Always Wins"](git.md#the-blueprints-tag-always-wins) for the general pattern across Placeables, Triggers, Sounds, Stores, Encounters, Creatures, and Items.

#### Rules the engine enforces
The `CSWSDoor` parser natively guarantees strict state adjustments upon parsing. 

| Engine Rule | Runtime Behavior |
|---|---|
| **Appearance Truncation** | The engine reads `Appearance` as a 32-bit integer but forcefully truncates it to a single byte. Any ID above `255` automatically wraps to 0 and breaks the physical door model. |
| **Static Enforcement** | If the door is marked `Static`, the engine automatically forces `plot = 1`. This safely guarantees that static level architecture cannot be destroyed by players. |
| **Trap Hook Fallback** | If the `OnTrapTriggered` script is left empty, set to null, or literally named `"default"`, the engine pulls the default standard script from `traps.2da` instead. |
| **HP Synchronization** | `CurrentHP` is clamped against the door's maximum `HP`, but only on the template load path. A direct savegame load takes the raw saved `CurrentHP` value with no clamp applied. |
| **No Other Omissions** | Aside from the Portrait fork below, the save routine writes every door field unconditionally. No other door field is ever left out of a vanilla save. |

##### The portrait fork, and why the fully-absent case still lands on `0x22E`

`PortraitId` selects between two branches:

| `PortraitId` | Behaviour |
|---|---|
| `0` | Hardcoded to `0x22E`. |
| `< 0xFFFE` | The ID is used and the `Portrait` resref is dead data. |
| `>= 0xFFFE` | The `Portrait` resref is consulted instead. |

**An absent `PortraitId` defaults to `0xFFFF`**, matching UTC, UTT and UTP. Doors have a single read site in `LoadDoor`, shared by both callers, so that is the only default rather than a save-path-specific one.

`0xFFFF` lands on the string branch. **But an absent `Portrait` then defaults to an empty resref, and an empty resref routes into the same hardcoded-portrait call with the same `0x22E` argument.** So a door missing both fields reaches `0x22E` anyway, by the string branch's fallback rather than by the ID default diverging from its siblings.

#### Absent-field defaults

Every read goes through a `CResGFF::ReadField*` call taking a fallback argument. That fallback is either **the object's own current member**, a true carry-over from whatever the constructor set, or **a fresh literal at the read site** that ignores the member. The two are indistinguishable from the resulting value, so each field is listed with which mechanism applies.

> [!NOTE]
> **`traps.2da` columns differ by object type**
> A door or placeable reads its default trap script from **`MineScript`**, where a trigger reads **`TrapScript`**. Doors and placeables also take their disarm and detect DCs from their own GFF fields rather than from the table's `DisarmDCMod` and `DetectDCMod`, which only triggers consult. See [UTT](utt.md) for the trigger side.

**All 15 script hooks default to the literal string `"default"`, not an empty resref.** The `CSWSDoor` constructor loops over every script slot -- `OnClosed`, `OnDamaged`, `OnDeath`, `OnDisarm`, `OnHeartbeat`, `OnLock`, `OnMeleeAttacked`, `OnOpen`, `OnSpellCastAt`, `OnTrapTriggered`, `OnUnlock`, `OnUserDefined`, `OnClick`, `OnFailToOpen`, `OnDialog` -- assigning that literal, and every hook read carries it over.

That is the mechanism behind the `OnTrapTriggered` fallback above: an absent hook *becomes* `"default"`, so the engine is not special-casing three spellings of empty. The other 14 have no secondary lookup and keep the resref `"default"`, which resolves to nothing unless a module ships an `.ncs` by that exact name.

##### `TrapType`

**Its absent default is the sentinel `0xFF` (255), not `0`, and it can chain into an out-of-range lookup.** Combined with the `OnTrapTriggered`-absent-becomes-`"default"` carry-over above: a door missing both `TrapType` and `OnTrapTriggered` ends up looking up row `255` of `traps.2da`, which almost certainly doesn't exist in vanilla data. That's an out-of-range 2DA lookup, not a clean "no trap configured" state -- worth a lint rule of its own, distinct from the already-flagged `OnTrapTriggered` fallback.

##### `Lockable`, `HP`, and the three fresh literals

**`Lockable` defaults to `0` -- a door is not lockable unless the file says so.** Same carry-over mechanism as most fields here (constructor sets `lockable = 0`), but worth calling out explicitly since "lockable by default" is the more intuitive assumption for a door.

**`HP` (maximum) carries over a constructed default of `1`, not `0`.** A freshly constructed door object nominally has 1 hit point before any GFF read touches it; an absent `HP` field leaves it there.

**`Hardness`, `Static`, and `LoadScreenID` use a fresh literal `0`, not carry-over -- distinct mechanism, same value.** Where most numeric fields on this page pass the object's current member as the read's fallback, these three pass a hardcoded `0` regardless of what the constructor set (which also happens to be `0` for `Hardness`/`Static`, so the observable value is identical either way -- only the mechanism differs, and it would matter if the constructed defaults ever diverged from `0`).

##### `Plot` and `Invulnerable`

**They are entangled, and the gate is unresolved.** `LoadDoor` reads a field named `"Invulnerable"` first, then conditionally reads `"Plot"`, which can overwrite the first result. Both use the same carry-over fallback (`this->object.plot`, constructed `0`).

The condition gating that second read traces to a stack value with no discoverable prior write in `LoadDoor` or either known caller. *(Provenance: **not traced** -- looked and could not settle it.)*

Whichever branch fires, both reads share a fallback, so **an absent `Plot` and an absent `Invulnerable` both resolve to `0`** -- unless `Static` is true, which forces `1` per the rule above. Note that `Invulnerable` is not part of the documented UTD schema and the toolset does not write it, but the engine reads it if a file supplies one.

##### `OpenState`

**It carries an override that never fires in practice.** The field carries over from a constructed `0`, and the result then feeds a check that can force a hardcoded `3`, gated on an internal flag the constructor sets to `1` and nothing in `LoadDoor` resets. Under the normal construct-then-load flow the override cannot fire, so an absent `OpenState` resolves to `0`. It is recorded in case some unexamined path clears that flag first.

##### The ordinary carry-overs

Carry-over from the constructor:

| Constructed value | Fields |
|---|---|
| `0` | `Faction`, `GenericType`, `AutoRemoveKey`, `KeyRequired`, `OpenLockDC`, `CloseLockDC`, `SecretDoorDC`, `Fort`, `Ref`, `Will`, `DisarmDC`, `TrapDetectDC`, `TrapFlag`, `Min1HP`, `Locked` (unlocked) |
| `0.0` | `Bearing` |
| `1` (true) | `TrapDetectable`, `TrapDisarmable`, `TrapOneShot` |

Fresh literal at the read site rather than carry-over, with the same practical value: `LocName` and `Description` to an empty localized string, `Conversation` to an empty resref, and `Tag` to an empty string, the one string field routed through `SetTag`.

#### Fields the engine never reads
What a *writer* should do with each is a separate question, and it has four possible answers: see [the engine ignores this is not you may leave it out](../index.md#the-engine-ignores-this-is-not-you-may-leave-it-out).

| Finding Type | Explanation |
|---|---|
| **Legacy Engine Artifacts** | Confirmed by full-text search of `LoadDoor`'s decompiled body: exactly seven fields are never read anywhere in the function, and this is the complete list, not a sample -- `AnimationState`, `NotBlastable`, `OpenLockDiff`, `OpenLockDiffMod`, `Comment`, `Interruptable`, `PaletteID`. Whatever storage (if any) the struct carries for these stays at whatever the constructor set, regardless of on-disk GFF content. |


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

### Every label the schema declares

Generated from the schema, so no label can be quietly left out. [How to read these tables](index.md#reading-the-field-tables).

{{#include ../../../generated/utd-fields.md}}
