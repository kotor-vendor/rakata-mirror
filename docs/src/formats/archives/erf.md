# ERF (Encapsulated Resource File)

ERFs are the heavy lifters for standard game modules (`.mod`) and save game architectures (`.sav`). Unlike BIFs, which rely entirely on an external KEY file to resolve their resource identities, ERFs are completely self-contained entities that carry their own internal file tables, localized descriptions, and asset payloads.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.erf`, `.mod`, `.hak`, `.sav` |
| **Magic Signatures** | `ERF `, `MOD `, `HAK ` (version `V1.0`). **Not `SAV `** -- see below. |
| **Type** | Self-Contained Archive |
| **Rust Reference** | [View `rakata_formats::Erf` in Rustdocs](/rakata/api/rakata_formats/erf/) |

## File Layout

An ERF is five blocks, and only the header sits at a fixed address. Everything else is found by reading a pointer back out of the header, so while the blocks are laid out contiguously in every file you'll ever meet, that ordering is a convention rather than a rule the format enforces.

| Block | Size | Located by |
|---|---|---|
| **Header** | 160 bytes | Always at `0x00` |
| **Localized string block** | `localized_string_size` bytes | `localized_strings_offset` |
| **Key table** | 24 bytes per entry | `keys_offset` |
| **Resource table** | 8 bytes per entry | `resources_offset` |
| **Resource payload** | remainder of the file | Each entry's own `data_offset` |

Note that `entry_count` governs both tables at once. The key table and the resource table are parallel arrays: key `n` describes what resource `n` *is*, and resource `n` says where its bytes live.

### Header (160 bytes)

| Offset | Field | Type | Notes |
|---|---|---|---|
| `0x00` | `file_type` | fourcc | `ERF `, `MOD ` or `HAK `. The trailing space is part of the signature. |
| `0x04` | `version` | fourcc | `V1.0` for anything KotOR reads. See below. |
| `0x08` | `localized_string_count` | `u32` | |
| `0x0C` | `localized_string_size` | `u32` | Byte length of the whole string block, not a count of entries. |
| `0x10` | `entry_count` | `u32` | Governs the key table and the resource table together. |
| `0x14` | `localized_strings_offset` | `u32` | |
| `0x18` | `keys_offset` | `u32` | |
| `0x1C` | `resources_offset` | `u32` | |
| `0x20` | `build_year` | `u32` | Years since 1900. |
| `0x24` | `build_day` | `u32` | Day of the year. |
| `0x28` | `description_strref` | `i32` | |
| `0x2C` | reserved | 116 bytes | The dead zone described further down. |

### Key Entry (24 bytes each)

| Offset | Field | Type | Notes |
|---|---|---|---|
| `0x00` | `resref` | `char[16]` | Null-padded, not null-terminated. |
| `0x10` | `resource_id` | `u32` | |
| `0x14` | `type_id` | `u16` | See the [resource type codes](../index.md#resource-type-codes). |
| `0x16` | unused | `u16` | |

### Resource Entry (8 bytes each)

| Offset | Field | Type |
|---|---|---|
| `0x00` | `data_offset` | `u32` |
| `0x04` | `data_size` | `u32` |

> [!NOTE]
> **The blank block some `.mod` files carry**
> A `.mod` archive may include an extra unused block sitting between the key table and the resource table, left behind by older tooling. Because both tables are located by their own header offsets rather than by following on from each other, a reader that trusts those offsets handles the padded and unpadded variants without noticing the difference. One that assumes the tables are adjacent will read garbage.

> [!WARNING]
> **A `.sav` file does not contain `SAV ` magic**
> The extension and the signature come apart here, and conflating them produces a file the engine refuses. A save archive is an ERF-family container with **`MOD `** in its `file_type` field, as the [save page](../save/index.md) records independently. There is no validation branch for a `SAV ` signature anywhere in the loader, so a file carrying one is not a save the engine reads leniently -- it is a file that fails. Rakata accepts `SAV ` magic in compatibility mode only, for inspecting whatever produced such a file, and never emits it.

> [!NOTE]
> **`V1.1` exists but KotOR will not touch it**
> The version field has a second value in the wild, `V1.1`, from later Aurora-family games. The KotOR engine validates for `V1.0` exactly and rejects anything else, so a `V1.1` archive is not a KotOR archive no matter what its extension says. Rakata's strict reader matches the engine and takes `V1.0` only; its compatibility mode accepts `V1.1` as well, which is there for inspecting foreign archives rather than for producing anything the game will load.

## Data Model Structure

ERF files share the same structural responsibility as `RIM` files: both act as self-contained module wrappers. Rakata hides that difference at the *module* level rather than the archive level.

- **Reading one archive:** `rakata_formats::erf::ErfIndex` parses the header and entry tables once and reads entry bytes on demand, so opening a large archive costs table parsing rather than its full size. `RimIndex` is the RIM equivalent. They stay separate types because their tables genuinely differ.
- **Reading a module:** `rakata_extract::CompositeModule` is what makes the container invisible. It merges a module's `.rim`, `_s.rim`, `_dlg.erf` and `.mod` parts behind one lookup, so callers ask for a resource by name and type and never name the archive it came from.

## Engine Audits & Decompilation

The following information documents the KOTOR engine's exact load sequence and field requirements for genuine `.erf` capsule variants. All behavior was mapped natively from `swkotor.exe` during clean-room reverse engineering.

#### Capsule Header Initialization (`CExoEncapsulatedFile::LoadHeader`)
*Mapped from `0x0040e1f0`.*

| Action | Engine Behavior |
|---|---|
| **Signature Check** | Explicitly validates the header against exactly matching `ERF `, `MOD `, or `HAK ` signatures, paired with the mandatory `V1.0` version string. |
| **Unchecked Saves** | The engine completely lacks a validation branch for `.sav` files. If a file is loaded as a Save Game (param flag 1), the engine falls through the validation tree and explicitly mandates the file use the `MOD ` magic string natively. An ERF file with `SAV ` magic will physically crash or reject here! |
| **Header Truncation** | The loader pulls the entire 160-byte header into scope (`CExoFile::Read(..., 0xa0)`) and then reads a **set** of offsets rather than a range: `0x00`, `0x04`, `0x08`, `0x0C`, `0x10`, `0x14` and `0x1C`. **`0x18` (`keys_offset`) is skipped even though it sits inside that span** -- traced by reading every dereference of the buffer in this function, where `0x18` never appears as a load, seek or comparison. Nothing from `0x20` onward is touched either. The buffer is retained for the object's lifetime rather than discarded, it is simply never read past `0x1C`. |

> [!TIP]
> **The dead zone is larger than the reserved block, and it is not discarded**
> The obvious dead region is `0x2C` to `0xA0`, 116 bytes of old BioWare build metadata. The engine's actual unread set is bigger: `0x18` is skipped, and so is everything from `0x20` on, which folds `build_year`, `build_day` and `description_strref` into it. Nor is any of it discarded -- the whole 160-byte buffer lives as long as the object does and is simply never read past `0x1C`.
>
> **How `keys_offset` being unread squares with the archive working.** Resource lookups in this class index the resource-list array built from `0x1C` by raw numeric position, never by name, so nothing in it needs the key table. Whether some other class reads the key table by its own computed offset was not traced. The practical consequence for a writer is unchanged: `keys_offset` is correct in every vanilla file and should be written correctly, since something outside this class plainly resolves resrefs.
