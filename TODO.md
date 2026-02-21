# TODO Checklist

This file tracks active and deferred tasks for the `rakata-rs` workspace.
For a high-level strategic view, see [docs/ROADMAP.md](docs/ROADMAP.md).

## Active Tasks

### Roundtrip Parity (Target: v0.3.0)

The goal is byte-exact roundtrip fidelity for all formats: `read(original) → write → bytes == original`.

#### Step 1: Add byte-exact assertions to existing fixture tests (low effort, high confidence)
These formats are believed to already be byte-exact — the assertions just need to be added to `fixture_integration.rs`.

- [x] **GFF**: Byte-exact assertion confirmed green. Engine write path (`WriteGFFData`) matches our layout.
- [x] **LIP**: Byte-exact assertion confirmed green. Zero-copy format; Ghidra confirms layout.
- [x] **SSF**: Byte-exact assertion confirmed green. Fixed-size table; Ghidra confirms layout.
- [x] **BWM/WOK**: Byte-exact assertion confirmed green. Gap bytes at `+0x24..+0x3C` and `+0x64..+0x6C` preserved verbatim.
- [x] **BIF**: Added `source_data_offset: Option<u32>` to `BifResource` (excluded from `PartialEq`). Reader stores original file offsets; writer honors them, falling back to 4-byte-aligned layout for programmatically-constructed resources.
- [x] **WAV**: Added `WavType::Standard` (no KotOR wrapper). Plain RIFF input now reads as `Standard` and writes back as plain RIFF — byte-exact roundtrip confirmed.

#### Step 2: Fix dropped reserved/padding fields (required for byte-exact)
These formats drop on-disk fields that must be preserved and re-emitted for byte-exact output.

- [x] **TLK**: Preserve `volume_var: u32` and `pitch_var: u32` (entry offsets 0x14–0x1B) in `TlkEntry`; read and write them back. Add byte-exact assertion.
- [x] **ERF**: Preserve the 116-byte reserved header block in `Erf`; write it back verbatim. Add byte-exact assertion.
- [x] **RIM**: Preserve the two reserved `u32` header fields (offsets 0x08, 0x14) and the 96-byte header padding in `Rim`; write them back verbatim. Add byte-exact assertion.
- [x] **KEY**: Preserve the 32-byte reserved header block in `Key`; write it back verbatim. Add byte-exact assertion.

#### Step 3: Add missing fixtures and fixture tests
- [x] **KEY**: Generated synthetic `fixtures/test.key` via our writer (3 BIFs, 8 resources, K1-style `drives=1`). Added `fixture_roundtrip_key` with byte-exact assertion. Regenerate with `cargo test --test gen_fixtures -- --ignored`.
- [x] **LTR**: Generated synthetic `fixtures/test.ltr` via our writer. Added `fixture_roundtrip_ltr` with byte-exact assertion. Regenerate with `cargo test --test gen_fixtures -- --ignored`.
- [x] **TPC**: Generated synthetic `fixtures/test.tpc` via our writer. Added `fixture_roundtrip_tpc` with byte-exact assertion. Regenerate with `cargo test --test gen_fixtures -- --ignored`.
- [x] **2DA**: Replaced `fixtures/test.2da` with our writer's output (same logical table). Added `fixture_roundtrip_twoda` with byte-exact assertion. Regenerate with `cargo test --test gen_fixtures -- --ignored`.

#### Step 4: Semantic gaps requiring design decisions
- [x] **LYT**: Audited `f32` Display formatting. Vanilla KotOR uses "shortest with at least 1 decimal" (not `{:.6}`). Added `fmt_f32` helper to writer; generates `"0.0"` / `"100.0"` for whole numbers. Replaced PyKotor fixture with synthetic writer output (`test_lyt_vanilla.lyt` kept for parser tests). Byte-exact assertion added.
- [x] **TXI**: Audited fixtures (`mipmap`, `filter`, `cube`) — all keys recognized. Unknown-key passthrough is already correct (`TxiDirective` handles unknowns; no `unknown_lines` field needed). Fixed writer: changed `lines.join("\n")` to per-line `\n` termination so output matches vanilla LF-terminated files. Byte-exact assertion added.
- [x] **DDS**: Added `write_cresdds_prefix` helper; `write_dds` now dispatches on `source_flavor` — emits 20-byte CResDDS prefix when `CResDds`, standard `DDS ` otherwise. Generated synthetic `fixtures/test.dds` (4×4 DXT1, single mip). Byte-exact assertion added.
- [x] **TGA**: Replaced `tga-source-preserving` feature with automatic lossless passthrough (re-emits source bytes when pixels unmodified; canonical output otherwise). Byte-exact for unmodified files; divergence for edited/new files is intentional.

### Testing & Validation
- [x] **LTR Parity**: `fixture_roundtrip_ltr` added with byte-exact assertion against synthetic `test.ltr`.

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
- [x] **TLK → JSON**: Implement JSON serialization for `TalkTable`.
- [x] **TLK Roundtrip Tests**: Verify JSON → binary roundtrip.

#### Audio Helpers (Priority: Medium)
- [x] **WAV PCM Decode**: Optional PCM decode helpers for playback/analysis tooling.
- [x] **WAV ADPCM Decode**: Optional ADPCM decode helpers.

#### Walkmesh & Model
- [x] **BWM ASCII I/O**: Optional BWM ASCII import/export for editor workflows.
- [x] **MDL Inspection**: Initial MDL read/inspect baseline (time-boxed spike, not mainline).

#### MDL/MDX Full Implementation (Priority: High)
- [ ] **MDL binary reader**: Full node hierarchy, geometry, controllers, and animation data.
- [ ] **MDX vertex data**: Read/write MDX alongside MDL (positions, normals, UVs, tangents).
- [ ] **MDL binary writer**: Round-trip writer matching engine layout; byte-exact where feasible.
- [ ] **Fixture tests**: Roundtrip and semantic coverage against real game MDL/MDX assets.

### Observability
- [x] **Tracing Expansion**: All 17 format modules now instrumented. `#[cfg_attr(feature = "tracing", tracing::instrument(...))]` applied to every public read/write function. `bytes_len` field captured on `from_bytes` entry points; heavy args (readers, writers, structs) skipped.
- [x] **Generics Tracing**: All 9 rakata-generics modules (ARE, UTC, UTI, UTD, UTP, UTM, UTS, UTT, UTW) instrumented with `tracing::instrument` behind optional `tracing` feature gate. 36 public functions covered.

### Resource Linter (`rakata-lint`) (Priority: High)

**Goal**: Validate mod files against engine expectations to help track down crash bugs.

#### Phase 0 — Engine Field Audit (Ghidra Investigation)
For each generic type, reverse-engineer the engine's `LoadFromGFF` / `LoadObject` function to extract:
- [x] **UTW field manifest** (proof of concept — simplest type, 11 engine fields confirmed)
- [x] **UTS field manifest** (24 engine fields + Sounds list, FixedVariance gap found)
- [x] **UTT field manifest** (28 scalar + Geometry list + 6 pos/orient, 3 gaps: LinkedToModule/TransitionDestination/SetByPlayerParty, 3 toolset-only trap fields derived from 2DA)
- [x] **UTM field manifest** (6 scalar + ItemList, no gaps — simplest type, BuySellFlag bit decomposition confirmed)
- [x] **UTI field manifest** (20 scalar + PropertiesList + ContainerItems, no gaps; Cost/BodyVariation 2DA-derived not loaded; ModelPart1 fallback; active/passive property split)
- [x] **UTD field manifest** (42 scalar + 15 scripts + 7 trap + 2 lock + 4 transition + LoadScreenID, no gaps; Appearance DWORD→byte truncation; Static→Plot chain; OnTrapTriggered 2DA fallback; model from 2DA; 7 toolset/K2 superset fields)
- [x] **UTP field manifest** (46 scalar + 16 scripts + 7 trap + ItemList, no gaps; Appearance DWORD→byte truncation; Static→Plot chain; Static defaults to !Useable; GroundPile forced to 1; AnimationState IS read (unlike UTD); OnFailToOpen is door-specific; 8 toolset/K2 superset fields)
- [x] **UTC field manifest** (57 ReadStatsFromGff scalars + 13 LoadCreature fields + 14 scripts + ClassList/FeatList/SkillList/SpecAbilityList/Equip_ItemList/ItemList; Invulnerable→Plot chain; Gender clamped ≤4; Race validated; GoodEvil clamped ≤100; Appearance_Head forced to 1 if 0; class count capped at 2; duplicate classes → error; MovementRate→WalkRate fallback; PerceptionRange NPC-only 2DA chain; 17 toolset/K2 superset fields; 15 engine-read fields missing from typed model; SaveWill/SaveFortitude are COMPUTED not loaded)
- [x] **ARE field manifest** (61 scalar + 4 scripts + 3 lists + 1 struct in LoadAreaHeader; Tag lowercased on load; interior flag zeroes weather; weather INT→byte truncation except ChanceFog; fog defaults 10000.0 not 0.0; AlphaTest default 0.2; Grass_TexName defaults to "grass"; MapZoom default 1; Map struct conditional on TGA/TPC; RestrictMode triggers unstealth; 19 toolset/K2 superset fields; 7 engine-read fields missing from typed model; 6 default value mismatches in Rust model)

Each manifest captures: field label, expected GFF type, required vs optional, default value when missing, valid range if applicable.

#### Phase 0 — Additional Type Audits (Planned)
- [ ] **GIT field manifest** (Game Instance Template — places UTC/UTD/UTP/UTW/UTS/UTT/UTE instances in areas; `LoadGIT` + 8 list loaders)
- [ ] **DLG field manifest** (Dialogue — conversation trees; `LoadDialog` + `LoadDialogBase` + `LoadDialogLinkedNode` + `LoadDialogCamera`)
- [ ] **UTE field manifest** (Encounter — creature spawn zones; `LoadEncounter` + spawn points + geometry)
- [ ] **IFO field manifest** (Module Info — module metadata, area lists, scripts; `LoadModuleStart`)

#### Phase 1 — Schema Validation
- [x] Per-type field schema definitions for 9 types (UTW, UTS, UTT, UTM, UTI, UTD, UTP, UTC, ARE)
- [x] GFF type checking (field present with correct GFF type)
- [x] Required vs optional field enforcement
- [x] Lint report output (warnings vs errors)
- [ ] Schema definitions for GIT, DLG, UTE, IFO (after Phase 0 audits)

#### Phase 2 — Range & Reference Validation
- [ ] Sub-list schema wiring (validate nested List/Struct fields against sub-schemas)
- [ ] ResRef format validation (length ≤16, valid characters via `rakata-core::ResRef`)
- [ ] Numeric range checking (engine-clamped values, truncation warnings)
- [ ] Dead data detection (engine-ignored fields)
- [ ] Multi-field context rules (Static→Plot, interior→weather, etc.)

#### Phase 3 — Cross-Resource Consistency
- [ ] Door/trigger `LinkedTo` tags resolve to actual waypoints
- [ ] Inventory item ResRefs exist as UTI files
- [ ] Conversation ResRef points to a valid DLG
- [ ] 2DA index validation (TrapType, BaseItem, Race, etc.)
- [ ] StrRef resolution (TLK indices are valid)

### Typed Generics Expansion (`rakata-generics`)
- [ ] **GIT generic model** — typed read/write for Game Instance Template (depends on GIT Phase 0 audit)
- [ ] **DLG generic model** — typed read/write for Dialogue (depends on DLG Phase 0 audit)
- [ ] **UTE generic model** — typed read/write for Encounter (depends on UTE Phase 0 audit)
- [ ] **IFO generic model** — typed read/write for Module Info (depends on IFO Phase 0 audit)

## Deferred / Backlog

### Infrastructure
- [ ] **Install Detection**: Design optional installation-discovery adapter crate (`rakata-install` or `rakata-runtime`) with typed probe results.
  *   *Note*: Installation probing must remain out of core workspace crates.

### Format Extensions
- [ ] **UTC Templates**: Add typed `TemplateList` compatibility surface only if concrete fixture evidence justifies it.
- [ ] **UTI Fields**: Expand typed coverage beyond canonical K1 baseline only if justified by workflow needs.

### Audio (`rakata-audio`)

- [ ] **Phase 1 — Tools**: New workspace crate depending on `rakata-formats` + `symphonia`. Replaces the `adpcm.rs`/`pcm.rs` decode helpers with battle-tested codec support (MS ADPCM including custom coefficients, IMA ADPCM, MP3, PCM). Primary API: `decode_wav(wav: &Wav) -> Result<AudioBuffer, AudioError>` for use by tools and CLI exporters. Resolves the `fmt` extra-bytes limitation in the current helpers.
- [ ] **Phase 2 — Engine**: Extend Phase 1 with a streaming playback API on top of `cpal` (direct) or `rodio` (higher-level). Stream `Wav::data` bytes through `symphonia`'s `MediaSource` trait without full upfront decode. Required by any future KotOR engine implementation.

### Future Modules
- [ ] **Scripting**: `ncs` module (bytecode analysis/decompilation).

### Enhancements
- [ ] **Patching**: `tslpatcher`-style logic (optional enhancement).

## Out of Scope
- K2/TSL-specific semantics (unless explicitly opted-in via feature flags or compatibility modes).
- Strict 1:1 API parity with PyKotor (we target canonical behavior over API mirroring).

## Recently Completed (Observability Pass)
- [x] **Tracing Expansion**: `rakata-formats` fully instrumented. All public read/write functions across TLK, 2DA, WAV, TGA, DDS, LYT, VIS, TXI, BWM, LIP, LTR (plus previously completed GFF, BIF, RIM, ERF, KEY, TPC) now carry `tracing::instrument` spans behind the optional `tracing` feature gate. `bytes_len` structured field captured on all `from_bytes` entry points.

## Recently Completed (v0.3.0 Roundtrip Parity Audit)
- [x] **ERF**: Preserve 116-byte reserved header block (`reserved: [u8; 116]`) verbatim.
- [x] **RIM**: Preserve `reserved_0x08`, `reserved_0x14`, and `reserved_0x18` verbatim.
- [x] **TLK**: Preserve `volume_var` and `pitch_var` entry fields verbatim.
- [x] **KEY**: Preserve 32-byte reserved header block (`reserved: [u8; 32]`) verbatim.
- [x] **TGA**: Replace `tga-source-preserving` feature with automatic lossless passthrough.

## Recently Completed (Phase 6 / v0.2.0 Baseline)
- [x] Internalize PyKotor fixtures to `fixtures/`.
- [x] Consolidate `rakata-core` (merged `rakata-fs` and `rakata-resource`).
- [x] Complete documentation pass (`docs/` migration, `THIRD_PARTY_NOTICES.md`).
- [x] Verify release readiness with mutation tests and provenance checks.
