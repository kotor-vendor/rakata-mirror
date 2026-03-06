# TODO Checklist

This file tracks active and deferred tasks for the `rakata-rs` workspace.
For a high-level strategic view, see [docs/ROADMAP.md](docs/ROADMAP.md).

## Active Tasks

### Resource Linter — Phase 2: Range & Reference Validation

- [ ] Sub-list schema wiring (validate nested List/Struct fields against sub-schemas)
- [ ] ResRef format validation (length <=16, valid characters via `rakata-core::ResRef`)
- [ ] Numeric range checking (engine-clamped values, truncation warnings)
- [ ] Dead data detection (engine-ignored fields)
- [ ] Multi-field context rules (Static->Plot, interior->weather, etc.)

### Resource Linter — Phase 3: Cross-Resource Consistency

- [ ] Door/trigger `LinkedTo` tags resolve to actual waypoints
- [ ] Inventory item ResRefs exist as UTI files
- [ ] Conversation ResRef points to a valid DLG
- [ ] 2DA index validation (TrapType, BaseItem, Race, etc.)
- [ ] StrRef resolution (TLK indices are valid)

## Deferred / Backlog

### Infrastructure

- [ ] **Install Detection**: Optional installation-discovery adapter crate (`rakata-install` or `rakata-runtime`) with typed probe results. Must remain out of core workspace crates.

### Format Extensions

- [ ] **UTC Templates**: Add typed `TemplateList` compatibility surface only if concrete fixture evidence justifies it.
- [ ] **UTI Fields**: Expand typed coverage beyond canonical K1 baseline only if justified by workflow needs.

### Audio (`rakata-audio`)

- [ ] **Phase 1 -- Tools**: New workspace crate depending on `rakata-formats` + `symphonia`. Replaces the `adpcm.rs`/`pcm.rs` decode helpers with battle-tested codec support (MS ADPCM including custom coefficients, IMA ADPCM, MP3, PCM). Primary API: `decode_wav(wav: &Wav) -> Result<AudioBuffer, AudioError>`.
- [ ] **Phase 2 -- Engine**: Streaming playback API on top of `cpal`/`rodio`. Stream `Wav::data` bytes through `symphonia`'s `MediaSource` trait without full upfront decode.

### Future Modules

- [ ] **Scripting**: `ncs` module (bytecode analysis/decompilation).

### Enhancements

- [ ] **Patching**: `tslpatcher`-style mod installation logic.
- [ ] **CLI tools / extractors**: Archive inspection/extraction (ERF, BIF/KEY, RIM), format conversion (2DA CSV/JSON, TGA/DDS export, TLK JSON dump).
- [ ] **Save editor polish**: UX hardening, validation integration, standalone distribution.

## Out of Scope

- K2/TSL-specific semantics (unless explicitly opted-in via feature flags or compatibility modes).
- Strict 1:1 API parity with PyKotor (we target canonical behavior over API mirroring).

## Completed

### Roundtrip Parity (v0.3.0)

Byte-exact roundtrip fidelity achieved for all formats. All fixture tests include byte-exact assertions.

- Steps 1-4 complete: GFF, LIP, SSF, BWM, BIF, WAV, TLK, ERF, RIM, KEY, LTR, TPC, 2DA, LYT, TXI, DDS, TGA.

### Tooling & Interop (v0.3.0)

- Serde feature: CSV and JSON for 2DA; JSON for GFF and TLK.
- Audio helpers: WAV PCM and ADPCM decode.
- BWM ASCII I/O.

### MDL/MDX (v0.3.0)

- Binary reader/writer: full node hierarchy, geometry, controllers, MDX vertex data.
- ASCII reader/writer: cross-validated against mdledit output.
- In-game verified: 2832/2832 models parse, roundtrip, and render correctly in K1.

### Resource Linter -- Phase 0 & 1 (v0.3.0)

- Phase 0: Ghidra audits complete for all 13 GFF types (UTW, UTM, UTS, UTT, UTI, UTD, UTP, UTC, ARE, UTE, GIT, DLG, IFO).
- Phase 1: Schema validation complete for all 13 types. Field type checking, required/optional enforcement, recursive sub-list validation.

### Typed Generics (v0.3.0)

- All 13 GFF types have typed read/write models in `rakata-generics`.

### Observability (v0.3.0)

- All `rakata-formats` public APIs instrumented with `tracing::instrument` behind optional `tracing` feature gate.
- All `rakata-generics` modules instrumented.
