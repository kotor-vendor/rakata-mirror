# TODO Checklist

This file tracks active and deferred tasks for the `rakata-rs` workspace.
For a high-level strategic view, see [docs/ROADMAP.md](docs/ROADMAP.md).

## Active Tasks

### Testing & Validation
- [ ] **LTR Parity**: Add fixture-driven parity tests once a distributable `.ltr` fixture is available.

### Tooling & Interop (Target: v0.3.0)

#### Serde/Serialization Overview
This work enables interoperability with community tools and external editing pipelines (inspired by xoreos-tools XML and PyKotor JSON/CSV conversions). The goal is to provide human-readable, diff-friendly formats for editing, debugging, and version control — without compromising canonical binary parity.

**Philosophy**: "Explicitly non-canonical convenience layer" — serde output is for tooling, not for canonical game data.

- [x] **Add Serde Feature Flags**: Add optional `serde` feature to `rakata-formats` with `serde_json` and `csv` dependencies.

#### 2DA Serialization (Priority: High)
- [x] **2DA → CSV**: Implement CSV read/write with `serde` feature.
- [x] **2DA → JSON**: Implement JSON read/write with `serde` feature.
- [x] **2DA Autodetect**: Add format detection from file extension/header.
- [x] **2DA Roundtrip Tests**: Verify CSV/JSON → binary roundtrip fidelity.

#### GFF Serialization (Priority: High, Deferred to mid-v0.3.0)
- [x] **GFF → JSON**: Implement JSON serialization for `Gff`, `GffStruct`, `GffValue`.
- [x] **JSON → GFF**: Implement JSON deserialization back to binary.
- [x] **GFF Diff-Friendly Output**: Design JSON schema for clean diffs (sorted keys, consistent ordering).
- [x] **GFF Roundtrip Tests**: Verify JSON → binary roundtrip fidelity.

#### TLK Serialization (Priority: Low, Deferred to v0.4.0+)
- [ ] **TLK → JSON**: Implement JSON serialization for `TalkTable`.
- [ ] **TLK Roundtrip Tests**: Verify JSON → binary roundtrip.

#### Audio Helpers (Priority: Medium)
- [ ] **WAV PCM Decode**: Optional PCM decode helpers for playback/analysis tooling.
- [ ] **WAV ADPCM Decode**: Optional ADPCM decode helpers.

#### Walkmesh & Model (Priority: Low)
- [ ] **BWM ASCII I/O**: Optional BWM ASCII import/export for editor workflows.
- [ ] **MDL Inspection**: Initial MDL read/inspect baseline (time-boxed spike, not mainline).

### Observability
- [ ] **Tracing Expansion**: Expand `rakata-formats` instrumentation to remaining modules where diagnostics justify it (keep noise low and use structured fields).

## Deferred / Backlog

### Infrastructure
- [ ] **Install Detection**: Design optional installation-discovery adapter crate (`rakata-install` or `rakata-runtime`) with typed probe results.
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

## Recently Completed (Phase 6 / v0.2.0 Baseline)
- [x] Internalize PyKotor fixtures to `fixtures/`.
- [x] Consolidate `rakata-core` (merged `rakata-fs` and `rakata-resource`).
- [x] Complete documentation pass (`docs/` migration, `THIRD_PARTY_NOTICES.md`).
- [x] Verify release readiness with mutation tests and provenance checks.
