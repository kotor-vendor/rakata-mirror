# rakata-core

Foundational primitives for the KotOR Rust workspace.

## Scope

This crate holds shared value types (`ResRef`, `ResourceType`, `ResourceId`) and core utilities (`fs`, `text`, `detect`) required by multiple higher-level crates. It serves as the foundational dependency for the workspace.

## Key Primitives

- **`ResRef`**: Resource reference string type (max 16 chars, case-insensitive, alphanumeric + underscore).
- **`ResourceType`**: Canonical resource type enum and extension mapping.
- **`ResourceId`**: Packed KEY/BIF resource identifier.
- **`ResourceIdentifier`**: Case-insensitive `(resname, restype)` identifier abstraction.
- **`StrRef`**: Talk-table string reference ID.
- **`LanguageId`**: Language ID wrapper.
- **`TextEncoding`**: Shared text encoding logic (Windows-1252, Windows-1250, etc.) for localized string handling.
- **`detect_resource_type`**: Fast binary signature and extension-based resource type detection.
- **`find_case_insensitive_file`**: Cross-platform filesystem helper.
