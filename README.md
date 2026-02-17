# Rakata

A clean-room Rust implementation of Knights of the Old Republic (KotOR) data formats and tooling.

Rakata is free and open-source software (FOSS), licensed under GPL-3.0-or-later.

## Project Overview

`rakata-rs` is a modular workspace designed to provide robust, type-safe, and canonical handling of KotOR game data. It targets the **canonical vanilla KotOR 1 (K1)** behavior as the primary source of truth (support for KOTOR2/TSL pending).

## Workspace Structure

The workspace is organized into focused crates:

- **`rakata-core`**: Foundational primitives (`ResRef`, `ResourceType`, `ResourceId`) and core utilities (encoding, filesystem, detection).
- **`rakata-formats`**: Binary and text format readers/writers (GFF, ERF, RIM, KEY/BIF, TPC, TGA, etc.). Implementation-focused and deterministic.
- **`rakata-generics`**: Higher-level typed wrappers around GFF-backed resources (`ARE`, `UTC`, `UTI`, etc.) with loss-aware conversion.
- **`rakata-extract`**: Resource resolution logic, composite module handling (`.mod` + `_s.rim` + `_dlg.erf`), and file system abstraction.
- **`rakata-save`**: Save game parsing and modification logic.
- **`rakata-saveeditor`**: Desktop GUI application for editing save games.

## Status & Philosophy

- **Canonical First**: Default behavior targets vanilla K1 compatibility. Non-canonical extensions are explicit opt-ins.
- **Rust-Centric**: Idiomatic Rust patterns (traits, typed errors, ownership) are preferred over porting Python/C++ class hierarchies.
- **Release Track**: `v0.2.0` is the stabilization baseline; new feature expansion targets `v0.3.0`.

## Documentation

- **[Architecture](docs/ARCHITECTURE.md)**: Workspace boundaries and design principles.
- **[Format Support](docs/FORMATS.md)**: Implementation status and provenance for K1 formats.
- **[Roadmap](docs/ROADMAP.md)**: Implementation phases and future goals.
- **[Contributing](docs/CONTRIBUTING.md)**: Licensing, clean-room policy, and testing standards.
- **[Legal & Compliance](docs/LEGAL.md)**: Interoperability statutes and project intent.

See also [TODO](TODO.md) for active tasks.

## License

See [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES.md).
