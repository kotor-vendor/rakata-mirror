# KEY (Global Index)

Think of the KEY file as the absolute master table of contents governing the entire game directory. Because uncompressed `BIF` archives are completely blind payloads that contain no internal filenames, the KEY file acts as the singular, authoritative index that tells the engine exactly which BIF holds which file, and precisely where to seek inside that BIF to find it.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.key` |
| **Magic Signatures** | `KEY ` (version `V1  `) |
| **Type** | Archive Global Index |
| **Rust Reference** | [View `rakata_formats::Key` in Rustdocs](/rakata/api/rakata_formats/key/) |

## File Layout

Four blocks, and only three of them are found the usual way. The header sits at `0x00`, the BIF file table and the key table are each located by their own header offset, and the BIF filenames are not a located block at all -- every file entry carries its own offset and length pointing into the filename region, so the strings are addressed individually rather than as a table.

| Block | Size | Located by |
|---|---|---|
| **Header** | 64 bytes | Always at `0x00` |
| **BIF file table** | 12 bytes per BIF | `file_table_offset` |
| **BIF filenames** | variable | Each file entry's own `filename_offset` and `filename_size` |
| **Key table** | 22 bytes per key | `key_table_offset` |

### Header (64 bytes)

| Offset | Field | Type | Notes |
|---|---|---|---|
| `0x00` | `magic` | fourcc | `KEY `, trailing space included. |
| `0x04` | `version` | fourcc | `V1  ` -- two trailing spaces. See the version note below. |
| `0x08` | `bif_count` | `u32` | |
| `0x0C` | `key_count` | `u32` | |
| `0x10` | `file_table_offset` | `u32` | |
| `0x14` | `key_table_offset` | `u32` | |
| `0x18` | `build_year` | `u32` | Years since 1900. |
| `0x1C` | `build_day` | `u32` | Day of the year. |
| `0x20` | reserved | 32 bytes | Preserved verbatim on round-trip. |

### BIF File Entry (12 bytes each)

| Offset | Field | Type | Notes |
|---|---|---|---|
| `0x00` | `file_size` | `u32` | Size of the BIF this entry names. |
| `0x04` | `filename_offset` | `u32` | Absolute, from the start of the KEY. |
| `0x08` | `filename_size` | `u16` | |
| `0x0A` | `drives` | `u16` | A bitfield naming which install medium holds the BIF. Nothing in the audits below traces what `swkotor.exe` does with it, so treat it as unexamined rather than inert. |

### Key Entry (22 bytes each)

| Offset | Field | Type |
|---|---|---|
| `0x00` | `resref` | `char[16]`, null-padded |
| `0x10` | `type_id` | `u16` (see the [resource type codes](../index.md#resource-type-codes)) |
| `0x12` | `resource_id` | `u32` |

### The `resource_id` bitmask

This is the whole point of the format, and it is what the engine's payload mapping below is tearing apart. A `resource_id` is not an index into anything on its own -- it is two numbers packed into one word:

| Bits | Meaning |
|---|---|
| `31..20` | Index into the BIF file table |
| `19..0` | Index of the resource *within* that BIF |

So resolving a resource is: find the key entry by resref and type, split its `resource_id`, use the high twelve bits to pick a BIF from the file table, and the low twenty bits to pick an entry inside it.

> [!WARNING]
> **The engine masks fewer bits than the format allocates, and the reconciliation is open.**
> The twenty-bit split above is what the field allocates and what Rakata implements. The [BIF audit](bif.md#archive-initialization-cexoresfileloadheader) records the engine deriving its entry index with `(resource_id & 0x3fff)`, which is **fourteen** bits, capping it at 16,384 entries per BIF rather than the roughly one million twenty bits would allow. Both can be true at once -- a format may reserve more room than the loader uses -- but it has not been confirmed which reading governs, and the two disagree for any resource index above 16,383.
>
> Nothing shipped comes near it. Counted across a full install, the largest vanilla archive is `models.bif` at 6,444 entries, so no vanilla lookup can reach the divergence. A hand-built BIF carrying more than 16,384 resources would, and Rakata and the engine would then resolve the same `resource_id` to different entries. Do not treat the higher ceiling as usable until this is settled.

> [!NOTE]
> **The version field has two trailing spaces**
> It is `V1  `, not `V1.0`. A `V1.1` constant exists in our reader and is accepted only in compatibility mode; the canonical K1 mode takes `V1  ` alone, matching the engine. As the audit below records, there is no `V1.1` branch anywhere in vanilla K1 and it is not established that such a file exists at all.

## Data Model Structure

The `rakata-formats` crate evaluates the `.key` file as the holy grail mapping for global engine initialization.
- **Indices Hierarchy:** Internally, the format houses an array of `bif_entries` bounding archive paths and sizes, alongside a massive array of `KeyResourceEntry` structures fusing a standard `ResRef` string and a format `TypeCode` to a bit-packed numeric `ResourceId`.
- **Conflict Resolution:** Because the game engine relies on a strict override hierarchy, multiple KEYs might accidentally declare the same resource! When constructing the active dictionary out of a KEY file (`KeyFile::build_key_resource_index`), Rakata explicitly utilizes `or_insert()` to strictly ensure only the *first* defined entry for a conflict is honored, perfectly mimicking the engine's aggressive linear-scan precedence rules.

## Engine Audits & Decompilation

The following information documents the KOTOR engine's exact load sequence and field constraints for genuine `.key` files. All behavior was mapped natively from `swkotor.exe` during clean-room reverse engineering.

#### Key Table Registration (`CExoKeyTable::AddKeyTableContents`)
*Mapped from `0x0040fb80`.*

| Action | Engine Behavior |
|---|---|
| **Signature Check** | Validates exactly for the `KEY ` magic and the explicit `V1  ` version signature. |
| **Version Branching** | There is absolutely zero logic handling any speculative `V1.1` version branch in vanilla K1. It is currently unknown if a `V1.1` KEY format actually exists in the wild, but the engine certainly wouldn't load it. |
| **Payload Mapping** | Extrapolates the file location natively by tearing apart the `ResourceId` bitmask to locate both the target `BIF` file index and the internal struct array offset. |

> [!NOTE]
> The engine handles `KEY` table loading extremely early in the application lifecycle during `CExoBase::InitObject`. If a global `KEY` fails to mount due to malformed headers, the engine immediately aborts execution.
