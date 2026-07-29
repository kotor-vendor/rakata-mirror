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
> `Tail` and `Wings` are stronger than "bypassed": `ReadStatsFromGff` never looks them up in the GFF struct at all -- there's no `ReadFieldBYTE` call for either label anywhere in the function. Instead it performs a flat, unconditional assignment of `0` to both members, overwriting whatever the object already held, regardless of whether the file even contains the fields. This is identical on the `.utc` blueprint path (`LoadFromTemplate`) and the save-instance path (`LoadCreature`) -- both call the same `ReadStatsFromGff`, with no branch anywhere in it that distinguishes the two callers. This isn't merely inert legacy data, though: `SaveStats` still writes both fields out unconditionally on every save. Whatever values a creature's tail or wings hold in a save file are silently discarded the moment it's loaded back in, a genuine round-trip loss rather than a "never populated" field.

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

Combat state (the active combat round and equipped-weapon data) is written separately through `CCombatInformation::SaveData` (`0x00550f30`; read back by `CCombatInformation::LoadData` at `0x00552350`). The class/skill/feat/power progression is written by `SaveClassInfo` (`0x005aec90`) and reflects the creature's *current* leveled state, which for a played character diverges from the blueprint. `SaveClassInfo` is a genuine member of `CSWSCreatureStats` itself, confirmed against the binary's own class layout; `CCombatInformation` is a separate class with no members in common with `CSWSCreatureStats`, reached through a nested object the creature owns rather than through inheritance.

##### Does `CSWSCreatureStats` name the whole shared block?

Short answer: no. `ReadStatsFromGff` reads the bulk of a creature's identity, six abilities, HP/FP pools, appearance and portrait fields, faction, challenge rating, AI state, and perception range directly inline, plus `ClassList`/`LvlStatList` inline too -- no separate "read class info" delegate exists on the load side, even though the save side modularizes the equivalent work into `SaveClassInfo`. The two structured exceptions on load are `CombatRoundData`, delegated to `CSWSCombatRound::LoadCombatRound`, and the nested `CombatInfo` struct, delegated to `CCombatInformation::LoadData`.

That accounts for a large, coherent chunk of the 86-field shared set, but not all of it. A comparable amount lives one level up, owned directly by `CSWSCreature::SaveCreature` / `CSWSCreature::LoadCreature` rather than by `CSWSCreatureStats`: `DetectMode`, `StealthMode`, `CreatureSize`, `IsDestroyable`, `IsRaiseable`, `DeadSelectable`, `AmbientAnimState`, `Animation`, `CreatnScrptFird`, `PM_IsDisguised`, `PM_Appearance`, `Listening`, the full set of `Script*` event-hook resrefs, position/orientation, `AreaId`, and `JoiningXP` are all read and written inline in those two functions, with no `CSWSCreatureStats` involvement at all. Scripts and items are handled by free functions, `ReadScriptsFromGff` and `ReadItemsFromGff`, that are not namespaced under any class in the binary; both are called from `LoadCreature`, not from `CSWSCreatureStats`. `FollowInfo` goes further still, delegated from `SaveCreature` to a fourth class, `CSWSCreaturePartyFollowInfo::Save`.

`PerceptionList` is the one field confirmed to split across classes in different directions: `ReadStatsFromGff` reads it, but `SaveCreature` writes it, directly and without delegating back to `CSWSCreatureStats`.

So `CSWSCreatureStats` is a real class boundary, not an invented one, and it does own everything under "Save-Game Snapshot Fields" above plus the class/skill/feat/power progression -- but the 86-field shared set as a whole spans at least four engine classes (`CSWSCreatureStats`, `CSWSCreature`, `CCombatInformation`, `CSWSCombatRound`, plus `CSWSCreaturePartyFollowInfo` for `FollowInfo`) and two unnamespaced free functions. No single engine name covers the whole set; a Rust type modelling the full shared block needs a `rakata`-invented name, not a borrowed one. One corner is left untraced: `CSWSObject::SaveObjectState` / `LoadObjectState` and `SaveListenData` / `LoadListenData` run at the tail of `SaveCreature` / `LoadCreature` and were not decompiled here, so there may be a further split at the base `CSWSObject` layer this pass didn't reach.

##### Write-Only Fields

Seven of the fields above look like round-trip state but are strictly one-way: `SaveStats` writes them on every save, and `ReadStatsFromGff` never reads a single one back. (`Tail` and `Wings` are in the same club; see the note above.) They're one-way for two very different reasons, though, and the difference matters if you're editing saves.

`MaxHitPoints`, `ArmorClass`, and the three saving-throw totals are *recomputed, not restored*. Each is written from a live getter (the same getters that combat rolls and UI displays call at runtime), and on load the engine simply rebuilds the number from inputs that already round-tripped:

| Snapshot total | Rebuilt on load from |
|---|---|
| `MaxHitPoints` | Class levels and the Constitution modifier (non-PC creatures: the template's own `HitPoints`) |
| `ArmorClass` | Per-class armour-bonus tables, natural AC, the Dexterity modifier, feat bonuses, and the active effect list (reapplied as the last step of `LoadCreature`) |
| `RefSaveThrow` / `WillSaveThrow` / `FortSaveThrow` | The class/feat base, the ability modifier, the effect bonus, and a permanent-bonus byte that *does* round-trip -- under the lowercase labels `refbonus` / `willbonus` / `fortbonus`, not the capitalized totals |

So editing any of these five totals in a save changes nothing; the engine derives the real numbers from the inputs in the right-hand column. The totals exist as convenience snapshots for external tooling, and no state is actually lost.

A corpus scan turns up capitalized variants of these labels -- `FortBonus`, `RefBonus`, `WillBonus` -- in a handful of `.utc` files, always holding `0`. These are dead by construction, not merely dead in practice: [GFF field-label lookup is case-sensitive](index.md), and the only literal strings `ReadStatsFromGff` ever constructs to search for are the lowercase `fortbonus`/`refbonus`/`willbonus` already documented above. A capitalized variant simply never matches during the field-lookup pass; it isn't found, read, discarded, or compared against anything. The same applies to `SubRace` versus the modeled `Subrace` -- the engine only ever looks up `Subrace`, so a `SubRace`-spelled field is unreachable regardless of what value it holds.

`MClassLevUpIn` and `PregameCurrent` are the genuine dead writes: no reader exists anywhere in the binary, not even in the character-generation export path (`SaveCharGenCreature`) that also writes them. The class count `MClassLevUpIn` supposedly bookkeeps is derived from the restored `ClassList`'s length instead, and `PregameCurrent` -- despite the name -- behaves as a continuously-refreshed current-HP mirror that nothing ever reads back.

##### Gold: Party Members Don't Round-Trip It

`Gold` is written for every creature, but on load the engine skips the read for anyone currently in the party: a party member's wealth lives in the shared `PT_GOLD` pool in [`PARTYTABLE.res`](../save/partytable.md), and the per-member snapshots are frozen copies the loader deliberately ignores. Editing a party member's `Gold` in a save does nothing -- edit `PT_GOLD` instead. Ordinary NPCs, merchants, and corpses round-trip `Gold` normally. The full routing design, including how the writer freezes those per-member copies, is covered in [Gold and the party pool](../../internals/save_deep_dive.md#gold-and-the-party-pool).

##### DetectMode: A Genuine Round-Trip Bug

Unlike the write-only fields above, `DetectMode` looks like it should round-trip and doesn't, and this one reads like an honest bug rather than a design choice. `SaveCreature` writes the live detect-mode value faithfully. On load, `LoadCreature` reads a `DetectMode` byte from the save struct just to advance past it; the value is never assigned to anything, and construction-time logic resets every restored creature to detect mode `1` regardless of what the save contained. This is an engine quirk to be aware of, not something `rakata` should "correct" on read; the on-disk value is real and byte-accurate, the engine's own loader simply never consumes it.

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
| **Confirmed-Dead by String Absence** | `TemplateList` (a List, present but empty in every `.utc` in a full install -- the single highest-prevalence unmodeled label found in the corpus), `CRAdjust`, `SaveReflex`, and `MemorizedList0` don't exist as field-name strings anywhere in `swkotor.exe` at all, the same decisive test already used to confirm several dead DLG fields. No code path can branch on `TemplateList`'s presence or read its contents; there's no reason for a canonical writer to start emitting an empty one where rakata currently omits it, since nothing reads it either way. `SaveReflex` follows the same dead pattern already documented for `SaveWill`/`SaveFortitude` -- none of the three raw saving-throw fields exist as strings to trace an override from, though the mechanism itself (a live `refbonus`-style computation superseding all three) is inferred by analogy rather than directly confirmed for `SaveReflex`. |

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

