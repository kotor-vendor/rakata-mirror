# MDX Format (Vertex Data)

The `.mdx` format is a companion file that always pairs with a `.mdl` model. It holds lists of raw 3D coordinates (vertices), and every mesh in the `.mdl` carries an offset into it.

**The engine reads it and uploads the block to OpenGL raw.** Nothing in the load-time reset chain dereferences the pointer, which is exactly what a straight upload looks like from the CPU side: no code there has to look inside a buffer bound for the GPU. Write it correctly. See [what the trace covers](#what-the-trace-covers).

## At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.mdx` |
| **Magic Signature** | Raw binary stream (No explicit signature block) |
| **Type** | Interleaved Vertex Payload Array |
| **Rust Reference** | [View `rakata_formats::Mdx` in Rustdocs](/rakata/api/rakata_formats/) |

## File Layout

There is no index and no table of contents. An `.mdx` is one interleaved buffer: each vertex's position, texture coordinates and normal sit next to each other in the stream, and the next vertex follows immediately. Which components a given mesh writes, and therefore how wide one vertex is, comes from the mesh node in the accompanying [`.mdl`](mdl.md) rather than from anything in this file.

That is the whole layout as far as reading goes. Writing needs three more rules, because a shipped `.mdx` is bigger than the vertex data alone and the extra bytes are structured rather than slack:

| Rule | What to emit |
|---|---|
| **Terminator row** | After each mesh's vertices, one further row of exactly one stride, starting with three copies of a sentinel float and zero-padded to the stride |
| **Sentinel value** | `10000000.0` for a non-skin mesh, `1000000.0` for a skin mesh, the two distinguished by bit `0x40` of the mesh type |
| **Inter-mesh alignment** | Pad up to the next 16-byte boundary after each mesh's terminator, except after the last mesh, which gets no trailing padding |

So the file size is the sum over meshes of `vertex_count * stride`, plus one `stride` per mesh, plus the alignment padding between them. A writer that emits only vertex data produces a file no community tool will match byte for byte.

The derivation of these rules, including how the sentinels were found and how the stride interacts with the alignment, is in the [MDL & MDX deep dive](../../internals/mdl_deep_dive.md#per-mesh-terminators-and-alignment).

## Engine Audits & Decompilation

> **Deep Dive**: For an exhaustive archive of the Ghidra decompilation notes detailing the exact byte-level layout of the binary MDL/MDX format and engine loading pipeline, refer to the [MDL & MDX Deep Dive](../../internals/mdl_deep_dive.md).

*Read from `InputBinary::Read` (`0x004a1230`) and `InputBinary::ResetMdlNode` (`0x004a0900`) in `swkotor.exe`. **Provenance: derived, not attested.** The rows below have not been separately re-derived, so they sit on the [reverse-engineering queue](../index.md#provenance).*

### What the trace covers

`InputBinary::Read` loads the file into a buffer, passes the pointer down the whole reset chain, and frees it. **No function in that chain ever reads through it**, and `ResetTriMeshParts` goes as far as overwriting its copy of the pointer to reuse the register as a loop counter. That is [traced](../../internals/mdl_deep_dive.md#the-mdx-file-and-who-reads-it), step by step through named functions, and it is exhaustive over the chain.

That result is about the reset chain, not about the file. The engine consumes MDX by handing the block to OpenGL, so the absence of a CPU-side reader is what the upload predicts rather than evidence against it. Three findings in [the deep dive](../../internals/mdl_deep_dive.md#the-mdx-file-and-who-reads-it) show the same thing from the other side: the model header carries an MDX pool offset at `+0xAC` and its size at `+0xB0`, feeding a GL pool; binary models carry per-vertex bone weights nowhere but MDX, so a skinned character deforms on the strength of it; and the mesh header's per-attribute offset slots are offsets into an MDX vertex record, with `LightPartTriMesh` and `PartTriMesh` reading at them.

Freeing the buffer at the end of load fits that too: copying a slice into a GL pool and then releasing the CPU-side copy is the ordinary shape of the operation.

Which function performs the upload is still open. `InternalPostProcess`, `RequestPool` and `LightPartTriMesh` are the candidates.

### Loading and Lifecycle

| Pipeline Event | Ghidra Provenance & Engine Behavior |
|---|---|
| **Memory Wrapping** | Triggered immediately alongside the `.mdl`. The wrapper dynamically outlines the exact byte-count of `.mdx` data required (`wrapper + 0x08`). |
| **Buffer Liberation** | The buffer is allocated at load and freed before `InputBinary::Read` returns. The contents go to a GL pool before that free, which the model header's `+0xAC` and `+0xB0` name as the pool's source offset and size. |

### TriMesh Structural Addressing

There is no scan through the file block by block. Whatever reads it is driven by the MDL hierarchy, which supplies both the per-mesh offset and the record layout.

| Mapped Property | Ghidra Provenance & Engine Behavior |
|---|---|
| **Array Slicing** | Every `TriMesh` carries an `mdx_data_offset` at `TriMesh + 0x144` naming where that mesh's records begin in this file. It is what the upload slices on, and community tools follow it too, so a wrong offset misfeeds both. |
| **Node Alignment Constraints** | Vanilla assets maintain extremely strict alignment formats. Meshes are dynamically sorted prior to hardware parsing: static rendering models fall to the top of the index chain, whereas dynamic procedural meshes (like character `.Skin` nodes) are specifically dumped sequentially to the rear of the `.mdx`. |

> [!NOTE]
> **Ghost Payload Sentinels**
> During memory extraction, the engine implicitly pads geometric mesh payloads out to distinct 16-byte aligned boundaries using *Terminator Rows*. Any mesh vertex iteration falling slightly out of stride will be explicitly back-filled with ghost/sentinel float arrays (`[0.0, 0.0, 0.0]`) to ensure OpenGL buffer calculations remain strictly uniform without overflowing pointer indexes during hardware streaming.

## Proposed Linter Rules (Rakata-Lint)

Incorrectly calculated `.mdx` offset spans or payload array lengths can cause the engine to read misaligned bytes or overflow data bounds. Providing a linter rule to validate these payload alignments helps prevent geometry corruption and potential engine/gpu crashes.

While `rakata-lint` currently only evaluates GFF formats and does not yet parse `.mdx` buffers dynamically, the engine behaviors above hint at the foundational requirements for `.mdx` stability:

**Planned Lint Diagnostics:**
1. **Mesh Slice Verification:** Enforces explicit iteration seeking. Validates `.mdx` vector boundaries by explicitly jumping pointers down the file according to individual `mdx_data_offset` assignments mapped on explicitly bound `TriMesh` headers, rather than assuming unverified sequential payload lengths.
