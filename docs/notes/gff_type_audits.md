# GFF Generic Type Audits (Phase 0)

Per-type engine audit of `Load*FromGFF` functions. Documents fields, defaults,
behavioral quirks, and linter rules for each GFF-backed resource type.
All evidence from `swkotor.exe` (K1 GOG build) via Ghidra decompilation.

Each entry documents the engine's `Load*FromGFF` function for a specific GFF generic type. Fields, defaults, behavioral quirks, and Rust model assessment are captured.

### UTW — Waypoint (2026-02-21)

**Functions**: `CSWSWaypoint::LoadWaypoint` (`0x005c7f30`), `SaveWaypoint` (`0x005c8230`), `LoadFromTemplate` (`0x005c83b0`), `CSWSArea::LoadWaypoints` (`0x00505360`)

#### Engine Fields (11)

| Field | GFF Type | Default |
|-------|----------|---------|
| Tag | CExoString | `""` |
| LocalizedName | CExoLocString | empty |
| XPosition, YPosition, ZPosition | FLOAT | `0.0` |
| XOrientation, YOrientation, ZOrientation | FLOAT | `0.0` |
| HasMapNote | BYTE | `0` |
| MapNoteEnabled | BYTE | `0` |
| MapNote | CExoLocString | empty |

#### Behavioral Findings

- **Map note two-gate pattern**: If `HasMapNote` missing or 0, engine never reads `MapNoteEnabled`/`MapNote`. If `HasMapNote == 1`, reads both, but a second gate checks `MapNote` existence — if absent, entire map note block discarded.
- **Orientation normalization**: Squared magnitude computed; if not exactly `1.0`, `Vector::Normalize` called. Non-unit vectors tolerated.
- **Position override**: `LoadWaypoints` re-reads X/Y/Z from GIT and overrides Z with terrain height via `ComputeHeight`.
- **ObjectId**: Read from GIT list element (default `0x7f000000`), not from UTW template.

#### Rust Model Assessment

**Superset-correct.** All 11 engine-read fields plus 6 toolset-only fields (`TemplateResRef`, `Appearance`, `PaletteID`, `Comment`, `LinkedTo`, `Description`). Position/orientation pass through via `source_root`.

#### Linter Rules

1. `Tag` should be non-empty for script targets
2. `HasMapNote` must be BYTE (wrong GFF type → default 0)
3. Orientation magnitude should be ~1.0 (warn; engine normalizes)
4. `MapNote`/`MapNoteEnabled` without `HasMapNote == 1` → dead data warning

---

### UTM — Store / Merchant (2026-02-21)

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

### UTS — Sound Object (2026-02-21)

**Functions**: `CSWSSoundObject::Load` (`0x005c9040`), `Save` (`0x005c86d0`), `LoadFromTemplate` (`0x005c94e0`), `CSWSArea::LoadSounds` (`0x00505560`)

#### Engine Fields (24 scalar + Sounds list)

| Field | GFF Type | Default |
|-------|----------|---------|
| Tag | CExoString | current |
| Active, Positional, Looping | BYTE | current |
| Volume, VolumeVrtn, Times | BYTE | current |
| PitchVariation | FLOAT | current |
| Hours | DWORD | current |
| GeneratedType | DWORD (→ byte truncation) | current |
| Interval, IntervalVrtn | DWORD | current |
| MinDistance, MaxDistance | FLOAT | current |
| Continuous, Random | BYTE | current |
| FixedVariance | FLOAT | current |
| RandomPosition | BYTE | current |
| RandomRangeX, RandomRangeY | FLOAT | current |
| XPosition, YPosition, ZPosition | FLOAT | `0.0` |

**Sounds list**: Each element reads `Sound` (CResRef); only added if field actually existed (success flag check).

#### Behavioral Findings

- **Defaults**: Uses constructor-initialized member values, not hardcoded literals (unlike UTW).
- **GeneratedType truncation**: Read as DWORD, stored as `*(char*)&generated_type` — only low byte meaningful. Save writes back as `(uint)(byte)`.
- **All fields unconditional** (no gating patterns like UTW's map notes).
- **Area-level LoadSounds**: Template path reads `TemplateResRef` + `GeneratedType` + X/Y/Z from GIT.

#### Rust Model Assessment

**Mostly superset-correct, 1 gap.** `FixedVariance` (FLOAT) is engine-read but not typed — passes through via `source_root`. `GeneratedType` is GIT-context, also passes through.

**Not read by engine**: `TemplateResRef`, `LocName`, `Comment`, `Elevation`, `Priority`, `PaletteID`.

#### Linter Rules

1. `FixedVariance` should be validated as FLOAT
2. `Volume` BYTE range 0–127
3. `Sounds` list should have ≥1 entry for functional emitter
4. Each `Sound` ResRef should resolve to valid audio resource
5. `GeneratedType` DWORD only uses low byte — values >255 silently truncated

---

### UTT — Trigger (2026-02-21)

**Functions**: `CSWSTrigger::LoadTrigger` (`0x0058da80`), `SaveTrigger` (`0x0058e660`), `LoadFromTemplate` (`0x0058ee06`), `CSWSArea::LoadTriggers` (`0x0050a600`), `LoadTriggerGeometry` (`0x0058d060`)

#### Engine Fields (28 scalar + Geometry list + 6 pos/orient)

**Identity/Interaction**: `Tag` (CExoString), `LocalizedName` (CExoLocString), `Faction` (DWORD, 0), `Cursor` (BYTE, 0), `KeyName` (CExoString), `PortraitId` (WORD, 0xFFFF — dual-path), `Portrait` (CResRef, if PortraitId ≥ 0xFFFE).

**Scripts (7)**: ScriptHeartbeat, ScriptOnEnter, ScriptOnExit, ScriptUserDefine, OnTrapTriggered, OnDisarm, OnClick — all CResRef.

**Trap**: `TrapType` (BYTE), `TrapOneShot` (BYTE), `TrapDisarmable` (BYTE, 0), `TrapDetectable` (BYTE, 0). `DisarmDCMod`/`DetectDCMod` are 2DA-derived, NOT from GFF.

**Transition**: `LinkedTo` (CExoString), `LinkedToFlags` (BYTE, 0), `LinkedToModule` (CResRef), `AutoRemoveKey` (BYTE, 0), `TransitionDestination` (CExoLocString).

**Other**: `Type` (INT, 0), `HighlightHeight` (FLOAT, 0.1), `LoadScreenID` (WORD, 0), `SetByPlayerParty` (BYTE), `CreatorId` (DWORD, 0x7f000000).

**Geometry list**: `PointX`/`PointY`/`PointZ` (FLOAT) as position-relative offsets. Rotation applied when orientation loaded from template.

#### Behavioral Findings

- **OnClick default quirk**: Default initialized from `scripts[1]` (OnEnter slot), not `scripts[6]`. Likely engine copy-paste bug — OnClick defaults to OnEnter value.
- **OnTrapTriggered 2DA fallback**: If null/empty/`"default"`, engine looks up `traps.2da[TrapType].TrapScript`.
- **Type affects runtime**: Type==1 → transition flag + cursor=1; Type==2 → is_trap + cursor=0.
- **HighlightHeight**: Only applied if >0.0 (default 0.1).
- **Geometry rotation**: On template load, vertices rotated from old to new orientation via quaternion math.
- **Context-conditional fields**: `LinkedTo`, `LinkedToModule`, `AutoRemoveKey`, `Tag`, `Faction` only assigned when loading from GIT.

#### Rust Model Assessment

**3 gaps**: `LinkedToModule` (CResRef), `TransitionDestination` (CExoLocString), `SetByPlayerParty` (BYTE) — all engine-read but not typed. Pass through via `source_root`.

**Toolset-only fields in model**: `TrapDetectDC`/`DisarmDC` (engine derives from 2DA), `TrapFlag` (engine derives from Type), `PartyRequired` (never read).

**Not read by engine**: `TemplateResRef`, `Comment`, `PaletteID`.

#### Linter Rules

1. `TrapType` should index into traps.2da
2. OnTrapTriggered empty/"default" → auto-resolves from 2DA (info)
3. `TrapDetectDC`/`DisarmDC` in GFF are ignored — dead data warning
4. `TrapFlag==1` but `Type!=2` → engine won't treat as trap (warn)
5. `Type==1` (transition) should have meaningful `LinkedTo`/`LinkedToModule`/`TransitionDestination`
6. `HighlightHeight` should be >0.0 (engine ignores ≤0.0, uses 0.1)
7. `PartyRequired` is dead data
8. Geometry should have ≥3 vertices
9. Portrait vs PortraitId dual-path — if PortraitId <0xFFFE, Portrait is ignored

---

### UTI — Item (2026-02-21)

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

### UTD — Door (2026-02-21)

**Functions**: `CSWSDoor::LoadDoor` (`0x0058a1f0`), `SaveDoor` (`0x00588ad0`), `LoadDoorExternal` (`0x0058c5f0`), `CSWSArea::LoadDoors` (`0x0050a0e0`)

#### Engine Fields (56 total: 42 scalar + 15 scripts + 7 trap + 2 lock + 4 transition + 1 other)

**Core scalars**: `Appearance` (DWORD → byte truncation!), `GenericType` (BYTE), `OpenState` (BYTE, forced to 3 if uninitialized), `AutoRemoveKey` (BYTE), `Bearing` (FLOAT), `Faction` (DWORD), `Fort`/`Will`/`Ref` (BYTE), `HP`/`CurrentHP` (SHORT), `Invulnerable` (BYTE, default=plot), `Plot` (BYTE, conditional), `Static` (BYTE, if !=0 forces plot=1), `Min1HP` (BYTE), `KeyName` (CExoString), `KeyRequired` (BYTE), `OpenLockDC`/`CloseLockDC`/`SecretDoorDC` (BYTE), `Tag` (CExoString), `Conversation` (CResRef), `PortraitId` (WORD, 0xFFFF — dual-path), `Portrait` (CResRef, if PortraitId ≥ 0xFFFE), `Hardness` (BYTE, 0), `LocName` (CExoLocString), `Description` (CExoLocString).

**Scripts (15)**: OnClosed, OnDamaged, OnDeath, OnDisarm, OnHeartbeat, OnLock, OnMeleeAttacked, OnOpen, OnSpellCastAt, OnTrapTriggered, OnUnlock, OnUserDefined, OnClick, OnFailToOpen, OnDialog.

**Trap (7)**: TrapType, TrapDisarmable, TrapDetectable, DisarmDC, TrapDetectDC, TrapFlag, TrapOneShot.

**Lock (2)**: Locked, Lockable.

**Transition (4)**: LinkedToFlags (BYTE, 0), LinkedTo (CExoString), TransitionDestination (CExoLocString), LinkedToModule (CResRef, conditional store).

**Other**: LoadScreenID (WORD, 0).

**2DA-derived**: Model from `genericdoors.2da[GenericType]` (if Appearance==0) or `doortypes.2da[Appearance]`.

#### Behavioral Findings

- **Appearance DWORD→byte truncation**: Values >255 wrap silently.
- **Static→Plot chain**: `Static=1` forces `plot=1`.
- **Invulnerable defaults to Plot** when absent.
- **OnTrapTriggered 2DA fallback**: If empty/null/"default", reads `traps.2da[TrapType].MineScript`.
- **PortraitId dual-path**: 0 → maps to 0x22E; ≥0xFFFE → fallback to Portrait ResRef.
- **CurrentHP clamped to HP** on template load.
- **LoadDoorExternal**: Reads TemplateResRef → LoadFromTemplate, then overrides transition fields from GIT.

#### Rust Model Assessment

**Superset-correct, no gaps.** All 56 engine-read fields covered. 7 extra fields are toolset/K2/computed: `Comment`, `AnimationState` (derived from OpenState), `OpenLockDiff`, `OpenLockDiffMod`, `NotBlastable`, `Interruptable`, `PaletteID`.

#### Linter Rules

1. `Appearance` ≤ 255
2. `Static=1` implies `Plot=1`
3. `PortraitId` 0 → maps to 0x22E
4. OnTrapTriggered empty → `traps.2da[TrapType].MineScript`
5. `GenericType`/`Appearance` must index valid 2DA row
6. `CurrentHP` ≤ `HP`
7. `AnimationState` is toolset-only, derived from `OpenState`
8. `OpenLockDiff`/`Mod` are K2-only

---

### UTP — Placeable (2026-02-21)

**Functions**: `CSWSPlaceable::LoadPlaceable` (`0x00585670`), `SavePlaceable` (`0x00586a70`), `CSWSArea::LoadPlaceables` (`0x0050a7b0`)

#### Engine Fields (62 total: 46 scalar + 16 scripts + 7 trap + 2 lock + LoadScreenID)

**Core scalars**: `Appearance` (DWORD → byte truncation!), `AutoRemoveKey` (BYTE), `BodyBag` (BYTE), `CloseLockDC` (BYTE), `Conversation` (CResRef), `CurrentHP` (SHORT, clamped to HP), `Description` (CExoLocString), `Faction` (DWORD), `Fort` (BYTE), `Hardness` (BYTE, 0), `HasInventory` (BYTE), `HP` (SHORT), `Invulnerable` (BYTE, default=plot), `KeyName` (CExoString), `KeyRequired` (BYTE), `LocName` (CExoLocString), `Locked`/`Lockable` (BYTE), `Min1HP` (BYTE), `OpenLockDC` (BYTE), `Plot` (BYTE), `PortraitId` (WORD, 0xFFFF), `Portrait` (CResRef, if PortraitId ≥ 0xFFFE), `Ref` (BYTE), `Static` (BYTE, defaults to !Useable), `Tag` (CExoString), `Useable` (BYTE), `Will` (BYTE), `AnimationState` (BYTE, conditional), `GroundPile` (BYTE, forced to 1).

**Scripts (16)**: OnClosed, OnDamaged, OnDeath, OnDisarm, OnHeartbeat, OnInvDisturbed, OnLock, OnMeleeAttacked, OnOpen, OnSpellCastAt, OnTrapTriggered, OnUnlock, OnUsed, OnUserDefined, OnDialog, OnEndDialogue.

**Trap (7)**: TrapType, TrapDisarmable, TrapDetectable, DisarmDC, TrapDetectDC, TrapFlag, TrapOneShot.

#### Behavioral Findings

- **Appearance DWORD→byte truncation** (same as UTD).
- **Static→Plot chain** (same as UTD).
- **Static defaults to !Useable** when missing from GFF.
- **GroundPile forced to 1**: Engine reads value then immediately overwrites with 1.
- **AnimationState IS read** (unlike UTD where it's derived from OpenState).
- **No OnFailToOpen** — that is door-specific (UTD), NOT read by placeable engine.
- **OnTrapTriggered 2DA fallback**: If empty/null/"default", reads `traps.2da[TrapType].TrapScript`.

#### Rust Model Assessment

**Superset-correct, no gaps.** All 62 engine-read fields covered. 8 extra fields: `Comment`, `OnFailToOpen` (door-specific), `OpenLockDiff`, `OpenLockDiffMod`, `NotBlastable`, `Interruptable`, `Type`, `PaletteID`.

#### Linter Rules

1. `Appearance` ≤ 255
2. `Static=1` implies `Plot=1`
3. `GroundPile` always forced to 1 (info)
4. `OnFailToOpen` is dead data for placeables
5. OnTrapTriggered empty → `traps.2da` fallback
6. `CurrentHP` ≤ `HP`
7. `AnimationState` conditional on `Open==0`

---

### UTC — Creature (2026-02-21)

**Functions**: `CSWSCreatureStats::ReadStatsFromGff` (`0x005afce0`, 7835 bytes), `CSWSCreature::LoadCreature` (`0x00500350`), `ReadScriptsFromGff` (`0x004ebf20`), `ReadItemsFromGff` (`0x004ffda0`), `CSWSCreatureStats::ReadSpellsFromGff` (`0x005aeb30`), `SaveStats` (`0x005b1b90`), `SaveCreature` (`0x00500610`)

Most complex generic type — split across 5 load functions.

#### Engine Fields

**ReadStatsFromGff scalars (57)**: `FirstName`/`LastName`/`Description` (LocString), `IsPC` (BYTE), `Tag` (CExoString), `Conversation` (CResRef), `Interruptable` (BYTE), `Age` (INT), `Gender` (BYTE, clamped max 4), `StartingPackage` (BYTE), `Race` (BYTE, validated against row count — fatal error 0x5f4 if invalid), `Subrace` (CExoString), `SubraceIndex` (BYTE), `Deity` (CExoString), `Str`/`Dex`/`Int`/`Wis`/`Con`/`Cha` (BYTE, mod computed immediately), `NaturalAC` (BYTE), `SoundSetFile` (WORD), `Gold` (DWORD, conditional), `Invulnerable` (BYTE, default=plot), `Plot` (BYTE, only if Invulnerable not found), `Min1HP` (BYTE), `PartyInteract` (BYTE), `NotReorienting` (BYTE, inverted logic), `Disarmable` (BYTE), `Experience` (DWORD), `PortraitId` (WORD, 0xFFFF — dual-path), `Portrait` (CResRef), `GoodEvil` (BYTE, clamped max 100), `Color_Skin`/`Color_Hair`/`Color_Tattoo1`/`Color_Tattoo2` (BYTE), `Phenotype` (INT → byte), `Appearance_Type` (WORD), `Appearance_Head` (BYTE, forced to 1 if 0), `DuplicatingHead`/`UseBackupHead` (BYTE), `FactionID` (WORD), `ChallengeRating` (FLOAT), `AIState` (INT → ushort), `BodyBag` (BYTE), `PerceptionRange` (BYTE, 0xb, NPC-only 2DA chain), `willbonus`/`fortbonus`/`refbonus` (SHORT), `HitPoints`/`ForcePoints`/`CurrentHitPoints`/`CurrentForce` (SHORT), `SkillPoints` (WORD), `MovementRate` (BYTE, fallback to `WalkRate` INT).

**Tail/Wings**: Zeroed (set to 0), NOT read from GFF.

**LoadCreature fields (13)**: `AreaId`, `DetectMode`, `StealthMode`, `CreatureSize` (INT, 3), `IsDestroyable`/`IsRaiseable`/`DeadSelectable` (BYTE, 1), `AmbientAnimState` (BYTE, special remap), `Animation` (INT, 10000), `CreatnScrptFird`, `PM_IsDisguised`, `PM_Appearance` (conditional), `Listening`.

**Scripts (14)**: ScriptHeartbeat, ScriptOnNotice, ScriptSpellAt, ScriptAttacked, ScriptDamaged, ScriptDisturbed, ScriptEndRound, ScriptDialogue, ScriptSpawn, ScriptRested, ScriptDeath, ScriptUserDefine, ScriptOnBlocked, ScriptEndDialogue.

**Lists**: `ClassList` (Class INT + ClassLevel SHORT + SpellsPerDayList; capped at 2 classes; duplicate class_ids → fatal error 0x5f7), `LvlStatList` (PC only), `FeatList` (Feat WORD), `SkillList` (Rank BYTE ×8), `SpecAbilityList` (Spell WORD + SpellFlags BYTE + SpellCasterLevel BYTE), `Equip_ItemList`/`ItemList`.

#### Behavioral Findings

- **Invulnerable→Plot fallback**: Same chain as UTD/UTP.
- **Gender clamped max 4**.
- **Race validated** against race_row_count — fatal error if invalid.
- **GoodEvil clamped max 100**.
- **Appearance_Head** forced to 1 if 0.
- **Class count capped at 2**; duplicate class_ids → fatal error.
- **MovementRate→WalkRate fallback**: If MovementRate absent, reads `WalkRate` (INT) instead.
- **PerceptionRange**: NPC-only 2DA lookup chain (appearance→PERCEPTIONDIST→ranges); failure → fatal error 0x5f5.
- **SaveWill/SaveFortitude are COMPUTED** — engine reads `willbonus`/`fortbonus`, not these.
- **AmbientAnimState remap**: Values 3/4 forced to 0xe for specific animation IDs.

#### Rust Model Assessment

**17 toolset/K2 superset fields**: `Comment`, `TemplateResRef`, `SaveWill`/`SaveFortitude` (computed), `Morale`/`MoraleRecovery`/`MoraleBreakpoint` (K2), `PaletteID`, `BodyVariation`/`TextureVar`, `BlindSpot`/`MultiplierSet`, `NoPermDeath`/`IgnoreCrePath`/`Hologram`/`WillNotRender`, `LawfulChaotic` (NWN).

**15 engine-read fields missing from typed model**: `Age`, `StartingPackage`, `Gold`, `Invulnerable`, `Experience`, `Color_Skin`/`Color_Hair`/`Color_Tattoo1`/`Color_Tattoo2`, `Appearance_Head`, `DuplicatingHead`, `UseBackupHead`, `AIState`, `SkillPoints`, `MovementRate`. All pass through via `source_root`.

**Type mismatch**: `SaveWill`/`SaveFortitude` in model read GFF fields the engine NEVER reads (engine reads `willbonus`/`fortbonus` instead).

#### Linter Rules

1. `Race` ≥ race_row_count → fatal
2. Duplicate class_ids in ClassList → fatal
3. `Gender` > 4 → clamped (warn)
4. `GoodEvil` > 100 → clamped (warn)
5. `Appearance_Head` == 0 → forced to 1 (warn)
6. Class count > 2 → third ignored (warn)
7. Invulnerable fallback (info)
8. MovementRate fallback (info)
9. PerceptionRange lookup failure → fatal 0x5f5
10. 17 toolset fields never read by K1 (info)
11. `SaveWill`/`SaveFortitude` ignored by engine — dead data

---

### ARE — Area (2026-02-21)

**Functions**: `CSWSArea::LoadArea` (`0x0050e190`, dispatcher), `LoadAreaHeader` (`0x00508c50`, 5246 bytes), `LoadRoomInfo` (`0x005073d0`, LYT), `LoadPathPoints` (`0x00508400`, PTH), `SaveAreaEffects` (`0x00507d60`)

`LoadArea` dispatcher calls `LoadAreaHeader` (ARE GFF), `LoadRoomInfo` (LYT file), `LoadGIT` (GIT file), `LoadPathPoints` (PTH file). **Only `LoadAreaHeader` reads from the ARE GFF.**

#### Engine Fields (61 scalar + 4 scripts + 3 lists + 1 struct)

**Identity**: `ID` (INT, 0), `Creator_ID` (INT, 0), `Version` (DWORD, 0), `Comments` (CExoString, ""), `Name` (CExoLocString), `Tag` (CExoString, "" — **lowercased on load**).

**Scripts (4)**: `OnHeartbeat`, `OnUserDefined`, `OnEnter`, `OnExit` — all CResRef.

**Flags & Mode**: `Flags` (DWORD, 0 — bit 0 = interior), `CameraStyle` (INT, 0), `DefaultEnvMap` (CResRef), `Unescapable` (BYTE), `RestrictMode` (BYTE — **triggers UnstealthParty on non-zero change**).

**Weather**: `ChanceRain`/`ChanceSnow`/`ChanceLightning`/`WindPower` (INT → byte truncation, 0), `ChanceFog` (INT, 0 — **NOT truncated**, unique among weather fields).

**Lighting**: `MoonAmbientColor`/`MoonDiffuseColor`/`MoonFogColor`/`SunAmbientColor`/`SunDiffuseColor`/`SunFogColor`/`DynAmbientColor` (DWORD, 0), `MoonFogNear`/`MoonFogFar`/`SunFogNear`/`SunFogFar` (FLOAT, **default 10000.0**, clamped ≥0), `MoonFogOn`/`SunFogOn`/`MoonShadows`/`SunShadows` (BYTE, 0), `DayNightCycle`/`IsNight` (BYTE, 0), `ShadowOpacity` (BYTE), `LightingScheme` (BYTE, 0), `NoRest` (BYTE).

**Skill modifiers**: `ModSpotCheck`/`ModListenCheck` (INT, 0).

**Grass**: `Grass_Diffuse`/`Grass_Ambient` (DWORD, 0), `Grass_Density`/`Grass_QuadSize` (FLOAT, 0.0), `Grass_TexName` (CResRef, "" — **defaults to "grass" if empty**), `Grass_Prob_LL`/`Grass_Prob_LR`/`Grass_Prob_UL`/`Grass_Prob_UR` (FLOAT, 0.0), `AlphaTest` (FLOAT, **default 0.2** not 0.0).

**Stealth/Transition (save-state)**: `StealthXPMax` (DWORD, clamps current), `StealthXPCurrent` (DWORD, default=max), `StealthXPLoss` (DWORD), `StealthXPEnabled` (BYTE), `TransPending`/`TransPendNextID`/`TransPendCurrID` (BYTE).

**Other**: `LoadScreenID` (WORD, 0), `MiniGame` (GetStructFromStruct, see below).

**MiniGame struct** (read via `CSWMiniGame::Load` at 0x006723d0, 1380 bytes):

Root fields:
- `Type` (DWORD, default 0) - minigame type: 1 = swoop racing, 2 = turret
- `MovementPerSec` (FLOAT, default: 6.0 if Type==1, 90.0 if Type==2, 0.0 otherwise)
- `LateralAccel` (FLOAT, default 60.0)
- `Bump_Plane` (DWORD, default 0, clamped to 0..3)
- `DoBumping` (BYTE, default 0)
- `UseInertia` (BYTE, default 0)
- `DOF` (DWORD, default 0, masked to low 3 bits)
- `Music` (CResRef, default "")
- `Far_Clip` (FLOAT, default 100.0)
- `Near_Clip` (FLOAT, default 0.1)
- `CameraViewAngle` (FLOAT, default 65.0)

`Player` sub-struct (GetStructFromStruct):
- `Models` list - per entry: `Model` (CResRef), `RotatingModel` (BYTE, default 1)
- `Track` (CResRef)
- `Camera` (CResRef, Type==2 only)
- `CameraRotate` (BYTE, default 0, Type==2 only)
- `Mouse` sub-struct: `AxisX` (DWORD, 0), `AxisY` (DWORD, 0), `FlipAxisX` (BYTE, 0), `FlipAxisY` (BYTE, 0)
- `Enemies` list - per enemy: `Models` list (Model/RotatingModel), `Track` (CResRef)
- `Obstacles` list - per obstacle: `Name` (CResRef)

**Rooms list**: Per room: `RoomName` (CExoString), `EnvAudio` (INT, 0), `AmbientScale` (FLOAT, 0.0); nested `PartSounds`: `Looping` (BYTE, 0), `ModelPart` (CExoString), `OmenEvent` (CExoString), `Sound` (CResRef).

**Map struct** (conditional on minimap TGA/TPC existence): `MapResX` (INT, must be nonzero), `NorthAxis` (INT, 0), `MapZoom` (INT, **default 1**), `MapPt1X`/`1Y`/`2X`/`2Y` (dual-path: FLOAT or INT), `WorldPt1X`/`1Y`/`2X`/`2Y` (FLOAT, 0.0).

**Expansion_List**: Per entry: `Expansion_Name` (CExoLocString), `Expansion_ID` (INT, 0).

#### Behavioral Findings

- **Tag lowercased on load** via `CExoString::LowerCase` — unique among all audited types.
- **Interior weather zeroing**: If `Flags` bit 0 set, all weather values forced to 0.
- **Weather INT→byte truncation**: ChanceRain/Snow/Lightning/WindPower stored as byte. ChanceFog is the exception (stays INT).
- **Fog distance defaults 10000.0**, not 0.0; clamped ≥0.
- **AlphaTest default 0.2**, not 0.0.
- **Grass_TexName fallback**: Empty/invalid resref → "grass".
- **Map struct conditional**: Only read when minimap TGA/TPC resource exists.
- **MapPt dual-path**: Engine checks field type — reads as FLOAT if type==FLOAT, otherwise as INT.
- **MapZoom default 1**, not 0.
- **RestrictMode behavioral**: Non-zero change triggers `CSWPartyTable::UnstealthParty`.

#### Rust Model Assessment

**19 fields NOT read by K1 engine**: `DisableTransit`, `NoHangBack`, `PlayerOnly`, `PlayerVsPlayer` (NWN/K2 flags), `Grass_Emissive` (rendering), 12 `Dirty*` fields (toolset rendering), room `ForceRating` (K2), room `DisableWeather` (K2).

**7 engine-read fields missing from typed model**: `RestrictMode` (BYTE, behavioral), `ChanceFog` (INT), `MiniGame` (struct), `StealthXPCurrent`/`TransPending`/`TransPendNextID`/`TransPendCurrID` (save-state). All pass through via `source_root`.

**Default mismatches**: fog near/far 0.0 vs engine 10000.0; AlphaTest 0.0 vs engine 0.2; MapZoom 0 vs engine 1.

#### Linter Rules

1. `Flags` bit 0 → interior → weather zeroed (warn)
2. ChanceRain/Snow/Lightning/WindPower > 255 → truncated (warn)
3. Fog near/far < 0 → clamped to 0 (warn)
4. `Grass_TexName` empty → "grass" fallback (info)
5. 19 toolset/K2 fields never read by K1 (info)
6. `Tag` lowercased on load (warn)
7. `RestrictMode` non-zero change → unstealth (warn)
8. Map struct only read when minimap texture exists (info)

---

### UTE — Encounter (2026-02-21)

**Functions**: `CSWSEncounter::LoadEncounter` (`0x00593830`, dispatcher), `ReadEncounterFromGff` (`0x00592430`, 3445 bytes), `ReadEncounterScriptsFromGff` (`0x00590820`, 567 bytes), `LoadEncounterSpawnPoints` (`0x00590410`, 364 bytes), `LoadEncounterGeometry` (`0x00590580`, 651 bytes)

`LoadEncounter` calls `ReadEncounterFromGff` then `ReadEncounterScriptsFromGff`, then sorts creature list by CR (bubble sort ascending) and logs creature resrefs. Also called by `LoadFromTemplate` (`0x00593a30`) which adds position/orientation override.

#### Engine Fields (30 scalar + 5 scripts + 5 lists)

**Identity**: `Tag` (CExoString — **lowercased on load** via SetTag), `LocalizedName` (CExoLocString).

**Spawn config**: `Active` (BYTE), `Reset` (BYTE), `ResetTime` (INT), `Respawns` (INT — stored as `max_spawns`), `SpawnOption` (INT), `MaxCreatures` (INT), `RecCreatures` (INT), `PlayerOnly` (BYTE), `Faction` (DWORD).

**Difficulty**: `DifficultyIndex` (INT, default -1), `Difficulty` (INT — **fallback only**: if `encdifficulty.2da` loaded, `DifficultyIndex` indexes "VALUE" column instead; `Difficulty` field only read when 2DA absent).

**Position**: `XPosition`/`YPosition`/`ZPosition` (FLOAT, default current position). Overridden by `LoadFromTemplate` position param when non-null.

**Scripts (5)**: `OnEntered`, `OnExit`, `OnHeartbeat`, `OnExhausted`, `OnUserDefined` — all CResRef.

**Runtime state**: `NumberSpawned` (INT), `HeartbeatDay`/`HeartbeatTime` (DWORD), `LastSpawnDay`/`LastSpawnTime` (DWORD), `LastEntered`/`LastLeft` (DWORD), `Started` (BYTE), `Exhausted` (BYTE), `CurrentSpawns` (INT), `CustomScriptId` (INT).

**Area tracking**: `AreaListMaxSize` (INT), `SpawnPoolActive` (FLOAT), `AreaPoints` (FLOAT).

**Lists**:
- `Geometry` — vertex list. Per entry: `X`/`Y`/`Z` (FLOAT, default 0.0). Added to object position. Requires ≥1 vertex; 0 vertices → error "Problem loading encounter with tag '%s'. It has geometry, but no vertices. Skipping." If Geometry list missing entirely AND called from template path, creates default 4-vertex box.
- `CreatureList` — creature templates. Per entry: `ResRef` (CResRef, default ""), `CR` (FLOAT, default 0.0), `SingleSpawn` (BYTE, default 0). Sorted by CR ascending after loading. Points-from-CR calculated per entry.
- `SpawnPointList` — spawn positions. Per entry: `X`/`Y`/`Z` (FLOAT, default 0.0), `Orientation` (FLOAT, default 0.0).
- `AreaList` — runtime object IDs. Per entry: `AreaObject` (DWORD, default 0). Capacity allocated from `AreaListMaxSize`.
- `SpawnList` — active spawn state. Per entry: `SpawnResRef` (CResRef, default ""), `SpawnCR` (FLOAT, default 0.0).

#### Behavioral Findings

- **Tag lowercased on load** via `CSWSObject::SetTag` (same as other types).
- **Difficulty 2DA derivation**: If `encdifficulty.2da` is loaded, engine looks up `DifficultyIndex` row, "VALUE" column → `this->difficulty`. The `Difficulty` GFF field is only read as a fallback when the 2DA is absent.
- **Geometry fallback**: When `Geometry` list is missing and called from template path (`param_4 != 0`), engine creates a default 4-vertex box centered on position.
- **Geometry validation**: 0 vertices in a present Geometry list → logs error and returns failure.
- **CreatureList sorting**: Bubble sort by CR ascending after all entries loaded.
- **AreaList capacity**: Allocated using `AreaListMaxSize`, not actual count — potential buffer overrun if `AreaListMaxSize` < actual count.

#### Toolset-Only Fields (not engine-read)

Common toolset fields appearing in UTE files: `TemplateResRef` (CResRef), `Comment` (CExoString), `PaletteID` (BYTE).

#### Linter Rules

1. `Difficulty` dead data when `DifficultyIndex` >= 0 and encdifficulty.2da would be loaded (info)
2. Empty `CreatureList` with `Active` = 1 → encounter won't spawn (warn)
3. 3 toolset fields not read by K1 engine (info)

---

### GIT — Game Instance Template (2026-02-21)

**Functions**: `CSWSArea::LoadGIT` (`0x0050dd80`, 549 bytes) — root fields + dispatch to 13 list/struct loaders:
`LoadCreatures` (`0x00504a70`), `LoadItems` (`0x00504de0`), `LoadDoors` (`0x0050a0e0`),
`LoadPlaceables` (`0x0050a7b0`), `LoadWaypoints` (`0x00505360`), `LoadSounds` (`0x00505560`),
`LoadTriggers` (`0x0050a350`), `LoadStores` (`0x005057a0`), `LoadEncounters` (`0x00505060`),
`LoadAreaEffects` (`0x00505af0`), `LoadProperties` (`0x00507490`), `LoadMaps` (`0x00505da0`),
`LoadPlaceableCameras` (`0x00505eb0`), `CSWSAmbientSound::Load` (`0x005c95f0`).

`LoadGIT` reads 3 root scalars, zeroes weather on interior areas, then dispatches to all 13 sub-loaders. Each object-list loader iterates entries by struct type, reads GIT-specific placement fields, then delegates to the per-type Load function (already audited in Phase 0). `UseTemplates` controls whether entries contain inline data or template references.

#### Root Fields (3 scalars)

- `CurrentWeather` (BYTE, default 0) — **zeroed to 0xFF on interior areas**
- `WeatherStarted` (BYTE, default 0) — **zeroed to 0 on interior areas**
- `UseTemplates` (BYTE, default 0) — controls template-reference vs inline-data loading

#### Object Instance Lists (10 lists)

Each list entry has GIT-specific placement fields. Template fields (read by LoadCreature, LoadDoor, etc.) are already documented in their respective Phase 0 entries.

**"Creature List"** (struct type 4):
`ObjectId` (DWORD, default 0x7f000000), `TemplateResRef` (CResRef),
`XPosition`/`YPosition`/`ZPosition` (FLOAT, 0.0),
`XOrientation`/`YOrientation`/`ZOrientation` (FLOAT, 0.0).
Position adjusted by `ComputeSafeLocation`.

**"List"** [Items] (struct type 0):
`ObjectId` (DWORD, default 0x7f000000), `TemplateResRef` (CResRef),
`XPosition`/`YPosition`/`ZPosition` (FLOAT, 0.0),
`XOrientation`/`YOrientation`/`ZOrientation` (FLOAT, 0.0).
Note: list label is the generic "List" — not "Item List".

**"Door List"** (struct type 8):
`ObjectId` (DWORD, default 0x7f000000), `Bearing` (FLOAT, 0.0),
`X`/`Y`/`Z` (FLOAT, 0.0).
Note: uses short position names and `Bearing` angle, not XYZ orientation vector.
`LoadObjectState` called on save-game loads. Template loaded internally by `LoadDoorExternal`.

**"Placeable List"** (struct type 9):
`ObjectId` (DWORD, default 0x7f000000), `TemplateResRef` (CResRef),
`Bearing` (FLOAT, 0.0), `X`/`Y`/`Z` (FLOAT, 0.0).
Same position/orientation naming as doors.

**"WaypointList"** (struct type 5):
`ObjectId` (DWORD, default 0x7f000000),
`XPosition`/`YPosition`/`ZPosition` (FLOAT, 0.0).
No orientation fields. Always loads inline (ignores `UseTemplates`). Z adjusted by `ComputeHeight`.

**"SoundList"** (struct type 6):
`ObjectId` (DWORD, default 0x7f000000), `TemplateResRef` (CResRef),
`GeneratedType` (DWORD → **byte truncation**, default 0),
`XPosition`/`YPosition`/`ZPosition` (FLOAT, 0.0).
No orientation fields.

**"TriggerList"** (struct type 1):
`ObjectId` (DWORD, default 0x7f000000), `TemplateResRef` (CResRef),
`LinkedToModule` (CResRef), `TransitionDestination` (CExoLocString),
`LinkedTo` (CExoString), `LinkedToFlags` (BYTE, default 0),
`XPosition`/`YPosition`/`ZPosition` (FLOAT, 0.0), `Geometry` (List).
Trigger geometry sub-list entries reuse UTT geometry format (X/Y/Z floats).

**"StoreList"** (struct type 0xb):
`ObjectId` (DWORD, default 0x7f000000), `ResRef` (CResRef — **not** "TemplateResRef"),
`XOrientation`/`YOrientation`/`ZOrientation` (FLOAT, 0.0),
`XPosition`/`YPosition`/`ZPosition` (FLOAT, 0.0).
Orientation normalized; zero-length vector → fallback (0, 1, 0).

**"Encounter List"** (struct type 7):
`ObjectId` (DWORD, default 0x7f000000), `TemplateResRef` (CResRef),
`XPosition`/`YPosition`/`ZPosition` (FLOAT, 0.0),
`Geometry` (List), `SpawnPointList` (List).
Geometry and SpawnPointList reuse UTE sub-schema format.

**"AreaEffectList"** (struct type 0xd):
`ObjectId` (DWORD, default 0x7f000000),
`OrientationX`/`OrientationY`/`OrientationZ` (FLOAT, 0.0),
`PositionX`/`PositionY`/`PositionZ` (FLOAT, 0.0).
Note: unique field naming ("OrientationX" not "XOrientation", "PositionX" not "XPosition").
Orientation normalized; zero-length vector → fallback (0, 1, 0).
No template reference — always loads inline via `LoadEffect`.

#### Structs (2 nested structs)

**"AreaProperties"** (struct):
Read by `LoadProperties` (`0x00507490`) + `CSWSAmbientSound::Load` (`0x005c95f0`).
Fields: `Unescapable` (BYTE), `StealthXPMax` (DWORD), `StealthXPCurrent` (DWORD — clamped to `StealthXPMax`), `StealthXPLoss` (DWORD), `StealthXPEnabled` (BYTE), `TransPending` (BYTE), `TransPendNextID` (BYTE), `TransPendCurrID` (BYTE), `SunFogColor` (DWORD), `MusicDelay` (INT), `MusicDay` (INT), `MusicNight` (INT), `MusicBattle` (INT), `AmbientSndDay` (INT), `AmbientSndNight` (INT), `AmbientSndDayVol` (INT → byte truncation), `AmbientSndNitVol` (INT → byte truncation).
Note: `RestrictMode` is read from the **ARE** file within this function, not from GIT.

**"AreaMap"** (struct):
Read by `LoadMaps` (`0x00505da0`). Save-game only data.
Fields: `AreaMapResX` (INT, 0), `AreaMapResY` (INT, 0), `AreaMapDataSize` (DWORD, 0), `AreaMapData` (VOID — binary blob, size = AreaMapDataSize × 4 bytes).

#### Camera List (1 list)

**"CameraList"**: Read by `LoadPlaceableCameras` (`0x00505eb0`). Client-side only.
Max 50 entries (≥ 51 → loader returns failure).
Per entry: `CameraID` (INT, default -1), `Position` (Vector, default (0,0,0)), `Orientation` (Quaternion, default (0,0,0,1)), `Pitch` (FLOAT, 0.0), `Height` (FLOAT, 0.0), `FieldOfView` (FLOAT, default **55.0**), `MicRange` (FLOAT, 0.0).
Note: `Position` and `Orientation` use GFF Vector/Quaternion composite types (ReadFieldVector/ReadFieldQuaternion), not individual float fields.

#### Behavioral Findings

- **Interior weather zeroing**: `LoadGIT` checks area interior flag; if set, `CurrentWeather` → 0xFF, `WeatherStarted` → 0.
- **UseTemplates branching**: When `UseTemplates` ≠ 0, loaders read `TemplateResRef` and call `LoadFromTemplate`; when 0, they call inline `LoadX` with the GFF struct directly. Waypoints always load inline regardless.
- **Field naming inconsistency**: Position fields use "XPosition"/"YPosition"/"ZPosition" in most lists, but "X"/"Y"/"Z" in Door List and Placeable List, and "PositionX"/"PositionY"/"PositionZ" in AreaEffectList. Orientation uses "XOrientation"/"YOrientation"/"ZOrientation" in most lists, "Bearing" (single float) for doors/placeables, and "OrientationX"/"OrientationY"/"OrientationZ" for area effects.
- **Store ResRef naming**: StoreList uses "ResRef" not "TemplateResRef" for the template reference.
- **Items generic list label**: Item list uses the bare label "List" instead of a type-prefixed name.
- **Sound GeneratedType truncation**: Read as DWORD but stored to byte — upper 24 bits discarded.
- **Orientation normalization**: Stores and area effects normalize the orientation vector; if zero-length, fall back to (0, 1, 0).
- **Camera limit**: Max 50 cameras; list with ≥ 51 entries causes loader to return 0 (failure).
- **StealthXPCurrent clamping**: Clamped to `StealthXPMax` on load.
- **AmbientSndDayVol/AmbientSndNitVol truncation**: Read as INT but stored to byte.

#### Linter Rules

1. `CurrentWeather`/`WeatherStarted` on interior areas → dead data, engine zeroes (info)
2. Field naming: position/orientation field names vary by list type — not a lint error but worth documenting
3. `StealthXPCurrent` > `StealthXPMax` → clamped (warn)
4. `AmbientSndDayVol`/`AmbientSndNitVol` > 255 → truncated (warn)
5. `GeneratedType` > 255 → truncated (warn)
6. CameraList with ≥ 51 entries → engine rejection (error)
7. AreaEffectList entries with no template ref always load inline — cannot use templates (info)

---

### DLG — Dialogue (2026-02-21)

**Functions**: `CSWSDialog::LoadDialog` (`0x005a2ae0`, 2900 bytes), `LoadDialogBase` (`0x0059f5f0`, 1385 bytes), `LoadDialogLinkedNode` (`0x0059ec10`, 115 bytes), `LoadDialogCamera` (`0x0059eaa0`, 360 bytes).

`LoadDialog` reads root scalars, then iterates `EntryList` and `ReplyList`. Each entry/reply node calls `LoadDialogBase` (shared per-node fields) then `LoadDialogCamera` (camera fields). Entry nodes contain `RepliesList` (links to replies); reply nodes contain `EntriesList` (links to entries). `StartingList` provides dialog entry points. `StuntList` provides cutscene actor models.

#### Root Fields (13 scalars + 4 lists)

**Conversation config**: `CameraModel` (CResRef, ""), `DelayEntry` (DWORD, 0), `DelayReply` (DWORD, 0), `EndConversation` (CResRef, ""), `EndConverAbort` (CResRef, ""), `Skippable` (BYTE, default **1** — true by default), `ConversationType` (INT, 0 — 0=cinematic, 1=computer, 2=special), `ComputerType` (BYTE, 0 — only used when ConversationType=1), `AmbientTrack` (CResRef, ""), `UnequipItems` (BYTE, 0), `UnequipHItem` (BYTE, 0), `AnimatedCut` (BYTE, 0), `OldHitCheck` (BYTE, 0).

**Lists**: `EntryList` (List), `ReplyList` (List), `StartingList` (List), `StuntList` (List).

#### Per-Node Fields — LoadDialogBase (shared by entries and replies)

`Text` (CExoLocString), `Script` (CResRef, ""), `Speaker` (CExoString, ""), `WaitFlags` (DWORD, 0), `Quest` (CExoString, ""), `QuestEntry` (DWORD, 0), `PlotIndex` (INT, 0), `PlotXPPercentage` (FLOAT, 0.0), `Delay` (DWORD, 0), `FadeType` (BYTE, 0 — tracked with separate read-success flag), `FadeColor` (Vector, (0,0,0)), `FadeDelay` (FLOAT, 0.0), `FadeLength` (FLOAT, 0.0), `Sound` (CResRef, ""), `VO_ResRef` (CResRef, ""), `SoundExists` (BYTE, default **0x80**), `AnimList` (List).

#### Per-Node Fields — LoadDialogCamera

`Listener` (CExoString, ""), `CameraAngle` (DWORD, 0), `CameraID` (INT, 0 — **forced to -1 if CameraAngle != 6**), `CamHeightOffset` (FLOAT, 0.0), `TarHeightOffset` (FLOAT, 0.0), `CameraAnimation` (WORD, 0), `CamVidEffect` (INT, -1), `CamFieldOfView` (FLOAT, 0.0 — **forced to -1.0 if field missing or negative**).

#### Link Sub-Schemas

**Entry->Reply links** (`RepliesList` within each entry): `Active` (CResRef, ""), `Index` (DWORD, 0 — validated against reply_count), `DisplayInactive` (BYTE, 0 — read in LoadDialog, not LoadDialogLinkedNode).

**Reply->Entry links** (`EntriesList` within each reply): `Active` (CResRef, ""), `Index` (DWORD, 0 — validated against entries_count). No `DisplayInactive`.

**StartingList entries**: `Active` (CResRef, ""), `Index` (DWORD, 0 — validated against entries_count). Same schema as Reply->Entry links.

#### Sub-List Schemas

**AnimList entries**: `Participant` (CExoString, ""), `Animation` (WORD, 0).

**StuntList entries**: `Participant` (CExoString, ""), `StuntModel` (CResRef, "").

#### Behavioral Findings

- **Sound fallback**: If `Sound` is invalid, engine tries `VO_ResRef` as fallback. If both invalid, `SoundExists` forced to 0.
- **Delay 0xFFFFFFFF special**: When `Delay` = 0xFFFFFFFF, engine uses `DelayEntry`/`DelayReply` root field as delay and adjusts `WaitFlags`. When `Delay` != 0xFFFFFFFF, `WaitFlags |= 0x10`.
- **FadeType zeroing**: FadeType 0 or failed read -> all fade fields zeroed. FadeType 1 or 2 -> FadeLength zeroed.
- **CameraID/CameraAngle coupling**: `CameraID` only meaningful when `CameraAngle` = 6 (placeable camera); otherwise forced to -1.
- **CamFieldOfView fallback**: Missing or negative -> forced to -1.0.
- **AnimatedCut unpause**: `AnimatedCut` non-zero -> sets global unpauseable state (client-side).
- **ConversationType dispatch**: 0 or 2 -> cinematic mode (party unstealthed); 1 -> computer mode (uses ComputerType). Type 2 also sets a special field.
- **Index validation**: Link indices validated against entry/reply counts; out-of-range -> load failure.

#### Linter Rules

1. `CameraID` set but `CameraAngle` != 6 -> dead data, engine forces to -1 (info)
2. `ComputerType` set but `ConversationType` != 1 -> dead data (info)
3. `Delay` = 0xFFFFFFFF with `Sound` invalid and `WaitFlags` = 0 -> Sound cleared (warn)
4. Link `Index` out of range -> engine load failure (error)
5. `FadeType` 0 -> all fade fields ignored (info)

---

### IFO — Module Info (`module.ifo`)

**Binary**: `k1_win_gog_swkotor.exe` (GOG Windows)

#### Decompiled Functions

| Function | Address | Size | Notes |
|---|---|---|---|
| `CSWSModule::LoadModuleStart` | 0x4c9050 | 5666 B | Main IFO loader (696 decompiled lines) |
| `CSWSModule::SaveModuleIFOStart` | 0x4c7050 | 2066 B | IFO saver (cross-reference) |
| `CSWSModule::LoadModuleInProgress` | 0x4c5720 | 347 B | Area creation, no GFF reads |
| `CSWSModule::LoadModuleFinish` | 0x4c5880 | 245 B | Event dispatch, no GFF reads |

#### Root Fields (always read)

| Field | GFF Type | Default | Notes |
|---|---|---|---|
| `Mod_IsSaveGame` | BYTE | current value | Self-defaulting |
| `Mod_IsNWMFile` | BYTE | current value | Self-defaulting |
| `Mod_NWMResName` | String | current value | Only read when IsNWMFile == 1 |
| `Mod_ID` | VOID(32) | null | 32-byte module ID blob |
| `Mod_Creator_ID` | INT | 0 | Stored at id_+0x20 |
| `Mod_Version` | DWORD | 0 | Stored at id_+0x24 |
| `Mod_Name` | LocString | empty | Module display name |
| `Mod_Description` | LocString | empty | Module description |
| `Mod_StartMovie` | ResRef | "" | Played on module load |
| `Mod_Tag` | String | "" | Module tag |
| `Mod_Entry_Area` | ResRef | "" | Starting area resref |
| `Mod_Entry_X` | FLOAT | 0.0 | Entry position X |
| `Mod_Entry_Y` | FLOAT | 0.0 | Entry position Y |
| `Mod_Entry_Z` | FLOAT | 0.0 | Entry position Z |
| `Mod_Entry_Dir_X` | FLOAT | 0.0 | Entry direction X |
| `Mod_Entry_Dir_Y` | FLOAT | 0.0 | Entry direction Y |
| `Mod_MinPerHour` | BYTE | 0 | Minutes per game hour |
| `Mod_DawnHour` | BYTE | 0 | Dawn hour |
| `Mod_DuskHour` | BYTE | 0 | Dusk hour |
| `Mod_XPScale` | BYTE | 10 | XP scaling factor |

#### Save-Game-Only Root Fields (isLoadGame != 0)

| Field | GFF Type | Default | Notes |
|---|---|---|---|
| `Mod_StartYear` | DWORD | 1340 (0x53C) | Game calendar year |
| `Mod_StartMonth` | BYTE | 6 | Calendar month |
| `Mod_StartDay` | BYTE | 1 | Calendar day |
| `Mod_StartHour` | BYTE | 23 | Calendar hour |
| `Mod_Transition` | DWORD | 0 | Transition state |
| `Mod_StartMinute` | WORD | 0 | Calendar minute |
| `Mod_StartSecond` | WORD | 0 | Calendar second |
| `Mod_StartMiliSec` | WORD | 0 | Calendar millisecond |
| `Mod_PauseTime` | DWORD | 0 | Paused time-of-day (ms) |
| `Mod_PauseDay` | DWORD | 0 | Paused calendar day |
| `Mod_Effect_NxtId` | DWORD64 | 0 | Next effect ID counter |
| `Mod_NextCharId0` | DWORD | 0 | Next character ID (low) |
| `Mod_NextCharId1` | DWORD | 0 | Next character ID (high) |
| `Mod_NextObjId0` | DWORD | 0 | Next object ID (low) |
| `Mod_NextObjId1` | DWORD | 0 | Next object ID (high) |

#### Scripts (always read, all ResRef, default "")

`Mod_OnHeartbeat` (scripts[0]), `Mod_OnUsrDefined` (scripts[1]),
`Mod_OnModLoad` (scripts[2]), `Mod_OnModStart` (scripts[3]),
`Mod_OnClientEntr` (scripts[4]), `Mod_OnClientLeav` (scripts[5]),
`Mod_OnActvtItem` (scripts[6]), `Mod_OnAcquirItem` (scripts[7]),
`Mod_OnUnAqreItem` (scripts[8]), `Mod_OnPlrDeath` (scripts[9]),
`Mod_OnPlrDying` (scripts[10]), `Mod_OnSpawnBtnDn` (scripts[11]),
`Mod_OnPlrRest` (scripts[12]), `Mod_OnPlrLvlUp` (scripts[13]),
`Mod_OnEquipItem` (scripts[14])

Note: `Mod_OnEquipItem` is read in LoadModuleStart but NOT written by SaveModuleIFOStart.

#### Lists

| List Label | Struct Type | Fields |
|---|---|---|
| `Mod_Expan_List` | 0 | Expansion_Name (LocString), Expansion_ID (INT) |
| `Mod_CutSceneList` | 1 | CutScene_Name (ResRef), CutScene_ID (DWORD) |
| `Mod_Area_list` | 6 | Area_Name (ResRef), ObjectId (DWORD, save-only) |
| `Mod_PlayerList` | save-only | Mod_CommntyName (String), Mod_FirstName (LocString), Mod_LastName (LocString), Mod_IsPrimaryPlr (BYTE) |
| `Mod_Tokens` | 7 | Mod_TokensNumber (DWORD), Mod_TokensValue (String) |

#### Behavioral Findings

- **Entry direction fallback**: If `Mod_Entry_Dir_Y` field not found (local_bc==0), engine forces Dir_X=1.0 and Dir_Y=0.0 (facing east).
- **Day/night state**: Computed from dawn_hour, dusk_hour, current_hour. Determines field67_0x1bc (1=day, 2=night, 3=dawn, 4=dusk).
- **Mod_Hak**: Written by Save but NOT read by Load. Save-only field.
- **Mod_OnEquipItem**: Read by Load (scripts[14]) but NOT written by Save. Load-only field.
- **Mod_NWMResName**: Conditionally read only when Mod_IsNWMFile == 1.
- **Mod_Area_list**: Only first element is used (single area per module in K1). ObjectId only read for save games.
- **Mod_PlayerList, Mod_Tokens, VarTable, EventQueue**: Only read for save games (inside is_save_game block).
- **REPUTE.fac**: Loaded separately from FAC file, not from IFO GFF. Not part of IFO schema.

#### Linter Rules

1. `Mod_Entry_Dir_X`/`Mod_Entry_Dir_Y` both 0.0 -> engine fallback to (1.0, 0.0), suspicious (info)
2. `Mod_XPScale` default is 10; value of 0 would disable XP (warn)
3. `Mod_DawnHour` == `Mod_DuskHour` -> always daytime (info)
4. `Mod_Area_list` empty -> no area to load (error)
5. `Mod_IsNWMFile` == 1 but `Mod_NWMResName` missing -> conditional field expected (warn)

