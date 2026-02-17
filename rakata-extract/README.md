# rakata-extract

Archive and resource-resolution helpers.

## Scope

This crate hosts higher-level lookup composition built on `rakata-formats` and `rakata-core`. It handles the complexity of "Composite Modules" (the common `.rim` + `_s.rim` + `_dlg.erf` pattern) and provides deterministic resource resolution.

## Key Features

- **`CompositeModule`**: Handles module content split across multiple archive files with deterministic precedence.
- **`Resolver`**: Shared ordered resource resolver supporting `Override`, `CompositeModule`, and `KeyBif` source families.
- **`Capsule`**: Abstraction for reading from either `ERF` or `RIM` archives.
- **`Chitin`**: Canonical `chitin.key` wrapper for loading and referencing game content.
- **`TalkTable`**: Convenience wrapper for `dialog.tlk`.
