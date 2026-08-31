# Rakata

A clean-room Rust workspace for reading, writing, and validating Knights of the Old Republic (KotOR) game data.

Rakata is free and open-source software (FOSS), licensed under GPL-3.0-or-later.

## Project Overview

`rakata` is a modular workspace targeting **canonical vanilla KotOR 1 (K1)** behavior. Engine semantics are paraphrased from Ghidra audits of `swkotor.exe`, recorded in `docs/src/formats/`, and implemented strictly against those notes. KotOR 2 (TSL) support is planned but not in scope yet.

## Requirements

- **Rust Version:** `1.88.0` or newer. The workspace resolves against
  that floor rather than around it, so a dependency needing more than it
  changes what cargo picks instead of quietly raising the real requirement.

## Workspace Structure

The workspace is organized into focused crates and tools:

### Libraries (`crates/`)

- **`rakata-core`**: Foundational primitives (`ResRef`, `ResourceType`, `ResourceId`, `StrRef`) and core utilities (text encoding, filesystem helpers, resource-type detection).
- **`rakata-formats`**: Binary readers/writers for the K1 file formats: GFF, ERF, RIM, KEY/BIF, MDL/MDX, TPC, TGA, 2DA, TLK, and more. See [FORMATS](https://synchro.codeberg.page/rakata/formats/index.html).
- **`rakata-formats-derive`**: Proc macro for `#[derive(GffModel)]`, consumed only by `rakata-formats`. One field declaration emits the reader, the writer and the schema entry, so the three cannot disagree.
- **`rakata-generics`**: Typed wrappers around all 14 GFF-backed game resources (UTC, UTI, UTD, UTE, UTM, UTP, UTS, UTT, UTW, ARE, DLG, FAC, GIT, IFO).
- **`rakata-extract`**: Tiered resource VFS (`GameVfs`) that mirrors engine precedence across overrides, the active module, and chitin/BIFs; composite module handling (`.rim` + `_s.rim` + `_dlg.erf`); 2DA caching; and game-installation access.
- **`rakata-lint`**: Resource validation against engine-derived field schemas. Catches crash-causing mod errors before they hit the engine.
- **`rakata-save`**: K1 save-game model and read/write helpers for the canonical split-save layout.
- **`rakata-install`**: Finds the game on this machine. Reports every installation it can see rather than choosing one, since a machine that has been modded holds several. The only crate that knows about operating systems.
- **`rakata`**: Facade crate re-exporting `core`, `formats`, `generics`, and `extract` under one namespace.

### Tools (`tools/`)

- **`rakata-saveeditor`**: Desktop GUI application for editing save games.
- **`vanilla-inspector`**: Corpus validation tool that runs format implementations against the vanilla game assets.

## Status & Philosophy

- **Canonical First**: Default behavior matches vanilla K1. Non-canonical extensions are explicit opt-ins.
- **Rust-Centric**: Idiomatic Rust patterns (traits, typed errors, ownership) over ports of Python or C++ class hierarchies.
- **Format Coverage**: Every K1 binary format the workspace targets has Full or Canonical status, including MDL/MDX verified end-to-end against the vanilla model corpus.

## Documentation

- **[Architecture](https://synchro.codeberg.page/rakata/architecture.html)**: Workspace boundaries and design principles.
- **[Format Support](https://synchro.codeberg.page/rakata/formats/index.html)**: Implementation status and provenance for K1 formats.
- **[Roadmap](https://synchro.codeberg.page/rakata/roadmap.html)**: Implementation phases and future goals.
- **[Contributing](https://synchro.codeberg.page/rakata/contributing.html)**: Licensing, clean-room policy, and testing standards.
- **[Legal & Compliance](https://synchro.codeberg.page/rakata/legal.html)**: Interoperability statutes and project intent.

## License

See [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES.md).
