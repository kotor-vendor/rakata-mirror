# Rakata

A clean-room Rust implementation of Knights of the Old Republic (KotOR) data formats and tooling.

Rakata is free and open-source software (FOSS), licensed under GPL-3.0-or-later.

## Project Overview

`rakata` is a modular workspace designed to provide robust, type-safe, and canonical handling of KotOR game data. It targets the **canonical vanilla KotOR 1 (K1)** behavior as the primary source of truth (support for KOTOR2/TSL pending).

## Requirements

- **Rust Version:** `1.85.0` or newer.

## Workspace Structure

The workspace is organized into focused crates and tools:

### Libraries (`crates/`)

- **`rakata-core`**: Foundational primitives (`ResRef`, `ResourceType`, `ResourceId`) and core utilities (encoding, filesystem, detection).
- **`rakata-formats`**: Binary and text format readers/writers for 19 KotOR formats including GFF, ERF, RIM, KEY/BIF, MDL/MDX, TPC, TGA, and more. See [FORMATS](docs/src/formats/index.md).
- **`rakata-generics`**: Typed wrappers around GFF-backed resources (all 13 types: UTW, UTC, UTI, etc.) with loss-aware conversion.
- **`rakata-extract`**: Resource resolution logic, composite module handling (`.mod` + `_s.rim` + `_dlg.erf`), and game-wide resource access (`GameResources`).
- **`rakata-lint`**: Comprehensive resource validation against engine-derived field schemas. Catches crash-causing mod errors across all formats before they hit the engine.
- **`rakata-save`**: Save game parsing and modification logic.
- **`rakata`**: Facade crate re-exporting the ecosystem.

### Tools (`tools/`)

- **`rakata-saveeditor`**: Desktop GUI application for editing save games.
- **`vanilla-inspector`**: Corpus validation tool for testing format implementations against all vanilla game assets.

## Status & Philosophy

- **Canonical First**: Default behavior targets vanilla K1 compatibility. Non-canonical extensions are explicit opt-ins.
- **Rust-Centric**: Idiomatic Rust patterns (traits, typed errors, ownership) are preferred over porting Python/C++ class hierarchies.
- **Format Coverage**: 19 formats with Full/Canonical status, including MDL/MDX (in-game verified with 2832 models).

## Documentation

- **[Architecture](docs/src/architecture.md)**: Workspace boundaries and design principles.
- **[Format Support](docs/src/formats/index.md)**: Implementation status and provenance for K1 formats.
- **[Roadmap](docs/src/roadmap.md)**: Implementation phases and future goals.
- **[Contributing](docs/src/contributing.md)**: Licensing, clean-room policy, and testing standards.
- **[Legal & Compliance](docs/src/legal.md)**: Interoperability statutes and project intent.

## License

See [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES.md).
