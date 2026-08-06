<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `NumWords` | DWORD | never reads it \[1\] | **NOT EXAMINED** |
| `VO_ID` | CExoString | never reads it \[1\] | **NOT EXAMINED** |
| `EntryList.Comment` | CExoString | never reads it \[1\] | **NOT EXAMINED** |
| `EntryList.RepliesList.IsChild` | BYTE | never reads it \[1\] | **NOT EXAMINED** |
| `EntryList.RepliesList.LinkComment` | CExoString | never reads it \[1\] | **NOT EXAMINED** |
| `ReplyList.Comment` | CExoString | never reads it \[1\] | **NOT EXAMINED** |
| `ReplyList.EntriesList.IsChild` | BYTE | never reads it \[1\] | **NOT EXAMINED** |
| `ReplyList.EntriesList.LinkComment` | CExoString | never reads it \[1\] | **NOT EXAMINED** |
| `StartingList.IsChild` | BYTE | never reads it \[1\] | **NOT EXAMINED** |
| `StartingList.LinkComment` | CExoString | never reads it \[1\] | **NOT EXAMINED** |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `CameraModel` | CResRef | stamps `""` \[2\] |
| `DelayEntry` | DWORD | stamps `0` \[2\] |
| `DelayReply` | DWORD | stamps `0` \[2\] |
| `EndConversation` | CResRef | stamps `""` \[2\] |
| `EndConverAbort` | CResRef | stamps `""` \[2\] |
| `Skippable` | BYTE | stamps `1` \[3\] |
| `ConversationType` | INT | stamps `0` \[4\] |
| `ComputerType` | BYTE | stamps `0` \[2\] |
| `AmbientTrack` | CResRef | stamps `""` \[2\] |
| `UnequipItems` | BYTE | stamps `0` \[2\] |
| `UnequipHItem` | BYTE | stamps `0` \[2\] |
| `AnimatedCut` | BYTE | stamps `0` \[2\] |
| `OldHitCheck` | BYTE | stamps `0` \[2\] |
| `EntryList` | List | **NOT EXAMINED** |
| `EntryList.Text` | CExoLocString | **NOT EXAMINED** |
| `EntryList.Script` | CResRef | **NOT EXAMINED** |
| `EntryList.Speaker` | CExoString | stamps `""` \[2\] |
| `EntryList.WaitFlags` | DWORD | stamps `0` \[2\] |
| `EntryList.Quest` | CExoString | stamps `""` \[2\] |
| `EntryList.QuestEntry` | DWORD | stamps `0` \[2\] |
| `EntryList.PlotIndex` | INT | stamps `0` \[2\] |
| `EntryList.PlotXPPercentage` | FLOAT | stamps `0.0` \[2\] |
| `EntryList.Delay` | DWORD | stamps `0` \[2\] |
| `EntryList.FadeType` | BYTE | stamps `0` \[2\] |
| `EntryList.FadeColor` | Vector3 | stamps `(0.0, 0.0, 0.0)` \[5\] |
| `EntryList.FadeDelay` | FLOAT | stamps `0.0` \[5\] |
| `EntryList.FadeLength` | FLOAT | stamps `0.0` \[5\] |
| `EntryList.Sound` | CResRef | **NOT EXAMINED** |
| `EntryList.VO_ResRef` | CResRef | stamps `""` \[6\] |
| `EntryList.SoundExists` | BYTE | stamps `128` \[7\] |
| `EntryList.AnimList` | List | **NOT EXAMINED** |
| `EntryList.AnimList.Participant` | CExoString | **NOT EXAMINED** |
| `EntryList.AnimList.Animation` | WORD | **NOT EXAMINED** |
| `EntryList.Listener` | CExoString | stamps `""` \[2\] |
| `EntryList.CameraAngle` | DWORD | stamps `0` \[8\] |
| `EntryList.CameraID` | INT | stamps `0` \[2\] |
| `EntryList.CamHeightOffset` | FLOAT | stamps `0.0` \[2\] |
| `EntryList.TarHeightOffset` | FLOAT | stamps `0.0` \[2\] |
| `EntryList.CameraAnimation` | WORD | stamps `0` \[2\] |
| `EntryList.CamVidEffect` | INT | stamps `-1` \[9\] |
| `EntryList.CamFieldOfView` | FLOAT | stamps `-1.0` \[10\] |
| `EntryList.RepliesList` | List | **NOT EXAMINED** |
| `EntryList.RepliesList.Active` | CResRef | stamps `""` \[11\] |
| `EntryList.RepliesList.Index` | DWORD | stamps `0` \[12\] |
| `EntryList.RepliesList.DisplayInactive` | BYTE | stamps `0` \[13\] |
| `ReplyList` | List | **NOT EXAMINED** |
| `ReplyList.Text` | CExoLocString | **NOT EXAMINED** |
| `ReplyList.Script` | CResRef | **NOT EXAMINED** |
| `ReplyList.Speaker` | CExoString | stamps `""` \[2\] |
| `ReplyList.WaitFlags` | DWORD | stamps `0` \[2\] |
| `ReplyList.Quest` | CExoString | stamps `""` \[2\] |
| `ReplyList.QuestEntry` | DWORD | stamps `0` \[2\] |
| `ReplyList.PlotIndex` | INT | stamps `0` \[2\] |
| `ReplyList.PlotXPPercentage` | FLOAT | stamps `0.0` \[2\] |
| `ReplyList.Delay` | DWORD | stamps `0` \[2\] |
| `ReplyList.FadeType` | BYTE | stamps `0` \[2\] |
| `ReplyList.FadeColor` | Vector3 | stamps `(0.0, 0.0, 0.0)` \[5\] |
| `ReplyList.FadeDelay` | FLOAT | stamps `0.0` \[5\] |
| `ReplyList.FadeLength` | FLOAT | stamps `0.0` \[5\] |
| `ReplyList.Sound` | CResRef | **NOT EXAMINED** |
| `ReplyList.VO_ResRef` | CResRef | stamps `""` \[6\] |
| `ReplyList.SoundExists` | BYTE | stamps `128` \[7\] |
| `ReplyList.AnimList` | List | **NOT EXAMINED** |
| `ReplyList.AnimList.Participant` | CExoString | **NOT EXAMINED** |
| `ReplyList.AnimList.Animation` | WORD | **NOT EXAMINED** |
| `ReplyList.Listener` | CExoString | stamps `""` \[2\] |
| `ReplyList.CameraAngle` | DWORD | stamps `0` \[8\] |
| `ReplyList.CameraID` | INT | stamps `0` \[2\] |
| `ReplyList.CamHeightOffset` | FLOAT | stamps `0.0` \[2\] |
| `ReplyList.TarHeightOffset` | FLOAT | stamps `0.0` \[2\] |
| `ReplyList.CameraAnimation` | WORD | stamps `0` \[2\] |
| `ReplyList.CamVidEffect` | INT | stamps `-1` \[9\] |
| `ReplyList.CamFieldOfView` | FLOAT | stamps `-1.0` \[10\] |
| `ReplyList.EntriesList` | List | **NOT EXAMINED** |
| `ReplyList.EntriesList.Active` | CResRef | stamps `""` \[11\] |
| `ReplyList.EntriesList.Index` | DWORD | stamps `0` \[12\] |
| `StartingList` | List | **NOT EXAMINED** |
| `StartingList.Active` | CResRef | stamps `""` \[11\] |
| `StartingList.Index` | DWORD | stamps `0` \[12\] |
| `StuntList` | List | **NOT EXAMINED** |
| `StuntList.Participant` | CExoString | **NOT EXAMINED** |
| `StuntList.StuntModel` | CResRef | **NOT EXAMINED** |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. the label string does not exist anywhere in the engine binary, so no read path can name it
2. [dlg.md](dlg.md): an unconditional literal default at the read site
3. [dlg.md](dlg.md): Skippable explicitly defaults to 1 (true) when missing
4. [dlg.md](dlg.md): ConversationType defaults to 0 and that default is itself the sentinel deciding the branch, so an absent field takes the Cinematic path
5. [dlg.md](dlg.md): FadeColor, FadeDelay and FadeLength each default at their own read site, distinct from the later FadeType == 0 pass that zeroes them again
6. [dlg.md](dlg.md): each read constructs its own fresh empty resref immediately before the call, not a value carried over from Sound or from any prior state
7. [dlg.md](dlg.md): SoundExists resolves to 0x80 when absent, not 0 or 1, and neither the runtime downgrade nor an explicit file value overrides that
8. [dlg.md](dlg.md): CameraAngle defaults to 0, a plain ungated default; it is the value later checked against 6 to gate CameraID, but the default carries no special meaning
9. [dlg.md](dlg.md): CamVidEffect defaults to -1 if missing, confirmed against the binary
10. [dlg.md](dlg.md): an entirely missing CamFieldOfView forces the perspective to -1.0, the same value an explicitly negative one produces
11. [dlg.md](dlg.md): an absent Active is an empty resref and genuinely means always active, since the condition check returns true for an empty resref without running a script
12. [dlg.md](dlg.md): an absent Index resolves to 0 and is bounds-checked like an explicit 0, so it silently links to the first element of the target list
13. [dlg.md](dlg.md): DisplayInactive defaults to 0, which drops a failing reply from the outgoing list rather than showing it disabled
