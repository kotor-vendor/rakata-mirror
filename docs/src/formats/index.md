# Format Implementation Reference

This launchpad tracks the implementation status of KotOR file formats across our parsing libraries (`rakata-formats`) and our strongly-typed wrappers (`rakata-generics`). 

Most individual format pages follow the same four-part shape, in the same order: **At a Glance** (extension, magic signature, type, Rust reference), **Data Model Structure** (how the format maps into rakata's types), **Engine Audits & Decompilation** (what the engine actually does, sourced from Ghidra decompilation), and **Implemented Linter Rules** (which `rakata-lint` rules the page's findings back). Knowing the shape in advance is the fastest way to find a specific fact on an unfamiliar page.

> [!IMPORTANT]
> **Every multi-byte integer and float in every format here is little-endian, and no page repeats it.** KotOR shipped on x86 and the engine reads its structures without byte-swapping anywhere, so the on-disk representation is the platform's. Take this as read for every offset table in this manual: a `u32` at `0x08` is four bytes low-order first. The only exceptions are called out where they occur, and there are currently none in the KotOR-native formats -- the notes elsewhere about endianness concern an embedded LZMA sub-header in `BZF` and the MDL float ABI, neither of which is a departure from this rule.

## Resource Type Codes

Every archive in the game identifies its contents by a numeric type code rather than by a filename extension. [KEY](archives/key.md) and [ERF](archives/erf.md) store it as a `u16`; [RIM](archives/rim.md) and [BIF](archives/bif.md) give the field four bytes and use the low two. **The table is the same everywhere, and nothing but this table connects a code to a format.**

The **`n`** column counts occurrences in a full retail install's `chitin.key`, so a number is direct attestation and a blank means the type lives in module archives rather than the base BIFs, not that it is doubtful.

| Code | Ext | `n` | Code | Ext | `n` | Code | Ext | `n` |
|---|---|---|---|---|---|---|---|---|
| `3` | `tga` | 5,601 | `2027` | `utc` | 205 | `2053` | `pwk` | 196 |
| `4` | `wav` | 1,928 | `2029` | `dlg` | 32 | `2056` | `jrl` | 1 |
| `2002` | `mdl` | 2,832 | `2030` | `itp` | 16 | `2057` | `sav` | |
| `2009` | `nss` | 1,774 | `2032` | `utt` | 21 | `2058` | `utw` | 9 |
| `2010` | `ncs` | 1,784 | `2033` | `dds` | | `2060` | `ssf` | 106 |
| `2011` | `mod` | | `2035` | `uts` | | `3000` | `lyt` | 124 |
| `2012` | `are` | | `2036` | `ltr` | 3 | `3001` | `vis` | 112 |
| `2014` | `ifo` | | `2037` | `gff` | | `3002` | `rim` | |
| `2015` | `bic` | 1 | `2038` | `fac` | | `3003` | `pth` | |
| `2016` | `wok` | 1,202 | `2040` | `ute` | 65 | `3004` | `lip` | |
| `2017` | `2da` | 209 | `2042` | `utd` | 50 | `3005` | `bwm` | |
| `2022` | `txi` | 5,615 | `2044` | `utp` | 317 | `3007` | `tpc` | |
| `2023` | `git` | | `2047` | `gui` | 84 | `3008` | `mdx` | 2,832 |
| `2024` | `bti` | 1 | `2051` | `utm` | | `9997` | `erf` | |
| `2025` | `uti` | 557 | `2052` | `dwk` | 156 | `9998` | `bif` | |
| `2026` | `btc` | 3 | | | | `9999` | `key` | |
| | | | | | | `26000` | `bzf` | |

Twenty-nine of these appear in `chitin.key`. Four were confirmed by opening a sample rather than by convention: `2026`, `2030` and `2047` announce themselves as `BTC V3.28`, `ITP V3.28` and `GUI V3.28` in their own first bytes, and `2009` is plainly NWScript source text. `2052` and `2053` were confirmed by walkmesh magic.

Seven of the blanks are now attested from the other side. A census of the 246 static RIM archives in a retail install, 234 under `modules/` and 12 under `rims/`, counts them directly:

| Code | Ext | In 246 RIMs | | Code | Ext | In 246 RIMs |
|---|---|---|---|---|---|---|
| `2012` | `are` | 117 | | `2038` | `fac` | 20 |
| `2014` | `ifo` | 117 | | `2051` | `utm` | 38 |
| `2023` | `git` | 117 | | `3003` | `pth` | 132 |
| `2035` | `uts` | 635 | | | | |

The matching 117 for `are`, `ifo` and `git` is the module count, so those three appearing exactly once per module is a consistency check on the census rather than a coincidence. `ncs` dominates the same population at 11,355 entries, ahead of `utw` at 2,049 and `utc` at 1,753.

Five codes appear in neither population: `2033` `dds`, `3007` `tpc`, `3004` `lip`, `2037` `gff` and `3005` `bwm`. That is two separate absences rather than one, and neither covers saves.

> [!NOTE]
> **Rakata names 34 of these and carries the rest as raw numbers.** `ResourceTypeCode` is a transparent wrapper over the `u16`, so a code the crate has no name for is read, stored and written back unchanged — an unknown type is never a parse failure. What it loses is the extension: extracting a `2052` resource yields the right bytes with no `.dwk` on the end. Worth knowing if you are enumerating an archive rather than fetching a known resource.

**Status Legend**:
*   `Full`: Binary reader/writer implemented with roundtrip tests.
*   `Generics`: Strongly-typed wrappers and linting schemas implemented.
*   `Documented`: Engine-audited spec page exists; not yet wrapped in `rakata-generics` or given a standalone reader/writer.
*   `Reference`: Structurally covered by another format's page; not separately modelled.
*   `Deferred`: Currently unimplemented, with no strongly-typed wrapper yet.

## Archive Formats
| Format | Status | Notes |
|---|---|---|
| **[BIF](archives/bif.md)** | Full | Supports variable/fixed tables. `BZF` compression feature-gated. Note our writer aligns payloads to 4 bytes where all 26 vanilla archives pack contiguously. |
| **[KEY](archives/key.md)** | Full | First-match lookup semantics (native verified). Duplicate key insertions ignored. |
| **[ERF](archives/erf.md)** | Full | Supports `ERF`/`MOD`/`SAV`. Optional blank-block emission for MODs is explicit opt-in. |
| **[RIM](archives/rim.md)** | Full | Supports `V1.0`. Offset fallback handled. Note our writer packs tightly where vanilla archives pad; see the page. |

## GFF & Blueprints
| Format | Status | Notes |
|---|---|---|
| **[GFF Structure](gff/index.md)** | Full | Core binary parity for structs/lists/fields. Localized strings supported. Stable list ordering. |
| **Generics** | Generics | 13 typed blueprints completed: [ARE](gff/are.md), [DLG](gff/dlg.md), [GIT](gff/git.md), [IFO](gff/ifo.md), [UTC](gff/utc.md), [UTD](gff/utd.md), [UTE](gff/ute.md), [UTI](gff/uti.md), [UTM](gff/utm.md), [UTP](gff/utp.md), [UTS](gff/uts.md), [UTT](gff/utt.md), [UTW](gff/utw.md). Tied into `rakata-lint`. |
| **[FAC](gff/fac.md)** | Documented | Faction & reputation table. Engine-audited spec page; not yet wrapped in `rakata-generics`. |
| **BIC** | Reference | Aurora player-character record: a header (`Mod_CommntyName`, `Mod_IsPrimaryPlr`, `ObjectId`) around a [UTC](gff/utc.md) creature snapshot, structurally one [IFO](gff/ifo.md) `Mod_PlayerList` entry. Used by character generation and transport; on disk only as the gated `Player.bic`, which normal K1 saves never produce. Reference-only, not separately modelled. |

The save-only GFFs (`NFO` savenfo, `PT` partytable, `GVT` globalvars) each have a page under [Save Games](save/index.md) rather than here; they exist only inside a save folder and are handled by `rakata-save`. `FAC` keeps its own page because `repute.fac` is a real module and save resource. `BIC` gets only the reference row above: it is structurally an `IFO`/`UTC` record with no routine on-disk presence to model, and its gated `Player.bic` save behaviour is covered in the [Save Game Deep Dive](../internals/save_deep_dive.md).

## 3D Models & Walkmeshes
| Format | Status | Notes |
|---|---|---|
| **[MDL/MDX](models/index.md)** | Full | Binary reader/writer with full geometry, node hierarchy, controllers, and MDX vertex data. ASCII reader/writer for modder interop. In-game verified. |
| **[BWM / WOK](models/walkmesh.md)**| Full | `V1.0` binary tables (vertices, faces, materials, etc.). Strict bounds validation. |

## Texture Formats
| Format | Status | Notes |
|---|---|---|
| **[TPC](textures/tpc.md)** | Full | Container header/payload/footer. Canonical pixel-type mapping (DXT5 for type 4). Mip payload sizing matches native right-shift. |
| **[DDS](textures/dds.md)** | Full | Supports standard D3D headers and K1-specific `CResDDS` prefix (20-byte metadata). |
| **[TGA](textures/tga.md)** | Full | Reader normalizes to RGBA8888. Canonical mode rejects grayscale RLE. Lossless passthrough when source pixels are unmodified. |
| **[TXI](textures/txi.md)** | Full | ASCII format. Case-insensitive command tokens (native verified). Coordinate block support. |

## Text & Data Formats
| Format | Status | Notes |
|---|---|---|
| **[2DA](text/2da.md)** | Full | Binary `V2.b`. |
| **[TLK](text/tlk.md)** | Full | Strict language-aware decode/encode. Validated against `test.tlk`. |
| **[VIS](text/vis.md)** | Full | ASCII format. Case-insensitive room normalization. Deterministic ordering. |
| **[LYT](text/lyt.md)** | Full | ASCII format. Strict Windows-1252 text handling. Count-driven parsing. |
| **[LTR](text/ltr.md)** | Full | `V1.0` headers. 28-char probability tables. |

## Audio Formats
| Format | Status | Notes |
|---|---|---|
| **[WAV](audio/wav.md)** | Full | Standard RIFF + KotOR SFX/VO obfuscation wrappers. MP3-in-WAV unwrapping support. |
| **[LIP](audio/lip.md)** | Full | `V1.0` header + keyframes. Deterministic writer. |
| **[SSF](audio/ssf.md)** | Full | `V1.1` header + 28-slot sound table. |

## Missing / Deferred Formats

These formats are currently unimplemented or do not yet have strongly-typed wrappers in `rakata-generics`.

| Format | Status | Notes |
|---|---|---|
| **NCS / NSS** | Deferred | NWScript Source and Compiled bytecode. NCS decompilation is slated for future work via an independent pipeline. |
| **GUI** | Deferred | Graphical User Interface layout blueprints (GFF). |
| **JRL** | Deferred | Journal and quest tracking blueprints (GFF). The in-save journal is documented on the [partytable](save/partytable.md) page. |
| **PTH** | Deferred | Pathfinding graphs and navigation waypoints (GFF). |
| **ITP** | Deferred | Item Palette definitions (GFF). |
| **BIK** | Deferred | Bink Video container (proprietary video format). Unlikely to be implemented natively. |

## Provenance Policy

Because this project seeks to achieve strict interoperability with a two-decade-old engine, mere "correctness" is insufficient. We guarantee **canonical behavior**.

*   **Target**: Canonical vanilla *Star Wars: Knights of the Old Republic 1* (2003).
*   **Engine Audits**: We do not guess how the engine behaves. Code is written exclusively from observed engine evidence notes derived from clean-room reverse engineering (via Ghidra/ret-sync). Every implementation choice is documented directly inside that format's specific page on this site.
*   **Verification**: Behaviors are locked via deep integration tests against synthetic fixtures. If a parser perfectly round-trips an invalid file but the game engine rejects it, it is treated as a critical bug.
