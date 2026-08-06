<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `Tag` | CExoString | **NOT EXAMINED** | keeps `""` | [1] |
| `LocName` | CExoLocString | **NOT EXAMINED** | stamps `empty` | [1] |
| `Description` | CExoLocString | **NOT EXAMINED** | stamps `empty` | [1] |
| `Conversation` | CResRef | **NOT EXAMINED** | stamps `""` | [1] |
| `Faction` | DWORD | **NOT EXAMINED** | keeps `0` | [1] |
| `Appearance` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `GenericType` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `OpenState` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `HP` | SHORT | **NOT EXAMINED** | keeps `1` | [2] |
| `CurrentHP` | SHORT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Hardness` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
| `Fort` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `Ref` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `Will` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `Plot` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `Static` | BYTE | **NOT EXAMINED** | stamps `0` | [3] |
| `Invulnerable` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `Min1HP` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `Locked` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `Lockable` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `OpenLockDC` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `CloseLockDC` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `SecretDoorDC` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `KeyName` | CExoString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `KeyRequired` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `AutoRemoveKey` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `Bearing` | FLOAT | **NOT EXAMINED** | keeps `0.0` | [1] |
| `PortraitId` | WORD | **NOT EXAMINED** | stamps `65535` | [4] |
| `Portrait` | CResRef | **NOT EXAMINED** | stamps `""` | [5] |
| `LinkedToFlags` | BYTE | never reads it: utd.md: LoadDoorExternal overlays this from the save instance immediately after LoadDoor returns, unconditionally whenever the template branch is taken, and a .utd blueprint only ever reaches LoadDoor through that branch | **NOT EXAMINED** |  |
| `LinkedTo` | CExoString | never reads it: utd.md: LoadDoorExternal overlays this from the save instance immediately after LoadDoor returns, unconditionally whenever the template branch is taken, and a .utd blueprint only ever reaches LoadDoor through that branch | **NOT EXAMINED** |  |
| `LinkedToModule` | CResRef | never reads it: utd.md: LoadDoorExternal overlays this from the save instance immediately after LoadDoor returns, unconditionally whenever the template branch is taken, and a .utd blueprint only ever reaches LoadDoor through that branch | **NOT EXAMINED** |  |
| `TransitionDestin` | CExoLocString | never reads it: utd.md: LoadDoorExternal overlays this from the save instance immediately after LoadDoor returns, unconditionally whenever the template branch is taken, and a .utd blueprint only ever reaches LoadDoor through that branch | **NOT EXAMINED** |  |
| `LoadScreenID` | WORD | **NOT EXAMINED** | stamps `0` | [1] |
| `TrapType` | BYTE | **NOT EXAMINED** | keeps `255` | [6] |
| `TrapDisarmable` | BYTE | **NOT EXAMINED** | keeps `1` | [7] |
| `TrapDetectable` | BYTE | **NOT EXAMINED** | keeps `1` | [7] |
| `DisarmDC` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `TrapDetectDC` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `TrapFlag` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `TrapOneShot` | BYTE | **NOT EXAMINED** | keeps `1` | [7] |
| `OnClosed` | CResRef | **NOT EXAMINED** | keeps `"default"` | [8] |
| `OnDamaged` | CResRef | **NOT EXAMINED** | keeps `"default"` | [8] |
| `OnDeath` | CResRef | **NOT EXAMINED** | keeps `"default"` | [8] |
| `OnDisarm` | CResRef | **NOT EXAMINED** | keeps `"default"` | [8] |
| `OnHeartbeat` | CResRef | **NOT EXAMINED** | keeps `"default"` | [8] |
| `OnLock` | CResRef | **NOT EXAMINED** | keeps `"default"` | [8] |
| `OnMeleeAttacked` | CResRef | **NOT EXAMINED** | keeps `"default"` | [8] |
| `OnOpen` | CResRef | **NOT EXAMINED** | keeps `"default"` | [8] |
| `OnSpellCastAt` | CResRef | **NOT EXAMINED** | keeps `"default"` | [8] |
| `OnTrapTriggered` | CResRef | **NOT EXAMINED** | keeps `"default"` | [8] |
| `OnUnlock` | CResRef | **NOT EXAMINED** | keeps `"default"` | [8] |
| `OnUserDefined` | CResRef | **NOT EXAMINED** | keeps `"default"` | [8] |
| `OnClick` | CResRef | **NOT EXAMINED** | keeps `"default"` | [8] |
| `OnFailToOpen` | CResRef | **NOT EXAMINED** | keeps `"default"` | [8] |
| `OnDialog` | CResRef | **NOT EXAMINED** | keeps `"default"` | [8] |
| `TemplateResRef` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Comment` | CExoString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `PaletteID` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `AnimationState` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `OpenLockDiff` | BYTE | never reads it: utd.md: a full-text search of LoadDoor's decompiled body lists exactly seven fields never read anywhere in the function, and this is one of them | not one constant | [9] |
| `OpenLockDiffMod` | CHAR | never reads it: utd.md: a full-text search of LoadDoor's decompiled body lists exactly seven fields never read anywhere in the function, and this is one of them | not one constant | [9] |
| `NotBlastable` | BYTE | never reads it: utd.md: a full-text search of LoadDoor's decompiled body lists exactly seven fields never read anywhere in the function, and this is one of them | not one constant | [9] |
| `Interruptable` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults
2. utd.md: a door nominally starts alive, so HP carries a constructed 1
3. utd.md: Hardness, Static and LoadScreenID use a fresh literal 0 rather than carry-over
4. utd.md: an absent PortraitId defaults to the literal sentinel 0xFFFF, which fails the < 0xFFFE check and routes to the string Portrait branch
5. utd.md: Portrait itself defaults to an empty resref when absent
6. utd.md: TrapType's absent default is the sentinel 0xFF, not a traps.2da row
7. utd.md: TrapDetectable/TrapDisarmable/TrapOneShot carry over a constructor that arms all three
8. utd.md: the door constructor seeds all fifteen script slots with the literal `default`
9. utd.md: nothing reads this, so there is no absent-value for a reader to hold
