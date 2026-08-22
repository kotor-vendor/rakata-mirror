<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `LinkedTo` | CExoString | never reads it: LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch | **NOT EXAMINED**; we substitute `""` |
| `LinkedToFlags` | BYTE | never reads it: LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch | **NOT EXAMINED**; we substitute `0` |
| `LinkedToModule` | CResRef | never reads it: LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch | **NOT EXAMINED**; we substitute `""` |
| `TransitionDestin` | CExoLocString | never reads it: LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch | **NOT EXAMINED**; we substitute `empty` |
| `PartyRequired` | BYTE | never reads it: read by nothing on the trigger path | not one constant; we substitute `0` |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `Tag` | CExoString | keeps `""` |
| `LocalizedName` | CExoLocString | stamps `empty` |
| `Faction` | DWORD | keeps `0` |
| `Cursor` | BYTE | stamps `0` |
| `KeyName` | CExoString | stamps `""` |
| `PortraitId` | WORD | stamps `65535` |
| `Portrait` | CResRef | stamps `""` |
| `ScriptHeartbeat` | CResRef | keeps `"default"` |
| `ScriptOnEnter` | CResRef | keeps `"default"` |
| `ScriptOnExit` | CResRef | keeps `"default"` |
| `ScriptUserDefine` | CResRef | keeps `"default"` |
| `OnTrapTriggered` | CResRef | keeps `"default"` |
| `OnDisarm` | CResRef | keeps `"default"` |
| `OnClick` | CResRef | keeps `"default"` |
| `TrapType` | BYTE | keeps `255` |
| `TrapOneShot` | BYTE | keeps `1` |
| `TrapDisarmable` | BYTE | stamps `0` |
| `TrapDetectable` | BYTE | stamps `0` |
| `AutoRemoveKey` | BYTE | keeps `0` |
| `Type` | INT | stamps `0` |
| `HighlightHeight` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `LoadScreenID` | WORD | stamps `0` |
| `SetByPlayerParty` | BYTE | stamps `0` |
| `Geometry` | List | not one constant; we substitute `container` |
| `Geometry[].PointX` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Geometry[].PointY` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Geometry[].PointZ` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `TemplateResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Comment` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `PaletteID` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `TrapDetectDC` | BYTE | stamps `0` |
| `DisarmDC` | BYTE | stamps `0` |
| `TrapFlag` | BYTE | stamps `0` |
| `CreatorId` | DWORD | stamps `2130706432` |
| `XPosition` | FLOAT | not one constant; we substitute `0.0` |
| `YPosition` | FLOAT | not one constant; we substitute `0.0` |
| `ZPosition` | FLOAT | not one constant; we substitute `0.0` |
| `XOrientation` | FLOAT | not one constant; we substitute `0.0` |
| `YOrientation` | FLOAT | not one constant; we substitute `0.0` |
| `ZOrientation` | FLOAT | not one constant; we substitute `0.0` |

