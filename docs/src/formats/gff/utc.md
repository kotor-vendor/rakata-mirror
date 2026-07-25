# UTC Format (Creature Blueprint)

**Description**: The Creature (`.utc`) blueprint format defines the attributes, stats, and behavior of all in-scene NPCs and monsters. It covers a creature's identity, class/level, appearance, equipment, and event scripts. Because they hold so much state, Creatures are one of the most dynamic and memory-heavy templates processed by the Odyssey Engine.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.utc` |
| **Magic Signature** | `UTC ` / `V3.2` |
| **Type** | Creature Blueprint |
| **Rust Reference** | [View `rakata_generics::Utc` in Rustdocs](/rakata/api/rakata_generics/utc/) |

### Data Model Structure

Rakata maps a Creature into the `rakata_generics::Utc` struct. The struct's Rustdocs document every field's binary schema and GFF mapping; the table below is the high-level anatomy.

| Category | Covers | Representative fields |
|---|---|---|
| **Core Statistics** | The base stats that define the creature's physical capabilities | `Strength`, `Dexterity`, `HitPoints` |
| **Identity & Graphics** | Who the creature is and which 3D model it uses | `Tag`, `Appearance_Type`, `Conversation` |
| **Class & Skill Progression** | The creature's level, classes, and skills | `ClassList`, `SkillList` |
| **Combat Capabilities** | The feats and Force powers the creature can use | `FeatList`, `SpellList` |
| **Inventory & Equipment** | The items the creature spawns with, both equipped gear and inventory drops | `Equip_ItemList`, `ItemList` |
| **Event Hooks** | The behavior scripts that fire when the creature reacts to the world, such as taking damage or noticing an enemy | `OnNotice`, `OnDamaged` |

`rakata-lint` validates these fields against the engine constraints documented below.


### Engine Audits & Decompilation

The following documents the engine's exact load sequence and field requirements for `.utc` files mapped from `swkotor.exe`.

*(Documented from Ghidra decompilation of `swkotor.exe`, pulling from `CSWSCreatureStats::ReadStatsFromGff` at `0x005afce0` and its save-side counterpart `CSWSCreatureStats::SaveStats` at `0x005b1b90`.)*

#### Structural Load Phasing

| Function | Size | Behavior |
|---|---|---|
| `ReadStatsFromGff` | 7835 B | The massive initial pass that parses 57 basic creature scalars including strength, dexterity, and physical appearance. |
| `LoadCreature` | -- | Sets up how the creature physically sits in the world, handling their stealth states, collision size, and idle animations. |
| `ReadScriptsFromGff` | -- | Attaches all the custom event scripts that fire when the creature notices an enemy, takes damage, dies, or simply stands around (heartbeat). |
| `ReadItemsFromGff` | -- | Pulls all loot into memory, structuring items specifically into equipped slots, the backpack, or dropping them entirely if a creature spawns dead. |
| `ReadSpellsFromGff` | -- | Specifically extracts the list of any Force powers or combat feats the creature is allowed to use. |

> [!NOTE]
> **Zeroed Data Elements**
> Legacy structures referencing `Tail` and `Wings` are explicitly hardcoded to `0` during parsing and completely bypassed by the binary loader. This isn't merely inert legacy data, though: `SaveStats` still writes both fields out unconditionally on every save. Whatever values a creature's tail or wings hold in a save file are silently discarded the moment it's loaded back in, a genuine round-trip loss rather than a "never populated" field.

#### Core Structural Findings

The engine strictly validates parameters when loading a `.utc` file. Improper formatting will trigger some of KOTOR's most notorious game crashes.

> [!WARNING]
> **Understanding Fatal Crash Codes (`0x5fX`)**
> When the game engine parses a file and hits an invalid stat, it completely aborts loading. Instead of recovering gracefully, the engine deliberately triggers a fatal crash to your desktop and returns a specific hexadecimal error code (e.g., `0x5f7` or `0x5f4`). The rules below track the specific scenarios where the game will crash.

| Engine Rule | Runtime Behavior |
|---|---|
| **Class Limits** | The engine expects a strict limit of 2 discrete class types. Providing duplicate class configuration completely crashes the game (Engine Error `0x5f7`). |
| **Race Bounds** | The engine compares `Race` against the compiled row count of `racialtypes.2da`. Exceeding this boundary fatally crashes the map loader (Engine Error `0x5f4`). |
| **Saves Calculation** | Pre-computed saving throws (`SaveWill`, `SaveFortitude`) in the `.utc` file are completely ignored dead data. The engine overrides them exclusively by reading `willbonus` and `fortbonus`. |
| **Perception Faults** | A non-PC `PerceptionRange` initiates a read against `appearance.2da` for `PERCEPTIONDIST`. Failing to resolve this distance fails the entire creature load (Engine Error `0x5f5`). |
| **Movement Fallbacks** | If a unique `MovementRate` isn't declared, the engine logic falls back directly to default `WalkRate` parameters. |
| **Hard Clamping** | The engine strictly limits specific numeric bounds upon load: `Gender` is clamped structurally at a maximum of `4`, and `GoodEvil` is fiercely clamped so that it cannot exceed `100`. |
| **Appearance Shifting** | If `Appearance_Head` is `0`, the engine overrides it to `1` to prevent rendering bugs. |

#### Save-Game Snapshot Fields

A creature serialized into a save game carries live runtime state that a static `.utc` blueprint does not. The save writer (`CSWSCreatureStats::SaveStats`, the counterpart to `ReadStatsFromGff`) emits these alongside the template fields. They appear on the creature structs inside a save's module `GIT` (`UseTemplates = 0`); see the [Save Game Deep Dive](../../internals/save_deep_dive.md).

| Field(s) | Meaning |
|---|---|
| `CurrentHitPoints`, `MaxHitPoints`, `PregameCurrent` | Live and computed HP, distinct from the template's base `HitPoints`. |
| `ForcePoints`, `CurrentForce`, `MaxForcePoints` | Live and computed Force-point pool. |
| `RefSaveThrow`, `WillSaveThrow`, `FortSaveThrow` | Computed saving-throw totals (base + ability modifier + active effects). Distinct from the template's ignored `SaveWill` / `SaveFortitude` dead fields. |
| `ArmorClass` | Computed AC snapshot. |
| `Experience`, `Gold` | Runtime progression. |
| `AIState`, `NotReorienting` | Runtime behaviour and orientation state. |
| `MClassLevUpIn` | Multiclass level-up bookkeeping (`class_count - 1`). |

Combat state (the active combat round and equipped-weapon data) is written separately through `CCombatInformation::SaveData`. The class/skill/feat/power progression is written by `SaveClassInfo` and reflects the creature's *current* leveled state, which for a played character diverges from the blueprint.

##### Write-Only Fields

A handful of the fields in the table above look like round-trip state but are, in practice, one-way: `SaveStats` writes `MClassLevUpIn`, `RefSaveThrow`, `WillSaveThrow`, `FortSaveThrow`, `ArmorClass`, `MaxHitPoints`, and `PregameCurrent` unconditionally on every save, but `ReadStatsFromGff` has no matching read for any of them. `Tail` and `Wings` belong to the same write-only family; see the note above. These aren't all the same *kind* of write-only field, though.

`MaxHitPoints`, `ArmorClass`, `RefSaveThrow`, `WillSaveThrow`, and `FortSaveThrow` are write-only by design, not by omission: `SaveStats` writes each of them straight from a live getter (the same getters that combat rolls and UI displays call at runtime), and every input those getters need is already restored earlier in the same load. Max HP comes from a live computation over the creature's class levels and Constitution modifier (or, for non-PC creatures, from the template's own `HitPoints` field). Armor class comes from per-class armour-bonus tables, the natural-AC field, the restored Dexterity modifier, feat bonuses, and the creature's active effect list (which is reapplied as the last step of `LoadCreature`). Each saving throw comes from the class/feat-derived base, the ability modifier, the active effect bonus, and a separate permanent-bonus byte that *is* read back under a different, lowercase field name (`willbonus`/`fortbonus`/`refbonus`, distinct from the capitalized totals). So none of these five fields carry state the engine fails to restore; they're recomputed snapshots taken for external tooling, and the actual inputs all round-trip through other fields.

`MClassLevUpIn` and `PregameCurrent` are the genuine dead writes. Neither has a reader anywhere in the binary, including the character-generation export path (`SaveCharGenCreature`) that also writes both -- there's no corresponding loader for either field at all. `class_count`, which `MClassLevUpIn` supposedly bookkeeps, is instead derived directly from the length of the restored `ClassList` on every load, so the write is inert rather than a round-trip loss: nothing depends on it. `PregameCurrent` behaves as a continuously-refreshed current-HP mirror at save time despite its "pregame" name, but nothing ever reads it back on any load path found.

##### Gold: An Asymmetric Read Gate, by Design

`Gold` is written unconditionally by `SaveStats`, but `ReadStatsFromGff` only reads it back when the creature is not currently a member of the active party. This isn't a rare edge case; it fires on every ordinary single-player load. The flag in question is the same one `SetInParty` maintains, and it's what the creature's gold accessors check to decide whether "this creature's gold" means its own private ledger or the party's shared pool (`PT_GOLD` in [`partytable.res`](../save/partytable.md)).

The asymmetry is deliberate, not a bug. `SaveCreature` briefly clears the in-party flag around its call into `SaveStats`, specifically so the gold accessor writes the creature's own frozen personal value rather than the live shared pool, then restores the flag afterward. Party members' `.utc`-shaped save blocks each carry their own snapshot this way, all with the party flag temporarily cleared for the write. `ReadStatsFromGff`'s gate is the load-side half of that same design: on a save load, the party's authoritative gold value comes from `PARTYTABLE.res`'s `PT_GOLD` field, not from any individual party member's `Gold` field, so the gate stops each party member's independently-saved personal snapshot from clobbering the shared pool as their save blocks load one after another. A creature that was never a party member (an ordinary NPC, a merchant, a corpse) has the flag clear throughout and its `Gold` field round-trips normally.

##### DetectMode: A Genuine Round-Trip Bug

Unlike the write-only fields above, `DetectMode` looks like it should round-trip and doesn't, and this one reads like an honest bug rather than a design choice. `SaveCreature` writes the live detect-mode value faithfully. On load, `LoadCreature` reads a `DetectMode` byte from the save struct just to advance past it; the value is never assigned to anything. Every creature's detect mode is instead reset to `1` by construction-time logic that runs identically regardless of what the save contained. The net effect: whatever detect mode a creature had at save time is thrown away, and every restored creature comes back at detect mode `1`. This is an engine quirk to be aware of, not something `rakata` should "correct" on read; the on-disk value is real and byte-accurate, the engine's own loader simply never consumes it.

##### JoiningXP: Only Restored on Fresh Spawns

`JoiningXP` shares the same shape as the `DetectMode` bug. `SaveCreature` writes it on every save, but only `LoadFromTemplate` (the fresh-spawn path used for template-based creatures) reads it back. `LoadCreature`, the loader used for ordinary save-game continuation, never reads `JoiningXP` at all, so it silently resets to `0` every time a save is reloaded.

##### Structural Fields Written Only When Live

`FollowInfo` (party-follow state) and `ExpressionList` (listen/expression data) are only written by `SaveCreature` when the corresponding live pointer or list is actually populated. Their absence from a save isn't a defaults question so much as a statement that there was no runtime state to save in the first place; on load, an absent struct just means that piece of party-follow or listen-data state stays unallocated.

A few more fields depend on runtime conditions at save time rather than always being present:

| Field(s) | Emitted when | Absent on load resolves to |
|---|---|---|
| `PM_Appearance` | `PM_IsDisguised == 1` | `0`; the loader only attempts the read at all if `PM_IsDisguised` decoded true |
| `CombatRoundData` contents | Combat was mid-round at save time | The struct header is always present, but `SaveStats` itself has no writer counterpart for this data at all; it's the outer `SaveCreature` that writes the struct shell, and whether the roughly two dozen combat-round scalars inside it were actually populated depends entirely on whether the game happened to be captured mid-round |
| `EffectList`, `VarTable`, `SWVarTable`, `ActionList` | List/struct headers are always written; contents reflect however many entries currently exist | Empty containers simply restore no effects, script variables, or queued actions |

As a minor aside: the per-level and per-class known-spell lists are always labelled `KnownList0` / `KnownRemoveList0` in the GFF, literally suffixed with the digit zero rather than substituting the level or class index. Reader and writer agree on this, so it's internally consistent rather than a bug, just an oddity worth knowing if you're ever diffing raw GFF structs by hand.

#### Legacy & Ignored Data

| Finding Type | Explanation |
|---|---|
| **Legacy Engine Artifacts** | A staggering 17 `.utc` fields (such as `Morale`, `SaveWill`, `BlindSpot`, `PaletteID`) present in older files are actually *Neverwinter Nights* superset metrics that the K1 engine natively ignores. |

#### Vanilla Data Anomalies

Corpus surveys of the K1 GOG `.utc` set surface two anomalies in the `SpecAbilityList` field. Both are vanilla data quirks rather than decoder bugs; the structural reader represents them faithfully.

##### Stacked `SpecAbilityList` entries on the Bastila variants

Six Bastila `.utc` templates (`bastila00c`, `p_bastilla`, `p_bastilla001`, `p_bastilla003`, `p_bastilla005`, `p_bastilla006`) each carry **99 identical entries** of `Spell = 52` (`SPECIAL_ABILITY_BODY_FUEL`) in their `SpecAbilityList`. The engine's loader (the `SpecAbilityList` block of `CSWSCreatureStats::ReadStatsFromGff` at `0x005afce0`) walks each list element and unconditionally appends `(Spell, SpellFlags, SpellCasterLevel)` to the in-memory `special_abilities_` array; there is no deduplication step. Each of the 99 entries occupies its own array slot with independent `SpellFlags` and `SpellCasterLevel`, so the stacking is faithfully preserved at runtime.

The loop iteration count itself is taken from `CResGFF::GetListCount` masked down to a single byte, so any UTC with more than 255 `SpecAbilityList` entries would have its tail silently truncated at load. Bastila's 99 sits comfortably below that cap.

##### Out-of-range `Spell` id on the `partymember` template

The `partymember.utc` template references `Spell = 299`. Vanilla K1 `spells.2da` has 132 rows (`0`–`131`), so `299` does not resolve to any row. The `SpecAbilityList` loader does **not** validate `Spell` against `spells.2da` at load time; the value is stored verbatim in the in-memory entry. `spells.2da` is itself read into a per-row struct array sized exactly to `row_count` (`CSWClass::LoadSpellsTable` at `0x005be4c0`), so a use-time lookup of `Spell = 299` indexes past the end of that array. The realised behaviour depends on heap layout at runtime and is not deterministic from the load path alone.

Both anomalies are candidate targets for future Phase 2 / Phase 3 UTC lint rules (e.g., "`SpecAbilityList[].Spell` must resolve to a row in `spells.2da`"; optionally "warn on stacked-duplicate `SpecAbilityList` entries unless explicitly whitelisted as a known vanilla pattern").

---

### Implemented Linter Rules (Rakata-Lint)

#### Phase 1 (intra-resource, no context)

Implemented under `rakata_lint::rules::utc`.

1. **UTC-001 (Appearance Correction):** Warns when `Appearance_Head == 0`; the engine forces this to 1 at runtime.
2. **UTC-002 (Class Limit):** Warns when more than 2 entries appear in `ClassList`; the engine ignores classes beyond the second.
3. **UTC-003 (Class Duplications):** Errors when duplicate class IDs exist in `ClassList`; causes a fatal engine crash (`0x5f7`) on load.
4. **UTC-004 (Dead Save Fields):** Informs when `SaveWill` or `SaveFortitude` are populated; the engine reads `willbonus`/`fortbonus` instead.
5. **UTC-005 (Gender Clamp):** Warns when `Gender > 4`; the engine clamps to a maximum of 4.
6. **UTC-006 (GoodEvil Clamp):** Warns when `GoodEvil > 100`; the engine clamps to a maximum of 100.
7. **UTC-007 (Toolset / Legacy Fields):** Informs when any of `Comment`, `Morale*`, `PaletteID`, `BodyVariation`, `TextureVar`, `BlindSpot`, `MultiplierSet`, `NoPermDeath`, `IgnoreCrePath`, `Hologram`, `WillNotRender`, or `LawfulChaotic` are set; never read by the K1 engine.

#### Phase 2 (range / 2DA / resref existence, requires `LintContext`)

Implemented under `rakata_lint::rules::utc_range`.

8. **UTC-008 (Race Bounds):** Errors when `Race` does not resolve to a row in `racialtypes.2da`; engine crash `0x5f4` on load.
9. **UTC-009 (Class Bounds):** Errors when any `ClassList[].Class` does not resolve to a row in `classes.2da` (or is negative); engine load failure.
10. **UTC-010 (Appearance Bounds):** Errors when `Appearance` does not resolve to a row in `appearance.2da`; engine renders missing model.
11. **UTC-011 (Portrait Bounds):** Errors when `PortraitId` (when not the `0xFFFE` "use string Portrait" sentinel) does not resolve to a row in `portraits.2da`.
12. **UTC-012 (Resref Existence):** Warns when `Conversation` (.dlg), `Portrait` (.tga), any of the 14 `Script*` hooks (.ncs), `Equip_ItemList[i].EquippedRes` (.uti), or `ItemList[i].InventoryRes` (.uti) does not resolve in the configured resource sources.

---

