# UTP Format (Placeable Blueprint)

**Description**: The Placeable (`.utp`) blueprint dictates the configuration of universally interactive scenery and containers within a map. Ranging from simple locked footlockers to rigged command consoles and explodable starship barricades, `.utp` structs blend physical static properties (like structural HP and lock difficulties) with heavy dynamic script bindings.

## At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.utp` |
| **Magic Signature** | `UTP ` / `V3.2` |
| **Type** | Placeable Blueprint |
| **Rust Reference** | [View `rakata_generics::Utp` in Rustdocs](/rakata/api/rakata_generics/utp/) |

## Field Schema

The format's field families, as an orientation before the full list.

| Category | Covers | Representative fields |
|---|---|---|
| **Core Identity & Geometry** | What the placeable looks like, its faction, and the text displayed when targeted | `Appearance`, `TemplateResRef`, `LocName` |
| **Interactive State & Dialogue** | Whether the placeable can be clicked, starts a conversation or computer sequence, or acts as a loot container | `Useable`, `Conversation`, `HasInventory` |
| **Lock & Trap Mechanics** | Whether it is locked, which key opens it, and the rules for attached traps | `Locked`, `KeyName`, `TrapType`, `DisarmDC` |
| **Health & Destruction** | Whether the object can be destroyed and its defensive thresholds | `HP`, `Hardness`, `Static`, `Plot` |
| **Behavioral Hooks** | The scripts that run when a player explores, attacks, or opens the placeable | `OnOpen`, `OnInvDisturbed`, `OnDamaged` |

Every label the schema declares is tabulated at [the end of this page](#every-label-the-schema-declares), generated from the schema rather than written by hand.

## Engine Audits & Decompilation

*Read from `CSWSPlaceable::LoadPlaceable` at `0x00585670` in `swkotor.exe`. **Provenance: derived, not attested.** The rows below have not been separately re-derived, so they sit on the [reverse-engineering queue](../index.md#provenance).*

Because Placeables act as physical junctions for event hooking, they expose a massive suite of script triggers natively. 

### The load path
| Function | Size | Behavior |
|---|---|---|
| `LoadPlaceable` | 5092 B | The primary physical parser evaluating 46 core metrics including health, conversation dialogues, basic trap bindings, and physical alignment states. All 16 script hooks are read directly inside this same function too, as hand-unrolled, byte-for-byte identical boilerplate -- there's no separate script-reading function for placeables. `ReadScriptsFromGff` (documented on other pages) is not it: its only callers are creature-related loaders, never `LoadPlaceable`. |

`CSWSArea::LoadPlaceables` allocates every placed entry and runs it through `CSWSPlaceable`'s real constructor unconditionally, before it looks at whether a template applies -- the identical shape already confirmed for doors and triggers. So a save-restored placeable's fields come off the same freshly-constructed object a templated one does, with no separate, lighter-weight path for the save-instance case. Confirmed directly: an absent script hook on a save-restored placeable resolves to an empty resref (unlike doors and triggers, `CSWSPlaceable`'s constructor never seeds its script slots to `"default"` -- see below), and the trap-settings fields resolve to the same constructed defaults already documented for the blueprint path, identically on both load paths.

### Rules the engine enforces
| Engine Rule | Runtime Behavior |
|---|---|
| **Appearance Truncation** | The engine reads `Appearance` as a 32-bit integer but forcefully truncates it to a single byte. Any ID above `255` automatically wraps to `0` and physically breaks the placeable model rendering. |
| **Static vs. Plot Chaining** | Just like Doors, if a Placeable is marked `Static=1`, the engine completely overrides all other behaviors and acts as if `Plot=1` is true, making the placeable totally indestructible even if it has an HP value defined. |
| **Default Usability Check** | If the `Static` toggle is completely missing from the binary file, the engine automatically derives it by actively checking if the Placeable is marked as usable (`!Useable`). |
| **Portrait Shadowing** | Where `PortraitId` is `< 0xFFFE`, the `Portrait` resref is dead data and the ID decides. An absent `PortraitId` defaults to the literal [sentinel](../sentinels.md) `0xFFFF`, the same unconditional literal UTC and UTT use, which fails that check and routes to the string branch exactly as an explicit `0xFFFE` would. `Portrait` is read once, inside that branch only -- unlike UTT, which reads it a second time unconditionally -- and defaults to an empty resref, so a placeable with neither field ends up with one. |
| **Ground Pile Forcing** | The engine reads whatever value you place in `GroundPile`, but the read result is discarded entirely and the field is unconditionally forced to `1` in memory. It's a pure dead read; native configuration of this field is decorative. |
| **Missing Door Hooks** | Toolsets erroneously expose `OnFailToOpen` for Placeables, but the engine specifically treats this as a Door-exclusive (`.utd`) script hook and completely ignores it here. |
| **Trap Hook Fallback** | If a trap bounds check fails or the `OnTrapTriggered` script is left blank, the engine automatically attempts to read the `traps.2da` table and pulls the default script based on the specific `TrapType`. |
| **Corpse Exclusion Lives at the Area Level** | A placeable's own save routine never skips itself, no matter its corpse state. The "skip corpses" behaviour actually lives one level up, in the area's own placeable-list saver, which omits the entire list entry for any placeable flagged as a corpse before the placeable's save routine is ever invoked. Doors have no equivalent skip: every tracked door is always written to the save. |
| **Empty Inventory Omission** | `ItemList` is only added to the written struct when the placeable's item repository holds at least one item. An empty inventory produces no `ItemList` field at all, not even an empty one. |

### `HasInventory` and `DieWhenEmpty` Are Cross-Wired

**Writing `HasInventory` has no observable effect.** The label is read as a BYTE with an unconditional literal `0` into a member nothing else in `LoadPlaceable` acts on.

The member the engine treats as "has inventory" is populated from **`DieWhenEmpty`** instead. Both reads are ordinary; the surprise is entirely in the label-to-member wiring, which looks like a field renamed engine-side without the GFF label following.

### `HP`, `CurrentHP`, and the Trap Flags: Absence Silently Un-Arms a "Fresh" Placeable

Five fields diverge sharply between what a freshly constructed placeable already holds and what the loader stamps when the GFF omits them -- worth calling out together, since all five follow the identical trap: the constructor pre-arms a meaningful nonzero value, but the read's own fallback is a hardcoded literal `0` that ignores it entirely.

- **`HP`** (maximum) and **`CurrentHP`**: the constructor sets both to `1` (a placeable nominally starts alive). The reads for both pass a hardcoded `0`, unconditional -- an absent field leaves a "fresh" placeable at 0 max and 0 current HP, not the 1/1 the constructor set up.
- **`TrapDetectable`, `TrapDisarmable`, `TrapOneShot`**: the constructor pre-arms all three to `1` (armed/on). Same hardcoded-`0` fallback, unconditional, for all three -- an absent trap flag set produces a "dead," non-functional trap rather than the constructor's default-armed one.

None of these five reference the object's current value at all; each is a plain unconditional-literal-`0` store that happens to silently overwrite a deliberately nonzero constructed default. A hand-authored or legacy `.utp` missing these fields loads noticeably weaker than a freshly-built placeable would suggest.

### `Plot` and `Invulnerable` Share One Member, and Presence Alone Decides Which Wins

`CSWSPlaceable` has no `invulnerable` member. Both labels feed the same plot flag, and which one is consulted is a presence check rather than a value comparison.

The loader tries `Invulnerable` first, falling back to the object's current plot value, `0` from construction. **If `Invulnerable` is present at all, `Plot` is never read** -- not defaulted, skipped. Only where `Invulnerable` is absent does the loader read `Plot`, with the same fallback. Either result then feeds the `Static`-forces-`Plot=1` override above.

So an absent `Plot`, with `Invulnerable` also absent and `Static` not forcing it, carries over `0`. **The finding that matters more is that `Invulnerable` is live**: the vanilla toolset never writes it, and the engine reads it and lets it pre-empt `Plot` entirely where a file supplies one.

### `LightState` Is Derived From `Appearance` Through a 2DA Lookup, Not a Raw Carry-Over

The constructor sets a light-state member to `1` and a separate "is the light actually on" flag to `0`. `LightState`'s own read doesn't fall back to either directly -- its default is the return value of a helper that looks up the placeable's already-resolved (and already-truncated) `Appearance` in `placeables.2da`'s `LightColor` column. If that column has no entry for the appearance, the default resolves to `0` (light off) regardless of the constructed value; only if the column entry exists does the default become the constructed `1` (light on). This is a genuine sibling-derived default, and unusually, the sibling is consulted through 2DA table data rather than another GFF field directly.

### `Open`, `Animation`, and `AnimationState` Form a Fully Gated Chain

`Open` itself is an ordinary unconditional-literal-`0` field. Its resolved value then drives a chain worth documenting field by field, since it directly substantiates the "Animation Conditional Limits" pending rule below:

- If `Open` resolves non-zero: `Animation` and `AnimationState` are never read at all. The engine unconditionally applies a fixed sentinel, `10075`, as the placeable's animation state.
- If `Open` resolves to `0`: the engine reads `Animation` (INT, default `0`). If present, its raw value is applied directly as the animation id, no validation.
- If `Animation` is absent, the engine falls through to `AnimationState` (BYTE, default `0`). If `AnimationState` is *also* absent, the animation-setting call is skipped entirely for this placeable -- a presence-chain abort scoped to this one derived step, not the whole struct. If `AnimationState` is present, it indexes into six preset animation-id sentinels; any value greater than `5` collapses to a different fallback sentinel, `10000`.

### Remaining Absent-Field Defaults

> [!NOTE]
> **`traps.2da` columns differ by object type**
> A door or placeable reads its default trap script from **`MineScript`**, where a trigger reads **`TrapScript`**. Doors and placeables also take their disarm and detect DCs from their own GFF fields rather than from the table's `DisarmDCMod` and `DetectDCMod`, which only triggers consult. See [UTT](utt.md) for the trigger side.

The rest of `LoadPlaceable`'s fields are unremarkable unconditional literals, no divergence between the read's fallback and the constructed value: `Tag` and `KeyName` to an empty string, `LocName`/`Description` to an empty localized string, `Conversation` to an empty resref, `Faction`/`AutoRemoveKey`/`KeyRequired`/`Lockable`/`Locked`/`OpenLockDC`/`CloseLockDC`/`Hardness`/`Fort`/`Will`/`Ref`/`PartyInteract`/`TrapDetectDC`/`DisarmDC`/`TrapFlag`/`Useable` to `0`. `Min1HP`, `BodyBag`, `IsBodyBag`, and `IsCorpse` carry over the object's own constructed value (all `0`/false) rather than using a fresh literal -- mechanically distinct from the group above, same observable outcome. `TrapType` also carries over, and the constructed value there is the sentinel `0xFF` (255), the same sentinel already documented for doors and triggers, feeding the same `traps.2da` fallback lookup.

**The 15 remaining script hooks (`OnClosed`, `OnDamaged`, `OnDeath`, `OnDisarm`, `OnHeartbeat`, `OnInvDisturbed`, `OnLock`, `OnMeleeAttacked`, `OnOpen`, `OnSpellCastAt`, `OnUnlock`, `OnUsed`, `OnUserDefined`, `OnDialog`, `OnEndDialogue`) default to an empty resref, unconditional, no exceptions across all 15.** This is worth contrasting directly with doors and triggers: `UTD`'s and `UTT`'s script hooks all carry over a constructor-seeded literal string `"default"` on absence, but placeables have no such seeding -- their constructor never pre-arms the script slots to anything but empty, so an absent placeable script hook is genuinely empty, not the string `"default"`. (`OnTrapTriggered` and `OnFailToOpen` are documented separately above.)

### `ItemList` Entries: A Direct `ObjectId` Read, and a Nested Container Path

`LoadPlaceable`'s own `ItemList` loop reads exactly one field per entry, `ObjectId` (DWORD), defaulting to the `0x7F000000` object-reference sentinel already established elsewhere in this codebase -- not a plain `0`. Everything else about a placeable's inventory items is resolved through the shared item-load chain, not read inline here.

`Repos_PosX`/`Repos_Posy` (both BYTE, both defaulting to the sentinel `0xFF`) are real, live fields -- but they don't belong to a placeable's own `ItemList` at all. They're read by `CSWSItem::ReadContainerItemsFromGff`, which has exactly one caller in the whole binary (`CSWSItem::LoadDataFromGff`) and only fires when the item currently being loaded is itself a container-type item (a bag, per `baseitems.2da`). So these two fields govern grid position for items nested *inside* a container item that happens to be sitting in a placeable's inventory -- reachable from a `.utp` corpus, but not a top-level placeable property, and not read by `LoadPlaceable` itself under any circumstance.

Each contained item's own data, `Dropable` included, goes through `CSWSItem::LoadItem`, **the same function at the same address** that [UTM's `ItemList`](utm.md#rules-the-engine-enforces) entries call. So `Dropable`'s resolution transfers by identity rather than analogy:

- Carrying neither `EquippedRes` nor `InventoryRes`, `LoadItem` falls through to `LoadDataFromGff`'s unconditional hardcoded `0`.
- Carrying either, `LoadItem` resolves the template, running `LoadDataFromGff` first (which zeroes the bit), then does its own presence-gated re-read that can only push the bit to `true` where the field is explicitly there.

**Every reachable branch lands the same way: a container-nested item with `Dropable` absent ends up `false`.**

An entirely absent `ItemList` is a pure skip in both places that read one, not a clear. `LoadPlaceable`'s own loop and `ReadContainerItemsFromGff`'s own read (the latter gated on the item's repository pointer being non-null *and* the list resolving) both simply do nothing when the field is missing -- neither contains a separate call that clears or deallocates the existing inventory/repository first. A placeable or a container item that already holds inventory keeps it exactly as-is if a load happens to omit `ItemList`.

### Fields the engine never reads
What a *writer* should do with each is a separate question, and it has four possible answers: see [the engine ignores this is not you may leave it out](../index.md#the-engine-ignores-this-is-not-you-may-leave-it-out).

| Finding Type | Explanation |
|---|---|
| **Legacy Engine Artifacts** | Placeable binaries are littered with legacy metrics from older tools or other Odyssey games (`Comment`, `OpenLockDiff`, `Interruptable`, `Type`, `PaletteID`). The physical KOTOR engine constructor entirely ignores these. `OpenLockDiff`, `OpenLockDiffMod`, and `NotBlastable` are confirmed dead the same decisive way as `IsComputer` below -- none of the three field-name strings exist anywhere in `swkotor.exe`, so no code path can read them at all, not merely "read and ignored." |
| **`IsComputer` Doesn't Exist in the Binary** | `IsComputer` appears in a handful of `.utp` files, always `0`. Its field-name string doesn't exist anywhere in `swkotor.exe`, so no code path can read it -- confirmed dead the same way as several unmodeled DLG fields, not merely "always zero in the sample." |
| **Live Somewhere Else, Dead Here** | `Infinite` and `LoadScreenID` both turn up in `.utp` files, and the engine really does read both -- just never on a placeable. `Infinite` has exactly two cross-references in the binary, both inside `CSWSStore::LoadStore` and its save counterpart, so nothing in the placeable's item-loading call graph ever asks for it. `LoadScreenID` is read on doors, triggers and areas. These are the ones that catch people out: the label is real, the behaviour is real, and neither is wired to this file. |
| **`Repos_PosY` Is a Spelling Nothing Looks For** | The capital-`Y` string does not exist anywhere in `swkotor.exe`, on any object type. What the engine looks up on an `ItemList` entry is `Repos_PosX` and lowercase `Repos_Posy`. The two engine spellings travel together: where a retail entry carries one it carries both. The capital `Repos_PosY` is mod content, written by an older tool, and turns up in module archives and override blueprints where no shipped file carries it -- so a reader matching only `Repos_Posy` will miss a grid coordinate sitting right there in the struct of a file somebody actually installed. Neither spelling changes what the game does -- the shop UI is built when it opens -- but a tool that silently normalizes one to the other is rewriting a label rather than a value. |


---

## Implemented Linter Rules (Rakata-Lint)

### Phase 1 (intra-resource, no context)

Implemented under `rakata_lint::rules::utp`.

1. **UTP-001 (Plot Chaining Context):** Warns when `Static=true` but `Plot=false`; the engine forces Plot to true at runtime.
2. **UTP-002 (Ghost Value Detection):** Informs when `GroundPile=false` since the engine immediately overwrites this to true on load.
3. **UTP-003 (Dead Hook Pruning):** Flags `OnFailToOpen` instances because placeables ignore this event hook (it is door-exclusive).
4. **UTP-004 (HP Health Ceiling):** Errors when `CurrentHP > HP`; the engine clamps to `HP` on template load.
5. **UTP-005 (Portrait Shadowing):** Warns when `PortraitId < 0xFFFE` and `Portrait` resref is set; the resref is ignored at runtime.

### Phase 2 (range / 2DA / resref existence, requires `LintContext`)

Implemented under `rakata_lint::rules::utp_range`.

6. **UTP-006 (Appearance Bounds):** Errors when `Appearance` does not resolve to a row in `placeables.2da`; engine renders missing model.
7. **UTP-007 (Portrait Bounds):** Errors when `PortraitId` (when not the `0xFFFE` "use string Portrait" sentinel) does not resolve to a row in `portraits.2da`.
8. **UTP-008 (Resref Existence):** Warns when `Conversation` (.dlg), `Portrait` (.tga), any of the 16 `On*` script hooks (.ncs), or `ItemList[i].InventoryRes` (.uti) does not resolve in the configured resource sources. `OnFailToOpen` is intentionally NOT included -- UTP-003 already flags it as door-exclusive dead data.

### Pending

- **Appearance Truncation:** Warns when `Appearance` exceeds 255 (engine truncates to a single byte before lookup, distinct from the row-count check in UTP-006).
- **Animation Conditional Limits:** Verifies that custom `AnimationState` indices are strictly guarded by `Open==0` closures.

---

## Every label the schema declares

Generated from the schema, so no label can be quietly left out. [How to read these tables](index.md#reading-the-field-tables).

{{#include ../../../generated/utp-fields.md}}
