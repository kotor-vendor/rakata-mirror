# rakata-extract

Tiered resource VFS and game-installation access.

## Scope

Higher-level lookup composition built on `rakata-formats` and `rakata-core`. Handles the realities of finding K1 resources on disk: composite modules (the `.rim` + `_s.rim` + `_dlg.erf` triple), override directories, KEY/BIF chains, and the lazy-loaded 2DA cache resolved typed views borrow at construction and the linter holds for a pass.

## Key Features

- **`GameVfs`**: Owned, tiered resource VFS mounted on a game install. Walks tiers in precedence order: mounted save → caller-pushed extra overrides → `Override/` directory → active module → `chitin.key` / BIFs. The last three match the engine's own key-table walk, which probes the override directory ahead of the ERF and RIM archives a module is built from; the first two are this crate's, and do not appear in that walk. Built via `GameVfs::from_game_root(path)` for real installs or `GameVfs::new()` for synthetic / test setups.
  - **Engine-shape resolution**: `vfs.resolve(&resref, type)` walks the tier ladder and returns the first hit with typed `ResolutionProvenance`.
  - **Module lifecycle**: `load_module(name)` / `unload_module()` / `active_module()` mount one module at a time, matching engine semantics.
  - **Save lifecycle**: `mount_save(path)` / `unmount_save()` / `mounted_save()` put a save's resources on top. Takes the `SAVEGAME.sav` path, not the save folder. Mounting does not load a module, and the two lifecycles are independent.
  - **Install-wide enumeration**: `for_each_resource(type, callback)` and `for_each_resource_pair(primary, companion, callback)` iterate every tier including every module under `modules/`, yielding typed `ResourceOrigin` for each hit. Used by catalogue tools (asset browsers, corpus surveys). Enumeration covers what `resolve` can currently return; `enumeration_exclusions()` names the saved module state deliberately left out of that set.
  - **Catalogue primitives**: `list_modules()`, `open_module(name)`, `has_module(name)`, `module_files(name)`, `modules_dir()` for tools that want to inspect or iterate the module catalogue without committing to a mount. `load_module_at(directory, name)` mounts from an arbitrary directory for testing or mod-development workflows.
- **`CompositeModule`**: Module content split across multiple archive files presented as a single read surface, with `iter_resources(type)` for direct per-module iteration.
- **`SaveSource`**: A save archive and every per-module archive nested inside it, indexed without reading payloads.
- **`Chitin`**: Wrapper for one game root's `chitin.key`.
- **`TalkTable`**: Convenience wrapper for `dialog.tlk`.
- **`OverrideSource`**: Deterministic in-memory override layer. `OverrideSource::load_from_directory(path)` walks a real `Override/` directory case-insensitively and classifies loose files by extension; `GameVfs::from_game_root` calls into it.
- **`TwoDaCache`**: GameVfs-backed lazy cache of parsed 2DA tables. `LintContext` holds one for the duration of a lint pass; typed decoded views borrow one at `resolve()` construction time (e.g. `Uti::resolve(&mut cache)`).
- **`tables`**: Compile-time-validated `TwoDaName` constants for vanilla K1 tables (`tables::ITEMPROPDEF`, `tables::BASEITEMS`, etc.).

## Out of Scope

Game-installation detection / probing -- downstream consumers own platform-specific discovery (Steam libraries, GOG paths, Linux Wine prefixes, etc.).

The save *domain* also lives elsewhere. This crate mounts a save's bytes and serves them through the tier ladder; the folder model (which file in a save folder is the archive, what the sidecars are called, how a folder name encodes a slot), the sidecar typed views, and per-module saved state all belong to the save crate above it.
