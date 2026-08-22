<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `OpenLockDiff` | BYTE | never reads it: a full-text search of LoadDoor's decompiled body lists exactly seven fields never read anywhere in the function, and this is one of them | not one constant; we substitute `0` |
| `OpenLockDiffMod` | CHAR | never reads it: a full-text search of LoadDoor's decompiled body lists exactly seven fields never read anywhere in the function, and this is one of them | not one constant; we substitute `0` |
| `NotBlastable` | BYTE | never reads it: a full-text search of LoadDoor's decompiled body lists exactly seven fields never read anywhere in the function, and this is one of them | not one constant; we substitute `0` |
| `LinkedToFlags` | BYTE | never reads it: LoadDoorExternal overlays this from the save instance immediately after LoadDoor returns, unconditionally whenever the template branch is taken, and a .utd blueprint only ever reaches LoadDoor through that branch | **NOT EXAMINED**; we substitute `0` |
| `LinkedTo` | CExoString | never reads it: LoadDoorExternal overlays this from the save instance immediately after LoadDoor returns, unconditionally whenever the template branch is taken, and a .utd blueprint only ever reaches LoadDoor through that branch | **NOT EXAMINED**; we substitute `""` |
| `LinkedToModule` | CResRef | never reads it: LoadDoorExternal overlays this from the save instance immediately after LoadDoor returns, unconditionally whenever the template branch is taken, and a .utd blueprint only ever reaches LoadDoor through that branch | **NOT EXAMINED**; we substitute `""` |
| `TransitionDestin` | CExoLocString | never reads it: LoadDoorExternal overlays this from the save instance immediately after LoadDoor returns, unconditionally whenever the template branch is taken, and a .utd blueprint only ever reaches LoadDoor through that branch | **NOT EXAMINED**; we substitute `empty` |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `TemplateResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Tag` | CExoString | keeps `""` |
| `LocName` | CExoLocString | stamps `empty` |
| `Description` | CExoLocString | stamps `empty` |
| `Comment` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `Conversation` | CResRef | stamps `""` |
| `Faction` | DWORD | keeps `0` |
| `GenericType` | BYTE | keeps `0` |
| `Appearance` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `OpenState` | BYTE | keeps `0` |
| `AnimationState` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Bearing` | FLOAT | keeps `0.0` |
| `Lockable` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Locked` | BYTE | keeps `0` |
| `KeyRequired` | BYTE | keeps `0` |
| `KeyName` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `AutoRemoveKey` | BYTE | keeps `0` |
| `OpenLockDC` | BYTE | keeps `0` |
| `CloseLockDC` | BYTE | keeps `0` |
| `SecretDoorDC` | BYTE | keeps `0` |
| `CurrentHP` | SHORT | **NOT EXAMINED**; we substitute `0` |
| `HP` | SHORT | keeps `1` |
| `Hardness` | BYTE | stamps `0` |
| `Fort` | BYTE | keeps `0` |
| `Ref` | BYTE | keeps `0` |
| `Will` | BYTE | keeps `0` |
| `Plot` | BYTE | keeps `0` |
| `Invulnerable` | BYTE | keeps `0` |
| `Min1HP` | BYTE | keeps `0` |
| `Static` | BYTE | stamps `0` |
| `Interruptable` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `PortraitId` | WORD | stamps `65535` |
| `Portrait` | CResRef | stamps `""` |
| `PaletteID` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `TrapDetectable` | BYTE | keeps `1` |
| `TrapDetectDC` | BYTE | keeps `0` |
| `TrapDisarmable` | BYTE | keeps `1` |
| `DisarmDC` | BYTE | keeps `0` |
| `TrapFlag` | BYTE | keeps `0` |
| `TrapOneShot` | BYTE | keeps `1` |
| `TrapType` | BYTE | keeps `255` |
| `OnClosed` | CResRef | keeps `"default"` |
| `OnDamaged` | CResRef | keeps `"default"` |
| `OnDeath` | CResRef | keeps `"default"` |
| `OnDisarm` | CResRef | keeps `"default"` |
| `OnHeartbeat` | CResRef | keeps `"default"` |
| `OnLock` | CResRef | keeps `"default"` |
| `OnMeleeAttacked` | CResRef | keeps `"default"` |
| `OnOpen` | CResRef | keeps `"default"` |
| `OnSpellCastAt` | CResRef | keeps `"default"` |
| `OnTrapTriggered` | CResRef | keeps `"default"` |
| `OnUnlock` | CResRef | keeps `"default"` |
| `OnUserDefined` | CResRef | keeps `"default"` |
| `OnClick` | CResRef | keeps `"default"` |
| `OnFailToOpen` | CResRef | keeps `"default"` |
| `OnDialog` | CResRef | keeps `"default"` |
| `LoadScreenID` | WORD | stamps `0` |

