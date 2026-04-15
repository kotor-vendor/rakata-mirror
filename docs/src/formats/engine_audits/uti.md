# UTI — Item (2026-02-21)

**Functions**: `CSWSItem::LoadDataFromGff` (`0x0055fcd0`), `LoadItem` (`0x00560970`), `SaveItem` (`0x0055ccd0`), `SaveItemProperties` (`0x00555790`), `LoadFromTemplate` (`0x005608b0`)

#### Engine Fields (20 scalar + PropertiesList)

| Field | GFF Type | Default | Notes |
|-------|----------|---------|-------|
| BaseItem | INT | current | |
| Tag | CExoString | current | |
| Identified | BYTE | `1` | |
| Description | CExoLocString | cross-swapped from DescIdentified | |
| DescIdentified | CExoLocString | cross-swapped from Description | |
| LocalizedName | CExoLocString | current | |
| StackSize | WORD | current | |
| Stolen | BYTE | bit 5 | |
| Upgrades | DWORD | | |
| Dropable | BYTE | `0`, bit 3 | |
| Pickpocketable | BYTE | `0`, bit 4 | |
| NonEquippable | BYTE | bit 6 | |
| ModelVariation | BYTE | fallback → `ModelPart1` | forced 0→1 |
| TextureVar | BYTE | `1` | conditional on baseitems model_type==1 |
| Charges | BYTE | `0x32` (50) | |
| MaxCharges | BYTE | =Charges | |
| NewItem | BYTE | bit 7 | |
| DELETING | BYTE | bit 8 | |
| AddCost | DWORD | | |
| Plot | BYTE | | |

**2DA-derived (NOT from GFF)**: `BodyVariation` from `baseitems.2da[BaseItem].body_var`; `Cost` computed via `GetCost()`.

**PropertiesList**: Two-pass active/passive split — PropertyName ∈ {10,37,46,53} = active.
Per property: `PropertyName` (WORD), `Subtype` (WORD), `CostTable` (BYTE), `CostValue` (WORD), `Param1` (BYTE), `Param1Value` (BYTE), `ChanceAppear` (BYTE, 0), `Useable` (BYTE, 1 active/0 passive), `UsesPerDay` (BYTE, 0xFF), `UpgradeType` (BYTE, 0xFF).

#### Behavioral Findings

- **LoadItem dispatcher**: EquippedRes → LoadFromTemplate; else InventoryRes → LoadFromTemplate; else LoadDataFromGff. Resref paths override Dropable/Pickpocketable.
- **SaveItem quirks**: Identified hardcoded to 1; BodyVariation/TextureVar conditional on model_type==1.
- **Description cross-swap**: Each defaults to the other if absent.

#### Rust Model Assessment

- `Cost` never loaded from GFF — engine computes; model stores toolset/save value.
- `BodyVariation` never loaded from GFF — engine uses 2DA.
- `UpgradeLevel` not engine-read; toolset-only.
- `ChanceAppear` default 0 vs model 100.
- **Not read**: `TemplateResRef`, `Comment`, `PaletteID`, `UpgradeLevel`, `Cost`, `BodyVariation` (from GFF).

#### Linter Rules

1. `BaseItem` indexes baseitems.2da
2. `ModelVariation` > 0
3. `TextureVar` only for model_type==1
4. `Cost` is informational (engine computes)
5. `BodyVariation` is informational (engine uses 2DA)
6. `PropertyName` valid index
7. `UpgradeType` 0xFF = no upgrade
8. `UsesPerDay` 0xFF = unlimited
9. `Dropable`/`Pickpocketable` per-instance overridable
10. `Identified` always 1 in saves

---

