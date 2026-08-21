# UTM Format (Merchant Blueprint)

**Description**: The Merchant (`.utm`) blueprint natively handles the interactive storefront data for merchants and shops. Because shops strictly behave as container interfaces that dynamically buy, sell, and map economic value onto spawned `.uti` items, the structure of a `.utm` is highly compact, primarily consisting of economic markups and inventory sorting parameters.

## At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.utm` |
| **Magic Signature** | `UTM ` / `V3.2` |
| **Type** | Merchant Blueprint |
| **Rust Reference** | [View `rakata_generics::Utm` in Rustdocs](/rakata/api/rakata_generics/utm/) |

## Field Schema

The format's field families, as an orientation before the full list.

| Category | Covers | Representative fields |
|---|---|---|
| **Core Identity** | The shop's name and tag | `Tag`, `LocName` |
| **Economic Metrics** | Price scaling when buying or selling, plus basic shop rules | `MarkUp`, `MarkDown`, `BuySellFlag` |
| **Store Inventory** | The items in stock, including rules for infinite restocking | `ItemList` |

Every label the schema declares is tabulated at [the end of this page](#every-label-the-schema-declares), generated from the schema rather than written by hand.

## Engine Audits & Decompilation

*Read from `CSWSStore::LoadStore` at `0x005c7180` in `swkotor.exe`. **Provenance: derived, not attested.** The rows below have not been separately re-derived, so they sit on the [reverse-engineering queue](../index.md#provenance).*

### The load path
| Function | Size | Behavior |
|---|---|---|
| `LoadStore` | 1341 B | The primary parser that pulls the merchant's basic identity, economic constraints (`MarkUp`/`MarkDown`), and buying capabilities. |
| `ItemList Read` | -- | Iterates through the list of store stock, actively pulling either explicitly saved item instances or generating them freshly from templates (`InventoryRes`). |
| `AddItemToInventory` | -- | Pushes the fully sorted loot stack into the physical storefront container so the player can actually interact with and purchase them. |

### Rules the engine enforces
| Engine Rule | Runtime Behavior |
|---|---|
| **Cost Sorting** | When building the store inventory, the engine actively sorts the merchant's final stock from cheapest to most expensive by checking the cost of each item. This completely overrides whatever custom display order you try to dictate statically. |
| **Dynamic Economics** | The engine relies entirely on the `MarkUp` and `MarkDown` integers to control shop prices. These act as simple percentages that mathematically bump or slash the base cost of every item the merchant sells or buys. |
| **Buy/Sell Bit Flags** | `BuySellFlag` is split into basic toggles: bit 0 controls whether you are allowed to sell your gear to the merchant, and bit 1 controls whether the merchant will actually sell anything to you. |
| **BuySellFlag Fallback** | Unlike most of the merchant's fields, `BuySellFlag` falls back to whatever value the store already holds when the field is missing, rather than resetting to a fixed literal. A freshly constructed store (never loaded from any file) starts at `3` -- buy and sell both allowed. |
| **Infinite Stacking** | If an item is flagged as `Infinite`, the engine specifically locks that item in memory so that no matter how many times a player buys it, the shop never physically runs out of stock. |
| **Save vs. Template Inventory** | On the savegame path every `ItemList` entry is a self-contained item snapshot. `InventoryRes` is consulted only on the template path, where it names a `.uti` the engine expands via `CSWSItem::LoadFromTemplate`; that resref is never written back into a save. |
| **Absent `ItemList`** | A pure skip, not a clear. The whole block is gated on the list being found, and nothing in the function clears existing stock. `LoadStore` only ever adds items. |

#### The remaining absent-field defaults

`Tag` and `LocName` are unconditional literal stamps, an empty string and an empty localized string, with no presence check afterward. `MarkUp` and `MarkDown` are unconditional literal `0`, so a missing markup is price-neutral rather than an error. `OnOpenStore` defaults to an empty resref, the ordinary "no script" sentinel.

**`Comment` and `ID` are dead outright.** Neither field-name string exists anywhere in `swkotor.exe`, so `LoadStore` cannot read either under any circumstance. That is a stronger claim than the one made for `Repos_PosX`/`Repos_Posy` below. Those strings do exist, and `CSWSItem::ReadContainerItemsFromGff` reads them for items nested inside a container item. `LoadStore` never does, so a store's grid coordinates go unread on this path while the same labels are live on another one.

#### `Infinite` belongs to the store entry; `Dropable` does not

`Infinite` is read off each `ItemList` entry with an unconditional literal `0` default, setting a bit the store loader owns outright. The underlying `.uti` has no say in it.

**`LoadStore`'s `ItemList` loop never reads `Dropable` at all.** It comes from the item load chain: a freshly constructed item is droppable, and `CSWSItem::LoadDataFromGff` then re-reads `Dropable` with an unconditional literal `0`, overwriting that regardless of source.

Entries resolving a linked `.uti` through `EquippedRes`/`InventoryRes` get a second, narrower read off the store entry afterward, which can override the item's value **only if the store entry supplies it**. Absent, whatever the item's own load set stands, already `false` by that point rather than the constructor's `true`. On the pure template path the entry is never asked for `Dropable`.

#### `Pickpocketable` has the same two-stage shape

`CSWSItem::LoadItem` reads `Pickpocketable` a second time off the store's list entry, gated on presence, but only in the branch that resolved a linked `.uti` and only *after* that branch called `LoadDataFromGff`, which zeroes the bit unconditionally.

So by the time the gated re-read runs, the constructor's `true` is gone. **An absent `Pickpocketable` leaves the bit `false`.** The presence-gated read can push it to `true` where the store entry supplies it; it cannot restore the constructed default the way a genuine carry-over would.

#### `ItemList[].ObjectId` never survives as the sentinel

`LoadStore` reads it per entry, defaulting to `0x7F000000`. The id is checked against the running server's live object table first: **a matching live object means the entry is skipped rather than duplicated**, which matters most when loading an in-progress session.

Where no live object matches, the loader allocates a new item and passes the resolved id into `CSWSItem`'s constructor and on to `CSWSObject`'s. That base constructor checks for `0x7F000000` specifically and, on a match, discards it and requests a fresh unique id from the global object table.

So an absent `ObjectId` never lands on the live item as the sentinel. The value exists transiently as the read's return value, on its way to being replaced.

### Fields the engine never reads
What a *writer* should do with each is a separate question, and it has four possible answers: see [the engine ignores this is not you may leave it out](../index.md#the-engine-ignores-this-is-not-you-may-leave-it-out).

| Finding Type | Explanation |
|---|---|
| **Legacy Interface Configurations** | Some older tools expose positional values like `Repos_PosX` or `Repos_PosY` inherited from other Odyssey games, but the engine completely ignores them. The game physically builds its shop UI dynamically when you open it, rendering those grid coordinates totally useless. |


---

## Implemented Linter Rules (Rakata-Lint)

### Phase 1 (intra-resource, no context)

Implemented under `rakata_lint::rules::utm`.

1. **UTM-001 (Legacy Grid Coordinates):** Informs when inventory items contain non-zero `Repos_PosX` or `Repos_PosY`; the engine builds its shop UI dynamically and ignores these coordinates.
2. **UTM-002 (Unknown Buy/Sell Flags):** Warns when `BuySellFlag` has bits set outside the canonical buy (bit 0) and sell (bit 1) toggles.
3. **UTM-003 (Legacy Store UI Fallback):** Warns when `BuySellFlag == 0` (missing or empty); the engine falls back to legacy UI behaviors and forcefully clamps `MarkUp` to 100.

### Phase 2 (resource existence, requires `LintContext`)

Implemented under `rakata_lint::rules::utm_range`.

4. **UTM-004 (Resref Existence):** Warns when `OnOpenStore` (.ncs) or any `ItemList[i].InventoryRes` (.uti) does not resolve in the configured resource sources. The toolset-only top-level `ResRef` (merchant template) is intentionally skipped -- it is never read by the engine.

---

## Every label the schema declares

Generated from the schema, so no label can be quietly left out. [How to read these tables](index.md#reading-the-field-tables).

{{#include ../../../generated/utm-fields.md}}
