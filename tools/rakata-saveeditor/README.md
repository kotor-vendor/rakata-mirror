# rakata-saveeditor

Desktop save editor application for Knights of the Old Republic 1.

## Scope

This crate provides a GUI frontend for `rakata-save` APIs, built with `eframe` / `egui`. It targets the canonical K1 split-save layout (`savegame.sav`, `savenfo.res`, `globalvars.res`, `partytable.res`, `screen.tga`).

## Features

### Workflow
*   **Load Save**: Browse for a K1 save directory or file.
*   **Discovery**: Index and browse all saves in a directory.
*   **Backup**: Automatic `.bak` creation on save.
*   **Validation**: Integrated diagnostics report (pre-save checks).

### Editors
*   **Info**: Edit save name, time played, and cheat flags.
*   **Globals**: Searchable boolean/numeric global variable editor.
*   **Party**: Modify party member stats (XP, credits, alignment) and inventory.
*   **Journal**: (Planned) Quest state editing.

## Architecture

The application is split into orchestration (`app.rs`) and rendering panels (`app/panels/*.rs`). It strictly delegates parsing/serialization to the `rakata-save` backend.
