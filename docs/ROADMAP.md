# Project Roadmap

This document outlines the high-level execution plan for `rakata-rs`.

Current release positioning: `v0.2.0` is the baseline release; feature growth is planned for `v0.3.0`.

## Completed Milestones

### Phase 1-3: Foundation
*   Core primitives (`rakata-core`), crate structure, and initial format support.

### Phase 4: Parity Hardening
*   Validated canonical behavior for complex formats (TPC, TXI, BIF) using native evidence.

### Phase 5: Save Backend
*   Implemented `rakata-save` with split-save support and backup logic.

### Phase 6: Release Readiness (v0.2.0 Baseline)
*   **Hardening**:
    *   Implemented crate-level fixture integration suite (`rakata-formats/tests/fixture_integration.rs`).
    *   Added critical-parser mutation/fuzzing campaign (`rakata-formats/tests/corruption_matrix.rs`).
    *   Published canonical parity/compliance status matrix (`docs/FORMATS.md`).
*   **Documentation**:
    *   Formalized `docs/` structure and migration from working notes.
    *   Created `THIRD_PARTY_NOTICES.md` with dependency license info.
*   **Refactoring**:
    *   Consolidated `rakata-fs` and `rakata-resource` into `rakata-core`.
    *   Decoupled PyKotor dependency by internalizing test fixtures to `fixtures/`.

## Future Phases

### Phase 7: Tooling & Interop (v0.3.0)
**Goal**: Enable human-readable serialization for interoperability with community tools and external editing pipelines.

This phase adds serde-based serialization (CSV/JSON) as an "explicitly non-canonical convenience layer" enabling diff-friendly editing, version control, and cross-tool compatibility without affecting canonical binary parity.

1.  **2DA Serialization (Priority: High)**:
    *   Add `serde` feature to `rakata-formats`.
    *   Implement CSV read/write for `TwoDa`.
    *   Implement JSON read/write for `TwoDa`.
    *   Add format autodetection from extension/header.
2.  **GFF Serialization (Priority: High, mid-v0.3.0)**:
    *   Implement JSON serialization for `Gff`, `GffStruct`, `GffValue`.
    *   Design diff-friendly JSON schema (sorted keys, consistent ordering).
    *   This enables tools like KotorDiff-style comparison.
3.  **TLK Serialization (Priority: Low, deferred to v0.4.0+)**:
    *   JSON serialization for `TalkTable` if workflow demand justifies it.
4.  **Audio Helpers**:
    *   Optional WAV PCM/ADPCM decode helpers for playback/analysis tooling.

**Interoperability Rationale**: Inspired by xoreos-tools (XML) and PyKotor (JSON/CSV), these formats enable:
- Debugging other tools (spotting corruption in diffs)
- Version control for mod source files
- External editing in any text editor
- Cross-tool compatibility pipelines

### Phase 8: Application Polish (`rakata-saveeditor`, target: v0.3.0)
**Goal**: Deliver a robust, usable desktop save editor for K1.

1.  **UX Hardening**:
    *   Improve error visibility (non-blocking diagnostics).
    *   Add save/backup path confirmation in footer.
    *   Wire up unsaved changes warnings.
2.  **Validation Integration**:
    *   Expose backend validation logic in the UI.
    *   Provide clear actionable feedback for save corruption.
3.  **Distribution**:
    *   Verify standalone binary builds.
    *   Ensure license compliance in release artifacts.

### Phase 8: Advanced Format Features (Deferred, post-v0.3.0)
**Goal**: Expand format support to complex assets (models, scripts) once core parity is locked.

1.  **Models (MDL/MDX)**:
    *   Implement binary reader/writer for MDL models.
    *   Validate against vanilla geometry behavior.
2.  **Scripting (NCS)**:
    *   Implement bytecode analysis tools.
    *   (Optional) Decompilation support.

### Future Enhancements
*   **Patching**: Design TSLPatcher-style logic for mod installation support.

## Strategy
We prioritize depth (canonical correctness) over breadth. We do not move to new formats until the current set is rigorously validated.
