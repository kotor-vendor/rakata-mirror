# kotor-saveeditor

Desktop save editor application for Knights of the Old Republic 1.

## Scope

This crate provides a GUI frontend for `kotor-save` APIs, built with `eframe` / `egui`.

## Features

- **Load Save**: Browse for a K1 save directory (`savegame.sav` + friends).
- **Edit Info**: Modify save name, time played, and other `savenfo.res` metadata.
- **Edit Globals**: Search and modify `globalvars.res` (booleans and numerics).
- **Edit Party**: View and modify party member stats (via `partytable.res`).
- **Validation**: Run diagnostics on the save structure before writing.
- **Backup**: Automatically creates a `.bak` copy of modified files on save.
