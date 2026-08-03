# DDS (DirectDraw Surface)

The `.dds` extension in KOTOR does not represent a standard Microsoft DirectDraw Surface file. Instead, the engine strictly expects a proprietary format consisting of a bespoke 20-byte configuration prefix followed by raw DXT compression blocks. The vanilla parsing logic completely ignores standard 124-byte `DDS ` magic headers.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.dds` |
| **Magic Signature** | None (Proprietary 20-Byte Prefix) |
| **Type** | BioWare DirectDraw Wrapper |
| **Rust Reference** | [View `rakata_formats::Dds` in Rustdocs](/rakata/api/rakata_formats/dds/) |

### Data Model Structure

`rakata-formats` is built to natively parse both standard Microsoft DDS architecture and KotOR's proprietary `CResDDS` format transparently. When evaluating a `.dds` file via `rakata_formats::Dds`:
- **Bilateral Read Path:** If the file begins with the standard Microsoft `DDS ` magic bytes, Rakata leverages a standard pipeline to extract the payload. If those magic bytes are missing, Rakata immediately pivots and parses the data natively as a proprietary K1 `CResDDS` 20-byte payload.
- **Strict Serialization:** Regardless of which variation is ingested from the disk, Rakata will strictly emit valid 20-byte KotOR-compliant payloads during binary serialization.

### Engine Audits & Decompilation

### File Layout

Two container variants share the extension, and which one you have is decided by the first four bytes.

| Variant | Discriminator | Structure |
|---|---|---|
| **Standard DDS** | Begins with the `DDS ` magic | 4-byte magic, then a 124-byte D3D9-era header, then the surface payload |
| **`CResDDS` prefixed** | No magic at all | A 20-byte proprietary prefix, then the surface payload directly |

The prefixed variant is the one vanilla resource paths use, and it does not contain a DDS header in any form -- the twenty bytes replace it rather than preceding it. Its field map is in the Prefix Stripping row below, since it is engine behaviour rather than a general DDS fact.

> [!IMPORTANT]
> **This is the one page in the manual with no file behind it**
> Every other format here has been checked against real bytes. DDS has not, because no `.dds` exists to check: none in a retail install, none in `chitin.key`, none in any of the 370 module archives, and none among the mod assets that supplied a corpus for TPC. The prefix field map and the reserved `+0x09`-`+0x0B` gap rest wholly on decompilation.
>
> That matters because decompilation-only claims are exactly what failed elsewhere: an audit table on the walkmesh page was refuted in nearly every row once files were read. Nothing suggests this page is wrong -- but nothing has tested it either, and it is the only page of which that is true.
>
> One result does transfer. The block-sizing formula this page shares with [TPC](tpc.md) was confirmed there across 3,002 files: `4` gives 16-byte blocks and the alternative gives 8. Whether this format's byte code at `+0x08` uses the same encoding as TPC's `pixel_type` is untested.

Rakata reads both and **writes only the standard form**. That is a deliberate limit rather than an oversight: emitting the prefixed variant would mean reproducing a container the engine reads but no other tool does.

The following documents the engine's exact load sequence for DDS textures mapped from `swkotor.exe`.

*(Decompilation logic for this section was audited and verified via native Ghidra pipeline against `swkotor.exe`, explicitly pulling from `CResDDS::GetDDSAttrib` at `0x00710ee0`.)*

| Pipeline Event | Ghidra Provenance & Engine Behavior |
|---|---|
| **Prefix Stripping** | The engine's parser explicitly expects and strips a proprietary 20-byte magic header wrapper prepended to the DDS buffer: `width` (+0x00), `height` (+0x04), `byte code` (+0x08), `base-size` (+0x0C), and an `alpha_mean` `FLOAT` (+0x10). |
| **Block Calculation** | The runtime completely mimics the TPC logic for memory block sizing. Fundamentally, the algorithm determines the 3D dimensions via the formula: `(pixel_type == 4) * 8 + 8`. Code `3` explicitly evaluates into 8-byte texture blocks, while Code `4` evaluates to 16-byte blocks. |

> [!TIP]
> **Reserved Gaps:** The bytes spanning `+0x09` to `+0x0B` in the header prefix are entirely ignored by the `GetDDSAttrib` read path. We preserve them strictly for round-trip fidelity.

---
