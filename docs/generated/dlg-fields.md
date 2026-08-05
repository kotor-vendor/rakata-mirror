<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `NumWords` | DWORD | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `VO_ID` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `CameraModel` | CResRef | reads it | stamps `""` | dlg.md: an unconditional literal default at the read site |
| `DelayEntry` | DWORD | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `DelayReply` | DWORD | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `EndConversation` | CResRef | reads it | stamps `""` | dlg.md: an unconditional literal default at the read site |
| `EndConverAbort` | CResRef | reads it | stamps `""` | dlg.md: an unconditional literal default at the read site |
| `Skippable` | BYTE | reads it | stamps `1` | dlg.md: Skippable explicitly defaults to 1 (true) when missing |
| `ConversationType` | INT | reads it | stamps `0` | dlg.md: ConversationType defaults to 0 and that default is itself the sentinel deciding the branch, so an absent field takes the Cinematic path |
| `ComputerType` | BYTE | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `AmbientTrack` | CResRef | reads it | stamps `""` | dlg.md: an unconditional literal default at the read site |
| `UnequipItems` | BYTE | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `UnequipHItem` | BYTE | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `AnimatedCut` | BYTE | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `OldHitCheck` | BYTE | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `EntryList` | List | reads it | **NOT EXAMINED** |  |
| `EntryList.Comment` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `EntryList.Text` | CExoLocString | reads it | **NOT EXAMINED** |  |
| `EntryList.Script` | CResRef | reads it | **NOT EXAMINED** |  |
| `EntryList.Speaker` | CExoString | reads it | stamps `""` | dlg.md: an unconditional literal default at the read site |
| `EntryList.WaitFlags` | DWORD | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `EntryList.Quest` | CExoString | reads it | stamps `""` | dlg.md: an unconditional literal default at the read site |
| `EntryList.QuestEntry` | DWORD | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `EntryList.PlotIndex` | INT | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `EntryList.PlotXPPercentage` | FLOAT | reads it | stamps `0.0` | dlg.md: an unconditional literal default at the read site |
| `EntryList.Delay` | DWORD | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `EntryList.FadeType` | BYTE | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `EntryList.FadeColor` | Vector | reads it | stamps `(0.0, 0.0, 0.0)` | dlg.md: FadeColor, FadeDelay and FadeLength each default at their own read site, distinct from the later FadeType == 0 pass that zeroes them again |
| `EntryList.FadeDelay` | FLOAT | reads it | stamps `0.0` | dlg.md: FadeColor, FadeDelay and FadeLength each default at their own read site, distinct from the later FadeType == 0 pass that zeroes them again |
| `EntryList.FadeLength` | FLOAT | reads it | stamps `0.0` | dlg.md: FadeColor, FadeDelay and FadeLength each default at their own read site, distinct from the later FadeType == 0 pass that zeroes them again |
| `EntryList.Sound` | CResRef | reads it | **NOT EXAMINED** |  |
| `EntryList.VO_ResRef` | CResRef | reads it | stamps `""` | dlg.md: each read constructs its own fresh empty resref immediately before the call, not a value carried over from Sound or from any prior state |
| `EntryList.SoundExists` | BYTE | reads it | stamps `128` | dlg.md: SoundExists resolves to 0x80 when absent, not 0 or 1, and neither the runtime downgrade nor an explicit file value overrides that |
| `EntryList.AnimList` | List | reads it | **NOT EXAMINED** |  |
| `EntryList.AnimList.Participant` | CExoString | reads it | **NOT EXAMINED** |  |
| `EntryList.AnimList.Animation` | WORD | reads it | **NOT EXAMINED** |  |
| `EntryList.Listener` | CExoString | reads it | stamps `""` | dlg.md: an unconditional literal default at the read site |
| `EntryList.CameraAngle` | DWORD | reads it | stamps `0` | dlg.md: CameraAngle defaults to 0, a plain ungated default; it is the value later checked against 6 to gate CameraID, but the default carries no special meaning |
| `EntryList.CameraID` | INT | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `EntryList.CamHeightOffset` | FLOAT | reads it | stamps `0.0` | dlg.md: an unconditional literal default at the read site |
| `EntryList.TarHeightOffset` | FLOAT | reads it | stamps `0.0` | dlg.md: an unconditional literal default at the read site |
| `EntryList.CameraAnimation` | WORD | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `EntryList.CamVidEffect` | INT | reads it | stamps `-1` | dlg.md: CamVidEffect defaults to -1 if missing, confirmed against the binary |
| `EntryList.CamFieldOfView` | FLOAT | reads it | stamps `-1.0` | dlg.md: an entirely missing CamFieldOfView forces the perspective to -1.0, the same value an explicitly negative one produces |
| `EntryList.RepliesList` | List | reads it | **NOT EXAMINED** |  |
| `EntryList.RepliesList.IsChild` | BYTE | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `EntryList.RepliesList.LinkComment` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `EntryList.RepliesList.Active` | CResRef | reads it | stamps `""` | dlg.md: an absent Active is an empty resref and genuinely means always active, since the condition check returns true for an empty resref without running a script |
| `EntryList.RepliesList.Index` | DWORD | reads it | stamps `0` | dlg.md: an absent Index resolves to 0 and is bounds-checked like an explicit 0, so it silently links to the first element of the target list |
| `EntryList.RepliesList.DisplayInactive` | BYTE | reads it | stamps `0` | dlg.md: DisplayInactive defaults to 0, which drops a failing reply from the outgoing list rather than showing it disabled |
| `ReplyList` | List | reads it | **NOT EXAMINED** |  |
| `ReplyList.Comment` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `ReplyList.Text` | CExoLocString | reads it | **NOT EXAMINED** |  |
| `ReplyList.Script` | CResRef | reads it | **NOT EXAMINED** |  |
| `ReplyList.Speaker` | CExoString | reads it | stamps `""` | dlg.md: an unconditional literal default at the read site |
| `ReplyList.WaitFlags` | DWORD | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `ReplyList.Quest` | CExoString | reads it | stamps `""` | dlg.md: an unconditional literal default at the read site |
| `ReplyList.QuestEntry` | DWORD | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `ReplyList.PlotIndex` | INT | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `ReplyList.PlotXPPercentage` | FLOAT | reads it | stamps `0.0` | dlg.md: an unconditional literal default at the read site |
| `ReplyList.Delay` | DWORD | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `ReplyList.FadeType` | BYTE | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `ReplyList.FadeColor` | Vector | reads it | stamps `(0.0, 0.0, 0.0)` | dlg.md: FadeColor, FadeDelay and FadeLength each default at their own read site, distinct from the later FadeType == 0 pass that zeroes them again |
| `ReplyList.FadeDelay` | FLOAT | reads it | stamps `0.0` | dlg.md: FadeColor, FadeDelay and FadeLength each default at their own read site, distinct from the later FadeType == 0 pass that zeroes them again |
| `ReplyList.FadeLength` | FLOAT | reads it | stamps `0.0` | dlg.md: FadeColor, FadeDelay and FadeLength each default at their own read site, distinct from the later FadeType == 0 pass that zeroes them again |
| `ReplyList.Sound` | CResRef | reads it | **NOT EXAMINED** |  |
| `ReplyList.VO_ResRef` | CResRef | reads it | stamps `""` | dlg.md: each read constructs its own fresh empty resref immediately before the call, not a value carried over from Sound or from any prior state |
| `ReplyList.SoundExists` | BYTE | reads it | stamps `128` | dlg.md: SoundExists resolves to 0x80 when absent, not 0 or 1, and neither the runtime downgrade nor an explicit file value overrides that |
| `ReplyList.AnimList` | List | reads it | **NOT EXAMINED** |  |
| `ReplyList.AnimList.Participant` | CExoString | reads it | **NOT EXAMINED** |  |
| `ReplyList.AnimList.Animation` | WORD | reads it | **NOT EXAMINED** |  |
| `ReplyList.Listener` | CExoString | reads it | stamps `""` | dlg.md: an unconditional literal default at the read site |
| `ReplyList.CameraAngle` | DWORD | reads it | stamps `0` | dlg.md: CameraAngle defaults to 0, a plain ungated default; it is the value later checked against 6 to gate CameraID, but the default carries no special meaning |
| `ReplyList.CameraID` | INT | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `ReplyList.CamHeightOffset` | FLOAT | reads it | stamps `0.0` | dlg.md: an unconditional literal default at the read site |
| `ReplyList.TarHeightOffset` | FLOAT | reads it | stamps `0.0` | dlg.md: an unconditional literal default at the read site |
| `ReplyList.CameraAnimation` | WORD | reads it | stamps `0` | dlg.md: an unconditional literal default at the read site |
| `ReplyList.CamVidEffect` | INT | reads it | stamps `-1` | dlg.md: CamVidEffect defaults to -1 if missing, confirmed against the binary |
| `ReplyList.CamFieldOfView` | FLOAT | reads it | stamps `-1.0` | dlg.md: an entirely missing CamFieldOfView forces the perspective to -1.0, the same value an explicitly negative one produces |
| `ReplyList.EntriesList` | List | reads it | **NOT EXAMINED** |  |
| `ReplyList.EntriesList.IsChild` | BYTE | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `ReplyList.EntriesList.LinkComment` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `ReplyList.EntriesList.Active` | CResRef | reads it | stamps `""` | dlg.md: an absent Active is an empty resref and genuinely means always active, since the condition check returns true for an empty resref without running a script |
| `ReplyList.EntriesList.Index` | DWORD | reads it | stamps `0` | dlg.md: an absent Index resolves to 0 and is bounds-checked like an explicit 0, so it silently links to the first element of the target list |
| `StartingList` | List | reads it | **NOT EXAMINED** |  |
| `StartingList.IsChild` | BYTE | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `StartingList.LinkComment` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED** |  |
| `StartingList.Active` | CResRef | reads it | stamps `""` | dlg.md: an absent Active is an empty resref and genuinely means always active, since the condition check returns true for an empty resref without running a script |
| `StartingList.Index` | DWORD | reads it | stamps `0` | dlg.md: an absent Index resolves to 0 and is bounds-checked like an explicit 0, so it silently links to the first element of the target list |
| `StuntList` | List | reads it | **NOT EXAMINED** |  |
| `StuntList.Participant` | CExoString | reads it | **NOT EXAMINED** |  |
| `StuntList.StuntModel` | CResRef | reads it | **NOT EXAMINED** |  |
