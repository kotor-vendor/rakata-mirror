# rakata-formats

Binary and text format readers/writers for KotOR resources.

## Scope

Modules in this crate are implementation-focused and designed to support deterministic roundtrip behavior. They provide low-level `read_*` and `write_*` functions and in-memory container types.

## Supported Formats

- **Archives**: `BIF`, `KEY`, `RIM`, `ERF`, `MOD`, `SAV`
- **Text/Localization**: `TLK`, `GFF`, `LIP`, `SSF`
- **Textures**: `TPC`, `DDS`, `TGA`, `TXI`
- **Models/Layout**: `MDL`, `LYT`, `VIS`, `BWM`, `WOK`
- **Audio**: `WAV` (PCM/ADPCM wrapper handling)
- **Data Tables**: `2DA`
- **Misc**: `LTR` (letter combo probabilities)
- **Schema**: `GffSchema` trait and `FieldSchema` types for engine-derived GFF validation metadata

## Usage

Each format module exposes standard I/O patterns:

```rust
// Reading from bytes
let tlk = rakata_formats::read_tlk_from_bytes(&bytes)?;

// Reading from a stream
let tlk = rakata_formats::read_tlk(&mut reader)?;

// Writing to bytes
let bytes = rakata_formats::write_tlk_to_vec(&tlk)?;
```
