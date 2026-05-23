# rakata-extract

Resource resolution and game-installation access.

## Scope

Higher-level lookup composition built on `rakata-formats` and `rakata-core`. Handles the realities of finding K1 resources on disk: composite modules (the `.rim` + `_s.rim` + `_dlg.erf` triple), override directories, KEY/BIF chains, and the lazy-loaded 2DA cache typed-view snapshots borrow at construction and the linter holds for a pass.

## Key Features

- **`Resolver`**: Shared ordered resource resolver supporting `Override`, `CompositeModule`, and `KeyBif` source families with deterministic precedence.
- **`CompositeModule`**: Module content split across multiple archive files presented as a single read surface.
- **`Capsule`**: Unified read interface over `ERF` and `RIM` archives.
- **`Chitin`**: Wrapper for one game root's `chitin.key`.
- **`TalkTable`**: Convenience wrapper for `dialog.tlk`.
- **`GameResources`**: Game-installation accessor that pairs RIM and KEY/BIF lookups.
- **`TwoDaCache`**: Resolver-backed lazy cache of parsed 2DA tables. `LintContext` holds one for the duration of a lint pass; typed decoded views borrow one at `snapshot()` construction time (e.g. `Uti::snapshot(&mut cache)`).
- **`tables`**: Compile-time-validated `TwoDaName` constants for vanilla K1 tables (`tables::ITEMPROPDEF`, `tables::BASEITEMS`, etc.).

## Out of Scope

Game-installation detection / probing -- downstream consumers own platform-specific discovery (Steam libraries, GOG paths, Linux Wine prefixes, etc.).
