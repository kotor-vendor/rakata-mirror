# TGA (Truevision Targa)

TGA is the standard uncompressed image format utilized by the engine, typically reserved for UI elements, icons, or high-fidelity models that demand lossless alpha channels.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.tga` |
| **Magic Signature** | Truevision Standard |
| **Type** | Uncompressed RGB/A Raster |
| **Rust Reference** | [View `rakata_formats::Tga` in Rustdocs](/rakata/api/rakata_formats/tga/) |

### File Layout

The standard Truevision structure: an 18-byte header, then up to four optional or variable-length regions.

| Block | Size | Notes |
|---|---|---|
| **Header** | 18 bytes | Always at `0x00` |
| **Image ID** | `id_len` bytes | Usually absent |
| **Colour map** | per the colour map spec | Absent for true-colour images |
| **Pixel data** | derived from dimensions and depth | |
| **Footer / extensions** | 26 or 521 bytes | Present on 127 vanilla textures. See below. |

#### Header (18 bytes)

| Offset | Field | Type | Does K1 read it? |
|---|---|---|---|
| `0x00` | `id_len` | `u8` | **No** |
| `0x01` | `color_map_type` | `u8` | No |
| `0x02` | `image_type` | `u8` | **No** |
| `0x03` | colour map spec | 5 bytes | No |
| `0x08` | `x_origin` | `u16` | No |
| `0x0A` | `y_origin` | `u16` | No |
| `0x0C` | `width` | `u16` | Yes |
| `0x0E` | `height` | `u16` | Yes |
| `0x10` | `pixel_depth` | `u8` | **Yes, and it is the only thing validated** |
| `0x11` | `image_descriptor` | `u8` | **No** |

That last column is the point of this page. Of eighteen header bytes the engine reads dimensions and depth and disregards the rest, so a KotOR `.tga` is far less constrained than a Truevision one -- and correspondingly, a file that a general-purpose image tool considers well-formed can still be one the engine refuses, since `pixel_depth` outside `8`, `24` or `32` is a hard failure while everything else passes unexamined.

#### Pixel data

| Depth | Layout | Notes |
|---|---|---|
| 32 | `B, G, R, A` | Alpha is the fourth byte, near-opaque in most vanilla textures. |
| 24 | `B, G, R` | |
| 8 | one greyscale sample | Every vanilla 8-bit file carries `image_type = 3`, uncompressed greyscale, so no ordering question arises. |

**Blue first.** This is standard Truevision order and it is the single easiest thing to get wrong here, because the wrong guess parses perfectly and silently swaps red and blue in every texture in the game.

> [!NOTE]
> **How the order was established, since the obvious test gives the wrong answer**
> Comparing channel means across the vanilla corpus points at RGBA -- `b0 > b2` in 2,955 of 4,470 32-bit files. That result is an artifact: lightmaps dominate the corpus and are not natural imagery.
>
> The decisive test pairs a mod `.tga` against a mod `.tpc` of the same texture at the same dimensions, because DXT stores colour as RGB565 whose bit layout is fixed by the S3TC standard -- ground truth from outside this manual. Across 19 such pairs the sign of the DXT red-minus-blue difference agrees with `b2 - b0` in 16. The skin textures settle it outright, since human skin is always R > G > B: `p_joleeh01` reads `(123, 70, 47)` from DXT and `(36, 51, 87)` from the TGA. The largest DXT channel is red; the largest TGA byte is `b2`. Depth 24 was confirmed the same way.

> [!WARNING]
> **Vanilla textures do carry footers, and dropping one loses real bytes**
> Measured across all 5,601 TGA resources in a full install: **127 carry a Truevision footer**, every one ending with the literal `TRUEVISION-XFILE\0`. Twenty carry the 26-byte footer alone; **107 carry a 495-byte extension area as well**, for a 521-byte trailer.
>
> This matters in both directions. A reader that computes the pixel payload's extent from the header and treats whatever follows as absent mis-handles 2.3% of vanilla textures. A writer that reproduces the header and payload and stops loses 495 bytes on 107 of them. The region is not addressed by any offset in the header -- it is found by looking at the end of the file -- so it is easy to write a parser that never notices it exists.

> [!WARNING]
> **Origin is not negotiable, and nothing in the file will tell you**
> `image_descriptor` at `0x11` is the byte that normally carries the origin bit, and the engine ignores it. Its own writer hardcodes the field to `0` and flips the image vertically on the way out, because its in-memory raster is top-left while its on-disk convention is bottom-left. So orientation is a convention the format cannot express here: a top-left file written with the descriptor set correctly will still load upside down.

### Data Model Structure

`rakata-formats` natively emulates the engine's parsing logic. When evaluating a `.tga` file, Rakata ignores non-essential Truevision header flags (such as `image_type` and `id_len`) and strictly validates the payload against the engine's natively supported `pixel_depth` thresholds.

### Engine Audits & Decompilation

The following documents the engine's exact load sequence for TGA textures mapped from `swkotor.exe`.

*(Decompilation logic for this section was audited and verified via native Ghidra pipeline against `swkotor.exe`, explicitly pulling from `ImageReadTGAHeader` at `0x0045e2e0`.)*

| Pipeline Event | Ghidra Provenance & Engine Behavior |
|---|---|
| **Header Stripping** | **Function:** `ImageReadTGAHeader` (`0x0045e2e0`)<br>The native engine parser is exceptionally loose. Standard Truevision fields such as `image_type` (offset `+0x02`), `image_descriptor` (offset `+0x11` governing the origin bit), and the `id_len` field are completely ignored and never validated during a read sequence. |
| **Depth Validation** | **Function:** `ImageReadTGAHeader` (`0x0045e2e0`)<br>The sole structural validation check performed before memory allocation dictates that the `pixel_depth` must strictly equal `8`, `24`, or `32`. Any other depth integer triggers an immediate process failure. |
| **Write Generation** | **Function:** `ImageWriteTGA`<br>The engine's in-memory rasterization is strictly top-left, but its canonical on-disk `.tga` format is entirely bottom-left. When saving screenshot files or extracting buffers to disk, the engine forcefully accommodates this by hardcoding `image_type=2`, `id_len=0`, and `image_descriptor=0`, explicitly triggering an `ImageFlipY` vertical inversion on the memory payload before pushing the image to disk. |


---
