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
| `0x10` | `resource_id` | `u32` | The entry's own index. Not the packed word [KEY](key.md#the-resource_id-bitmask) uses. See below. |
| `0x14` | `type_id` | `u16` | See the [resource type codes](../index.md#resource-type-codes). |
| `0x16` | unused | `u16` | |

### Resource Entry (8 bytes each)

| Offset | Field | Type |
|---|---|---|
| `0x00` | `data_offset` | `u32` |
| `0x04` | `data_size` | `u32` |

### What the two ERF populations agree on

Two sets of ERF archives have been read byte by byte, and they are worth naming because one of them is far narrower than "vanilla ERFs" suggests.

- **Shipped archives:** every `.mod` under `lips/`, plus `patch.erf`. Almost all of it is lip-sync data, so an invariant measured only here is really a statement about one content type.
- **Save archives:** every `SAVEGAME.sav` in a save corpus, plus the per-module ERFs nested inside them.

Five invariants hold in both, which is what makes them worth relying on rather than an artefact of the lipsync archives being uniform:

| Invariant | Shipped | Saves |
|---|:-:|:-:|
| Localized string block empty | ● | ● |
| 116-byte reserved zone all-zero | ● | ● |
| Key entry `unused` `u16` at `+0x16` zero | ● | ● |
| Key entry `resource_id` equals the entry's index | ● | ● |
| Blocks tile with zero gaps and no tail | ● | ● |

That fourth row is the whole answer to what `resource_id` means here, and it is worth stating plainly because the name is shared with [KEY](key.md#the-resource_id-bitmask) and the meaning is not. A KEY packs two numbers into that word, since a KEY entry has to say *which* archive as well as which entry. An ERF resolves inside itself, so there is no archive half to carry, and the field is just the entry's position in the two parallel tables -- the same `n` that already selects the row. It is redundant with the array index, and a writer emits it by counting.

> [!NOTE]
> **The localized string block is a scope statement, not a hole**
> The entry layout inside that block is undocumented here, and it stays undocumented because nothing in either population carries one: `localized_string_count` and `localized_string_size` are both zero in every shipped archive and every save archive, at both nesting levels.
>
> The claim is falsifiable and has survived the test that would break it: a save carrying a populated block would overturn it, and none does. So the gap spans both producers rather than one, and a writer emitting a description has nothing to work from.
>
> Also invariant across the save archives: `localized_strings_offset` and `keys_offset` are both `160`. With the block empty they name the same byte, so a reader deriving the key table by adding `localized_string_size` to the string offset gets the right answer for the wrong reason and will break on the first archive that populates one.

> [!IMPORTANT]
> **`build_year` and `build_day` are unread on load and actively written on save**
> The audit below folds both into the engine's unread set, which is true of the loader and misleading about the format. Every save archive carries a real date in them: `build_year` as years since 1900, spanning several actual years across a save corpus, and `build_day` as a genuine day-of-year taking many distinct values.
>
> So "the engine never reads it" and "a writer may leave it zero" are different claims, and only the first is established. `description_strref` is the one field in that group that really is zero everywhere.
>
> This is the general rule in one field: [the engine ignores this is not you may leave it out](../index.md#the-engine-ignores-this-is-not-you-may-leave-it-out) sets out the four cases, and these two are the one where something outside the traced loader consumes the value.

> [!NOTE]
> **The blank block some `.mod` files carry**
> A `.mod` archive may include an extra unused block sitting between the key table and the resource table, left behind by older tooling. Because both tables are located by their own header offsets rather than by following on from each other, a reader that trusts those offsets handles the padded and unpadded variants without noticing the difference. One that assumes the tables are adjacent will read garbage.

> [!WARNING]
> **A `.sav` file does not contain `SAV ` magic**
> The extension and the signature come apart here, and conflating them produces a file the engine refuses. A save archive is an ERF-family container with **`MOD `** in its `file_type` field, as the [save page](../save/index.md) records independently. There is no validation branch for a `SAV ` signature anywhere in the loader, so a file carrying one is not a save the engine reads leniently -- it is a file that fails. Rakata accepts `SAV ` magic in compatibility mode only, for inspecting whatever produced such a file, and never emits it.
>
> The claim is measured rather than reasoned from the loader alone: every `SAVEGAME.sav` in a save corpus and every per-module ERF nested inside them carries `MOD ` with version `V1.0`, without exception at either level.

> [!NOTE]
> **`V1.1` exists but KotOR will not touch it**
> The version field has a second value in the wild, `V1.1`, from later Aurora-family games. The KotOR engine validates for `V1.0` exactly and rejects anything else, so a `V1.1` archive is not a KotOR archive no matter what its extension says. Rakata's strict reader matches the engine and takes `V1.0` only; its compatibility mode accepts `V1.1` as well, which is there for inspecting foreign archives rather than for producing anything the game will load.

## Engine Audits & Decompilation

*Read from `CExoEncapsulatedFile::LoadHeader` at `0x0040e1f0` in `swkotor.exe`, with each subsection naming its own function below. **Provenance: derived, not attested.** The rows below have not been separately re-derived, so they sit on the [reverse-engineering queue](../index.md#provenance).*

#### Capsule Header Initialization (`CExoEncapsulatedFile::LoadHeader`)
*Mapped from `0x0040e1f0`.*

| Action | Engine Behavior |
|---|---|
| **Signature Check** | Explicitly validates the header against exactly matching `ERF `, `MOD `, or `HAK ` signatures, paired with the mandatory `V1.0` version string. |
| **Unchecked Saves** | The engine completely lacks a validation branch for `.sav` files. If a file is loaded as a Save Game (param flag 1), the engine falls through the validation tree and explicitly mandates the file use the `MOD ` magic string natively. An ERF file with `SAV ` magic will physically crash or reject here! |
| **Header Truncation** | The loader pulls the entire 160-byte header into scope (`CExoFile::Read(..., 0xa0)`) and then reads a **set** of offsets rather than a range: `0x00`, `0x04`, `0x08`, `0x0C`, `0x10`, `0x14` and `0x1C`. **`0x18` (`keys_offset`) is skipped even though it sits inside that span** -- traced by reading every dereference of the buffer in this function, where `0x18` never appears as a load, seek or comparison. Nothing from `0x20` onward is touched either. The buffer is retained for the object's lifetime rather than discarded, it is simply never read past `0x1C`. |

> [!TIP]
> **The dead zone is larger than the reserved block, and it is not discarded**
> The obvious dead region is `0x2C` to `0xA0`, 116 bytes of old BioWare build metadata. The engine's actual unread set is bigger: `0x18` is skipped, and so is everything from `0x20` on, which folds `build_year`, `build_day` and `description_strref` into it. Unread is not the same as unwritten -- see the note above on the dates the save writer puts there. Nor is any of it discarded -- the whole 160-byte buffer lives as long as the object does and is simply never read past `0x1C`.
>
> **How `keys_offset` being unread squares with the archive working.** Resource lookups in this class index the resource-list array built from `0x1C` by raw numeric position, never by name, so nothing in it needs the key table. Whether some other class reads the key table by its own computed offset was not traced. The practical consequence for a writer is unchanged: `keys_offset` is correct in every vanilla file and should be written correctly, since something outside this class plainly resolves resrefs.
