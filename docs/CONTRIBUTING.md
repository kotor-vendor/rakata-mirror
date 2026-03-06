# Contributing Guide

This document defines the compliance and contribution rules for the `rakata-rs` workspace.

## License Policy

*   **License**: All workspace crates use `GPL-3.0-or-later`.
*   **Third-Party Components**: New dependencies must be compatible (MIT, Apache-2.0, BSD). Add them to `THIRD_PARTY_NOTICES.md` before merge.

## Clean Room Implementation

To minimize derivative risk and ensure long-term maintainability (see [`docs/LEGAL.md`](LEGAL.md) for legal basis):

1.  **Reference Policy**: Treat existing tools (like PyKotor) as behavioral references, not copy sources.
2.  **No Copy-Paste**: Do not copy source code blocks, large comments, or docstrings from third-party sources into Rust files.
3.  **Re-Derivation**: Derive implementation logic from format documentation, observed behavior (hex dumps), and black-box fixture analysis.
4.  **Reverse Engineering**:
    *   Behavior verification via disassembly tools (e.g., Ghidra) is allowed for interoperability analysis.
    *   Do not copy decompiled code into source files.
    *   Record findings as paraphrased behavior notes in the appropriate file under [`docs/notes/`](notes/README.md).

### What belongs in the evidence log

The evidence log serves as the **specification layer** between reverse engineering and implementation. All code is written from the evidence log, not from decompilation output.

*   **Record**: Field names, data types, default values, error conditions, and observable behavioral rules (e.g., "field X is clamped to range 0–100", "list is sorted ascending by field Y").
*   **Do not record**: Step-by-step algorithmic sequences, control flow structure, or implementation details that go beyond what is needed for interoperability. The test is: *could someone implement correct behavior from this note without it dictating a specific code structure?*

### Format work vs engine reimplementation

This workspace covers **format parsing and modding tools** — reading, writing, and validating the game's data files. This is interoperability work: field names, types, and layout constraints are format facts necessary for compatibility, not creative expression.

**Engine reimplementation** (game logic, AI, rendering) carries a different risk profile and should live in a separate repository when that work begins. The evidence log remains the shared specification: engine implementors work from behavioral notes, never from decompilation output directly.

## Code Style & Linting

Before submitting changes, run the following from the workspace root:

```sh
cargo fmt --all
cargo clippy --workspace --all-targets --all-features
cargo test --workspace --all-features
```

`cargo fmt` must produce no diff. `cargo clippy` must produce no errors (warnings are also expected to be clean for code in the workspace crates). The `--all-features` flag is required to cover feature-gated code paths (e.g. `serde`, `tracing`). All tests must pass before submitting.

## Testing & Quality

We employ a **Gray Box** testing strategy: using white-box knowledge of the engine internals (derived from reverse engineering) to design high-value black-box test cases. We validate against the observed behavior of the real game engine and its data files, rather than relying solely on internal mocks.

Every new format implementation must include:

*   **Fixture-Backed Tests**: Roundtrip coverage using real game assets (stored in `fixtures/`). Byte-exact roundtrip assertions are required for any format where the engine is confirmed to consume bytes exactly as written.
*   **Mutation Tests**: Verification that parsers do not panic on malformed input (using `corruption_matrix.rs`).
*   **Module Documentation**: Clear rustdoc overview of the format layout.

### Reserved Field Rule

Every struct field that corresponds to a reserved or padding region in the on-disk format must be:

*   Stored as a named field (e.g. `reserved: [u8; N]`) in the format struct.
*   Read from the source bytes verbatim.
*   Written back verbatim on roundtrip.

A writer that zeroes or drops a reserved field is a lossless bug, regardless of whether the engine uses those bytes. New-file construction may write zeroes for reserved regions, but must store them in the struct so a subsequent roundtrip preserves whatever the reader found.

## Release Process

Current planning policy: `v0.2.0` is the stabilization baseline, and net-new feature work should target `v0.3.0` unless explicitly reprioritized.

Before creating a release:

1.  Refresh dependency licenses in `THIRD_PARTY_NOTICES.md`.
2.  Run `cargo package --list` to ensure no test fixtures (`fixtures/`) are bundled in the crate artifacts.
3.  Ensure `fixtures/README.md` accurately reflects the test data inventory.
