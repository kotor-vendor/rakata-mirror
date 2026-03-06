# Archive Formats

Engine-native evidence for archive format handling (BIF, KEY, ERF, RIM).
All evidence from `swkotor.exe` (K1 GOG build) via Ghidra decompilation.

### BIF (2026-02-16, 2026-02-20)

**Functions**: `CExoResFile::LoadHeader` (`0x0040d910`), `CExoResFile::ReadResource` (`0x0040da20`)

- Validates `BIFF` magic and exact `V1  ` version.
- Reads `variable_count * 16` table entries from `variable_table_offset`.
- `fixed_count` is not part of the runtime read path (files with nonzero values accepted).
- Resource read: `entry_index = (resource_id & 0x3fff) * 0x10`; seeks to the raw `data_offset` u32 at byte `+4` of the 16-byte variable table entry. No alignment or normalization applied.

**Rust Impact**: Enforce `V1  `. `data_offset` is a direct `fseek(SEEK_SET)` argument — rewritten BIFs must reproduce original offsets exactly. Justifies `BifResource::source_data_offset: Option<u32>`.

### KEY (2026-02-16)

**Function**: `CExoKeyTable::AddKeyTableContents` (`0x0040fb80`)

Validates `KEY ` magic and exact `V1  ` version. No `V1.1` acceptance branch present.

**Rust Impact**: Enforce `V1  `; `V1.1` support remains explicit compatibility behavior.

### ERF (2026-02-16, 2026-02-18)

**Functions**: `CExoEncapsulatedFile::LoadHeader` (`0x0040e1f0`), `CExoKeyTable::AddEncapsulatedContents` (`0x0040f3c0`)

- Validates `ERF ` / `MOD ` / `HAK ` signatures and exact `V1.0` version. No `SAV ` magic check.
- Reads full 160-byte header. Only references: magic (+0x00), version (+0x04), entry_count (+0x10), keys_offset (+0x18).
- **116-byte reserved block** (offsets 0x2C–0x9F): loaded into stack and immediately discarded. Definitively dead to engine.
- Fields at +0x08 (language_count), +0x0C (localized_string_size), +0x14, +0x1C, +0x20 (build_year), +0x24 (build_day), +0x28 (description_strref): not accessed by key-table function, but likely read by other engine paths.

**Rust Impact**: Enforce `V1.0` and K1 signatures. Safe to write zeros for reserved block in new files; preserve verbatim for roundtrip.

### RIM (2026-02-16, 2026-02-18)

**Functions**: `CExoKeyTable::AddResourceImageContents` (`0x0040f990`)

- Parsing delegated to `CExoResourceImageFile` via vtable.
- Accesses: entry_count (struct+0x0c), keys_offset area (struct+0x10).
- Header fields at 0x08, 0x14: not referenced by key-table path.
- **96-byte padding** (0x18–0x77): never accessed; engine seeks directly to keys_offset.
- Uses header offset directly; Rust keeps tolerant `keys_offset == 0 -> 120` fallback.

**Rust Impact**: Header 0x08, 0x14, and padding 0x18–0x77 are structurally inert in vanilla K1. Write zeros for new; preserve verbatim for roundtrip.

