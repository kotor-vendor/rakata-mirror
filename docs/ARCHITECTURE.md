# Architecture Guide

This document defines the architectural contract for the `rakata-rs` workspace.

## Core Principles

1.  **Canonical Vanilla Target**
    *   Default behavior targets canonical vanilla KotOR (K1).
    *   Compatibility behavior must be explicit opt-in, never implicit default drift.
    *   Evidence hierarchy: vanilla runtime behavior first, local canonical fixtures/tests second, PyKotor third (for context only).
    *   Scope gate: new parser/writer behavior requires canonical evidence or is rejected.

2.  **Lossless by Default**
    *   Semantic fidelity is the hard requirement: the engine must consume our output identically to the original.
    *   Byte-exact roundtrip is the target for container and data formats (GFF, ERF, RIM, KEY, TLK, etc.) and is achieved for all of them.
    *   Complex formats (MDL/MDX) may have documented, engine-harmless divergences where byte-exact roundtrip is structurally impractical (e.g., MDX vertex block ordering, unreferenced name table entries). These are tracked per-format.
    *   Reserved and padding fields are stored in structs and re-emitted verbatim. Writers that drop such fields have a bug, not a design choice.
    *   Intentional semantic normalization (e.g. writing a canonical header value for a new file) is permitted where evidence-backed, and must be documented per-format.

3.  **Strict Text Handling**
    *   All text decoding in format APIs goes through `rakata-core::text`.
    *   Localized text (TLK entries, GFF CExoLocStrings) uses language-aware encodings (Windows-1252, Shift-JIS, etc.) via `decode_text_strict`/`encode_text`.
    *   Binary format strings (model names, texture names, resource labels, node names) use `TextEncoding::Windows1252` -- the engine's native single-byte encoding. These are ASCII in practice but Windows-1252 is the engine's actual codepage.
    *   Do not silently replace unrepresentable characters.

4.  **Deterministic Behavior**
    *   No implicit ordering from filesystem iteration.
    *   Stable writer output for equivalent in-memory inputs.
    *   Resolver precedence must be explicit and tested.

5.  **Idiomatic Rust**
    *   Prefer plain structs + free functions.
    *   Prefer narrow traits for capabilities, not class-style hierarchies.
    *   Prefer typed error enums and `Result` propagation over panics.

## Workspace Boundaries

The workspace is organized into a one-way dependency chain:

*   **`rakata-core`**: Foundational primitives (`ResRef`, `ResourceType`, `ResourceId`) and core utilities (`fs`, `text`).
*   **`rakata-formats`**: Binary and text format parsers/writers (GFF, ERF, RIM, KEY/BIF, MDL/MDX, TPC, TGA, etc.). Implementation-focused.
*   **`rakata-generics`**: Typed wrappers around GFF-backed resources (all 13 types: UTW through IFO).
*   **`rakata-extract`**: Resource resolution logic, composite module handling (`.mod` + `_s.rim`), and game-wide resource access.
*   **`rakata-lint`**: GFF resource validation against engine-derived field schemas.
*   **`rakata-save`**: Save-domain read/write orchestration over canonical formats.
*   **`rakata`**: Facade crate re-exporting the ecosystem.
*   **`rakata-saveeditor`** (tool): Desktop GUI for save game editing.
*   **`vanilla-inspector`** (tool): Corpus validation against vanilla game assets.

## Format API Contract

*   **Explicit I/O**: `read_*`, `read_*_from_bytes`, `write_*`, `write_*_to_vec`.
*   **Separation of Concerns**: Keep container parsing separate from higher-level resolution logic.
*   **Preservation**: Reserved and padding fields must be stored and re-emitted verbatim. Known divergences in complex formats (see principle 2) must be documented in the format's evidence notes.

## Resolver Contract

*   Resource resolution is case-insensitive and deterministic.
*   Precedence policy is explicit configuration (Override -> Composite -> Key/Bif).
