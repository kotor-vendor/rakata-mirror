<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `LinkedTo` | CExoString | never reads it \[1\] | **NOT EXAMINED** |
| `LinkedToFlags` | BYTE | never reads it \[1\] | **NOT EXAMINED** |
| `LinkedToModule` | CResRef | never reads it \[1\] | **NOT EXAMINED** |
| `TransitionDestin` | CExoLocString | never reads it \[1\] | **NOT EXAMINED** |
| `PartyRequired` | BYTE | never reads it \[2\] | not one constant \[3\] |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `Tag` | CExoString | keeps `""` \[4\] |
| `LocalizedName` | CExoLocString | stamps `empty` \[4\] |
| `Faction` | DWORD | keeps `0` \[5\] |
| `Cursor` | BYTE | stamps `0` \[4\] |
| `KeyName` | CExoString | stamps `""` \[4\] |
| `PortraitId` | WORD | stamps `65535` \[6\] |
| `Portrait` | CResRef | stamps `""` \[6\] |
| `ScriptHeartbeat` | CResRef | keeps `"default"` \[7\] |
| `ScriptOnEnter` | CResRef | keeps `"default"` \[7\] |
| `ScriptOnExit` | CResRef | keeps `"default"` \[7\] |
| `ScriptUserDefine` | CResRef | keeps `"default"` \[7\] |
| `OnTrapTriggered` | CResRef | keeps `"default"` \[7\] |
| `OnDisarm` | CResRef | keeps `"default"` \[7\] |
| `OnClick` | CResRef | keeps `"default"` \[7\] |
| `TrapType` | BYTE | keeps `255` \[8\] |
| `TrapOneShot` | BYTE | keeps `1` \[9\] |
| `TrapDisarmable` | BYTE | stamps `0` \[10\] |
| `TrapDetectable` | BYTE | stamps `0` \[10\] |
| `AutoRemoveKey` | BYTE | keeps `0` \[5\] |
| `Type` | INT | stamps `0` \[4\] |
| `HighlightHeight` | FLOAT | **NOT EXAMINED** |
| `LoadScreenID` | WORD | stamps `0` \[4\] |
| `SetByPlayerParty` | BYTE | stamps `0` \[4\] |
| `CreatorId` | DWORD | stamps `2130706432` \[11\] |
| `XPosition` | FLOAT | not one constant \[12\] |
| `YPosition` | FLOAT | not one constant \[12\] |
| `ZPosition` | FLOAT | not one constant \[12\] |
| `XOrientation` | FLOAT | not one constant \[12\] |
| `YOrientation` | FLOAT | not one constant \[12\] |
| `ZOrientation` | FLOAT | not one constant \[12\] |
| `Geometry` | List | not one constant \[13\] |
| `Geometry.PointX` | FLOAT | **NOT EXAMINED** |
| `Geometry.PointY` | FLOAT | **NOT EXAMINED** |
| `Geometry.PointZ` | FLOAT | **NOT EXAMINED** |
| `TemplateResRef` | CResRef | **NOT EXAMINED** |
| `Comment` | CExoString | **NOT EXAMINED** |
| `PaletteID` | BYTE | **NOT EXAMINED** |
| `TrapDetectDC` | BYTE | stamps `0` \[4\] |
| `DisarmDC` | BYTE | stamps `0` \[4\] |
| `TrapFlag` | BYTE | stamps `0` \[4\] |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. [utt.md](utt.md): LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch
2. [utt.md](utt.md): read by nothing on the trigger path
3. [utt.md](utt.md): nothing reads this, so there is no absent-value for a reader to hold
4. [utt.md](utt.md): the remaining fields are unconditional literals
5. [utt.md](utt.md): a found-flag leaves the prior value in place when the label is absent
6. [utt.md](utt.md): an absent PortraitId stamps 0xFFFF, inside the range that defers to the Portrait resref
7. [utt.md](utt.md): the trigger constructor seeds all seven script slots with the literal `default`
8. [utt.md](utt.md): TrapType's absent default is the sentinel 0xFF
9. [utt.md](utt.md): TrapOneShot is the one trap flag that genuinely carries its constructed 1
10. [utt.md](utt.md): TrapDetectable and TrapDisarmable are constructed 1 and stamped 0 by their own reads
11. [utt.md](utt.md): CSWSTrigger's constructor sets 0x7F000000 independently of the read, so the value is the same however a trigger comes into existence
12. [utt.md](utt.md): SetPosition and SetOrientation are only applied if the corresponding fields were present in the file at all, so an absent component leaves the object where construction put it rather than resolving a literal
13. [utt.md](utt.md): the Geometry read is gated only on whether the struct it was handed contains a Geometry list at all, unlike the found-flag family beside it
