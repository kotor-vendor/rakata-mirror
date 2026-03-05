# Project Roadmap

This document outlines the high-level execution plan for `rakata-rs`.

Current release positioning: `v0.2.0` is the baseline release. Active work is moving toward tools.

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

### Phase 7: Tooling & Interop
*   **Serde/serialization layer**: Optional `serde` feature with CSV and JSON read/write for 2DA and GFF; JSON for TLK. Enables diff-friendly editing and cross-tool compatibility without affecting canonical binary parity.
*   **Audio helpers**: WAV PCM and ADPCM decode helpers (`adpcm.rs`, `pcm.rs`) added to `rakata-formats` for tooling use.
*   **BWM ASCII I/O**: Optional ASCII import/export for walkmesh editor workflows.
*   **MDL inspection spike**: Initial binary MDL reader/inspector

### Phase 8: Observability & Backend Hardening
*   **Roundtrip parity audit**: Byte-exact roundtrip assertions for all 17 format modules. Reserved fields preserved verbatim across ERF, RIM, TLK, KEY, TGA, and others. Engine behavior cross-referenced via Ghidra evidence log (`docs/notes/evidence_log.md`).
*   **Tracing instrumentation**: All `rakata-formats` public APIs instrumented with `tracing::instrument` spans behind the optional `tracing` feature gate. Structured `bytes_len` field on every `from_bytes` entry point. Zero cost when feature is disabled.

## Active Development

### Phase 9: Tools (Current Focus)
**Goal**: Deliver practical command-line and library tools backed by the now-solid `rakata-formats` + `rakata-save` backend.

1.  **`rakata-audio` crate (Priority: High)**:
    *   New workspace crate. Phase 1 (tools): symphonia-backed decode replacing the `adpcm.rs`/`pcm.rs` helpers. Primary API: `decode_wav(wav: &Wav) -> Result<AudioBuffer, AudioError>`. Resolves the `fmt` extra-bytes / custom coefficient limitation in the current helpers.
    *   Phase 2 (engine): streaming playback via `cpal` or `rodio`; stream `Wav::data` through `symphonia`'s `MediaSource` without full upfront decode.
2.  **Models (MDL/MDX) (Priority: High)**:
    *   Full binary reader/writer graduating from the Phase 7 inspection spike.
    *   Covers geometry, node hierarchy, controllers, and MDX vertex data.
    *   Non-skin-first MDX ordering matches vanilla; future: auto-detect ordering for files from mdlops/PyKotor to support reading and re-exporting modded assets with correct vanilla-format output.
    *   Ghidra audit complete: all node types, binary header layouts, and MDX data flow documented in `docs/notes/evidence_log.md`.
    *   **In-game verified** (2026-03-04): 2832/2832 models parse + roundtrip; all models load, animate, and render correctly in K1.
    *   **ASCII I/O** complete: writer emits text format matching mdledit output; reader parses ASCII back to `Mdl` struct for full binary-ASCII round-trip. Cross-validated for all node types, controllers, and animations. Enables modder workflows and interop with mdledit/kotorblender.
3.  **Resource linter (Priority: High)**:
    *   Validate mod GFF files against engine-derived field schemas. Goal: catch crash-causing errors in mods before they hit the engine.
    *   Phase 0: Ghidra audit of each `LoadFromGFF` function to build per-type field manifests (label, GFF type, required/optional, defaults, valid ranges).
        *   **Complete**: UTW, UTS, UTT, UTM, UTI, UTD, UTP, UTC, ARE (9 types).
        *   **Planned**: GIT, DLG, UTE, IFO (4 additional types).
    *   Phase 1: Schema validation (field types, required fields). **Complete** for 9 types.
    *   Phase 2: Range and reference validation (ResRef format, numeric range, dead data, context rules). Sub-list schema wiring. Covers all 13 types after Phase 0 audits complete.
    *   Phase 3: Cross-resource consistency (linked tags, inventory items, conversations, 2DA index validation).
4.  **Typed generics expansion (`rakata-generics`)**:
    *   Add typed read/write models for GIT, DLG, UTE, IFO — matching the existing 9-type coverage (UTW through ARE).
    *   Depends on Phase 0 audit findings for field manifests.
    *   `rakata-formats` GFF reader/writer is already type-agnostic; no format-level changes needed.
5.  **CLI tools / extractors**:
    *   Archive inspection and extraction (ERF, BIF/KEY, RIM).
    *   Format conversion (2DA CSV/JSON round-trips, TGA/DDS export, TLK JSON dump).
6.  **Save editor polish (`rakata-saveeditor`)**:
    *   UX hardening: error visibility, save/backup path confirmation, unsaved-changes warnings.
    *   Validation integration: expose backend validation in UI with actionable feedback.
    *   Distribution: standalone binary builds and license compliance in release artifacts.

## Deferred / Future

### Phase 10: Engine
**Goal**: First-class engine integration once the tools layer validates the backend APIs.

1.  **Audio streaming** (`rakata-audio` Phase 2): streaming playback via `cpal`/`rodio`.
2.  **Rendering pipeline**: Asset loading pipeline integrating formats, audio, and model data.

### Advanced Format Features
*   **Scripting (`ncs`)**: Bytecode analysis tools; optional decompilation support.

### Future Enhancements
*   **Patching**: `tslpatcher`-style mod installation logic
*   **Install Detection**: Optional `rakata-install` adapter crate for game path discovery (must remain out of core workspace crates).

## Strategy
We prioritize depth (canonical correctness) over breadth. We aim to get each layer as complete as practical before building on top of it, not to block forward progress, but to minimize costly rewrites later. APIs are expected to grow iteratively; the goal is a solid, well-understood foundation rather than a frozen one. We do not move to new formats until the current set is rigorously validated.
