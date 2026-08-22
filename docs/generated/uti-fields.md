<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `PaletteID` | BYTE | never reads it: UTI-004 records this as a toolset-only field bypassed on load entirely and never read by the K1 engine | not one constant; we substitute `0` |
| `Comment` | CExoString | never reads it: UTI-004 records this as a toolset-only field bypassed on load entirely and never read by the K1 engine | not one constant; we substitute `""` |
| `BodyVariation` | BYTE | never reads it: read by nothing on the item path | not one constant; we substitute `0` |
| `UpgradeLevel` | BYTE | never reads it: UTI-004 records this as a toolset-only field bypassed on load entirely and never read by the K1 engine | not one constant; we substitute `0` |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `TemplateResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `BaseItem` | INT | keeps `30` |
| `LocalizedName` | CExoLocString | keeps `empty` |
| `Description` | CExoLocString | keeps `empty` |
| `DescIdentified` | CExoLocString | keeps `empty` |
| `Tag` | CExoString | keeps `""` |
| `Charges` | BYTE | stamps `50` |
| `Cost` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `StackSize` | WORD | keeps `1` |
| `Plot` | BYTE | keeps `0` |
| `AddCost` | DWORD | keeps `0` |
| `TextureVar` | BYTE | stamps `1` |
| `Stolen` | BYTE | keeps `0` |
| `Identified` | BYTE | stamps `1` |
| `Dropable` | BYTE | stamps `0` |
| `Pickpocketable` | BYTE | stamps `0` |
| `NonEquippable` | BYTE | keeps `0` |
| `NewItem` | BYTE | keeps `0` |
| `DELETING` | BYTE | keeps `0` |
| `Upgrades` | DWORD | keeps `0` |
| `PropertiesList` | List | not one constant; we substitute `container` |
| `PropertiesList[].CostTable` **(required)** | BYTE | whatever the memory held; we substitute `0` |
| `PropertiesList[].CostValue` **(required)** | WORD | whatever the memory held; we substitute `0` |
| `PropertiesList[].Param1` **(required)** | BYTE | whatever the memory held; we substitute `0` |
| `PropertiesList[].Param1Value` **(required)** | BYTE | whatever the memory held; we substitute `0` |
| `PropertiesList[].PropertyName` **(required)** | WORD | whatever the memory held; we substitute `0` |
| `PropertiesList[].Subtype` **(required)** | WORD | whatever the memory held; we substitute `0` |
| `PropertiesList[].ChanceAppear` **(required)** | BYTE | whatever the memory held; we substitute `100` |
| `PropertiesList[].Useable` | BYTE | not one constant; the field holds the absence |
| `PropertiesList[].UsesPerDay` | BYTE | stamps `0` |
| `PropertiesList[].UpgradeType` | BYTE | stamps `0`; we keep the absence instead |
| `MaxCharges` | BYTE | not one constant; our reader works it out from other fields |
| `ModelVariation` | BYTE | not one constant; our reader works it out from other fields |
| `ModelPart1` | BYTE | not one constant; our reader works it out from other fields |

