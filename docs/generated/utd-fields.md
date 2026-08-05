<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `Tag` | CExoString | reads it | keeps `""` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `LocName` | CExoLocString | reads it | stamps `empty` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `Description` | CExoLocString | reads it | stamps `empty` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `Conversation` | CResRef | reads it | stamps `""` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `Faction` | DWORD | reads it | keeps `0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `Appearance` | DWORD | reads it | **NOT EXAMINED** |  |
| `GenericType` | BYTE | reads it | keeps `0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `OpenState` | BYTE | reads it | keeps `0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `HP` | SHORT | reads it | keeps `1` | utd.md: a door nominally starts alive, so HP carries a constructed 1 |
| `CurrentHP` | SHORT | reads it | **NOT EXAMINED** |  |
| `Hardness` | BYTE | reads it | stamps `0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `Fort` | BYTE | reads it | keeps `0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `Ref` | BYTE | reads it | keeps `0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `Will` | BYTE | reads it | keeps `0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `Plot` | BYTE | reads it | keeps `0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `Static` | BYTE | reads it | stamps `0` | utd.md: Hardness, Static and LoadScreenID use a fresh literal 0 rather than carry-over |
| `Invulnerable` | BYTE | reads it | keeps `0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `Min1HP` | BYTE | reads it | keeps `0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `Locked` | BYTE | reads it | keeps `0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `Lockable` | BYTE | reads it | **NOT EXAMINED** |  |
| `OpenLockDC` | BYTE | reads it | keeps `0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `CloseLockDC` | BYTE | reads it | keeps `0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `SecretDoorDC` | BYTE | reads it | keeps `0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `KeyName` | CExoString | reads it | **NOT EXAMINED** |  |
| `KeyRequired` | BYTE | reads it | keeps `0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `AutoRemoveKey` | BYTE | reads it | keeps `0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `Bearing` | FLOAT | reads it | keeps `0.0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `PortraitId` | WORD | reads it | stamps `65535` | utd.md: an absent PortraitId defaults to the literal sentinel 0xFFFF, which fails the < 0xFFFE check and routes to the string Portrait branch |
| `Portrait` | CResRef | reads it | stamps `""` | utd.md: Portrait itself defaults to an empty resref when absent |
| `LinkedToFlags` | BYTE | never reads it: utd.md: LoadDoorExternal overlays this from the save instance immediately after LoadDoor returns, unconditionally whenever the template branch is taken, and a .utd blueprint only ever reaches LoadDoor through that branch | **NOT EXAMINED** |  |
| `LinkedTo` | CExoString | never reads it: utd.md: LoadDoorExternal overlays this from the save instance immediately after LoadDoor returns, unconditionally whenever the template branch is taken, and a .utd blueprint only ever reaches LoadDoor through that branch | **NOT EXAMINED** |  |
| `LinkedToModule` | CResRef | never reads it: utd.md: LoadDoorExternal overlays this from the save instance immediately after LoadDoor returns, unconditionally whenever the template branch is taken, and a .utd blueprint only ever reaches LoadDoor through that branch | **NOT EXAMINED** |  |
| `TransitionDestin` | CExoLocString | never reads it: utd.md: LoadDoorExternal overlays this from the save instance immediately after LoadDoor returns, unconditionally whenever the template branch is taken, and a .utd blueprint only ever reaches LoadDoor through that branch | **NOT EXAMINED** |  |
| `LoadScreenID` | WORD | reads it | stamps `0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `TrapType` | BYTE | reads it | keeps `255` | utd.md: TrapType's absent default is the sentinel 0xFF, not a traps.2da row |
| `TrapDisarmable` | BYTE | reads it | keeps `1` | utd.md: TrapDetectable/TrapDisarmable/TrapOneShot carry over a constructor that arms all three |
| `TrapDetectable` | BYTE | reads it | keeps `1` | utd.md: TrapDetectable/TrapDisarmable/TrapOneShot carry over a constructor that arms all three |
| `DisarmDC` | BYTE | reads it | keeps `0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `TrapDetectDC` | BYTE | reads it | keeps `0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `TrapFlag` | BYTE | reads it | keeps `0` | utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults |
| `TrapOneShot` | BYTE | reads it | keeps `1` | utd.md: TrapDetectable/TrapDisarmable/TrapOneShot carry over a constructor that arms all three |
| `OnClosed` | CResRef | reads it | keeps `"default"` | utd.md: the door constructor seeds all fifteen script slots with the literal `default` |
| `OnDamaged` | CResRef | reads it | keeps `"default"` | utd.md: the door constructor seeds all fifteen script slots with the literal `default` |
| `OnDeath` | CResRef | reads it | keeps `"default"` | utd.md: the door constructor seeds all fifteen script slots with the literal `default` |
| `OnDisarm` | CResRef | reads it | keeps `"default"` | utd.md: the door constructor seeds all fifteen script slots with the literal `default` |
| `OnHeartbeat` | CResRef | reads it | keeps `"default"` | utd.md: the door constructor seeds all fifteen script slots with the literal `default` |
| `OnLock` | CResRef | reads it | keeps `"default"` | utd.md: the door constructor seeds all fifteen script slots with the literal `default` |
| `OnMeleeAttacked` | CResRef | reads it | keeps `"default"` | utd.md: the door constructor seeds all fifteen script slots with the literal `default` |
| `OnOpen` | CResRef | reads it | keeps `"default"` | utd.md: the door constructor seeds all fifteen script slots with the literal `default` |
| `OnSpellCastAt` | CResRef | reads it | keeps `"default"` | utd.md: the door constructor seeds all fifteen script slots with the literal `default` |
| `OnTrapTriggered` | CResRef | reads it | keeps `"default"` | utd.md: the door constructor seeds all fifteen script slots with the literal `default` |
| `OnUnlock` | CResRef | reads it | keeps `"default"` | utd.md: the door constructor seeds all fifteen script slots with the literal `default` |
| `OnUserDefined` | CResRef | reads it | keeps `"default"` | utd.md: the door constructor seeds all fifteen script slots with the literal `default` |
| `OnClick` | CResRef | reads it | keeps `"default"` | utd.md: the door constructor seeds all fifteen script slots with the literal `default` |
| `OnFailToOpen` | CResRef | reads it | keeps `"default"` | utd.md: the door constructor seeds all fifteen script slots with the literal `default` |
| `OnDialog` | CResRef | reads it | keeps `"default"` | utd.md: the door constructor seeds all fifteen script slots with the literal `default` |
| `TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `Comment` | CExoString | reads it | **NOT EXAMINED** |  |
| `PaletteID` | BYTE | reads it | **NOT EXAMINED** |  |
| `AnimationState` | BYTE | reads it | **NOT EXAMINED** |  |
| `OpenLockDiff` | BYTE | never reads it: utd.md: a full-text search of LoadDoor's decompiled body lists exactly seven fields never read anywhere in the function, and this is one of them | not one constant | utd.md: nothing reads this, so there is no absent-value for a reader to hold |
| `OpenLockDiffMod` | CHAR | never reads it: utd.md: a full-text search of LoadDoor's decompiled body lists exactly seven fields never read anywhere in the function, and this is one of them | not one constant | utd.md: nothing reads this, so there is no absent-value for a reader to hold |
| `NotBlastable` | BYTE | never reads it: utd.md: a full-text search of LoadDoor's decompiled body lists exactly seven fields never read anywhere in the function, and this is one of them | not one constant | utd.md: nothing reads this, so there is no absent-value for a reader to hold |
| `Interruptable` | BYTE | reads it | **NOT EXAMINED** |  |
