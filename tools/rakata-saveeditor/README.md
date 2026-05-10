# rakata-saveeditor

Desktop save editor for Knights of the Old Republic 1.

## Scope

GUI frontend over the `rakata-save` APIs, built with `eframe` / `egui`. Targets the canonical K1 split-save layout (`savegame.sav`, `savenfo.res`, `globalvars.res`, `partytable.res`, `screen.tga`). All parsing and serialization stays in the `rakata-save` backend; this crate is presentation only.

## Features

### Workflow
- **Load Save**: Browse for a K1 save directory or file.
- **Discovery**: Index and browse all saves under a root directory.
- **Backup**: Automatic `.bak` creation on save.
- **Validation**: Pre-save diagnostics panel that surfaces issues before writing.

### Editors
- **Info**: Edit save name, time played, and cheat flags.
- **Globals**: Searchable boolean / numeric global variable editor.
- **Party**: Modify party member stats (XP, credits, alignment) and inventory.
- **Journal**: (Planned) Quest state editing.

## Architecture

The application splits orchestration (`app.rs`) from rendering panels (`app/panels/*.rs`). Parsing and serialization are strictly delegated to the `rakata-save` backend.
