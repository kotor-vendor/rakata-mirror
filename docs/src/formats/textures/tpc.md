# TPC (Texture Pack Compressed)

TPC is the proprietary bundled texture format created by BioWare. It contains the raw DXT-compressed texture data, pre-computed mipmaps, and potentially appended TXI configuration data all in one blob.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.tpc` |
| **Magic Signature** | None |
| **Type** | Compressed Texture Pack |
| **Rust Reference** | [View `rakata_formats::Tpc` in Rustdocs](/rakata/api/rakata_formats/tpc/) |

### File Layout

A fixed 128-byte header, the texture payload immediately after it, and optionally some TXI text tacked onto the end. Nothing points anywhere; the payload always starts at `0x80`.

| Block | Size | Located by |
|---|---|---|
| **Header** | 128 bytes | Always at `0x00` |
| **Texture payload** | `data_size`, plus the mip chain | Always at `0x80` |
| **TXI footer** | remainder of the file | Whatever follows the payload |

#### Header (128 bytes)

| Offset | Field | Type | Notes |
|---|---|---|---|
| `0x00` | `data_size` | `u32` | Size of the base level. `0` marks an uncompressed image. |
| `0x04` | `alpha_test` | `f32` | |
| `0x08` | `width` | `u16` | |
| `0x0A` | `height` | `u16` | |
| `0x0C` | `pixel_type` | `u8` | Two values occur on disk: `2` and `4`. See below. |
| `0x0D` | `mipmap_count` | `u8` | Present, but see the mip note. |
| `0x0E` | reserved | 114 bytes | |

There is **no magic signature**. A `.tpc` is identified by its extension and by the header parsing plausibly, which is worth knowing before writing anything that sniffs file types.

> [!WARNING]
> **Mip sizes are computed, not read, and the arithmetic does not clamp**
> The engine does not use the stored dimensions per level. It halves the base width and height for each level with a plain right shift and no clamp to a minimum of 1, so once a dimension reaches zero the level contributes no bytes at all. A deep enough mip chain therefore has trailing levels that occupy nothing. Rakata reproduces this exactly rather than the more usual clamp-at-one behaviour, because a writer that clamps produces a payload the engine will read at the wrong offsets from that level onward.

#### `pixel_type`, on disk and internally

The engine checks this byte bit by bit to produce an internal format code, and the audit below describes that internal value. **An implementer reads the byte, which is one step removed.** Only two values occur:

| On disk | Internal code | Format | Block size |
|---|---|---|---|
| `2` | `3` | DXT1 | 8 bytes |
| `4` | `4` | DXT5 | 16 bytes |

Established two independent ways across several thousand textures: which block size makes `data_size` equal the base level, and which makes the whole mip chain fit the file. No DXT3 value appears, matching the absence of any DXT3 path in the parser -- so a DXT3 payload is not a variant handled badly, it is one not handled.

> [!NOTE]
> **The mip formula is confirmed on the only files that can test it**
> The unclamped chain fits every texture tested, with the remainder past it being the TXI tail this page describes. The claim only *bites* where a chain reaches a zero dimension, and on every file that does, the no-clamp model reproduces the file's length while a clamp-at-one model does not. **Where the two models give measurably different totals, file length refutes the clamping reader.**
>
> The 114-byte reserved region is zero in every file tested, at every byte position.
>
> One caveat on all of the above: no vanilla `.tpc` exists in a PC install, so this is verified against **mod-produced output** rather than shipped data. The arithmetic does not care about provenance, since a wrong formula will not reproduce thousands of file lengths -- but what BioWare's own encoder emitted is not what was measured.

### Data Model Structure

The `rakata-formats` crate provides a formally mapped `Tpc` container that completely shields you from managing pixel type bitmasks.
- **Pixel Enum Decoding:** Instead of raw integer flag codes, calling `known_pixel_format()` instantly resolves the byte code into a robust `TpcHeaderPixelFormat` enumeration (e.g., `Dxt1`, `Dxt5`, `Rgb`, `Greyscale`).
- **Footer Management:** Trailing TXI text is seamlessly maintained, and can be cleanly updated via `.set_txi_text_strict()`.

### Engine Audits & Decompilation

The following documents the engine's exact load sequence for TPC textures mapped from `swkotor.exe`.

*Read from `CAuroraProcessedTexture::ReadProcessedTextureHeader` at `0x0070f590` in `swkotor.exe`. **Provenance: derived, not attested.** The rows below have not been separately re-derived, so they sit on the [reverse-engineering queue](../index.md#provenance).*

| Pipeline Event | Ghidra Provenance & Engine Behavior |
|---|---|
| **Format Byte Mapping** | The single header format byte acts as a strict bitmask. The engine explicitly checks bit0, bit1, and bit2 to generate internal format codes: `1`, `3`, and `4`. |
| **Compression Dispatch** | The runtime fundamentally ignores other variants. It strictly requires Code `3` to process 8-byte geometry chunks (standard S3TC DXT1) or Code `4` to process 16-byte chunks (standard S3TC DXT5). |
| **Mipmap Calculations** | Rather than parsing explicit counts, the engine calculates mipmap storage dimensions by blindly right-shifting the base dimensions for each depth level *without* natively clamping the integer to 1. Because of this, extremely deep architectural mip levels can produce 0 geometry bytes! |
| **OpenGL Hardware Binding** | When aggressively pushing the TPC bytes into OpenGL video memory, the engine natively maps Code `3` directly to OpenGL constant `0x83F0` (DXT1) and Code `4` straight to `0x83F3` (DXT5). Technically, there is zero branching logic to support native DXT3 (`0x83F2`) inside the vanilla engine's parser. |

---
