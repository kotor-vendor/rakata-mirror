# UTD — Door (2026-02-21)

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

