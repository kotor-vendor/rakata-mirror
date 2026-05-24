# rakata-extract

Tiered resource VFS and game-installation access.

## Scope

Higher-level lookup composition built on `rakata-formats` and `rakata-core`. Handles the realities of finding K1 resources on disk: composite modules (the `.rim` + `_s.rim` + `_dlg.erf` triple), override directories, KEY/BIF chains, and the lazy-loaded 2DA cache typed-view snapshots borrow at construction and the linter holds for a pass.

## Key Features

- **`GameVfs`**: Owned, tiered resource VFS mounted on a game install. Walks tiers in engine-correct precedence order: caller-pushed extra overrides → active module → `Override/` directory → `chitin.key` / BIFs. Built via `GameVfs::from_game_root(path)` for real installs or `GameVfs::new()` for synthetic / test setups.
  - **Engine-shape resolution**: `vfs.resolve(&resref, type)` walks the tier ladder and returns the first hit with typed `ResolutionProvenance`.
  - **Module lifecycle**: `load_module(name)` / `unload_module()` / `active_module()` mount one module at a time, matching engine semantics.
  - **Install-wide enumeration**: `for_each_resource(type, callback)` and `for_each_resource_pair(primary, companion, callback)` iterate every tier including every module under `modules/`, yielding typed `ResourceOrigin` for each hit. Used by catalogue tools (asset browsers, corpus surveys).
  - **Catalogue primitives**: `list_modules()`, `open_module(name)`, `has_module(name)`, `module_files(name)`, `modules_dir()` for tools that want to inspect or iterate the module catalogue without committing to a mount. `load_module_at(directory, name)` mounts from an arbitrary directory for testing or mod-development workflows.
- **`CompositeModule`**: Module content split across multiple archive files presented as a single read surface, with `iter_resources(type)` for direct per-module iteration.
- **`Capsule`**: Unified read interface over `ERF` and `RIM` archives.
- **`Chitin`**: Wrapper for one game root's `chitin.key`.
- **`TalkTable`**: Convenience wrapper for `dialog.tlk`.
- **`OverrideSource`**: Deterministic in-memory override layer. `OverrideSource::load_from_directory(path)` walks a real `Override/` directory case-insensitively and classifies loose files by extension; `GameVfs::from_game_root` calls into it.
- **`TwoDaCache`**: GameVfs-backed lazy cache of parsed 2DA tables. `LintContext` holds one for the duration of a lint pass; typed decoded views borrow one at `snapshot()` construction time (e.g. `Uti::snapshot(&mut cache)`).
- **`tables`**: Compile-time-validated `TwoDaName` constants for vanilla K1 tables (`tables::ITEMPROPDEF`, `tables::BASEITEMS`, etc.).

## Out of Scope

Game-installation detection / probing -- downstream consumers own platform-specific discovery (Steam libraries, GOG paths, Linux Wine prefixes, etc.). The future save tier (`#28`) sits above the active module in the same precedence ladder when it lands.
