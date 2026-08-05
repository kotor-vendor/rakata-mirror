<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `Tag` | CExoString | reads it | keeps `""` | [1] |
| `LocalizedName` | CExoLocString | reads it | stamps `empty` | [1] |
| `Faction` | DWORD | reads it | keeps `0` | [2] |
| `Cursor` | BYTE | reads it | stamps `0` | [1] |
| `KeyName` | CExoString | reads it | stamps `""` | [1] |
| `PortraitId` | WORD | reads it | stamps `65535` | [3] |
| `Portrait` | CResRef | reads it | stamps `""` | [3] |
| `ScriptHeartbeat` | CResRef | reads it | keeps `"default"` | [4] |
| `ScriptOnEnter` | CResRef | reads it | keeps `"default"` | [4] |
| `ScriptOnExit` | CResRef | reads it | keeps `"default"` | [4] |
| `ScriptUserDefine` | CResRef | reads it | keeps `"default"` | [4] |
| `OnTrapTriggered` | CResRef | reads it | keeps `"default"` | [4] |
| `OnDisarm` | CResRef | reads it | keeps `"default"` | [4] |
| `OnClick` | CResRef | reads it | keeps `"default"` | [4] |
| `TrapType` | BYTE | reads it | keeps `255` | [5] |
| `TrapOneShot` | BYTE | reads it | keeps `1` | [6] |
| `TrapDisarmable` | BYTE | reads it | stamps `0` | [7] |
| `TrapDetectable` | BYTE | reads it | stamps `0` | [7] |
| `LinkedTo` | CExoString | never reads it: utt.md: LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch | **NOT EXAMINED** |  |
| `LinkedToFlags` | BYTE | never reads it: utt.md: LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch | **NOT EXAMINED** |  |
| `LinkedToModule` | CResRef | never reads it: utt.md: LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch | **NOT EXAMINED** |  |
| `AutoRemoveKey` | BYTE | reads it | keeps `0` | [2] |
| `TransitionDestin` | CExoLocString | never reads it: utt.md: LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch | **NOT EXAMINED** |  |
| `Type` | INT | reads it | stamps `0` | [1] |
| `HighlightHeight` | FLOAT | reads it | **NOT EXAMINED** |  |
| `LoadScreenID` | WORD | reads it | stamps `0` | [1] |
| `SetByPlayerParty` | BYTE | reads it | stamps `0` | [1] |
| `CreatorId` | DWORD | reads it | stamps `2130706432` | [8] |
| `XPosition` | FLOAT | reads it | not one constant | [9] |
| `YPosition` | FLOAT | reads it | not one constant | [9] |
| `ZPosition` | FLOAT | reads it | not one constant | [9] |
| `XOrientation` | FLOAT | reads it | not one constant | [9] |
| `YOrientation` | FLOAT | reads it | not one constant | [9] |
| `ZOrientation` | FLOAT | reads it | not one constant | [9] |
| `Geometry` | List | reads it | not one constant | [10] |
| `Geometry.PointX` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Geometry.PointY` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Geometry.PointZ` | FLOAT | reads it | **NOT EXAMINED** |  |
| `TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `Comment` | CExoString | reads it | **NOT EXAMINED** |  |
| `PaletteID` | BYTE | reads it | **NOT EXAMINED** |  |
| `TrapDetectDC` | BYTE | reads it | stamps `0` | [1] |
| `DisarmDC` | BYTE | reads it | stamps `0` | [1] |
| `TrapFlag` | BYTE | reads it | stamps `0` | [1] |
| `PartyRequired` | BYTE | never reads it: utt.md: read by nothing on the trigger path | not one constant | [11] |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. utt.md: the remaining fields are unconditional literals
2. utt.md: a found-flag leaves the prior value in place when the label is absent
3. utt.md: an absent PortraitId stamps 0xFFFF, inside the range that defers to the Portrait resref
4. utt.md: the trigger constructor seeds all seven script slots with the literal `default`
5. utt.md: TrapType's absent default is the sentinel 0xFF
6. utt.md: TrapOneShot is the one trap flag that genuinely carries its constructed 1
7. utt.md: TrapDetectable and TrapDisarmable are constructed 1 and stamped 0 by their own reads
8. utt.md: CSWSTrigger's constructor sets 0x7F000000 independently of the read, so the value is the same however a trigger comes into existence
9. utt.md: SetPosition and SetOrientation are only applied if the corresponding fields were present in the file at all, so an absent component leaves the object where construction put it rather than resolving a literal
10. utt.md: the Geometry read is gated only on whether the struct it was handed contains a Geometry list at all, unlike the found-flag family beside it
11. utt.md: nothing reads this, so there is no absent-value for a reader to hold
