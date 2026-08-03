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
| **Header Truncation** | The loader explicitly pulls the entire 160-byte header into scope (`CExoFile::Read(..., 0xa0)`), but only evaluates offsets `0x00` through `0x1C`. Offset `0x18` (Key List) and anything beyond `0x1C` is entirely ignored during initialization. |

> [!TIP]
> **The 116-Byte "Dead Zone"**
> The giant block of bytes stretching from physical offsets `0x2C` down to `0xA0` inside the 160-byte header is formally loaded into the engine's active memory stack... and then completely discarded immediately. It is totally inert data containing old Bioware build metadata.
