# rakata-save

K1 save-game backend APIs.

## Scope

Read and write helpers for the canonical K1 split-save layout: `SAVEGAME.sav` and the sidecars beside it in one save directory. `savenfo.res`, `PARTYTABLE.res` and `GLOBALVARS.res` are always there; `Screen.tga`, the autosave-only `pifo.ifo` and the `CORRUPT.res` marker are each conditional, so a folder carrying only some of them is ordinary rather than damaged. Pairs with `rakata-saveeditor` (the GUI frontend) but is usable on its own from any application.

## Key Features

- **`SaveSlot::discover`**: Lists the save folders under a root, reading each one's sidecar without opening its archive, so a folder of saves lists as fast as one.
- **`MountedSave`**: A save opened for real, with the archive mounted and its resources reachable. Reports what would not read rather than failing the whole open.
- **`Staged` and `commit`**: Writes changes back a file at a time, saying which files were replaced.
- **Typed views** for the sidecars a save carries: [`Nfo`](src/nfo.rs) for the load menu, [`PartyTable`](src/partytable.rs) for party and session state, [`GlobalVars`](src/globalvars.rs) for campaign plot state, and [`Inv`](src/inventory.rs) for the shared stash.
