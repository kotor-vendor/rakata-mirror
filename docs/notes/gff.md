# GFF Binary Format

Engine-native evidence for GFF binary read/write behavior.
All evidence from `swkotor.exe` (K1 GOG build) via Ghidra decompilation.

### GFF Write Path (2026-02-18)

**Functions**: `CResGFF::WriteGFFFile` (`0x00413030`), `CResGFF::WriteGFFData` (`0x004113d0`)

Allocates output in-memory and serializes exactly 7 contiguous sections in order:
1. 56-byte header (`0x38` bytes)
2. Struct table (`12B × struct_count`)
3. Field table (`12B × field_count`)
4. Label table (`16B × label_count`)
5. Raw field-data blob
6. Field-indices blob
7. List-indices blob

No inter-section padding or reserved bytes inserted. Each section's byte-offset stored in header. This is the canonical write path (saves, area templates).

**Rust Impact**: Confirms 7-section layout and header offset fields. Byte-exact assertion valid.

