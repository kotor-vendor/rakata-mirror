<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `LinkedToFlags` | BYTE | never reads it \[1\] | **NOT EXAMINED** |
| `LinkedTo` | CExoString | never reads it \[1\] | **NOT EXAMINED** |
| `LinkedToModule` | CResRef | never reads it \[1\] | **NOT EXAMINED** |
| `TransitionDestin` | CExoLocString | never reads it \[1\] | **NOT EXAMINED** |
| `OpenLockDiff` | BYTE | never reads it \[2\] | not one constant \[3\] |
| `OpenLockDiffMod` | CHAR | never reads it \[2\] | not one constant \[3\] |
| `NotBlastable` | BYTE | never reads it \[2\] | not one constant \[3\] |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `Tag` | CExoString | keeps `""` \[4\] |
| `LocName` | CExoLocString | stamps `empty` \[4\] |
| `Description` | CExoLocString | stamps `empty` \[4\] |
| `Conversation` | CResRef | stamps `""` \[4\] |
| `Faction` | DWORD | keeps `0` \[4\] |
| `Appearance` | DWORD | **NOT EXAMINED** |
| `GenericType` | BYTE | keeps `0` \[4\] |
| `OpenState` | BYTE | keeps `0` \[4\] |
| `HP` | SHORT | keeps `1` \[5\] |
| `CurrentHP` | SHORT | **NOT EXAMINED** |
| `Hardness` | BYTE | stamps `0` \[4\] |
| `Fort` | BYTE | keeps `0` \[4\] |
| `Ref` | BYTE | keeps `0` \[4\] |
| `Will` | BYTE | keeps `0` \[4\] |
| `Plot` | BYTE | keeps `0` \[4\] |
| `Static` | BYTE | stamps `0` \[6\] |
| `Invulnerable` | BYTE | keeps `0` \[4\] |
| `Min1HP` | BYTE | keeps `0` \[4\] |
| `Locked` | BYTE | keeps `0` \[4\] |
| `Lockable` | BYTE | **NOT EXAMINED** |
| `OpenLockDC` | BYTE | keeps `0` \[4\] |
| `CloseLockDC` | BYTE | keeps `0` \[4\] |
| `SecretDoorDC` | BYTE | keeps `0` \[4\] |
| `KeyName` | CExoString | **NOT EXAMINED** |
| `KeyRequired` | BYTE | keeps `0` \[4\] |
| `AutoRemoveKey` | BYTE | keeps `0` \[4\] |
| `Bearing` | FLOAT | keeps `0.0` \[4\] |
| `PortraitId` | WORD | stamps `65535` \[7\] |
| `Portrait` | CResRef | stamps `""` \[8\] |
| `LoadScreenID` | WORD | stamps `0` \[4\] |
| `TrapType` | BYTE | keeps `255` \[9\] |
| `TrapDisarmable` | BYTE | keeps `1` \[10\] |
| `TrapDetectable` | BYTE | keeps `1` \[10\] |
| `DisarmDC` | BYTE | keeps `0` \[4\] |
| `TrapDetectDC` | BYTE | keeps `0` \[4\] |
| `TrapFlag` | BYTE | keeps `0` \[4\] |
| `TrapOneShot` | BYTE | keeps `1` \[10\] |
| `OnClosed` | CResRef | keeps `"default"` \[11\] |
| `OnDamaged` | CResRef | keeps `"default"` \[11\] |
| `OnDeath` | CResRef | keeps `"default"` \[11\] |
| `OnDisarm` | CResRef | keeps `"default"` \[11\] |
| `OnHeartbeat` | CResRef | keeps `"default"` \[11\] |
| `OnLock` | CResRef | keeps `"default"` \[11\] |
| `OnMeleeAttacked` | CResRef | keeps `"default"` \[11\] |
| `OnOpen` | CResRef | keeps `"default"` \[11\] |
| `OnSpellCastAt` | CResRef | keeps `"default"` \[11\] |
| `OnTrapTriggered` | CResRef | keeps `"default"` \[11\] |
| `OnUnlock` | CResRef | keeps `"default"` \[11\] |
| `OnUserDefined` | CResRef | keeps `"default"` \[11\] |
| `OnClick` | CResRef | keeps `"default"` \[11\] |
| `OnFailToOpen` | CResRef | keeps `"default"` \[11\] |
| `OnDialog` | CResRef | keeps `"default"` \[11\] |
| `TemplateResRef` | CResRef | **NOT EXAMINED** |
| `Comment` | CExoString | **NOT EXAMINED** |
| `PaletteID` | BYTE | **NOT EXAMINED** |
| `AnimationState` | BYTE | **NOT EXAMINED** |
| `Interruptable` | BYTE | **NOT EXAMINED** |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. [utd.md](utd.md): LoadDoorExternal overlays this from the save instance immediately after LoadDoor returns, unconditionally whenever the template branch is taken, and a .utd blueprint only ever reaches LoadDoor through that branch
2. [utd.md](utd.md): a full-text search of LoadDoor's decompiled body lists exactly seven fields never read anywhere in the function, and this is one of them
3. [utd.md](utd.md): nothing reads this, so there is no absent-value for a reader to hold
4. [utd.md](utd.md): the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults
5. [utd.md](utd.md): a door nominally starts alive, so HP carries a constructed 1
6. [utd.md](utd.md): Hardness, Static and LoadScreenID use a fresh literal 0 rather than carry-over
7. [utd.md](utd.md): an absent PortraitId defaults to the literal sentinel 0xFFFF, which fails the < 0xFFFE check and routes to the string Portrait branch
8. [utd.md](utd.md): Portrait itself defaults to an empty resref when absent
9. [utd.md](utd.md): TrapType's absent default is the sentinel 0xFF, not a traps.2da row
10. [utd.md](utd.md): TrapDetectable/TrapDisarmable/TrapOneShot carry over a constructor that arms all three
11. [utd.md](utd.md): the door constructor seeds all fifteen script slots with the literal `default`
