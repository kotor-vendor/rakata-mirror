# TODO Checklist

This file tracks active and deferred tasks for the `kotor-rs` workspace.
For a high-level strategic view, see [docs/ROADMAP.md](docs/ROADMAP.md).

## Active Tasks

### Testing & Validation
- [ ] **LTR Parity**: Add fixture-driven parity tests once a distributable `.ltr` fixture is available.

### Tooling & Interop (Target: v0.2.0)
- [ ] **Serde Support**: Implement serde-oriented tooling serialization surfaces where useful (explicitly non-canonical convenience layer).
- [ ] **2DA Export**: Deliver first serde-backed tooling APIs for `2DA` (CSV/JSON read/write + explicit autodetect helpers).
- [ ] **Audio Helpers**: Implement optional WAV PCM/ADPCM decode helpers for playback/analysis tooling.
- [ ] **Walkmesh ASCII**: Implement optional BWM ASCII import/export APIs for editor workflows.
- [ ] **Model Inspection**: Implement initial MDL support slice (read/inspect baseline with canonical evidence-driven behavior).

### Observability
- [ ] **Tracing Expansion**: Expand `kotor-formats` instrumentation to remaining modules where diagnostics justify it (keep noise low and use structured fields).

## Deferred / Backlog

### Infrastructure
- [ ] **Install Detection**: Design optional installation-discovery adapter crate (`kotor-install` or `kotor-runtime`) with typed probe results.
  *   *Note*: Installation probing must remain out of core workspace crates.

### Format Extensions
- [ ] **UTC Templates**: Add typed `TemplateList` compatibility surface only if concrete fixture evidence justifies it.
- [ ] **UTI Fields**: Expand typed coverage beyond canonical K1 baseline only if justified by workflow needs.

### Future Modules
- [ ] **Scripting**: `ncs` module (bytecode analysis/decompilation).

### Enhancements
- [ ] **Patching**: `tslpatcher`-style logic (optional enhancement).

## Out of Scope
- K2/TSL-specific semantics (unless explicitly opted-in via feature flags or compatibility modes).
- Strict 1:1 API parity with PyKotor (we target canonical behavior over API mirroring).

## Recently Completed (Phase 6)
- [x] Internalize PyKotor fixtures to `fixtures/`.
- [x] Consolidate `kotor-core` (merged `kotor-fs` and `kotor-resource`).
- [x] Complete documentation pass (`docs/` migration, `THIRD_PARTY_NOTICES.md`).
- [x] Verify release readiness with mutation tests and provenance checks.
