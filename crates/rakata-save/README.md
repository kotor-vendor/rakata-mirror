# rakata-save

K1 save-game backend APIs.

## Scope

Typed save model and read/write helpers for the canonical K1 split-save layout: `savegame.sav`, `savenfo.res`, `partytable.res`, `globalvars.res`, and `screen.tga` in one save directory. Pairs with `rakata-saveeditor` (the GUI frontend) but is usable on its own from any application.

## Key Features

- **`open_save`**: Loads a save directory into an editable in-memory model.
- **`save_in_place_with_backup`**: Writes changes back to disk, creating a `.bak` copy of the original first.
- **`SaveEditorModel`**: Typed model grouping `savenfo`, `globalvars`, and `partytable` data.
- **`discover_saves`**: Finds save directories under a given root path.
