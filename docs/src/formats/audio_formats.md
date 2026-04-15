# Audio Formats

Engine-native evidence for audio format handling (WAV, LIP, SSF).
All evidence from `swkotor.exe` (K1 GOG build) via Ghidra decompilation.

### WAV / Streaming Audio (2026-02-17, 2026-02-20)

**Functions**: `CExoStreamingSoundSourceInternal::InitializeSource` (`0x005dbd30`), `CExoSoundInternal::LoadSoundProvider` (`0x005d9140`)

Three-way detection confirmed:

1. **Standard**: Non-MP3 path; 4 bytes at offset 0 = `"RIFF"` → `_Offset=0`, passes whole file to Miles.
2. **SFX**: Non-MP3 path; no RIFF at 0, but RIFF at `0x1d6` (470 bytes) → `_Offset=0x1d6`, `size=file_size-0x1d6`.
3. **VO**: MP3 path; `.wav` sidecar starts with `"RIFF"` and `riff_size+8 < file_size` → seeks to `riff_size+8`, passes as `.mp3` stream.

All internal WAV/RIFF chunk parsing delegated to Miles Sound System. No write path.

**Rust Impact**: Confirms all three `WavType` variants. `SfxHeader` skip formula (`riff_size + 8`) correct. Byte-exact assertion valid for standard RIFF WAV.

### LIP (2026-02-18)

**Function**: `CLIP::LoadLip` (`0x0070c590`)

Zero-copy format. Validates 8-byte magic `"LIP V1.0"` at offset 0. `anim_length` (f32) at +0x08; `entry_count` (u32) at +0x0C; keyframe array at +0x10, each entry 5 bytes (f32 time + u8 shape). No write path.

**Rust Impact**: Field order and sizes confirmed. Byte-exact assertion valid (no optional/reordered fields).

### SSF (2026-02-18)

**Function**: `CSoundSet::GetStrres` (`0x00678820`)

Reads u32 at +0x08 as byte offset to StrRef table. From that offset, reads 28 × u32 slots. Slots are 1-indexed; `0xFFFFFFFF` = absent-sound sentinel. No write path.

**Rust Impact**: 28-slot layout, 1-indexed mapping, sentinel value confirmed. Byte-exact assertion valid.

