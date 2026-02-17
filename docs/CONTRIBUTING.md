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
    *   Do not copy decompiled code.
    *   Record findings as paraphrased behavior notes in evidence logs.

## Testing & Quality

We employ a **Gray Box** testing strategy: using white-box knowledge of the engine internals (derived from reverse engineering) to design high-value black-box test cases. We validate against the observed behavior of the real game engine and its data files, rather than relying solely on internal mocks.

Every new format implementation must include:

*   **Fixture-Backed Tests**: Roundtrip coverage using real game assets (stored in `fixtures/`).
*   **Mutation Tests**: Verification that parsers do not panic on malformed input (using `corruption_matrix.rs`).
*   **Module Documentation**: Clear rustdoc overview of the format layout.

## Release Process

Current planning policy: `v0.2.0` is the stabilization baseline, and net-new feature work should target `v0.3.0` unless explicitly reprioritized.

Before creating a release:

1.  Refresh dependency licenses in `THIRD_PARTY_NOTICES.md`.
2.  Run `cargo package --list` to ensure no test fixtures (`fixtures/`) are bundled in the crate artifacts.
3.  Ensure `fixtures/README.md` accurately reflects the test data inventory.
