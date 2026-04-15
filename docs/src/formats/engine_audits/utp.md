# UTP — Placeable (2026-02-21)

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

