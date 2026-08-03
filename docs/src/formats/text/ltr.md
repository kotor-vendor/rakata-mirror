# LTR (Letter Frequency)

LTR files contain matrices defining the probabilistic sequence groupings of letters used by the engine's random name generator.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.ltr` |
| **Magic Signature** | `LTR ` / `V1.0` |
| **Type** | Naming State Matrix |
| **Rust Reference** | [View `rakata_formats::Ltr` in Rustdocs](/rakata/api/rakata_formats/ltr/) |

### File Layout

A 9-byte header followed by three probability blocks, one per Markov order. Nothing points anywhere -- every block's size falls out of `letter_count`, so the whole file is positional.

| Offset | Field | Type | Notes |
|---|---|---|---|
| `0x00` | `magic` | fourcc | `LTR `, trailing space included. |
| `0x04` | `version` | fourcc | `V1.0`, strictly validated. |
| `0x08` | `letter_count` | `u8` | `28` in every KotOR file. Sizes everything below. |

Writing `L` for `letter_count`, the three blocks follow immediately at `0x09`:

| Block | Shape | Size at `L = 28` |
|---|---|---|
| **Singles** | `3 x L` floats | 336 bytes |
| **Doubles** | `L x (3 x L)` floats | 9,408 bytes |
| **Triples** | `L x L x (3 x L)` floats | 263,424 bytes |

The recurring `3` is the position within a name: start, middle and end each get their own distribution, which is how the generator knows that some letters are plausible openers and others only ever appear inside a word. The three blocks are the first, second and third Markov orders -- the singles say what letter comes next given nothing, the doubles given one preceding letter, the triples given two.

#### The alphabet

Every index in every block refers to a position in this sequence, and nothing in the file states it -- a table indexed by letter with the letters left implicit:

| Index | Letter | Index | Letter |
|---|---|---|---|
| `0`–`25` | `a` through `z`, in order | `26` | `'` (apostrophe) |
| | | `27` | `-` (hyphen) |

The two non-alphabetic entries are what let the generator produce names like `Bel'aya` or `Jar-Kai` rather than treating them as impossible. A reader that assumes 26 letters reads the tables correctly for a-z and silently misplaces everything after.

> [!NOTE]
> **Every KotOR `.ltr` is exactly 273,177 bytes**
> Nothing in the format is variable-length once `letter_count` is fixed, so at the 28 letters KotOR uses, the total is `9 + 336 + 9,408 + 263,424`. The engine closes its read by asserting that the final parse offset equals the buffer length, as the audit below records, which means a file even one byte off that figure is rejected outright rather than partially accepted. A generator producing these has no slack whatsoever.

### Data Model Structure

The `rakata-formats` crate maps character frequency architectures directly into the strongly-typed `Ltr` container, safely abstracting away the fallible raw string-parsing logic for downstream implementations.

### Engine Audits & Decompilation

The following documents the engine's exact load sequence for Letter Frequency structures mapped from `swkotor.exe`.

*(Decompilation logic for this section was audited and verified via native Ghidra pipeline against `swkotor.exe`, explicitly pulling from `CResLTR::OnResourceServiced` at `0x00712410`.)*

| Pipeline Event | Ghidra Provenance & Engine Behavior |
|---|---|
| **Magic Validation** | The native parser enforces a mandatory `"LTR "` signature and strictly validates the `"V1.0"` format tag. These parameters collectively structure a rigid 9-byte header block. The sequence natively defines the `letter_count` variable as a single byte resting exactly at offset `+0x08`. |
| **Contiguous Ingestion** | Memory buffer extraction initiates immediately at offset `+0x09`. The parser algorithm sequentially extracts natively chained string arrays grouping `start`, `middle`, and `end` blocks to map against procedural probability matrices. |
| **Payload Bounds Check** | Upon closing the read operations, the memory allocator immediately verifies a structural bounding condition asserting that the terminal parsing offset explicitly matches the buffer array's total byte allocation length. |
