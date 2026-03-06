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
    *   Do not silently replace unrepresentable characters. No `from_utf8_lossy`.

4.  **Deterministic Behavior**
    *   No implicit ordering from filesystem iteration.
    *   Stable writer output for equivalent in-memory inputs.
    *   Resolver precedence must be explicit and tested.

5.  **Idiomatic Rust**
    *   Prefer plain structs + free functions over method-heavy types.
    *   Prefer narrow traits for capabilities, not class-style hierarchies.
    *   Prefer typed error enums and `Result` propagation over panics.
    *   `#![forbid(unsafe_code)]` and `#![deny(missing_docs)]` on all library crates.
    *   Optional features (`serde`, `tracing`) are zero-cost when disabled. Feature-gated code uses `#[cfg(feature = "...")]` or `#[cfg_attr(...)]` attributes, never runtime checks.

## Workspace Boundaries

The workspace is organized into a one-way dependency chain. Each crate depends only on crates above it in this list:

```
rakata-core          (no workspace deps)
  rakata-formats     (depends on: core)
    rakata-generics  (depends on: core, formats)
    rakata-extract   (depends on: core, formats)
    rakata-lint      (depends on: formats, generics)
    rakata-save      (depends on: core, formats)
rakata               (facade: re-exports all library crates)
```

### Library Crates (`crates/`)

*   **`rakata-core`**: Foundational primitives (`ResRef`, `ResourceType`, `ResourceId`) and core utilities (`fs`, `text`).
*   **`rakata-formats`**: Binary and text format parsers/writers (GFF, ERF, RIM, KEY/BIF, MDL/MDX, TPC, TGA, etc.). Implementation-focused. No game-level semantics.
*   **`rakata-generics`**: Typed wrappers around GFF-backed resources (all 13 types: UTW through IFO) with loss-aware conversion.
*   **`rakata-extract`**: Resource resolution logic, composite module handling (`.mod` + `_s.rim` + `_dlg.erf`), and game-wide resource access (`GameResources`).
*   **`rakata-lint`**: GFF resource validation against engine-derived field schemas.
*   **`rakata-save`**: Save-domain read/write orchestration over canonical formats.
*   **`rakata`**: Facade crate re-exporting the ecosystem.

### Tool Crates (`tools/`)

*   **`rakata-saveeditor`**: Desktop GUI for save game editing.
*   **`vanilla-inspector`**: Corpus validation against vanilla game assets.

## Format API Contract

### Public API Shape

Every format module in `rakata-formats` exposes a consistent set of public functions:

*   `read_<fmt><R: Read>(reader: &mut R) -> Result<T, E>` -- streaming reader.
*   `read_<fmt>_from_bytes(bytes: &[u8]) -> Result<T, E>` -- convenience wrapper; buffers to memory, delegates to the streaming reader.
*   `write_<fmt><W: Write>(writer: &mut W, data: &T) -> Result<(), E>` -- streaming writer.
*   `write_<fmt>_to_vec(data: &T) -> Result<Vec<u8>, E>` -- convenience wrapper; writes to an in-memory buffer.

Formats with multiple I/O modes (e.g. ASCII MDL, serde JSON for GFF) follow the same pattern with distinct names (`read_mdl_ascii`, `write_gff_to_json`).

### Separation of Concerns

*   Format modules parse and emit bytes. They do not resolve resources, access the filesystem, or apply game-level semantics.
*   Higher-level composition (resource lookup, companion pairing, module assembly) lives in `rakata-extract`.

### Preservation

*   Reserved and padding fields must be stored and re-emitted verbatim.
*   Known divergences in complex formats (see principle 2) must be documented in the format's evidence notes under `docs/notes/`.

### Tracing

All public format APIs are instrumented with `tracing::instrument` spans behind the optional `tracing` feature gate. `from_bytes` entry points include a `bytes_len` field. Zero cost when the feature is disabled:

```rust
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_foo_from_bytes(bytes: &[u8]) -> Result<Foo, FooError> { ... }
```

### Error Types

Each format module defines a typed error enum (e.g. `GffBinaryError`, `MdlError`, `TpcBinaryError`). Errors are propagated via `Result`, never panics. Format errors wrap the shared `BinaryLayoutError` for low-level read failures (bounds checks, truncation).

## Resolver Contract

### Resource Resolution (`rakata-extract`)

The extract crate provides layered resource access at three levels:

1.  **Primitives**: `Capsule` (single ERF/RIM), `KeyFile` (single KEY + BIF set), `TalkTable` (single TLK).
2.  **Composition**: `CompositeModule` composes the per-module triple (`.rim` + `_s.rim` + `_dlg.erf`) with deterministic source precedence. `Resolver` composes multiple source families (Override, Composite, KEY/BIF) into a single lookup with explicit precedence.
3.  **Game-wide**: `GameResources` provides unified access across an entire game installation (all RIM files + KEY/BIF), with both single-resource lookup and bulk enumeration.

### Invariants

*   Resolution is **case-insensitive** via canonical `ResRef` normalization (lowercase).
*   Precedence is **explicit configuration**, not implicit convention. The `Resolver` accepts sources in caller-specified order. `GameResources` uses RIM-first, KEY/BIF-second deduplication.
*   Override collision handling is **deterministic**: canonical key is `(lowercase_resref, resource_type)`, tie-break is first entry after deterministic source-label sorting.
*   Companion resolution (MDL+MDX, TPC+TXI) uses **independent global precedence** -- the companion is resolved through the full source chain, not constrained to the same container as the primary resource.
