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

**Population for everything on this page:** every `.tpc` in the four ERF archives under `TexturePacks/` in a retail PC install. Three of them, `swpc_tex_tpa`, `tpb` and `tpc`, hold the same resrefs at three resolutions; the fourth, `swpc_tex_gui`, holds the interface textures. **None of the four is indexed by `chitin.key`**, which is worth knowing before writing anything that enumerates game resources by walking the KEY file: do that and you will conclude, wrongly, that the game ships no textures in this format.

A fixed 128-byte header, the texture payload immediately after it, and optionally some TXI text tacked onto the end. Nothing points anywhere; the payload always starts at `0x80`.

| Block | Size | Located by |
|---|---|---|
| **Header** | 128 bytes | Always at `0x00` |
| **Texture payload** | `data_size`, plus the mip chain | Always at `0x80` |
| **TXI footer** | remainder of the file | Whatever follows the payload |

#### Header (128 bytes)

| Offset | Field | Type | Notes |
|---|---|---|---|
| `0x00` | `data_size` | `u32` | **Not one quantity.** `0` means uncompressed; otherwise see below. |
| `0x04` | `alpha_test` | `f32` | |
| `0x08` | `width` | `u16` | |
| `0x0A` | `height` | `u16` | |
| `0x0C` | `pixel_type` | `u8` | Three values occur on disk: `1`, `2` and `4`. See below. |
| `0x0D` | `mipmap_count` | `u8` | Present, but see the mip note. |
| `0x0E` | reserved | 114 bytes | |

There is **no magic signature**. A `.tpc` is identified by its extension and by the header parsing plausibly, which is worth knowing before writing anything that sniffs file types.

> [!WARNING]
> **Mip sizes are computed, not read, and the arithmetic does not clamp**
> The engine does not use the stored dimensions per level. It halves the base width and height for each level with a plain right shift and no clamp to a minimum of 1, so once a dimension reaches zero the level contributes no bytes at all. A deep enough mip chain therefore has trailing levels that occupy nothing. Rakata reproduces this exactly rather than the more usual clamp-at-one behaviour, because a writer that clamps produces a payload the engine will read at the wrong offsets from that level onward.

#### `pixel_type`, on disk and internally

The engine checks this byte bit by bit to produce an internal format code, and the audit below describes that internal value. **An implementer reads the byte, which is one step removed.** Three values occur:

| On disk | Format | Payload size per level |
|---|---|---|
| `2` | DXT1 | 8 bytes per 4x4 block |
| `4` | DXT5 | 16 bytes per 4x4 block |
| `1` | uncompressed, one byte per pixel | `width x height` |

`2` and `4` are the bulk of the corpus and split it roughly evenly. **`1` is rare**, a dozen textures, and it is the value a reader written against the two-value description meets and cannot handle. Its payload reproduces the file length at one byte per pixel, and the audit below already records the engine deriving an internal code `1` from this bit that the DXT dispatch then does not consume.

No DXT3 value appears, matching the absence of any DXT3 path in the parser, so a DXT3 payload is not a variant handled badly. It is one not handled.

> [!WARNING]
> **Uncompressed is not an edge case here**
> `data_size` is `0` in roughly **one texture in seven**, and those are not one pixel type: the zero appears against `1`, `2` and `4` alike. A reader that treats an uncompressed TPC as a curiosity, or that infers the encoding from `pixel_type` alone without checking `data_size` first, mis-sizes a substantial slice of the shipped textures.

> [!WARNING]
> **`data_size` carries at least three meanings, and the page used to claim one**
> Where it is non-zero it usually is the base level's byte count, and for most textures reading it that way is correct. Two groups depart from it, and one of them departs by a factor of six.
>
> **Cubemaps store six faces and `data_size` sizes one.** Every texture in this group is named `CM_*` and has a height six times its width: six square faces stacked vertically in one image. The base level computed from `width x height` is exactly six times the stored value. **A reader trusting `data_size` to bound the base level reads one face and calls it the texture; a reader trusting the dimensions reads six times what the field says.**
>
> **A second group stores more than the base level**, close to the whole mip chain rather than the first level of it. `C_HoloDodonna` at 512x512 DXT1 has a 131,072-byte base and a `data_size` of 174,816. What rule produces those figures is **unexplained**: the group is identifiable by the field exceeding the computed base, and beyond that this page does not know.
>
> The way out is that **nothing needs this field**. The mip arithmetic below derives every level from `width`, `height` and `pixel_type`, and it reproduces the payload without consulting `data_size` at all. Treat the field as something to preserve on round trip rather than something to read.

> [!NOTE]
> **The mip formula is confirmed against shipped textures, by tiling**
> Summing the chain with the unclamped shift and consulting nothing else, **the computed payload overruns none of the textures in the `TexturePacks/` archives**. It lands exactly on the end of the file in a little under half of them, and in the rest the remainder past it is the TXI tail this page describes, opening on `mipmap`, `envmaptexture`, `clamp` or another directive. There is no file the arithmetic overshoots.
>
> That is the same tiling check that settles [GFF](../gff/index.md) and [LIP](../audio/lip.md), and it is the strongest form of confirmation available without reading the loader: a wrong formula does not reproduce thousands of file lengths by accident, and one that overran even slightly would show up as a negative remainder somewhere.
>
> The claim only *bites* where a chain reaches a zero dimension, and on every file that does, the no-clamp model reproduces the file's length while a clamp-at-one model does not. **Where the two models give measurably different totals, file length refutes the clamping reader.**
>
> The 114-byte reserved region is zero in every file tested, at every byte position.

### Engine Audits & Decompilation

The following documents the engine's exact load sequence for TPC textures mapped from `swkotor.exe`.

*Read from `CAuroraProcessedTexture::ReadProcessedTextureHeader` at `0x0070f590` in `swkotor.exe`. **Provenance: derived, not attested** for the rows below, which have not been separately re-derived and sit on the [reverse-engineering queue](../index.md#provenance). The file layout above is no longer in that class: it is **measured**, against the archives under `TexturePacks/`.*

> [!IMPORTANT]
> **This page has left the risk class, and [DDS](dds.md) is now alone in it**
> The [provenance ladder](../index.md#provenance) singles out claims resting on decompilation that no file has ever been checked against, because both audit tables that were eventually checked lost rows. This page used to be in that group and is not any more: its header map and its mip arithmetic now reproduce thousands of shipped textures.
>
> DDS is the last page in the manual with no file behind it at all, so the caution that used to be shared now belongs there alone.

| Pipeline Event | Ghidra Provenance & Engine Behavior |
|---|---|
| **Format Byte Mapping** | The single header format byte acts as a strict bitmask. The engine explicitly checks bit0, bit1, and bit2 to generate internal format codes: `1`, `3`, and `4`. |
| **Compression Dispatch** | The runtime fundamentally ignores other variants. It strictly requires Code `3` to process 8-byte geometry chunks (standard S3TC DXT1) or Code `4` to process 16-byte chunks (standard S3TC DXT5). |
| **Mipmap Calculations** | Rather than parsing explicit counts, the engine calculates mipmap storage dimensions by blindly right-shifting the base dimensions for each depth level *without* natively clamping the integer to 1. Because of this, extremely deep architectural mip levels can produce 0 geometry bytes! |
| **OpenGL Hardware Binding** | When aggressively pushing the TPC bytes into OpenGL video memory, the engine natively maps Code `3` directly to OpenGL constant `0x83F0` (DXT1) and Code `4` straight to `0x83F3` (DXT5). Technically, there is zero branching logic to support native DXT3 (`0x83F2`) inside the vanilla engine's parser. |

---
