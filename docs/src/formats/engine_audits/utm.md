# UTM — Store / Merchant (2026-02-21)

**Functions**: `CSWSStore::LoadStore` (`0x005c7180`), `SaveStore` (`0x005c6cd0`), `LoadFromTemplate` (`0x005c7760`)

#### Engine Fields (6 scalar + ItemList)

| Field | GFF Type | Default |
|-------|----------|---------|
| Tag | CExoString | `""` |
| LocName | CExoLocString | empty |
| MarkDown | INT | `0` |
| MarkUp | INT | `0` |
| OnOpenStore | CResRef | `""` |
| BuySellFlag | BYTE | current member |

**ItemList**: Two paths per entry — save-game: `ObjectId` (DWORD) + `LoadItem` from sub-struct; template: `InventoryRes` (CResRef) + `LoadFromTemplate`. Both read `Infinite` (BYTE).

**BuySellFlag bit semantics**: bit 0 = can buy from player, bit 1 = can sell to player.

#### Rust Model Assessment

**Superset-correct, no gaps.** All 6 engine scalars + ItemList fields typed. `BuySellFlag` correctly decomposed into `can_buy`/`can_sell` with unknown-bit preservation. Toolset-only: `ResRef`, `Comment`, `ID`, `Dropable`, `Repos_PosX`/`Repos_PosY`.

Simplest GFF generic audited — only 6 scalar fields matter at runtime.

#### Linter Rules

1. `MarkUp`/`MarkDown` should be INT type
2. `BuySellFlag` should be BYTE
3. `OnOpenStore` ResRef should resolve if non-empty
4. ItemList `InventoryRes` should resolve to valid UTI
5. `Infinite` should be BYTE (0 or 1)

---

