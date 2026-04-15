# Save Game

Engine-native evidence for save game paths and party table behavior.
All evidence from `swkotor.exe` (K1 GOG build) via Ghidra decompilation.

### Save Paths & Party Table (2026-02-16)

**Functions**: `DoPCAutosave` (`0x004b8300`), `StallEventSaveGame` (`0x004b3110`), `CSWPartyTable::SaveTableInfo` (`0x005648c0`), `CSWPartyTable::LoadTableInfo` (`0x00565d20`), `CSWSPlayer::LoadCharacterFromIFO` (`0x00561e30`), `CSWSArea::SaveGIT` (`0x0050ba00`), `CSWSArea::LoadGIT` (`0x0050dd80`)

- `savenfo.CHEATUSED` synchronized from `partytable.PT_CHEAT_USED`.
- Player loading: module IFO player list for normal flow; `pifo` only as fallback (`param_1 == 0xffffffff`).
- Area GIT: written/loaded using GIT type id (`0x7e7`) and area/module resref.
- No K1 runtime string evidence for K2 crafting/influence fields (`PT_ITEM_COMPONEN`, `PT_INFLUENCE`, `UpgradeSlot*`).

**Rust Impact**: Synchronize cheatused from party table. Prefer module leader data, fallback to pifo. Use typed Git resources matching module resref. K2-only party-table fields excluded from K1 typed model.

