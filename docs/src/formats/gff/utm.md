# UTM Format (Merchant Blueprint)

**Description**: The Merchant (`.utm`) blueprint natively handles the interactive storefront data for merchants and shops. Because shops strictly behave as container interfaces that dynamically buy, sell, and map economic value onto spawned `.uti` items, the structure of a `.utm` is highly compact, primarily consisting of economic markups and inventory sorting parameters.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.utm` |
| **Magic Signature** | `UTM ` / `V3.2` |
| **Type** | Merchant Blueprint |
| **Rust Reference** | [View `rakata_generics::Utm` in Rustdocs](/rakata/api/rakata_generics/utm/) |

### Data Model Structure

Rakata maps the Merchant definition directly into the `rakata_generics::Utm` struct. To view the exhaustive binary schema and strict GFF field mappings, please refer to the Rustdocs for this struct, where each field is explicitly documented.

A Merchant breaks down into three main categories:
1. **Core Identity**: The basic identifiers providing the shop's name and tag (e.g., `Tag`, `LocName`).
2. **Economic Metrics**: The percentages controlling price scaling when buying or selling items, alongside basic shop rules (e.g., `MarkUp`, `MarkDown`, `BuySellFlag`).
3. **Store Inventory (`ItemList`)**: The list of items actively available in the shop's stock, including rules for infinite regeneration.

- **State Validation:** `rakata-lint` checks the data against engine constraints to ensure merchants don't silently fail during initialization.


### Engine Audits & Decompilation

Because `.utm` evaluating is structurally straightforward, the engine bypasses heavy memory allocations and maps fields in an incredibly fast iteration.

*(Decompilation logic for this section was entirely audited and verified via native Ghidra pipeline against `swkotor.exe`, explicitly pulling from `CSWSStore::LoadStore` at `0x005c7180`.)*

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
| **Infinite Stacking** | If an item is flagged as `Infinite`, the engine specifically locks that item in memory so that no matter how many times a player buys it, the shop never physically runs out of stock. |

#### Legacy & Ignored Data

| Finding Type | Explanation |
|---|---|
| **Legacy Interface Configurations** | Some older tools expose positional values like `Repos_PosX` or `Repos_PosY` inherited from other Odyssey games, but the engine completely ignores them. The game physically builds its shop UI dynamically when you open it, rendering those grid coordinates totally useless. |


---

### Implemented Linter Rules (Rakata-Lint)

These static constraints are targeted for implementation under `rakata_lint::rules::utm`.

1. **Economic Bounding:** *(Pending)* Ensures `MarkUp` and `MarkDown` exist natively as `INT` types, preventing memory reads from failing parsing boundaries.
2. **Flag Enforcement:** *(Pending)* Actively asserts `BuySellFlag` and `Infinite` map strictly to `BYTE` logic to prevent memory overhang collisions.
3. **Reference Mapping:** *(Pending)* Confirms `OnOpenStore` script hooks perfectly resolve to active files natively.
4. **Inventory Integrity:** *(Pending)* Prevents broken shops by verifying `InventoryRes` strings identically match standard 16-character limits natively linking to valid `.uti` items.

---
