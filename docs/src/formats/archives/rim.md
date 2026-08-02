# RIM (Resource Image)

RIM files operate as a radically leaner alternative to ERFs. They are used exclusively by the game engine for distributing absolutely essential or lightweight modules without the hefty structural metadata overhead of an ERF file. They provide rapid, self-contained loading for core engine environments.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.rim` |
| **Magic Signatures** | `RIM ` (version `V1.0`) |
| **Type** | Lightweight Archive |
| **Rust Reference** | [View `rakata_formats::Rim` in Rustdocs](/rakata/api/rakata_formats/rim/) |

## File Layout

Three blocks: a fixed 120-byte header, a single key table, and the payload. The key table is found by `keys_offset` out of the header, and each entry carries its own payload offset, so nothing here depends on the blocks sitting next to each other.

| Block | Size | Located by |
|---|---|---|
| **Header** | 120 bytes | Always at `0x00` |
| **Key table** | 32 bytes per entry | `keys_offset` |
| **Resource payload** | remainder of the file | Each entry's own `data_offset` |

The leanness compared to [ERF](erf.md) is structural rather than cosmetic. An ERF splits its bookkeeping across two parallel tables, one saying what each resource *is* and another saying where its bytes are. **A RIM has one table that does both jobs**, which is why its entries are 32 bytes where an ERF's are 24 plus 8. There is also no localized string block and no description, which is the metadata a RIM gives up in exchange.

### Header (120 bytes)

| Offset | Field | Type | Notes |
|---|---|---|---|
| `0x00` | `magic` | fourcc | `RIM `, trailing space included. |
| `0x04` | `version` | fourcc | `V1.0`. |
| `0x08` | reserved | `u32` | Preserved verbatim on round-trip. |
| `0x0C` | `entry_count` | `u32` | |
| `0x10` | `keys_offset` | `u32` | |
| `0x14` | reserved | `u32` | Preserved verbatim on round-trip. |
| `0x18` | reserved | 96 bytes | The dead zone described below. |

### Key Entry (32 bytes each)

| Offset | Field | Type | Notes |
|---|---|---|---|
| `0x00` | `resref` | `char[16]` | Null-padded, not null-terminated. |
| `0x10` | `type_id` | `u32` | Four bytes on disk. See the note below. |
| `0x14` | `resource_id` | `u32` | |
| `0x18` | `data_offset` | `u32` | Absolute, from the start of the file. |
| `0x1C` | `data_size` | `u32` | |

> [!NOTE]
> **`type_id` is four bytes wide holding a two-byte value**
> Resource type codes are 16-bit everywhere else in the engine, including in `KEY` and `ERF`, but a RIM key entry gives the field a full four bytes. Rakata's reader rejects any value that does not fit in a `u16`, and that rejection is our own strictness rather than an observed engine behaviour -- what `swkotor.exe` does with an out-of-range value here has not been traced. Treat the upper two bytes as unexamined rather than as known padding.

## Data Model Structure

RIM files are a lightweight twin to the `ERF` format, and Rakata treats the pair the same way: separate readers per container, one merged surface per module.

- **Reading one archive:** `rakata_formats::rim::RimIndex` parses the header and entry table once and reads entry bytes on demand. `ErfIndex` is the ERF equivalent. They stay separate types because the tables genuinely differ, even though the job is the same.
- **Reading a module:** `rakata_extract::CompositeModule` merges a module's `.rim`, `_s.rim`, `_dlg.erf` and `.mod` parts behind one lookup, so a caller asking for a resource never has to know which container answered.

## Engine Audits & Decompilation

The following information documents the KOTOR engine's exact load sequence and field requirements for genuine `.rim` capsule variants. All behavior was mapped natively from `swkotor.exe` during clean-room reverse engineering.

#### Resource Image Overrides (`CExoKeyTable::AddResourceImageContents`)
*Mapped from `0x0040f990`.*

| Action | Engine Behavior |
|---|---|
| **Signature Check** | Explicitly validates the exact `RIM ` magic and the `V1.0` version string implicitly upon loading. |
| **Header Evaluation** | The engine physically reads the `entry_count` (offset `0x0C`) and the `keys_offset` (offset `0x10`) from the header to explicitly navigate the file structures. |

> [!TIP]
> **The 96-Byte "Dead Zone"**
> Exactly like the `ERF` dead zone, RIM files feature a massive 96 bytes of completely inert padding sitting physically between offsets `0x18` and `0x77` inside the 120-byte header. The engine blindly sweeps right past it during initialization. It is perfectly safe to zero out this region when generating new synthetic fixtures.
