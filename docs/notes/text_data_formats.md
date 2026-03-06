# Text & Data Formats

Engine-native evidence for text/data format handling (2DA, TLK, VIS, LYT, LTR).
All evidence from `swkotor.exe` (K1 GOG build) via Ghidra decompilation.

### 2DA (2026-02-20)

**Functions**: `CRes2DA::OnResourceServiced` (`0x0041d790`), `C2DA::Load2DArray` (`0x004143b0`), `C2DA::GetColumnIndex` (`0x00413100`), `C2DA::GetINTEntry` (`0x00413660`), `C2DA::SkipNewLines` (`0x00413940`), `C2DA::GetNextToken` (`0x004137e0`)

**Magic/Version gate**: `"2DA "` (LE `0x20414432`); `"V2.b"` → binary, `"V2.0"` → text; other → error.

**Binary path** (`V2.b`):
- 8-byte header skip (`data_ptr = raw_data_ptr + 8`); first parsed byte is `\n` at offset 8.
- Column headers: tab-separated, NUL-terminated block.
- Row count: u32 LE after headers.
- Row labels: tab-terminated (no block-level NUL).
- Cell offsets: `u16 × (rows × cols)`, row-major.
- 2-byte `cell_data_size` u16: engine skips with `+2`, does not read or validate.
- String blob: NUL-terminated strings. `GetINTEntry`: `sscanf(blob + offset, "%i", out)`.

**Text path** (`V2.0`):
- Skips `\r\n\r\n` + whitespace; checks for `"DEFAULT:"` / `"DEFAULT"` to extract default.
- Column headers lowercased via `_strlwr`.
- `"****"` → empty string (DEFAULT value).
- `GetNextToken` stops at `\0`, `' '`, `\t`, `\n`, `\r`; quoted strings delimited by `"`.

No write path in swkotor.exe.

**Rust Impact**: Magic/version gate correct. 8-byte skip confirmed. Row-major cell indexing matches. `cell_data_size` has no semantic impact. Byte-exact assertion valid against synthetic fixture.

### TLK (2026-02-20)

**Functions**: `CTlkFile::ReadHeader` (`0x0041d890`), `CTlkTable::AddFile` (`0x0041d920`), `CTlkTable::FetchInternal` (`0x0041e1a0`)

- 20-byte header: magic (char[4]), version (u32), language_id (u32), entry_count (u32), entries_offset (u32).
- Validates only magic `"TLK "` (LE `0x204b4c54`). **Version is not validated** — any version accepted.
- Version selects entry size: V3.0 → 40 bytes (`0x28`), other → 36 bytes (`0x24`).
- Entry seek: `entry_size * strref + 0x14` (header_size = 20).
- Flag dispatch: bit 0 → text_present, bit 1 → sound_present, bit 2 → sound_length_present.
- Feminine variant: `AddFile` loads `<basename>F.tlk` as secondary file (separate on-disk file).
- No write path.

**Rust Impact**: 20-byte header (`FILE_HEADER_SIZE = 20`) confirmed. Flag bits match exactly. Our strict `InvalidVersion` error on non-V3.0 is more conservative than engine (which tolerates older), but canonical K1 TLKs are always V3.0. `volume_var`/`pitch_var` roundtrip correctly.

### VIS (2026-02-20)

**Functions**: `Scene::LoadVisibility` (`0x004568d0`), `Scene::SetVisibility` (`0x00454940`), `Scene::SaveVisibility` (`0x00452b70`)

- Loads via `AurResGet(name, ".vis", NULL, true)` + `AurResGetNextLine()` loop.
- Each line: `_sscanf(line, "%s%d", room_buf[64], &child_count)`.
- Version header skip: if `%d` parse fails (e.g. `"room V3.28"`), `child_count` stays 0, child loop skipped.
- Unknown observer/child rooms: `FindRoom` returns NULL → silently skipped.
- `SetVisibility(a, b, 1)`: **bidirectional** — adds `b` to `a`'s list AND `a` to `b`'s list, with dedup.
- Save: `fopen(path, "w")` (text mode → CRLF on Windows); `"%s %d\n"` header + `"  %s\n"` children (two-space indent). Room order = scene insertion order.
- No magic/version header in output. Room name buffer is 64 bytes.

**Rust Impact**: No version validation needed. LF output valid (CRLF on Windows, both accepted on read). Two-space indent confirmed. Byte-exact assertion valid against writer-generated fixture.

### LYT (2026-02-20)

**Function**: `CLYT::LoadLayout` (`0x005de900`)

LYT is **read-only** in swkotor.exe — no write path. Authored by the Aurora Toolset.

- Scans lines via `_sscanf("%[^\r\n]", ...)` + `+2` pointer advance (**expects CRLF**).
- Loops until `beginlayout` found via memcmp.
- Section order: `roomcount` → `trackcount` → `obstaclecount` → `doorhookcount` → `donelayout`.
- Room entry: `"%s%f%f%f"` (model + 3 position floats).
- Doorhook entry: `"%s%s%d%f%f%f%f%f%f%f"` (room, door, reserved_int, 3 pos, 4 orient as w,x,y,z).
- `donelayout` checked after each section; NOT verified after doorhook section.
- Lines before `beginlayout` (e.g. `#MAXLAYOUT ASCII`, `filedependancy`) skipped.
- All floats parsed with `%f` — `"0"`, `"0.0"`, `"100.0"` all valid.

**Rust Impact**: `LYT_LINE_SEP = "\r\n"` correct (engine's `+2` advance assumes CRLF). `fmt_f32` helper matches toolset conventions but not required. All four sections emitted even at count 0. Doorhook reserved int always `0`.

### LTR (2026-02-20)

**Functions**: `CResLTR::OnResourceServiced` (`0x00712410`), `CResLTR::OnResourceFreed` (`0x00712200`)

- Validates `"LTR "` + `"V1.0"`. 9-byte header.
- `letter_count` at byte 8. Payload starts at byte 9.
- Block layout: for each context level, 3 consecutive arrays of `letter_count` f32s (start, middle, end). Sequentially: singles → doubles[0..N-1] → triples[0..N-1][0..N-1].
- No padding or reserved fields between sections.
- Success gate: consumed offset must not exceed payload size.
- No write path.

**Rust Impact**: `FILE_HEADER_SIZE = 9` confirmed. Block read order matches engine loops exactly. Byte-exact assertion valid.

