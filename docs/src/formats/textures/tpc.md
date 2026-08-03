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
| `0x0C` | `pixel_type` | `u8` | Read as a bitmask, not an enum. See below. |
| `0x0D` | `mipmap_count` | `u8` | Present, but see the mip note. |
| `0x0E` | reserved | 114 bytes | |

There is **no magic signature**. A `.tpc` is identified by its extension and by the header parsing plausibly, which is worth knowing before writing anything that sniffs file types.

> [!WARNING]
> **Mip sizes are computed, not read, and the arithmetic does not clamp**
> The engine does not use the stored dimensions per level. It halves the base width and height for each level with a plain right shift and no clamp to a minimum of 1, so once a dimension reaches zero the level contributes no bytes at all. A deep enough mip chain therefore has trailing levels that occupy nothing. Rakata reproduces this exactly rather than the more usual clamp-at-one behaviour, because a writer that clamps produces a payload the engine will read at the wrong offsets from that level onward.

> [!NOTE]
> **Only two compressed formats actually exist here**
> `pixel_type` is checked bit by bit to produce an internal code, and only codes `3` and `4` are processed, mapping to DXT1 with 8-byte blocks and DXT5 with 16-byte blocks. There is no DXT3 path anywhere in the vanilla parser, so a DXT3 payload is not a variant the engine handles badly -- it is one it does not handle.

### Data Model Structure

The `rakata-formats` crate provides a formally mapped `Tpc` container that completely shields you from managing pixel type bitmasks.
- **Pixel Enum Decoding:** Instead of raw integer flag codes, calling `known_pixel_format()` instantly resolves the byte code into a robust `TpcHeaderPixelFormat` enumeration (e.g., `Dxt1`, `Dxt5`, `Rgb`, `Greyscale`).
- **Footer Management:** Trailing TXI text is seamlessly maintained, and can be cleanly updated via `.set_txi_text_strict()`.

### Engine Audits & Decompilation

The following documents the engine's exact load sequence for TPC textures mapped from `swkotor.exe`.

*(Decompilation logic for this section was audited and verified via native Ghidra pipeline against `swkotor.exe`, explicitly pulling from `CAuroraProcessedTexture::ReadProcessedTextureHeader` at `0x0070f590`.)*

| Pipeline Event | Ghidra Provenance & Engine Behavior |
|---|---|
| **Format Byte Mapping** | The single header format byte acts as a strict bitmask. The engine explicitly checks bit0, bit1, and bit2 to generate internal format codes: `1`, `3`, and `4`. |
| **Compression Dispatch** | The runtime fundamentally ignores other variants. It strictly requires Code `3` to process 8-byte geometry chunks (standard S3TC DXT1) or Code `4` to process 16-byte chunks (standard S3TC DXT5). |
| **Mipmap Calculations** | Rather than parsing explicit counts, the engine calculates mipmap storage dimensions by blindly right-shifting the base dimensions for each depth level *without* natively clamping the integer to 1. Because of this, extremely deep architectural mip levels can produce 0 geometry bytes! |
| **OpenGL Hardware Binding** | When aggressively pushing the TPC bytes into OpenGL video memory, the engine natively maps Code `3` directly to OpenGL constant `0x83F0` (DXT1) and Code `4` straight to `0x83F3` (DXT5). Technically, there is zero branching logic to support native DXT3 (`0x83F2`) inside the vanilla engine's parser. |

---
