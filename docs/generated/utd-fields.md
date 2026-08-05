<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `Tag` | CExoString | reads it | keeps `""` | [1] |
| `LocName` | CExoLocString | reads it | stamps `empty` | [1] |
| `Description` | CExoLocString | reads it | stamps `empty` | [1] |
| `Conversation` | CResRef | reads it | stamps `""` | [1] |
| `Faction` | DWORD | reads it | keeps `0` | [1] |
| `Appearance` | DWORD | reads it | **NOT EXAMINED** |  |
| `GenericType` | BYTE | reads it | keeps `0` | [1] |
| `OpenState` | BYTE | reads it | keeps `0` | [1] |
| `HP` | SHORT | reads it | keeps `1` | [2] |
| `CurrentHP` | SHORT | reads it | **NOT EXAMINED** |  |
| `Hardness` | BYTE | reads it | stamps `0` | [1] |
| `Fort` | BYTE | reads it | keeps `0` | [1] |
| `Ref` | BYTE | reads it | keeps `0` | [1] |
| `Will` | BYTE | reads it | keeps `0` | [1] |
| `Plot` | BYTE | reads it | keeps `0` | [1] |
| `Static` | BYTE | reads it | stamps `0` | [3] |
| `Invulnerable` | BYTE | reads it | keeps `0` | [1] |
| `Min1HP` | BYTE | reads it | keeps `0` | [1] |
| `Locked` | BYTE | reads it | keeps `0` | [1] |
| `Lockable` | BYTE | reads it | **NOT EXAMINED** |  |
| `OpenLockDC` | BYTE | reads it | keeps `0` | [1] |
| `CloseLockDC` | BYTE | reads it | keeps `0` | [1] |
| `SecretDoorDC` | BYTE | reads it | keeps `0` | [1] |
| `KeyName` | CExoString | reads it | **NOT EXAMINED** |  |
| `KeyRequired` | BYTE | reads it | keeps `0` | [1] |
| `AutoRemoveKey` | BYTE | reads it | keeps `0` | [1] |
| `Bearing` | FLOAT | reads it | keeps `0.0` | [1] |
| `PortraitId` | WORD | reads it | stamps `65535` | [4] |
| `Portrait` | CResRef | reads it | stamps `""` | [5] |
| `LinkedToFlags` | BYTE | never reads it: utd.md: LoadDoorExternal overlays this from the save instance immediately after LoadDoor returns, unconditionally whenever the template branch is taken, and a .utd blueprint only ever reaches LoadDoor through that branch | **NOT EXAMINED** |  |
| `LinkedTo` | CExoString | never reads it: utd.md: LoadDoorExternal overlays this from the save instance immediately after LoadDoor returns, unconditionally whenever the template branch is taken, and a .utd blueprint only ever reaches LoadDoor through that branch | **NOT EXAMINED** |  |
| `LinkedToModule` | CResRef | never reads it: utd.md: LoadDoorExternal overlays this from the save instance immediately after LoadDoor returns, unconditionally whenever the template branch is taken, and a .utd blueprint only ever reaches LoadDoor through that branch | **NOT EXAMINED** |  |
| `TransitionDestin` | CExoLocString | never reads it: utd.md: LoadDoorExternal overlays this from the save instance immediately after LoadDoor returns, unconditionally whenever the template branch is taken, and a .utd blueprint only ever reaches LoadDoor through that branch | **NOT EXAMINED** |  |
| `LoadScreenID` | WORD | reads it | stamps `0` | [1] |
| `TrapType` | BYTE | reads it | keeps `255` | [6] |
| `TrapDisarmable` | BYTE | reads it | keeps `1` | [7] |
| `TrapDetectable` | BYTE | reads it | keeps `1` | [7] |
| `DisarmDC` | BYTE | reads it | keeps `0` | [1] |
| `TrapDetectDC` | BYTE | reads it | keeps `0` | [1] |
| `TrapFlag` | BYTE | reads it | keeps `0` | [1] |
| `TrapOneShot` | BYTE | reads it | keeps `1` | [7] |
| `OnClosed` | CResRef | reads it | keeps `"default"` | [8] |
| `OnDamaged` | CResRef | reads it | keeps `"default"` | [8] |
| `OnDeath` | CResRef | reads it | keeps `"default"` | [8] |
| `OnDisarm` | CResRef | reads it | keeps `"default"` | [8] |
| `OnHeartbeat` | CResRef | reads it | keeps `"default"` | [8] |
| `OnLock` | CResRef | reads it | keeps `"default"` | [8] |
| `OnMeleeAttacked` | CResRef | reads it | keeps `"default"` | [8] |
| `OnOpen` | CResRef | reads it | keeps `"default"` | [8] |
| `OnSpellCastAt` | CResRef | reads it | keeps `"default"` | [8] |
| `OnTrapTriggered` | CResRef | reads it | keeps `"default"` | [8] |
| `OnUnlock` | CResRef | reads it | keeps `"default"` | [8] |
| `OnUserDefined` | CResRef | reads it | keeps `"default"` | [8] |
| `OnClick` | CResRef | reads it | keeps `"default"` | [8] |
| `OnFailToOpen` | CResRef | reads it | keeps `"default"` | [8] |
| `OnDialog` | CResRef | reads it | keeps `"default"` | [8] |
| `TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `Comment` | CExoString | reads it | **NOT EXAMINED** |  |
| `PaletteID` | BYTE | reads it | **NOT EXAMINED** |  |
| `AnimationState` | BYTE | reads it | **NOT EXAMINED** |  |
| `OpenLockDiff` | BYTE | never reads it: utd.md: a full-text search of LoadDoor's decompiled body lists exactly seven fields never read anywhere in the function, and this is one of them | not one constant | [9] |
| `OpenLockDiffMod` | CHAR | never reads it: utd.md: a full-text search of LoadDoor's decompiled body lists exactly seven fields never read anywhere in the function, and this is one of them | not one constant | [9] |
| `NotBlastable` | BYTE | never reads it: utd.md: a full-text search of LoadDoor's decompiled body lists exactly seven fields never read anywhere in the function, and this is one of them | not one constant | [9] |
| `Interruptable` | BYTE | reads it | **NOT EXAMINED** |  |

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
