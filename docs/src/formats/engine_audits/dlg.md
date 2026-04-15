# DLG — Dialogue (2026-02-21)

**Functions**: `CSWSDialog::LoadDialog` (`0x005a2ae0`, 2900 bytes), `LoadDialogBase` (`0x0059f5f0`, 1385 bytes), `LoadDialogLinkedNode` (`0x0059ec10`, 115 bytes), `LoadDialogCamera` (`0x0059eaa0`, 360 bytes).

`LoadDialog` reads root scalars, then iterates `EntryList` and `ReplyList`. Each entry/reply node calls `LoadDialogBase` (shared per-node fields) then `LoadDialogCamera` (camera fields). Entry nodes contain `RepliesList` (links to replies); reply nodes contain `EntriesList` (links to entries). `StartingList` provides dialog entry points. `StuntList` provides cutscene actor models.

#### Root Fields (13 scalars + 4 lists)

**Conversation config**: `CameraModel` (CResRef, ""), `DelayEntry` (DWORD, 0), `DelayReply` (DWORD, 0), `EndConversation` (CResRef, ""), `EndConverAbort` (CResRef, ""), `Skippable` (BYTE, default **1** — true by default), `ConversationType` (INT, 0 — 0=cinematic, 1=computer, 2=special), `ComputerType` (BYTE, 0 — only used when ConversationType=1), `AmbientTrack` (CResRef, ""), `UnequipItems` (BYTE, 0), `UnequipHItem` (BYTE, 0), `AnimatedCut` (BYTE, 0), `OldHitCheck` (BYTE, 0).

**Lists**: `EntryList` (List), `ReplyList` (List), `StartingList` (List), `StuntList` (List).

#### Per-Node Fields — LoadDialogBase (shared by entries and replies)

`Text` (CExoLocString), `Script` (CResRef, ""), `Speaker` (CExoString, ""), `WaitFlags` (DWORD, 0), `Quest` (CExoString, ""), `QuestEntry` (DWORD, 0), `PlotIndex` (INT, 0), `PlotXPPercentage` (FLOAT, 0.0), `Delay` (DWORD, 0), `FadeType` (BYTE, 0 — tracked with separate read-success flag), `FadeColor` (Vector, (0,0,0)), `FadeDelay` (FLOAT, 0.0), `FadeLength` (FLOAT, 0.0), `Sound` (CResRef, ""), `VO_ResRef` (CResRef, ""), `SoundExists` (BYTE, default **0x80**), `AnimList` (List).

#### Per-Node Fields — LoadDialogCamera

`Listener` (CExoString, ""), `CameraAngle` (DWORD, 0), `CameraID` (INT, 0 — **forced to -1 if CameraAngle != 6**), `CamHeightOffset` (FLOAT, 0.0), `TarHeightOffset` (FLOAT, 0.0), `CameraAnimation` (WORD, 0), `CamVidEffect` (INT, -1), `CamFieldOfView` (FLOAT, 0.0 — **forced to -1.0 if field missing or negative**).

#### Link Sub-Schemas

**Entry->Reply links** (`RepliesList` within each entry): `Active` (CResRef, ""), `Index` (DWORD, 0 — validated against reply_count), `DisplayInactive` (BYTE, 0 — read in LoadDialog, not LoadDialogLinkedNode).

**Reply->Entry links** (`EntriesList` within each reply): `Active` (CResRef, ""), `Index` (DWORD, 0 — validated against entries_count). No `DisplayInactive`.

**StartingList entries**: `Active` (CResRef, ""), `Index` (DWORD, 0 — validated against entries_count). Same schema as Reply->Entry links.

#### Sub-List Schemas

**AnimList entries**: `Participant` (CExoString, ""), `Animation` (WORD, 0).

**StuntList entries**: `Participant` (CExoString, ""), `StuntModel` (CResRef, "").

#### Behavioral Findings

- **Sound fallback**: If `Sound` is invalid, engine tries `VO_ResRef` as fallback. If both invalid, `SoundExists` forced to 0.
- **Delay 0xFFFFFFFF special**: When `Delay` = 0xFFFFFFFF, engine uses `DelayEntry`/`DelayReply` root field as delay and adjusts `WaitFlags`. When `Delay` != 0xFFFFFFFF, `WaitFlags |= 0x10`.
- **FadeType zeroing**: FadeType 0 or failed read -> all fade fields zeroed. FadeType 1 or 2 -> FadeLength zeroed.
- **CameraID/CameraAngle coupling**: `CameraID` only meaningful when `CameraAngle` = 6 (placeable camera); otherwise forced to -1.
- **CamFieldOfView fallback**: Missing or negative -> forced to -1.0.
- **AnimatedCut unpause**: `AnimatedCut` non-zero -> sets global unpauseable state (client-side).
- **ConversationType dispatch**: 0 or 2 -> cinematic mode (party unstealthed); 1 -> computer mode (uses ComputerType). Type 2 also sets a special field.
- **Index validation**: Link indices validated against entry/reply counts; out-of-range -> load failure.

#### Linter Rules

1. `CameraID` set but `CameraAngle` != 6 -> dead data, engine forces to -1 (info)
2. `ComputerType` set but `ConversationType` != 1 -> dead data (info)
3. `Delay` = 0xFFFFFFFF with `Sound` invalid and `WaitFlags` = 0 -> Sound cleared (warn)
4. Link `Index` out of range -> engine load failure (error)
5. `FadeType` 0 -> all fade fields ignored (info)

---

