# TLK (Talk Table)

The Talk Table is a massive localized string repository. Every item description, line of dialogue, and UI text in KOTOR references an index (a `StrRef`) pointing into this master dictionary file.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.tlk` |
| **Magic Signature** | `TLK ` / `V3.0` |
| **Type** | Localized String Bundle |
| **Rust Reference** | [View `rakata_formats::Tlk` in Rustdocs](/rakata/api/rakata_formats/tlk/) |

### File Layout

Three blocks, and the middle one is the only table in the file. The entry table starts immediately after the header at a fixed `0x14`; the text blob is wherever `entries_offset` says, and every entry's `text_offset` is measured from there rather than from the start of the file.

| Block | Size | Located by |
|---|---|---|
| **Header** | 20 bytes | Always at `0x00` |
| **Entry table** | 40 bytes per entry | Always at `0x14`, immediately after the header |
| **Text blob** | remainder of the file | `entries_offset`, with each entry's `text_offset` relative to it |

#### Header (20 bytes)

| Offset | Field | Type | Notes |
|---|---|---|---|
| `0x00` | `magic` | fourcc | `TLK `, trailing space included. |
| `0x04` | `version` | fourcc | `V3.0`. Not validated by the engine, but it does pick the entry size. See below. |
| `0x08` | `language_id` | `u32` | Selects the text encoding. |
| `0x0C` | `entry_count` | `u32` | |
| `0x10` | `entries_offset` | `u32` | Start of the text blob, not of the entry table. |

#### Entry Record (40 bytes each)

| Offset | Field | Type | Notes |
|---|---|---|---|
| `0x00` | `flags` | `u32` | Says which of the optional parts this entry actually has. |
| `0x04` | `sound_resref` | `char[16]` | Voice-over resource, when the entry has one. |
| `0x14` | volume variance | `u32` | Reserved. |
| `0x18` | pitch variance | `u32` | Reserved. |
| `0x1C` | `text_offset` | `u32` | **Relative to `entries_offset`**, not absolute. |
| `0x20` | `text_length` | `u32` | |
| `0x24` | `sound_length` | `f32` | |

> [!WARNING]
> **The version field is unvalidated but load-bearing**
> As the audit below records, the engine accepts any version tag without complaint -- and then uses it to pick the entry stride, taking 40 bytes for `V3.0` and 36 for anything else. So a file with a mistyped version does not fail; it parses at the wrong stride and every entry after the first is garbage. Rakata implements the `V3.0` form documented above; the 36-byte shape has not been mapped, so which field the shorter record drops is unknown.

> [!NOTE]
> **Text encoding follows `language_id`**
> There is no encoding declaration anywhere in the file. The language identifier in the header is what selects it, and Rakata enforces the mapping strictly rather than guessing, so a mislabelled table fails loudly rather than producing mojibake.

### Data Model Structure

The entire Talk Table format maps to the `rakata_formats::Tlk` struct. Each entry fuses the separated audio and text flags into a single `TlkEntry`. The struct safely handles missing text flags natively, preventing out-of-bounds string lookups if an entry contains audio parameters but no valid string text offset.

### Engine Audits & Decompilation

The following documents the engine's exact load sequence for Talk Tables mapped from `swkotor.exe`.

*(Decompilation logic for this section was audited and verified via native Ghidra pipeline against `swkotor.exe`, explicitly pulling from `CTlkFile::ReadHeader` at `0x0041d890` and `CTlkFile::AddFile`.)*

| Pipeline Event | Ghidra Provenance & Engine Behavior |
|---|---|
| **Magic Check** | **Function:** `CTlkFile::ReadHeader` (`0x0041d890`)<br>The parser requires a `"TLK "` signature. However, strict version validation is entirely absent. The engine accepts essentially any version tag without raising a failure. |
| **Size Dispatching** | **Function:** `CTlkFile::ReadHeader` (`0x0041d890`)<br>While the version isn't used for rejection, it dynamically determines memory block sizing. A `"V3.0"` tag dictates 40 bytes (`0x28`) per entry, whereas any other version tag automatically falls back to 36 bytes (`0x24`). |
| **Feminine Dialects** | **Function:** `CTlkFile::AddFile`<br>When mounting the primary archive, the engine systematically queries the directory for a secondary `<basename>F.tlk` (e.g., `dialogF.tlk`) specifically to supply overriding feminine vocabulary strings for character-gendered text queries. |

---
