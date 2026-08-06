<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `Comment` | CExoString | never reads it \[1\] | not one constant \[2\] |
| `PaletteID` | BYTE | never reads it \[1\] | not one constant \[2\] |
| `BodyVariation` | BYTE | never reads it \[3\] | not one constant \[2\] |
| `UpgradeLevel` | BYTE | never reads it \[1\] | not one constant \[2\] |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `BaseItem` | INT | keeps `30` \[4\] |
| `Tag` | CExoString | keeps `""` \[4\] |
| `Identified` | BYTE | stamps `1` \[5\] |
| `Description` | CExoLocString | keeps `empty` \[4\] |
| `DescIdentified` | CExoLocString | keeps `empty` \[4\] |
| `LocalizedName` | CExoLocString | keeps `empty` \[4\] |
| `StackSize` | WORD | keeps `1` \[4\] |
| `Stolen` | BYTE | keeps `0` \[4\] |
| `Upgrades` | DWORD | keeps `0` \[4\] |
| `Dropable` | BYTE | stamps `0` \[6\] |
| `Pickpocketable` | BYTE | stamps `0` \[6\] |
| `NonEquippable` | BYTE | keeps `0` \[4\] |
| `ModelVariation` | BYTE | not one constant \[7\] |
| `TextureVar` | BYTE | stamps `1` \[8\] |
| `Charges` | BYTE | stamps `50` \[9\] |
| `MaxCharges` | BYTE | not one constant \[10\] |
| `NewItem` | BYTE | keeps `0` \[4\] |
| `DELETING` | BYTE | keeps `0` \[4\] |
| `AddCost` | DWORD | keeps `0` \[4\] |
| `Plot` | BYTE | keeps `0` \[4\] |
| `PropertiesList` | List | not one constant \[11\] |
| `PropertiesList.PropertyName` **(required)** | WORD | whatever the memory held \[12\] |
| `PropertiesList.Subtype` **(required)** | WORD | whatever the memory held \[12\] |
| `PropertiesList.CostTable` **(required)** | BYTE | whatever the memory held \[12\] |
| `PropertiesList.CostValue` **(required)** | WORD | whatever the memory held \[12\] |
| `PropertiesList.Param1` **(required)** | BYTE | whatever the memory held \[12\] |
| `PropertiesList.Param1Value` **(required)** | BYTE | whatever the memory held \[12\] |
| `PropertiesList.ChanceAppear` **(required)** | BYTE | whatever the memory held \[12\] |
| `PropertiesList.Useable` | BYTE | not one constant \[13\] |
| `PropertiesList.UsesPerDay` | BYTE | stamps `0` \[14\] |
| `PropertiesList.UpgradeType` | BYTE | stamps `0` \[14\] |
| `TemplateResRef` | CResRef | **NOT EXAMINED** |
| `Cost` | DWORD | **NOT EXAMINED** |
| `ModelPart1` | BYTE | not one constant \[15\] |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. [uti.md](uti.md): UTI-004 records this as a toolset-only field bypassed on load entirely and never read by the K1 engine
2. [uti.md](uti.md): nothing reads this, so there is no absent-value for a reader to hold
3. [uti.md](uti.md): read by nothing on the item path
4. [uti.md](uti.md): most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member
5. [uti.md](uti.md): Identified's load-side default is a hardcoded 1, stamped unconditionally with no presence check, unlike most of this item's boolean flags
6. [uti.md](uti.md): the constructor flips both bits on, and the read is a hardcoded-literal-0 read with no presence check, so it overwrites that constructed true back to false on every load, present or absent
7. [uti.md](uti.md): an absent ModelVariation falls back to the older ModelPart1 label before the same zero-check applies, so it resolves from a sibling rather than a literal
8. [uti.md](uti.md): TextureVar is the exception among the carry-over fields; when consulted at all it is read with a hardcoded literal default of 1, unconditional
9. [uti.md](uti.md): Charges falls back to the constant 50, which MaxCharges then chains off
10. [uti.md](uti.md): MaxCharges has no default of its own; when missing the engine reuses whatever Charges just resolved to, including the constant 50 fallback if Charges was absent
11. [uti.md](uti.md): a container item with the list absent loads with an empty inner inventory, and a non-container never has the list looked for at all
12. [uti.md](uti.md): each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide
13. [uti.md](uti.md): when a PropertiesList entry omits a field the engine fills it from a fixed table keyed on PropertyName, Useable=1 for active properties and 0 for passive, so the value is table-derived rather than a single literal
14. [uti.md](uti.md): Useable, UsesPerDay and UpgradeType are stamped unconditionally with no presence gate, the only PropertiesList fields that are deterministic when absent
15. [uti.md](uti.md): ModelPart1's read takes as its fallback whatever the preceding failed ModelVariation read produced, itself the item's own prior model_variation, so it is a chain of two carry-overs rather than a constant
