# Architecture Guide

This document defines the architectural contract for the `rakata-rs` workspace.

## Core Principles

1.  **Canonical Vanilla Target**
    *   Default behavior targets canonical vanilla KotOR (K1).
    *   Compatibility behavior must be explicit opt-in, never implicit default drift.
    *   Evidence hierarchy: vanilla runtime behavior first, local canonical fixtures/tests second, PyKotor third (for context only).
    *   Scope gate: new parser/writer behavior requires canonical evidence or is rejected.

2.  **Lossless by Default**
    *   Every byte present in a source file must survive a read→write roundtrip unchanged.
    *   Reserved and padding fields are stored in structs and re-emitted verbatim. This is not an optional mode — it is the baseline correctness requirement.
    *   Intentional semantic normalization (e.g. writing a canonical header value for a new file) is permitted where evidence-backed, and must be documented per-format.
    *   Writers avoid dropping information that was present in source data.

3.  **Strict Text Handling**
    *   Use strict decode/encode paths in core format APIs via `rakata-core::text`.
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
*   **`rakata-formats`**: Binary format parsers/writers (GFF, ERF, RIM, KEY/BIF, etc.). Implementation-focused.
*   **`rakata-generics`**: Higher-level typed wrappers around GFF-backed resources (`ARE`, `UTC`, `UTI`, etc.).
*   **`rakata-extract`**: Resource resolution logic, composite module handling (`.mod` + `_s.rim`), and file system abstraction.
*   **`rakata-save`**: Save-domain read/write orchestration over canonical formats.
*   **`rakata`**: Facade crate re-exporting the ecosystem.
*   **`rakata-saveeditor`**: Application layer (GUI) consuming `rakata-save`.

## Format API Contract

*   **Explicit I/O**: `read_*`, `read_*_from_bytes`, `write_*`, `write_*_to_vec`.
*   **Separation of Concerns**: Keep container parsing separate from higher-level resolution logic.
*   **Preservation**: Every struct field corresponding to a reserved or padding region must be stored and re-emitted. Writers that drop such fields have a bug, not a design choice.

## Resolver Contract

*   Resource resolution is case-insensitive and deterministic.
*   Precedence policy is explicit configuration (Override -> Composite -> Key/Bif).
