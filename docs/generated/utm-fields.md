<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `ItemList.Repos_PosX` | WORD | never reads it \[1\] | not one constant; we substitute `0` \[2\] |
| `ItemList.Repos_Posy` | WORD | never reads it \[1\] | not one constant; we substitute `0` \[2\] |
| `ItemList.Repos_PosY` | WORD | never reads it \[1\] | not one constant \[2\] |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `ResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Tag` | CExoString | stamps `""` \[3\] |
| `LocName` | CExoLocString | stamps `empty` \[3\] |
| `MarkUp` | INT | stamps `0` \[3\] |
| `MarkDown` | INT | stamps `0` \[3\] |
| `OnOpenStore` | CResRef | stamps `""` \[3\] |
| `Comment` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `ID` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `BuySellFlag` | BYTE | keeps `3` \[4\] |
| `ItemList` | List | not one constant \[5\] |
| `ItemList.InventoryRes` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `ItemList.Dropable` | BYTE | not one constant; we substitute `0` \[6\] |
| `ItemList.Infinite` | BYTE | stamps `0` \[7\] |
| `ItemList.ObjectId` | DWORD | stamps `2130706432` \[8\] |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. [utm.md](utm.md): an older tool's shop-grid coordinate; the engine builds its shop UI dynamically when opened and never reads these
2. [utm.md](utm.md): nothing reads this, so there is no absent-value for a reader to hold
3. [utm.md](utm.md): Tag and LocName are unconditional literal stamps, MarkUp and MarkDown unconditional literal 0, and OnOpenStore an unconditional empty resref, none with a presence check consulted afterward
4. [utm.md](utm.md): BuySellFlag falls back to whatever the store already holds rather than resetting to a literal, and a freshly constructed store starts at 3, buy and sell both allowed
5. [utm.md](utm.md): LoadStore gates its whole ItemList block on the list being found and is purely additive either way, so an absent list leaves the store's existing stock untouched rather than cleared
6. [utm.md](utm.md): LoadStore's ItemList loop never reads Dropable; it is inherited from the item load chain, and on the pure template-store path the entry is never asked for it at all
7. [utm.md](utm.md): Infinite is read directly off each ItemList entry with an unconditional literal 0 default, setting a bit the store loader owns exclusively
8. [utm.md](utm.md): the read's fallback is the 0x7F000000 sentinel; CSWSObject's base constructor then discards a matching value for a freshly allocated unique id, which is resolution rather than the read's own answer
