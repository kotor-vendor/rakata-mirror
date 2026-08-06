<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `NumWords` | DWORD | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `VO_ID` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `CameraModel` | CResRef | **NOT EXAMINED** | stamps `""` | [1] |
| `DelayEntry` | DWORD | **NOT EXAMINED** | stamps `0` | [1] |
| `DelayReply` | DWORD | **NOT EXAMINED** | stamps `0` | [1] |
| `EndConversation` | CResRef | **NOT EXAMINED** | stamps `""` | [1] |
| `EndConverAbort` | CResRef | **NOT EXAMINED** | stamps `""` | [1] |
| `Skippable` | BYTE | **NOT EXAMINED** | stamps `1` | [2] |
| `ConversationType` | INT | **NOT EXAMINED** | stamps `0` | [3] |
| `ComputerType` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
| `AmbientTrack` | CResRef | **NOT EXAMINED** | stamps `""` | [1] |
| `UnequipItems` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
| `UnequipHItem` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
| `AnimatedCut` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
| `OldHitCheck` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
| `EntryList` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `EntryList.Comment` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `EntryList.Text` | CExoLocString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `EntryList.Script` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `EntryList.Speaker` | CExoString | **NOT EXAMINED** | stamps `""` | [1] |
| `EntryList.WaitFlags` | DWORD | **NOT EXAMINED** | stamps `0` | [1] |
| `EntryList.Quest` | CExoString | **NOT EXAMINED** | stamps `""` | [1] |
| `EntryList.QuestEntry` | DWORD | **NOT EXAMINED** | stamps `0` | [1] |
| `EntryList.PlotIndex` | INT | **NOT EXAMINED** | stamps `0` | [1] |
| `EntryList.PlotXPPercentage` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [1] |
| `EntryList.Delay` | DWORD | **NOT EXAMINED** | stamps `0` | [1] |
| `EntryList.FadeType` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
| `EntryList.FadeColor` | Vector3 | **NOT EXAMINED** | stamps `(0.0, 0.0, 0.0)` | [4] |
| `EntryList.FadeDelay` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [4] |
| `EntryList.FadeLength` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [4] |
| `EntryList.Sound` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `EntryList.VO_ResRef` | CResRef | **NOT EXAMINED** | stamps `""` | [5] |
| `EntryList.SoundExists` | BYTE | **NOT EXAMINED** | stamps `128` | [6] |
| `EntryList.AnimList` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `EntryList.AnimList.Participant` | CExoString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `EntryList.AnimList.Animation` | WORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `EntryList.Listener` | CExoString | **NOT EXAMINED** | stamps `""` | [1] |
| `EntryList.CameraAngle` | DWORD | **NOT EXAMINED** | stamps `0` | [7] |
| `EntryList.CameraID` | INT | **NOT EXAMINED** | stamps `0` | [1] |
| `EntryList.CamHeightOffset` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [1] |
| `EntryList.TarHeightOffset` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [1] |
| `EntryList.CameraAnimation` | WORD | **NOT EXAMINED** | stamps `0` | [1] |
| `EntryList.CamVidEffect` | INT | **NOT EXAMINED** | stamps `-1` | [8] |
| `EntryList.CamFieldOfView` | FLOAT | **NOT EXAMINED** | stamps `-1.0` | [9] |
| `EntryList.RepliesList` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `EntryList.RepliesList.IsChild` | BYTE | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `EntryList.RepliesList.LinkComment` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `EntryList.RepliesList.Active` | CResRef | **NOT EXAMINED** | stamps `""` | [10] |
| `EntryList.RepliesList.Index` | DWORD | **NOT EXAMINED** | stamps `0` | [11] |
| `EntryList.RepliesList.DisplayInactive` | BYTE | **NOT EXAMINED** | stamps `0` | [12] |
| `ReplyList` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `ReplyList.Comment` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `ReplyList.Text` | CExoLocString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `ReplyList.Script` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `ReplyList.Speaker` | CExoString | **NOT EXAMINED** | stamps `""` | [1] |
| `ReplyList.WaitFlags` | DWORD | **NOT EXAMINED** | stamps `0` | [1] |
| `ReplyList.Quest` | CExoString | **NOT EXAMINED** | stamps `""` | [1] |
| `ReplyList.QuestEntry` | DWORD | **NOT EXAMINED** | stamps `0` | [1] |
| `ReplyList.PlotIndex` | INT | **NOT EXAMINED** | stamps `0` | [1] |
| `ReplyList.PlotXPPercentage` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [1] |
| `ReplyList.Delay` | DWORD | **NOT EXAMINED** | stamps `0` | [1] |
| `ReplyList.FadeType` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
| `ReplyList.FadeColor` | Vector3 | **NOT EXAMINED** | stamps `(0.0, 0.0, 0.0)` | [4] |
| `ReplyList.FadeDelay` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [4] |
| `ReplyList.FadeLength` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [4] |
| `ReplyList.Sound` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `ReplyList.VO_ResRef` | CResRef | **NOT EXAMINED** | stamps `""` | [5] |
| `ReplyList.SoundExists` | BYTE | **NOT EXAMINED** | stamps `128` | [6] |
| `ReplyList.AnimList` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `ReplyList.AnimList.Participant` | CExoString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `ReplyList.AnimList.Animation` | WORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `ReplyList.Listener` | CExoString | **NOT EXAMINED** | stamps `""` | [1] |
| `ReplyList.CameraAngle` | DWORD | **NOT EXAMINED** | stamps `0` | [7] |
| `ReplyList.CameraID` | INT | **NOT EXAMINED** | stamps `0` | [1] |
| `ReplyList.CamHeightOffset` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [1] |
| `ReplyList.TarHeightOffset` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [1] |
| `ReplyList.CameraAnimation` | WORD | **NOT EXAMINED** | stamps `0` | [1] |
| `ReplyList.CamVidEffect` | INT | **NOT EXAMINED** | stamps `-1` | [8] |
| `ReplyList.CamFieldOfView` | FLOAT | **NOT EXAMINED** | stamps `-1.0` | [9] |
| `ReplyList.EntriesList` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `ReplyList.EntriesList.IsChild` | BYTE | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `ReplyList.EntriesList.LinkComment` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `ReplyList.EntriesList.Active` | CResRef | **NOT EXAMINED** | stamps `""` | [10] |
| `ReplyList.EntriesList.Index` | DWORD | **NOT EXAMINED** | stamps `0` | [11] |
| `StartingList` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StartingList.IsChild` | BYTE | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `StartingList.LinkComment` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `StartingList.Active` | CResRef | **NOT EXAMINED** | stamps `""` | [10] |
| `StartingList.Index` | DWORD | **NOT EXAMINED** | stamps `0` | [11] |
| `StuntList` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StuntList.Participant` | CExoString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StuntList.StuntModel` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |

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
