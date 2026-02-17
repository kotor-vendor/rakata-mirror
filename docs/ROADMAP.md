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

### Phase 7: Application Polish (`rakata-saveeditor`, target: v0.3.0)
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
