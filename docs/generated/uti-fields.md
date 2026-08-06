<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `BaseItem` | INT | **NOT EXAMINED** | keeps `30` | [1] |
| `Tag` | CExoString | **NOT EXAMINED** | keeps `""` | [1] |
| `Identified` | BYTE | **NOT EXAMINED** | stamps `1` | [2] |
| `Description` | CExoLocString | **NOT EXAMINED** | keeps `empty` | [1] |
| `DescIdentified` | CExoLocString | **NOT EXAMINED** | keeps `empty` | [1] |
| `LocalizedName` | CExoLocString | **NOT EXAMINED** | keeps `empty` | [1] |
| `StackSize` | WORD | **NOT EXAMINED** | keeps `1` | [1] |
| `Stolen` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `Upgrades` | DWORD | **NOT EXAMINED** | keeps `0` | [1] |
| `Dropable` | BYTE | **NOT EXAMINED** | stamps `0` | [3] |
| `Pickpocketable` | BYTE | **NOT EXAMINED** | stamps `0` | [3] |
| `NonEquippable` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `ModelVariation` | BYTE | **NOT EXAMINED** | not one constant | [4] |
| `TextureVar` | BYTE | **NOT EXAMINED** | stamps `1` | [5] |
| `Charges` | BYTE | **NOT EXAMINED** | stamps `50` | [6] |
| `MaxCharges` | BYTE | **NOT EXAMINED** | not one constant | [7] |
| `NewItem` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `DELETING` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `AddCost` | DWORD | **NOT EXAMINED** | keeps `0` | [1] |
| `Plot` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `PropertiesList` | List | **NOT EXAMINED** | not one constant | [8] |
| `PropertiesList.PropertyName` | WORD | **NOT EXAMINED**. **Required** | whatever the memory held | [9] |
| `PropertiesList.Subtype` | WORD | **NOT EXAMINED**. **Required** | whatever the memory held | [9] |
| `PropertiesList.CostTable` | BYTE | **NOT EXAMINED**. **Required** | whatever the memory held | [9] |
| `PropertiesList.CostValue` | WORD | **NOT EXAMINED**. **Required** | whatever the memory held | [9] |
| `PropertiesList.Param1` | BYTE | **NOT EXAMINED**. **Required** | whatever the memory held | [9] |
| `PropertiesList.Param1Value` | BYTE | **NOT EXAMINED**. **Required** | whatever the memory held | [9] |
| `PropertiesList.ChanceAppear` | BYTE | **NOT EXAMINED**. **Required** | whatever the memory held | [9] |
| `PropertiesList.Useable` | BYTE | **NOT EXAMINED** | not one constant | [10] |
| `PropertiesList.UsesPerDay` | BYTE | **NOT EXAMINED** | stamps `0` | [11] |
| `PropertiesList.UpgradeType` | BYTE | **NOT EXAMINED** | stamps `0` | [11] |
| `TemplateResRef` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Comment` | CExoString | never reads it: uti.md: UTI-004 records this as a toolset-only field bypassed on load entirely and never read by the K1 engine | not one constant | [12] |
| `PaletteID` | BYTE | never reads it: uti.md: UTI-004 records this as a toolset-only field bypassed on load entirely and never read by the K1 engine | not one constant | [12] |
| `Cost` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `BodyVariation` | BYTE | never reads it: uti.md: read by nothing on the item path | not one constant | [12] |
| `UpgradeLevel` | BYTE | never reads it: uti.md: UTI-004 records this as a toolset-only field bypassed on load entirely and never read by the K1 engine | not one constant | [12] |
| `ModelPart1` | BYTE | **NOT EXAMINED** | not one constant | [13] |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member
2. uti.md: Identified's load-side default is a hardcoded 1, stamped unconditionally with no presence check, unlike most of this item's boolean flags
3. uti.md: the constructor flips both bits on, and the read is a hardcoded-literal-0 read with no presence check, so it overwrites that constructed true back to false on every load, present or absent
4. uti.md: an absent ModelVariation falls back to the older ModelPart1 label before the same zero-check applies, so it resolves from a sibling rather than a literal
5. uti.md: TextureVar is the exception among the carry-over fields; when consulted at all it is read with a hardcoded literal default of 1, unconditional
6. uti.md: Charges falls back to the constant 50, which MaxCharges then chains off
7. uti.md: MaxCharges has no default of its own; when missing the engine reuses whatever Charges just resolved to, including the constant 50 fallback if Charges was absent
8. uti.md: a container item with the list absent loads with an empty inner inventory, and a non-container never has the list looked for at all
9. uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide
10. uti.md: when a PropertiesList entry omits a field the engine fills it from a fixed table keyed on PropertyName, Useable=1 for active properties and 0 for passive, so the value is table-derived rather than a single literal
11. uti.md: Useable, UsesPerDay and UpgradeType are stamped unconditionally with no presence gate, the only PropertiesList fields that are deterministic when absent
12. uti.md: nothing reads this, so there is no absent-value for a reader to hold
13. uti.md: ModelPart1's read takes as its fallback whatever the preceding failed ModelVariation read produced, itself the item's own prior model_variation, so it is a chain of two carry-overs rather than a constant
