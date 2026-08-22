<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `ItemList[].Repos_PosX` | WORD | never reads it: an older tool's shop-grid coordinate; the engine builds its shop UI dynamically when opened and never reads these | not one constant; we substitute `0` |
| `ItemList[].Repos_Posy` | WORD | never reads it: an older tool's shop-grid coordinate; the engine builds its shop UI dynamically when opened and never reads these | not one constant; we substitute `0` |
| `ItemList[].Repos_PosY` | WORD | never reads it: an older tool's shop-grid coordinate; the engine builds its shop UI dynamically when opened and never reads these | not one constant; we substitute `0` |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `ResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Tag` | CExoString | stamps `""` |
| `LocName` | CExoLocString | stamps `empty` |
| `MarkUp` | INT | stamps `0` |
| `MarkDown` | INT | stamps `0` |
| `OnOpenStore` | CResRef | stamps `""` |
| `Comment` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `ID` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `BuySellFlag` | BYTE | keeps `3` |
| `ItemList` | List | not one constant; we substitute `container` |
| `ItemList[].InventoryRes` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `ItemList[].Dropable` | BYTE | not one constant; we substitute `0` |
| `ItemList[].Infinite` | BYTE | stamps `0` |
| `ItemList[].ObjectId` | DWORD | stamps `2130706432` |

