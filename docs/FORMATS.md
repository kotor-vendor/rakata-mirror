# Format Implementation Reference

This table tracks the implementation status of KotOR file formats in `rakata-formats`.

This snapshot represents the `v0.2.0` baseline; new feature-surface expansion is planned for `v0.3.0`.

**Status Legend**:
*   `Full`: Binary reader/writer implemented with roundtrip tests.
*   `Partial`: Basic parsing support, advanced features deferred.
*   `Canonical`: Validated against vanilla KotOR (K1) runtime behavior.

| Format | Status | Parity | Notes & Provenance |
|---|---|---|---|
| **GFF** | Full | Canonical | Core binary parity for structs/lists/fields. Localized strings supported. List ordering verified stable. |
| **TLK** | Full | Canonical | Strict language-aware decode/encode. Validated against `test.tlk`. |
| **2DA** | Full | Canonical | Binary `V2.b`. CSV/JSON/autodetect intentionally deferred. |
| **ERF** | Full | Canonical | Supports `ERF`/`MOD`/`SAV`. Optional blank-block emission for MODs is explicit opt-in. |
| **RIM** | Full | Canonical | Supports `V1.0`. Offset fallback handled. Tight packing. |
| **BIF** | Full | Canonical | Supports variable/fixed tables. Deterministic 4-byte payload alignment. `BZF` compression feature-gated. |
| **KEY** | Full | Canonical | First-match lookup semantics (native verified). Duplicate key insertions ignored. |
| **LIP** | Full | Canonical | `V1.0` header + keyframes. Deterministic writer. |
| **SSF** | Full | Canonical | `V1.1` header + 28-slot sound table. |
| **LYT** | Full | Canonical | ASCII format. Strict Windows-1252 text handling. Count-driven parsing. |
| **VIS** | Full | Canonical | ASCII format. Case-insensitive room normalization. Deterministic ordering. |
| **LTR** | Full | Canonical | `V1.0` headers. 28-char probability tables. |
| **TXI** | Full | Canonical | ASCII format. Case-insensitive command tokens (native verified). Coordinate block support. |
| **TPC** | Full | Canonical | Container header/payload/footer. Canonical pixel-type mapping (DXT5 for type 4). Mip payload sizing matches native right-shift. |
| **TGA** | Full | Canonical | Reader normalizes to RGBA8888. Canonical mode rejects grayscale RLE. Feature-gated source-preserving writer available. |
| **DDS** | Full | Canonical | Supports standard D3D headers and K1-specific `CResDDS` prefix (20-byte metadata). |
| **WAV** | Full | Canonical | Standard RIFF + KotOR SFX/VO obfuscation wrappers. MP3-in-WAV unwrapping support. |
| **BWM/WOK**| Full | Canonical | `V1.0` binary tables (vertices, faces, materials, etc.). Strict bounds validation. |

## Missing / Deferred Formats

These formats are currently unimplemented in `rakata-formats`.

| Format | Status | Notes |
|---|---|---|
| **MDL/MDX** | Partial | Inspection | Writer implemented for hierarchy/controllers/mesh-headers. Full geometry/MDX deferred. |
| **NCS** | Deferred | Compiled NWScript bytecode. Planned for Phase 8. |

## Provenance Policy

*   **Target**: Canonical vanilla KotOR 1.
*   **Verification**: Behaviors are locked via integration tests against `fixtures/` and mutation tests for stability.
*   **Documentation**: Native reverse-engineering findings justifying these decisions are logged in `docs/notes/evidence_log.md`.
