# UTM Format (Merchant Blueprint)

**Description**: The Merchant (`.utm`) blueprint natively handles the interactive storefront data for merchants and shops. Because shops strictly behave as container interfaces that dynamically buy, sell, and map economic value onto spawned `.uti` items, the structure of a `.utm` is highly compact, primarily consisting of economic markups and inventory sorting parameters.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.utm` |
| **Magic Signature** | `UTM ` / `V3.2` |
| **Type** | Merchant Blueprint |
| **Rust Reference** | [View `rakata_generics::Utm` in Rustdocs](/rakata/api/rakata_generics/utm/) |

### Field Schema

The format's field families, as an orientation before the full list.

| Category | Covers | Representative fields |
|---|---|---|
| **Core Identity** | The shop's name and tag | `Tag`, `LocName` |
| **Economic Metrics** | Price scaling when buying or selling, plus basic shop rules | `MarkUp`, `MarkDown`, `BuySellFlag` |
| **Store Inventory** | The items in stock, including rules for infinite restocking | `ItemList` |

Every label the schema declares, what the engine does with it, and what it holds when a file omits it. Generated from the schema rather than written by hand, which is what makes it worth reading closely.

**Two columns can say NOT EXAMINED, and they mean different things.** In **Engine** it means nobody has established whether the engine reads the field, which is not the same as establishing that it does not. In **When absent** it means nobody has established what the engine holds when the field is missing. Both are gaps stated as gaps rather than rows quietly not appearing.

The **Source** column numbers the finding each answer rests on, with the numbers listed under the table. A number repeated down many rows means one passage is carrying all of them, which is worth knowing before trusting any single row.

{{#include ../../../generated/utm-fields.md}}

### Engine Audits & Decompilation

Because `.utm` evaluating is structurally straightforward, the engine bypasses heavy memory allocations and maps fields in an incredibly fast iteration.

*Read from `CSWSStore::LoadStore` at `0x005c7180` in `swkotor.exe`. **Provenance: derived, not attested.** The rows below have not been separately re-derived, so they sit on the [reverse-engineering queue](../index.md#provenance).*

#### Structural Load Phasing

| Function | Size | Behavior |
|---|---|---|
| `LoadStore` | 1341 B | The primary parser that pulls the merchant's basic identity, economic constraints (`MarkUp`/`MarkDown`), and buying capabilities. |
| `ItemList Read` | -- | Iterates through the list of store stock, actively pulling either explicitly saved item instances or generating them freshly from templates (`InventoryRes`). |
| `AddItemToInventory` | -- | Pushes the fully sorted loot stack into the physical storefront container so the player can actually interact with and purchase them. |

#### Core Structural Findings

| Engine Rule | Runtime Behavior |
|---|---|
| **Cost Sorting** | When building the store inventory, the engine actively sorts the merchant's final stock from cheapest to most expensive by checking the cost of each item. This completely overrides whatever custom display order you try to dictate statically. |
| **Dynamic Economics** | The engine relies entirely on the `MarkUp` and `MarkDown` integers to control shop prices. These act as simple percentages that mathematically bump or slash the base cost of every item the merchant sells or buys. |
| **Buy/Sell Bit Flags** | `BuySellFlag` is split into basic toggles: bit 0 controls whether you are allowed to sell your gear to the merchant, and bit 1 controls whether the merchant will actually sell anything to you. |
| **BuySellFlag Fallback** | Unlike most of the merchant's fields, `BuySellFlag` falls back to whatever value the store already holds when the field is missing, rather than resetting to a fixed literal. A freshly constructed store (never loaded from any file) starts at `3` -- buy and sell both allowed. |
| **Infinite Stacking** | If an item is flagged as `Infinite`, the engine specifically locks that item in memory so that no matter how many times a player buys it, the shop never physically runs out of stock. |
| **Save vs. Template Inventory** | On the savegame load path, every `ItemList` entry is a fully self-contained item snapshot -- the item's complete field set, not a reference. `InventoryRes` is only consulted on the template/blueprint load path, where it names a `.uti` blueprint the engine expands via `CSWSItem::LoadFromTemplate`; that resref is never written back into a save. |
| **Remaining Absent-Field Defaults** | `Tag` and `LocName` are unconditional literal stamps (empty string, empty localized string) with no presence check consulted afterward. `MarkUp` and `MarkDown` are unconditional literal `0` -- a missing markup/markdown is price-neutral, not an error state. `OnOpenStore` is an unconditional empty-resref default, the standard "no script" sentinel. `Comment` and `ID` are dead: neither field-name string exists anywhere in `swkotor.exe`, so `LoadStore` cannot read either under any circumstance -- `ID` is dead more thoroughly than the earlier "deprecated" framing suggested, and `Comment` doesn't even have the `Repos_PosX`/`Repos_PosY`-style "read but ignored" fate below, it's simply never looked up. |
| **`Infinite` vs. `Dropable`: One Belongs to the Store Entry, One Doesn't** | `Infinite` is read directly off each `ItemList` entry with an unconditional literal `0` default, setting a bit the store loader owns exclusively -- the underlying `.uti` item has no competing say in it. `Dropable` is different: `LoadStore`'s own `ItemList` loop never reads it at all. It's entirely inherited from the item load chain instead. A freshly constructed item defaults droppable to `true`, but `CSWSItem::LoadDataFromGff` always re-reads `Dropable` with an unconditional literal `0` default, overwriting that `true` regardless of source. For inventory entries that resolve a linked `.uti` (via `EquippedRes`/`InventoryRes`), there's a second, narrower read directly off the store entry afterward that CAN override the item's own value -- but only if the store entry supplies it; if absent, whatever the item's own load already set (already `false` by that point, not the original constructor default) stands. On the pure template-store path, the `ItemList` entry is never asked for `Dropable` at all -- it comes solely from the linked `.uti`. |
| **`ItemList[].ObjectId`** | Read directly by `LoadStore` for every entry, defaulting to the `0x7F000000` object-reference sentinel already established elsewhere in this codebase. This id is checked against the running server's live object table first -- if a matching object already exists, the entry is skipped entirely rather than constructing a duplicate, a dedup mechanism most relevant to live-session/in-progress-save loading. Only when no live object matches does the loader allocate a new item, passing the resolved id straight into `CSWSItem`'s constructor and, through it, the base `CSWSObject` constructor. That base constructor doesn't simply store whatever it's handed: it specifically checks for the `0x7F000000` sentinel and, on a match, discards it and requests a genuinely fresh, unique id from the engine's global object table instead -- a real value is only kept as-given when it isn't the sentinel. So an absent `ObjectId` never actually lands on the live item as `0x7F000000`; that value only exists transiently as the read's own return value, on its way to being replaced. |
| **`Pickpocketable` Shares `Dropable`'s Two-Stage Shape, Including the Same Practical Outcome** | `CSWSItem::LoadItem` reads `Pickpocketable` a second time, directly off the store's own list-entry struct, gated on presence -- but only in the branch that already resolved a linked `.uti` via `EquippedRes`/`InventoryRes`, and only *after* that branch has already called `LoadDataFromGff` on the referenced item, which unconditionally zeroes the `Pickpocketable` bit with no presence check of its own (the identical, unconditional-literal-`0` mechanism already documented for `Dropable`). So by the time `LoadItem`'s own gated re-read runs, the constructor's `true` is already gone -- an absent `Pickpocketable` on the store entry leaves the bit at whatever `LoadDataFromGff` already set it to, `false`, not the constructed value. The presence-gated read can only ever push the bit to `true` when the store entry explicitly supplies it; it cannot restore the constructor's default the way a genuine carry-over would. |
| **An Entirely Absent `ItemList` Is a Pure Skip, Not a Clear** | `LoadStore` gates its whole `ItemList`-processing block -- both the per-entry read loop and the later pass that adds new items to the store's inventory -- on the list being found at all. When the field is absent, the whole block is skipped outright; there is no separate call anywhere in the function that clears or deallocates the store's existing inventory first. This function is purely additive in general, present-field or not: it only ever adds newly-read items, never removes or clears pre-existing stock as part of processing this field. |

#### Legacy & Ignored Data

These are fields the engine does not read. What a *writer* should do with each is a separate question with four possible answers, and "ignored" is not automatically "omittable": see [the engine ignores this is not you may leave it out](../index.md#the-engine-ignores-this-is-not-you-may-leave-it-out).

| Finding Type | Explanation |
|---|---|
| **Legacy Interface Configurations** | Some older tools expose positional values like `Repos_PosX` or `Repos_PosY` inherited from other Odyssey games, but the engine completely ignores them. The game physically builds its shop UI dynamically when you open it, rendering those grid coordinates totally useless. |


---

### Implemented Linter Rules (Rakata-Lint)

#### Phase 1 (intra-resource, no context)

Implemented under `rakata_lint::rules::utm`.

1. **UTM-001 (Legacy Grid Coordinates):** Informs when inventory items contain non-zero `Repos_PosX` or `Repos_PosY`; the engine builds its shop UI dynamically and ignores these coordinates.
2. **UTM-002 (Unknown Buy/Sell Flags):** Warns when `BuySellFlag` has bits set outside the canonical buy (bit 0) and sell (bit 1) toggles.
3. **UTM-003 (Legacy Store UI Fallback):** Warns when `BuySellFlag == 0` (missing or empty); the engine falls back to legacy UI behaviors and forcefully clamps `MarkUp` to 100.

#### Phase 2 (resource existence, requires `LintContext`)

Implemented under `rakata_lint::rules::utm_range`.

4. **UTM-004 (Resref Existence):** Warns when `OnOpenStore` (.ncs) or any `ItemList[i].InventoryRes` (.uti) does not resolve in the configured resource sources. The toolset-only top-level `ResRef` (merchant template) is intentionally skipped -- it is never read by the engine.
