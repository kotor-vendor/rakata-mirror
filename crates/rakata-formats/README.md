# rakata-formats

Binary readers and writers for K1 file formats.

## Scope

Low-level format I/O. Each module exposes `read_*` and `write_*` functions plus an in-memory container type, with deterministic byte-for-byte roundtrip behavior wherever the engine consumes bytes literally.

## Supported Formats

- **Archives**: `BIF`, `KEY`, `RIM`, `ERF`, `MOD`, `SAV`
- **Text/Localization**: `TLK`, `GFF`, `LIP`, `SSF`
- **Textures**: `TPC`, `DDS`, `TGA`, `TXI`
- **Models/Layout**: `MDL`, `LYT`, `VIS`, `BWM`, `WOK`
- **Audio**: `WAV` (PCM/ADPCM wrapper handling)
- **Data Tables**: `2DA`
- **Misc**: `LTR` (letter combination probabilities)
- **Schema**: the `HasSchema` trait and `Field`, which record what the engine does with each label

## Usage

Each format module exposes the same I/O shape:

```rust
// Reading from bytes
let tlk = rakata_formats::read_tlk_from_bytes(&bytes)?;

// Reading from a stream
let tlk = rakata_formats::read_tlk(&mut reader)?;

// Writing to bytes
let bytes = rakata_formats::write_tlk_to_vec(&tlk)?;
```
