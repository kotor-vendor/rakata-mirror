# rakata-save

K1 save-domain backend APIs.

## Scope

This crate provides a K1-focused, typed save model and read/write helpers for canonical split save-directory layouts (containing `savegame.sav`, `savenfo.res`, `partytable.res`, `globalvars.res`, `screen.tga`).

## Key Features

- **`open_save`**: Loads a save directory into an editable in-memory model.
- **`save_in_place_with_backup`**: Writes changes back to disk with automatic backup creation.
- **`SaveEditorModel`**: Typed model grouping `savenfo`, `globalvars`, and `partytable` data.
- **`discover_saves`**: Finds save directories in a given root path.
