<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `Tag` | CExoString | reads it | stamps `""` | utm.md: Tag and LocName are unconditional literal stamps, MarkUp and MarkDown unconditional literal 0, and OnOpenStore an unconditional empty resref, none with a presence check consulted afterward |
| `LocName` | CExoLocString | reads it | stamps `empty` | utm.md: Tag and LocName are unconditional literal stamps, MarkUp and MarkDown unconditional literal 0, and OnOpenStore an unconditional empty resref, none with a presence check consulted afterward |
| `MarkDown` | INT | reads it | stamps `0` | utm.md: Tag and LocName are unconditional literal stamps, MarkUp and MarkDown unconditional literal 0, and OnOpenStore an unconditional empty resref, none with a presence check consulted afterward |
| `MarkUp` | INT | reads it | stamps `0` | utm.md: Tag and LocName are unconditional literal stamps, MarkUp and MarkDown unconditional literal 0, and OnOpenStore an unconditional empty resref, none with a presence check consulted afterward |
| `OnOpenStore` | CResRef | reads it | stamps `""` | utm.md: Tag and LocName are unconditional literal stamps, MarkUp and MarkDown unconditional literal 0, and OnOpenStore an unconditional empty resref, none with a presence check consulted afterward |
| `BuySellFlag` | BYTE | reads it | keeps `3` | utm.md: BuySellFlag falls back to whatever the store already holds rather than resetting to a literal, and a freshly constructed store starts at 3, buy and sell both allowed |
| `ItemList` | List | reads it | not one constant | utm.md: LoadStore gates its whole ItemList block on the list being found and is purely additive either way, so an absent list leaves the store's existing stock untouched rather than cleared |
| `ItemList.InventoryRes` | CResRef | reads it | **NOT EXAMINED** |  |
| `ItemList.Infinite` | BYTE | reads it | stamps `0` | utm.md: Infinite is read directly off each ItemList entry with an unconditional literal 0 default, setting a bit the store loader owns exclusively |
| `ItemList.ObjectId` | DWORD | reads it | stamps `2130706432` | utm.md: the read's fallback is the 0x7F000000 sentinel; CSWSObject's base constructor then discards a matching value for a freshly allocated unique id, which is resolution rather than the read's own answer |
| `ItemList.Dropable` | BYTE | reads it | not one constant | utm.md: LoadStore's ItemList loop never reads Dropable; it is inherited from the item load chain, and on the pure template-store path the entry is never asked for it at all |
| `ItemList.Repos_PosX` | WORD | never reads it: utm.md: an older tool's shop-grid coordinate; the engine builds its shop UI dynamically when opened and never reads these | not one constant | utm.md: nothing reads this, so there is no absent-value for a reader to hold |
| `ItemList.Repos_PosY` | WORD | never reads it: utm.md: an older tool's shop-grid coordinate; the engine builds its shop UI dynamically when opened and never reads these | not one constant | utm.md: nothing reads this, so there is no absent-value for a reader to hold |
| `ItemList.Repos_Posy` | WORD | never reads it: utm.md: an older tool's shop-grid coordinate; the engine builds its shop UI dynamically when opened and never reads these | not one constant | utm.md: nothing reads this, so there is no absent-value for a reader to hold |
| `ResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `Comment` | CExoString | reads it | **NOT EXAMINED** |  |
| `ID` | BYTE | reads it | **NOT EXAMINED** |  |
