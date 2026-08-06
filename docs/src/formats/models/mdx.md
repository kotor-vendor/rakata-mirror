# MDX Format (Vertex Data)

The `.mdx` format is a companion file that always pairs with a `.mdl` model. It holds lists of raw 3D coordinates (vertices), and every mesh in the `.mdl` carries an offset into it.

**The K1 engine loads the file and never reads a byte of it.** That is the finding this page exists to record, and it is set out in full a few lines down. The vertices the game actually draws come out of the `.mdl` instead. So the two files are a pair on disk and by convention, not a pair the engine assembles at load time -- which changes what an `.mdx` is for rather than making it pointless, since community tools do read it.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.mdx` |
| **Magic Signature** | Raw binary stream (No explicit signature block) |
| **Type** | Interleaved Vertex Payload Array |
| **Rust Reference** | [View `rakata_formats::Mdx` in Rustdocs](/rakata/api/rakata_formats/) |

### File Layout

There is no index and no table of contents. An `.mdx` is one interleaved buffer: each vertex's position, texture coordinates and normal sit next to each other in the stream, and the next vertex follows immediately. Which components a given mesh writes, and therefore how wide one vertex is, comes from the mesh node in the accompanying [`.mdl`](mdl.md) rather than from anything in this file.

That is the whole layout as far as reading goes. Writing needs three more rules, because a shipped `.mdx` is bigger than the vertex data alone and the extra bytes are structured rather than slack:

| Rule | What to emit |
|---|---|
| **Terminator row** | After each mesh's vertices, one further row of exactly one stride, starting with three copies of a sentinel float and zero-padded to the stride |
| **Sentinel value** | `10000000.0` for a non-skin mesh, `1000000.0` for a skin mesh, the two distinguished by bit `0x40` of the mesh type |
| **Inter-mesh alignment** | Pad up to the next 16-byte boundary after each mesh's terminator, except after the last mesh, which gets no trailing padding |

So the file size is the sum over meshes of `vertex_count * stride`, plus one `stride` per mesh, plus the alignment padding between them. A writer that emits only vertex data produces a file the engine still loads, since it reads none of this, and one that no community tool will match byte for byte.

The derivation of these rules, including how the sentinels were found and how the stride interacts with the alignment, is in the [MDL & MDX deep dive](../../internals/mdl_deep_dive.md#per-mesh-terminators-and-alignment).

### Engine Audits & Decompilation

> **Deep Dive**: For an exhaustive archive of the Ghidra decompilation notes detailing the exact byte-level layout of the binary MDL/MDX format and engine loading pipeline, refer to the [MDL & MDX Deep Dive](../../internals/mdl_deep_dive.md).

The following documents the engine's exact load sequence and structure for `.mdx` interleaved data pipelines mapped from `swkotor.exe`.

*Read from `InputBinary::Read` (`0x004a1230`) and `InputBinary::ResetMdlNode` (`0x004a0900`) in `swkotor.exe`. **Provenance: derived, not attested.** The rows below have not been separately re-derived, so they sit on the [reverse-engineering queue](../index.md#provenance).*

> [!WARNING]
> **The K1 engine never reads this file, and two rows below used to say otherwise**
> The claim that the engine seeks into the `.mdx` payload to fetch a mesh's points does not survive contact with the trace. `InputBinary::Read` loads the file into a buffer, passes the pointer down the whole reset chain, and frees it; **no function in that chain ever reads through it**, and `ResetTriMeshParts` goes as far as overwriting its copy of the pointer to reuse the register as a loop counter. The vertex data the engine actually draws from comes out of the MDL content blob, through `vert_array_offset` at mesh `+0x148`.
>
> That is [traced](../../internals/mdl_deep_dive.md#the-mdx-file-a-mystery), step by step through named functions, and the rows below it contradicted were **derived, not attested**. Under [the ladder](../index.md#provenance) the traced side wins, which is the same way two walkmesh rows were settled.
>
> **What survives from those rows is the plumbing, not the consumption.** The wrapper does give the file's byte count at `+0x08`, the buffer is allocated and later freed, and every `TriMesh` does carry an `mdx_data_offset` at `+0x144` that points into this file. The field exists and is correct. Nothing follows it.
>
> **For a writer this splits in two.** A file the engine ignores cannot be wrong for the engine, so all-zero `.mdx` content loads and plays. Community tools do read it, so byte-accurate output still matters for interoperating with them and as a round-trip check. Those are different bars and only the second is demanding.

#### Loading and Lifecycle

| Pipeline Event | Ghidra Provenance & Engine Behavior |
|---|---|
| **Memory Wrapping** | Triggered immediately alongside the `.mdl`. The wrapper dynamically outlines the exact byte-count of `.mdx` data required (`wrapper + 0x08`). |
| **Buffer Liberation** | The buffer is allocated at load and freed before `InputBinary::Read` returns. It is not copied into the GL pools on the way out: that pool is filled from the MDL content blob, so the buffer is freed without ever having been read. |

#### TriMesh Structural Addressing

The KOTOR Engine avoids parsing the MDX data by scanning through it block-for-block. Instead, traversing the actual MDL hierarchy drives vertex payload requests explicitly.

| Mapped Property | Ghidra Provenance & Engine Behavior |
|---|---|
| **Array Slicing** | Every `TriMesh` carries an `mdx_data_offset` at `TriMesh + 0x144` naming where that mesh's records begin in this file. The offset is real and correct; **the K1 engine does not follow it**, per the note above. Community tools do, which is what makes it worth writing correctly. |
| **Node Alignment Constraints** | Vanilla assets maintain extremely strict alignment formats. Meshes are dynamically sorted prior to hardware parsing: static rendering models fall to the top of the index chain, whereas dynamic procedural meshes (like character `.Skin` nodes) are specifically dumped sequentially to the rear of the `.mdx`. |

> [!NOTE]
> **Ghost Payload Sentinels**
> During memory extraction, the engine implicitly pads geometric mesh payloads out to distinct 16-byte aligned boundaries using *Terminator Rows*. Any mesh vertex iteration falling slightly out of stride will be explicitly back-filled with ghost/sentinel float arrays (`[0.0, 0.0, 0.0]`) to ensure OpenGL buffer calculations remain strictly uniform without overflowing pointer indexes during hardware streaming.

### Proposed Linter Rules (Rakata-Lint)

Incorrectly calculated `.mdx` offset spans or payload array lengths can cause the engine to read misaligned bytes or overflow data bounds. Providing a linter rule to validate these payload alignments helps prevent geometry corruption and potential engine/gpu crashes.

While `rakata-lint` currently only evaluates GFF formats and does not yet parse `.mdx` buffers dynamically, the engine behaviors above hint at the foundational requirements for `.mdx` stability:

**Planned Lint Diagnostics:**
1. **Mesh Slice Verification:** Enforces explicit iteration seeking. Validates `.mdx` vector boundaries by explicitly jumping pointers down the file according to individual `mdx_data_offset` assignments mapped on explicitly bound `TriMesh` headers, rather than assuming unverified sequential payload lengths.
