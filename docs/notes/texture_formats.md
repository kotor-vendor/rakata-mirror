# Texture Formats

Engine-native evidence for texture format handling (TPC, DDS, TGA, TXI).
All evidence from `swkotor.exe` (K1 GOG build) via Ghidra decompilation.

### TPC Header & Attributes (2026-02-15)

**Functions**: `CAuroraProcessedTexture::ReadProcessedTextureHeader` (`0x0070f590`), `CResTPC::GetTPCAttrib` (`0x00712ef0`), `CAuroraProcessedTexture::Load` (`0x0070f440`), `GLRender::CreateProcessedTexture` (`0x00424dd0`)

- TPC header flag byte bits map to code values `1`/`3`/`4` (bit0/bit1/bit2).
- Runtime attribute path returns only `1`, `3`, or `4`.
- Compressed branch: code `3` = 8-byte blocks (DXT1), code `4` = 16-byte blocks (DXT5).
- Mip dimensions right-shifted each level without clamping (later levels can contribute zero bytes).
- GL upload enum table at `0x0073f36c`: `0x83F0` (S3TC DXT1) and `0x83F3` (S3TC DXT5); no `0x83F2` (DXT3) present.

**Rust Impact**: Confirms `pixel_type` signaling matrix, DXT1/DXT5 block sizes, unclamped mip accumulation, and canonical 16-byte branch = DXT5.

### DDS / CResDDS (2026-02-16, 2026-02-20)

**Functions**: `CResDDS::GetDDSAttrib` (`0x00710ee0`), `CResDDS::OnResourceServiced` (`0x00710f30`), `CAuroraCompressedTexture::ReadTextureHeader` (`0x00710430`), `CAuroraCompressedTexture::GetCompressedTextureAttrib` (`0x007103c0`), `CAuroraInterface::GetCompressedRaster` (`0x0070d380`)

- Native DDS prefix is 20 bytes: width (`+0x00`), height (`+0x04`), byte code (`+0x08`), base-size (`+0x0C`), alpha_mean float (`+0x10`).
- Gap bytes at `+0x09..+0x0B` not consumed by attribute-read paths.
- `GetCompressedTextureAttrib` delegates to `CResDDS::GetDDSAttrib` when resource loaded.
- Block size formula: `(pixel_type == 4) * 8 + 8` — code `3` = 8B/block (DXT1), code `4` = 16B/block (DXT5).
- No CResDDS write path found — read-only tooling-side output.

**Rust Impact**: Confirms `CResDdsHeader` field layout, `bytes_per_pixel_code` mapping, and convergent TPC/CResDDS path in `CreateProcessedTexture`. Preserves reserved gap bytes for roundtrip.

### TGA (2026-02-18)

**Functions**: `ImageReadTGAHeader` (`0x0045e2e0`), `CResTGA::GetTGAAttrib` (`0x007129f0`), `CAuroraTexture::Load` (`0x0070ebf0`)

- `image_type` (+0x02) is **never read or validated** in any K1 path.
- `image_descriptor` (+0x11, origin bit) is never read.
- `id_len` (+0x00) is read into struct but never used to skip the id field.
- Only validation gate: `pixel_depth ∈ {8, 24, 32}` (returns 0 on mismatch).
- `ImageWriteTGA` always writes `image_type=2`, `id_len=0`, `image_descriptor=0` (bottom-left origin) and calls `ImageFlipY` before writing.
- Engine in-memory representation is top-left; canonical on-disk form is bottom-left.

**Rust Impact**: Preserve all 18 header bytes verbatim for roundtrip. Canonical new-file writes: `image_type=2`, `id_len=0`, `image_descriptor=0`, `pixel_depth ∈ {8,24,32}`. Lossless passthrough is the correct default; `tga-source-preserving` feature removed.

### TXI Parsing (2026-02-16, 2026-02-20)

**Functions**: `CAurTextureBasic::ParseField` (`0x00422390`), `CAurFontInfo::ParseField` (`0x00422210`), `firstword` (`0x00463530`), `Parse_float` (`0x004635c0`), `Parse_bool` (`0x00463680`), `getnextline_res` (`0x0044be70`), `getnextline_file` (`0x0044be20`)

- Field matching: `firstword(line)` + `__stricmp(known_key, ...)` — **case-insensitive** token matching.
- Unknown commands: `ParseField` returns silently if no branch matches. No error raised.
- `decal` is explicit; no `decal1` token found. `decal1 -> decal 1` is not canonical.
- Line endings: `getnextline_res` scans for `'\n'`; `getnextline_file` uses `fgets(buf, 4000, file)` (Windows text-mode converts CRLF→LF). `firstword` terminates on `' '`, `'\t'`, `'\n'`, and `'\r'`. LF is canonical; CRLF tolerated.
- `Parse_float` = `_sscanf("%f")` — accepts any valid C decimal float.
- `Parse_bool` = `_sscanf "%s"` + case-insensitive compare against `"true"`, `"false"`, `"1"`, `"0"`.
- Arguments: `param_1 + strlen(command)` — raw bytes after command; `sscanf` skips leading whitespace.
- No TXI write path in swkotor.exe.

**Rust Impact**: LF output correct. Unknown commands silently ignored (our `TxiDirective` passthrough is a fidelity feature). `{}` Display fine for float args. We emit `"0"`/`"1"` for bools, matching `Parse_bool`.

