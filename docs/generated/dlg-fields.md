<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `EntryList[].Comment` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED**; we substitute `""` |
| `EntryList[].RepliesList[].IsChild` | BYTE | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED**; we substitute `0` |
| `EntryList[].RepliesList[].LinkComment` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED**; we substitute `""` |
| `ReplyList[].Comment` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED**; we substitute `""` |
| `ReplyList[].EntriesList[].IsChild` | BYTE | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED**; we substitute `0` |
| `ReplyList[].EntriesList[].LinkComment` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED**; we substitute `""` |
| `StartingList[].IsChild` | BYTE | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED**; we substitute `0` |
| `StartingList[].LinkComment` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED**; we substitute `""` |
| `NumWords` | DWORD | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED**; we substitute `0` |
| `VO_ID` | CExoString | never reads it: the label string does not exist anywhere in the engine binary, so no read path can name it | **NOT EXAMINED**; we substitute `""` |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `CameraModel` | CResRef | stamps `""` |
| `DelayEntry` | DWORD | stamps `0` |
| `DelayReply` | DWORD | stamps `0` |
| `EndConversation` | CResRef | stamps `""` |
| `EndConverAbort` | CResRef | stamps `""` |
| `Skippable` | BYTE | stamps `1` |
| `ConversationType` | INT | stamps `0` |
| `ComputerType` | BYTE | stamps `0` |
| `AmbientTrack` | CResRef | stamps `""` |
| `UnequipItems` | BYTE | stamps `0` |
| `UnequipHItem` | BYTE | stamps `0` |
| `AnimatedCut` | BYTE | stamps `0` |
| `OldHitCheck` | BYTE | stamps `0` |
| `EntryList` | List | **NOT EXAMINED**; we substitute `container` |
| `EntryList[].AnimList` | List | **NOT EXAMINED**; we substitute `container` |
| `EntryList[].AnimList[].Participant` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `EntryList[].AnimList[].Animation` | WORD | **NOT EXAMINED**; we substitute `0` |
| `EntryList[].Text` | CExoLocString | **NOT EXAMINED**; we substitute `empty` |
| `EntryList[].Script` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `EntryList[].Speaker` | CExoString | stamps `""` |
| `EntryList[].WaitFlags` | DWORD | stamps `0` |
| `EntryList[].Quest` | CExoString | stamps `""` |
| `EntryList[].QuestEntry` | DWORD | stamps `0` |
| `EntryList[].PlotIndex` | INT | stamps `0` |
| `EntryList[].PlotXPPercentage` | FLOAT | stamps `0.0` |
| `EntryList[].Delay` | DWORD | stamps `0` |
| `EntryList[].FadeType` | BYTE | stamps `0` |
| `EntryList[].FadeColor` | Vector3 | stamps `(0.0, 0.0, 0.0)` |
| `EntryList[].FadeDelay` | FLOAT | stamps `0.0` |
| `EntryList[].FadeLength` | FLOAT | stamps `0.0` |
| `EntryList[].Sound` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `EntryList[].VO_ResRef` | CResRef | stamps `""` |
| `EntryList[].SoundExists` | BYTE | stamps `128` |
| `EntryList[].Listener` | CExoString | stamps `""` |
| `EntryList[].CameraAngle` | DWORD | stamps `0` |
| `EntryList[].CameraID` | INT | stamps `0` |
| `EntryList[].CamHeightOffset` | FLOAT | stamps `0.0` |
| `EntryList[].TarHeightOffset` | FLOAT | stamps `0.0` |
| `EntryList[].CameraAnimation` | WORD | stamps `0` |
| `EntryList[].CamVidEffect` | INT | stamps `-1` |
| `EntryList[].CamFieldOfView` | FLOAT | stamps `-1.0` |
| `EntryList[].RepliesList` | List | **NOT EXAMINED**; we substitute `container` |
| `EntryList[].RepliesList[].Active` | CResRef | stamps `""` |
| `EntryList[].RepliesList[].Index` | DWORD | stamps `0` |
| `EntryList[].RepliesList[].DisplayInactive` | BYTE | stamps `0` |
| `ReplyList` | List | **NOT EXAMINED**; we substitute `container` |
| `ReplyList[].AnimList` | List | **NOT EXAMINED**; we substitute `container` |
| `ReplyList[].AnimList[].Participant` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `ReplyList[].AnimList[].Animation` | WORD | **NOT EXAMINED**; we substitute `0` |
| `ReplyList[].Text` | CExoLocString | **NOT EXAMINED**; we substitute `empty` |
| `ReplyList[].Script` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `ReplyList[].Speaker` | CExoString | stamps `""` |
| `ReplyList[].WaitFlags` | DWORD | stamps `0` |
| `ReplyList[].Quest` | CExoString | stamps `""` |
| `ReplyList[].QuestEntry` | DWORD | stamps `0` |
| `ReplyList[].PlotIndex` | INT | stamps `0` |
| `ReplyList[].PlotXPPercentage` | FLOAT | stamps `0.0` |
| `ReplyList[].Delay` | DWORD | stamps `0` |
| `ReplyList[].FadeType` | BYTE | stamps `0` |
| `ReplyList[].FadeColor` | Vector3 | stamps `(0.0, 0.0, 0.0)` |
| `ReplyList[].FadeDelay` | FLOAT | stamps `0.0` |
| `ReplyList[].FadeLength` | FLOAT | stamps `0.0` |
| `ReplyList[].Sound` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `ReplyList[].VO_ResRef` | CResRef | stamps `""` |
| `ReplyList[].SoundExists` | BYTE | stamps `128` |
| `ReplyList[].Listener` | CExoString | stamps `""` |
| `ReplyList[].CameraAngle` | DWORD | stamps `0` |
| `ReplyList[].CameraID` | INT | stamps `0` |
| `ReplyList[].CamHeightOffset` | FLOAT | stamps `0.0` |
| `ReplyList[].TarHeightOffset` | FLOAT | stamps `0.0` |
| `ReplyList[].CameraAnimation` | WORD | stamps `0` |
| `ReplyList[].CamVidEffect` | INT | stamps `-1` |
| `ReplyList[].CamFieldOfView` | FLOAT | stamps `-1.0` |
| `ReplyList[].EntriesList` | List | **NOT EXAMINED**; we substitute `container` |
| `ReplyList[].EntriesList[].Active` | CResRef | stamps `""` |
| `ReplyList[].EntriesList[].Index` | DWORD | stamps `0` |
| `StartingList` | List | **NOT EXAMINED**; we substitute `container` |
| `StartingList[].Active` | CResRef | stamps `""` |
| `StartingList[].Index` | DWORD | stamps `0` |
| `StuntList` | List | **NOT EXAMINED**; we substitute `container` |
| `StuntList[].Participant` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `StuntList[].StuntModel` | CResRef | **NOT EXAMINED**; we substitute `""` |

