<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `Tag` | CExoString | reads it | keeps `""` | utt.md: the remaining fields are unconditional literals |
| `LocalizedName` | CExoLocString | reads it | stamps `empty` | utt.md: the remaining fields are unconditional literals |
| `Faction` | DWORD | reads it | keeps `0` | utt.md: a found-flag leaves the prior value in place when the label is absent |
| `Cursor` | BYTE | reads it | stamps `0` | utt.md: the remaining fields are unconditional literals |
| `KeyName` | CExoString | reads it | stamps `""` | utt.md: the remaining fields are unconditional literals |
| `PortraitId` | WORD | reads it | stamps `65535` | utt.md: an absent PortraitId stamps 0xFFFF, inside the range that defers to the Portrait resref |
| `Portrait` | CResRef | reads it | stamps `""` | utt.md: an absent PortraitId stamps 0xFFFF, inside the range that defers to the Portrait resref |
| `ScriptHeartbeat` | CResRef | reads it | keeps `"default"` | utt.md: the trigger constructor seeds all seven script slots with the literal `default` |
| `ScriptOnEnter` | CResRef | reads it | keeps `"default"` | utt.md: the trigger constructor seeds all seven script slots with the literal `default` |
| `ScriptOnExit` | CResRef | reads it | keeps `"default"` | utt.md: the trigger constructor seeds all seven script slots with the literal `default` |
| `ScriptUserDefine` | CResRef | reads it | keeps `"default"` | utt.md: the trigger constructor seeds all seven script slots with the literal `default` |
| `OnTrapTriggered` | CResRef | reads it | keeps `"default"` | utt.md: the trigger constructor seeds all seven script slots with the literal `default` |
| `OnDisarm` | CResRef | reads it | keeps `"default"` | utt.md: the trigger constructor seeds all seven script slots with the literal `default` |
| `OnClick` | CResRef | reads it | keeps `"default"` | utt.md: the trigger constructor seeds all seven script slots with the literal `default` |
| `TrapType` | BYTE | reads it | keeps `255` | utt.md: TrapType's absent default is the sentinel 0xFF |
| `TrapOneShot` | BYTE | reads it | keeps `1` | utt.md: TrapOneShot is the one trap flag that genuinely carries its constructed 1 |
| `TrapDisarmable` | BYTE | reads it | stamps `0` | utt.md: TrapDetectable and TrapDisarmable are constructed 1 and stamped 0 by their own reads |
| `TrapDetectable` | BYTE | reads it | stamps `0` | utt.md: TrapDetectable and TrapDisarmable are constructed 1 and stamped 0 by their own reads |
| `LinkedTo` | CExoString | never reads it: utt.md: LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch | **NOT EXAMINED** |  |
| `LinkedToFlags` | BYTE | never reads it: utt.md: LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch | **NOT EXAMINED** |  |
| `LinkedToModule` | CResRef | never reads it: utt.md: LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch | **NOT EXAMINED** |  |
| `AutoRemoveKey` | BYTE | reads it | keeps `0` | utt.md: a found-flag leaves the prior value in place when the label is absent |
| `TransitionDestin` | CExoLocString | never reads it: utt.md: LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch | **NOT EXAMINED** |  |
| `Type` | INT | reads it | stamps `0` | utt.md: the remaining fields are unconditional literals |
| `HighlightHeight` | FLOAT | reads it | **NOT EXAMINED** |  |
| `LoadScreenID` | WORD | reads it | stamps `0` | utt.md: the remaining fields are unconditional literals |
| `SetByPlayerParty` | BYTE | reads it | stamps `0` | utt.md: the remaining fields are unconditional literals |
| `CreatorId` | DWORD | reads it | stamps `2130706432` | utt.md: CSWSTrigger's constructor sets 0x7F000000 independently of the read, so the value is the same however a trigger comes into existence |
| `XPosition` | FLOAT | reads it | not one constant | utt.md: SetPosition and SetOrientation are only applied if the corresponding fields were present in the file at all, so an absent component leaves the object where construction put it rather than resolving a literal |
| `YPosition` | FLOAT | reads it | not one constant | utt.md: SetPosition and SetOrientation are only applied if the corresponding fields were present in the file at all, so an absent component leaves the object where construction put it rather than resolving a literal |
| `ZPosition` | FLOAT | reads it | not one constant | utt.md: SetPosition and SetOrientation are only applied if the corresponding fields were present in the file at all, so an absent component leaves the object where construction put it rather than resolving a literal |
| `XOrientation` | FLOAT | reads it | not one constant | utt.md: SetPosition and SetOrientation are only applied if the corresponding fields were present in the file at all, so an absent component leaves the object where construction put it rather than resolving a literal |
| `YOrientation` | FLOAT | reads it | not one constant | utt.md: SetPosition and SetOrientation are only applied if the corresponding fields were present in the file at all, so an absent component leaves the object where construction put it rather than resolving a literal |
| `ZOrientation` | FLOAT | reads it | not one constant | utt.md: SetPosition and SetOrientation are only applied if the corresponding fields were present in the file at all, so an absent component leaves the object where construction put it rather than resolving a literal |
| `Geometry` | List | reads it | not one constant | utt.md: the Geometry read is gated only on whether the struct it was handed contains a Geometry list at all, unlike the found-flag family beside it |
| `Geometry.PointX` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Geometry.PointY` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Geometry.PointZ` | FLOAT | reads it | **NOT EXAMINED** |  |
| `TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `Comment` | CExoString | reads it | **NOT EXAMINED** |  |
| `PaletteID` | BYTE | reads it | **NOT EXAMINED** |  |
| `TrapDetectDC` | BYTE | reads it | stamps `0` | utt.md: the remaining fields are unconditional literals |
| `DisarmDC` | BYTE | reads it | stamps `0` | utt.md: the remaining fields are unconditional literals |
| `TrapFlag` | BYTE | reads it | stamps `0` | utt.md: the remaining fields are unconditional literals |
| `PartyRequired` | BYTE | never reads it: utt.md: read by nothing on the trigger path | not one constant | utt.md: nothing reads this, so there is no absent-value for a reader to hold |
