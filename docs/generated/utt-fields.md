<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `Tag` | CExoString | **NOT EXAMINED** | keeps `""` | [1] |
| `LocalizedName` | CExoLocString | **NOT EXAMINED** | stamps `empty` | [1] |
| `Faction` | DWORD | **NOT EXAMINED** | keeps `0` | [2] |
| `Cursor` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
| `KeyName` | CExoString | **NOT EXAMINED** | stamps `""` | [1] |
| `PortraitId` | WORD | **NOT EXAMINED** | stamps `65535` | [3] |
| `Portrait` | CResRef | **NOT EXAMINED** | stamps `""` | [3] |
| `ScriptHeartbeat` | CResRef | **NOT EXAMINED** | keeps `"default"` | [4] |
| `ScriptOnEnter` | CResRef | **NOT EXAMINED** | keeps `"default"` | [4] |
| `ScriptOnExit` | CResRef | **NOT EXAMINED** | keeps `"default"` | [4] |
| `ScriptUserDefine` | CResRef | **NOT EXAMINED** | keeps `"default"` | [4] |
| `OnTrapTriggered` | CResRef | **NOT EXAMINED** | keeps `"default"` | [4] |
| `OnDisarm` | CResRef | **NOT EXAMINED** | keeps `"default"` | [4] |
| `OnClick` | CResRef | **NOT EXAMINED** | keeps `"default"` | [4] |
| `TrapType` | BYTE | **NOT EXAMINED** | keeps `255` | [5] |
| `TrapOneShot` | BYTE | **NOT EXAMINED** | keeps `1` | [6] |
| `TrapDisarmable` | BYTE | **NOT EXAMINED** | stamps `0` | [7] |
| `TrapDetectable` | BYTE | **NOT EXAMINED** | stamps `0` | [7] |
| `LinkedTo` | CExoString | never reads it: utt.md: LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch | **NOT EXAMINED** |  |
| `LinkedToFlags` | BYTE | never reads it: utt.md: LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch | **NOT EXAMINED** |  |
| `LinkedToModule` | CResRef | never reads it: utt.md: LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch | **NOT EXAMINED** |  |
| `AutoRemoveKey` | BYTE | **NOT EXAMINED** | keeps `0` | [2] |
| `TransitionDestin` | CExoLocString | never reads it: utt.md: LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch | **NOT EXAMINED** |  |
| `Type` | INT | **NOT EXAMINED** | stamps `0` | [1] |
| `HighlightHeight` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `LoadScreenID` | WORD | **NOT EXAMINED** | stamps `0` | [1] |
| `SetByPlayerParty` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
| `CreatorId` | DWORD | **NOT EXAMINED** | stamps `2130706432` | [8] |
| `XPosition` | FLOAT | **NOT EXAMINED** | not one constant | [9] |
| `YPosition` | FLOAT | **NOT EXAMINED** | not one constant | [9] |
| `ZPosition` | FLOAT | **NOT EXAMINED** | not one constant | [9] |
| `XOrientation` | FLOAT | **NOT EXAMINED** | not one constant | [9] |
| `YOrientation` | FLOAT | **NOT EXAMINED** | not one constant | [9] |
| `ZOrientation` | FLOAT | **NOT EXAMINED** | not one constant | [9] |
| `Geometry` | List | **NOT EXAMINED** | not one constant | [10] |
| `Geometry.PointX` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Geometry.PointY` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Geometry.PointZ` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TemplateResRef` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Comment` | CExoString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `PaletteID` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TrapDetectDC` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
| `DisarmDC` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
| `TrapFlag` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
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
