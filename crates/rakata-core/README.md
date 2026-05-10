# rakata-core

Foundational primitives for the KotOR Rust workspace.

## Scope

Shared value types and core utilities used by every higher-level crate. This is the bottom of the dependency graph -- nothing in `rakata-core` reaches outward to other workspace crates.

## Key Primitives

- **`ResRef`**: Resource reference string (max 16 chars, case-insensitive, ASCII alphanumeric + underscore + hyphen). `const`-friendly via `ResRef::const_new`.
- **`ResourceType` / `ResourceTypeCode`**: Canonical resource type enum, extension mapping, and the raw `u16` type-code KEY/BIF stores on disk.
- **`ResourceId`**: Packed KEY/BIF resource identifier.
- **`ResourceIdentifier`**: Case-insensitive `(resname, restype)` pair.
- **`StrRef`**: Talktable string reference.
- **`LanguageId`**: Language identifier wrapper.
- **`text` module**: Encoding helpers (Windows-1252, Windows-1250, etc.) for localized strings.
- **`detect_resource_type`**: Binary signature + extension based resource-type detection.
- **`fs::find_case_insensitive_file`**: Cross-platform filesystem lookup that tolerates case-mismatched filenames.
