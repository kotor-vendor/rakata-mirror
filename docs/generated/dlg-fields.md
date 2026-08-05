<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `NumWords` | DWORD | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `VO_ID` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `CameraModel` | CResRef | reads it | stamps `""` | [1] |
| `DelayEntry` | DWORD | reads it | stamps `0` | [1] |
| `DelayReply` | DWORD | reads it | stamps `0` | [1] |
| `EndConversation` | CResRef | reads it | stamps `""` | [1] |
| `EndConverAbort` | CResRef | reads it | stamps `""` | [1] |
| `Skippable` | BYTE | reads it | stamps `1` | [2] |
| `ConversationType` | INT | reads it | stamps `0` | [3] |
| `ComputerType` | BYTE | reads it | stamps `0` | [1] |
| `AmbientTrack` | CResRef | reads it | stamps `""` | [1] |
| `UnequipItems` | BYTE | reads it | stamps `0` | [1] |
| `UnequipHItem` | BYTE | reads it | stamps `0` | [1] |
| `AnimatedCut` | BYTE | reads it | stamps `0` | [1] |
| `OldHitCheck` | BYTE | reads it | stamps `0` | [1] |
| `EntryList` | List | reads it | **NOT EXAMINED** |  |
| `EntryList.Comment` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `EntryList.Text` | CExoLocString | reads it | **NOT EXAMINED** |  |
| `EntryList.Script` | CResRef | reads it | **NOT EXAMINED** |  |
| `EntryList.Speaker` | CExoString | reads it | stamps `""` | [1] |
| `EntryList.WaitFlags` | DWORD | reads it | stamps `0` | [1] |
| `EntryList.Quest` | CExoString | reads it | stamps `""` | [1] |
| `EntryList.QuestEntry` | DWORD | reads it | stamps `0` | [1] |
| `EntryList.PlotIndex` | INT | reads it | stamps `0` | [1] |
| `EntryList.PlotXPPercentage` | FLOAT | reads it | stamps `0.0` | [1] |
| `EntryList.Delay` | DWORD | reads it | stamps `0` | [1] |
| `EntryList.FadeType` | BYTE | reads it | stamps `0` | [1] |
| `EntryList.FadeColor` | Vector | reads it | stamps `(0.0, 0.0, 0.0)` | [4] |
| `EntryList.FadeDelay` | FLOAT | reads it | stamps `0.0` | [4] |
| `EntryList.FadeLength` | FLOAT | reads it | stamps `0.0` | [4] |
| `EntryList.Sound` | CResRef | reads it | **NOT EXAMINED** |  |
| `EntryList.VO_ResRef` | CResRef | reads it | stamps `""` | [5] |
| `EntryList.SoundExists` | BYTE | reads it | stamps `128` | [6] |
| `EntryList.AnimList` | List | reads it | **NOT EXAMINED** |  |
| `EntryList.AnimList.Participant` | CExoString | reads it | **NOT EXAMINED** |  |
| `EntryList.AnimList.Animation` | WORD | reads it | **NOT EXAMINED** |  |
| `EntryList.Listener` | CExoString | reads it | stamps `""` | [1] |
| `EntryList.CameraAngle` | DWORD | reads it | stamps `0` | [7] |
| `EntryList.CameraID` | INT | reads it | stamps `0` | [1] |
| `EntryList.CamHeightOffset` | FLOAT | reads it | stamps `0.0` | [1] |
| `EntryList.TarHeightOffset` | FLOAT | reads it | stamps `0.0` | [1] |
| `EntryList.CameraAnimation` | WORD | reads it | stamps `0` | [1] |
| `EntryList.CamVidEffect` | INT | reads it | stamps `-1` | [8] |
| `EntryList.CamFieldOfView` | FLOAT | reads it | stamps `-1.0` | [9] |
| `EntryList.RepliesList` | List | reads it | **NOT EXAMINED** |  |
| `EntryList.RepliesList.IsChild` | BYTE | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `EntryList.RepliesList.LinkComment` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `EntryList.RepliesList.Active` | CResRef | reads it | stamps `""` | [10] |
| `EntryList.RepliesList.Index` | DWORD | reads it | stamps `0` | [11] |
| `EntryList.RepliesList.DisplayInactive` | BYTE | reads it | stamps `0` | [12] |
| `ReplyList` | List | reads it | **NOT EXAMINED** |  |
| `ReplyList.Comment` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `ReplyList.Text` | CExoLocString | reads it | **NOT EXAMINED** |  |
| `ReplyList.Script` | CResRef | reads it | **NOT EXAMINED** |  |
| `ReplyList.Speaker` | CExoString | reads it | stamps `""` | [1] |
| `ReplyList.WaitFlags` | DWORD | reads it | stamps `0` | [1] |
| `ReplyList.Quest` | CExoString | reads it | stamps `""` | [1] |
| `ReplyList.QuestEntry` | DWORD | reads it | stamps `0` | [1] |
| `ReplyList.PlotIndex` | INT | reads it | stamps `0` | [1] |
| `ReplyList.PlotXPPercentage` | FLOAT | reads it | stamps `0.0` | [1] |
| `ReplyList.Delay` | DWORD | reads it | stamps `0` | [1] |
| `ReplyList.FadeType` | BYTE | reads it | stamps `0` | [1] |
| `ReplyList.FadeColor` | Vector | reads it | stamps `(0.0, 0.0, 0.0)` | [4] |
| `ReplyList.FadeDelay` | FLOAT | reads it | stamps `0.0` | [4] |
| `ReplyList.FadeLength` | FLOAT | reads it | stamps `0.0` | [4] |
| `ReplyList.Sound` | CResRef | reads it | **NOT EXAMINED** |  |
| `ReplyList.VO_ResRef` | CResRef | reads it | stamps `""` | [5] |
| `ReplyList.SoundExists` | BYTE | reads it | stamps `128` | [6] |
| `ReplyList.AnimList` | List | reads it | **NOT EXAMINED** |  |
| `ReplyList.AnimList.Participant` | CExoString | reads it | **NOT EXAMINED** |  |
| `ReplyList.AnimList.Animation` | WORD | reads it | **NOT EXAMINED** |  |
| `ReplyList.Listener` | CExoString | reads it | stamps `""` | [1] |
| `ReplyList.CameraAngle` | DWORD | reads it | stamps `0` | [7] |
| `ReplyList.CameraID` | INT | reads it | stamps `0` | [1] |
| `ReplyList.CamHeightOffset` | FLOAT | reads it | stamps `0.0` | [1] |
| `ReplyList.TarHeightOffset` | FLOAT | reads it | stamps `0.0` | [1] |
| `ReplyList.CameraAnimation` | WORD | reads it | stamps `0` | [1] |
| `ReplyList.CamVidEffect` | INT | reads it | stamps `-1` | [8] |
| `ReplyList.CamFieldOfView` | FLOAT | reads it | stamps `-1.0` | [9] |
| `ReplyList.EntriesList` | List | reads it | **NOT EXAMINED** |  |
| `ReplyList.EntriesList.IsChild` | BYTE | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `ReplyList.EntriesList.LinkComment` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `ReplyList.EntriesList.Active` | CResRef | reads it | stamps `""` | [10] |
| `ReplyList.EntriesList.Index` | DWORD | reads it | stamps `0` | [11] |
| `StartingList` | List | reads it | **NOT EXAMINED** |  |
| `StartingList.IsChild` | BYTE | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `StartingList.LinkComment` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `StartingList.Active` | CResRef | reads it | stamps `""` | [10] |
| `StartingList.Index` | DWORD | reads it | stamps `0` | [11] |
| `StuntList` | List | reads it | **NOT EXAMINED** |  |
| `StuntList.Participant` | CExoString | reads it | **NOT EXAMINED** |  |
| `StuntList.StuntModel` | CResRef | reads it | **NOT EXAMINED** |  |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. dlg.md: an unconditional literal default at the read site
2. dlg.md: Skippable explicitly defaults to 1 (true) when missing
3. dlg.md: ConversationType defaults to 0 and that default is itself the sentinel deciding the branch, so an absent field takes the Cinematic path
4. dlg.md: FadeColor, FadeDelay and FadeLength each default at their own read site, distinct from the later FadeType == 0 pass that zeroes them again
5. dlg.md: each read constructs its own fresh empty resref immediately before the call, not a value carried over from Sound or from any prior state
6. dlg.md: SoundExists resolves to 0x80 when absent, not 0 or 1, and neither the runtime downgrade nor an explicit file value overrides that
7. dlg.md: CameraAngle defaults to 0, a plain ungated default; it is the value later checked against 6 to gate CameraID, but the default carries no special meaning
8. dlg.md: CamVidEffect defaults to -1 if missing, confirmed against the binary
9. dlg.md: an entirely missing CamFieldOfView forces the perspective to -1.0, the same value an explicitly negative one produces
10. dlg.md: an absent Active is an empty resref and genuinely means always active, since the condition check returns true for an empty resref without running a script
11. dlg.md: an absent Index resolves to 0 and is bounds-checked like an explicit 0, so it silently links to the first element of the target list
12. dlg.md: DisplayInactive defaults to 0, which drops a failing reply from the outgoing list rather than showing it disabled
