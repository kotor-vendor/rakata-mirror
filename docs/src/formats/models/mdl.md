# MDL Format (Model Hierarchy)

The `.mdl` format serves as the overarching structural spine for 3D model geometry. Rather than storing literal vertex positions directly, it recursively structures a tree of generalized nodes (Bones, Trimeshes, Lights, Emitters) into a unified visual mesh. It delegates vertex geometry out, binds textures, links dynamic controllers (keyframe transformations), and maps bounding sphere matrices directly to the model's rigid physical space.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.mdl` |
| **Magic Signature** | Text (`filedependancy`) or Binary (`\0` byte header) |
| **Type** | 3D Hierarchical Mesh |
| **Rust Reference** | [View `rakata_formats::Mdl` in Rustdocs](/rakata/api/rakata_formats/mdl/) |

## File Layout

A binary MDL is one contiguous blob behind a 12-byte wrapper, and almost nothing in it sits at a fixed address. Past the two headers, every block is found by reading a pointer back out of an earlier one, so a reader navigates rather than walks.

Two things make this format unlike the archive formats. The pointers are **content-relative**, counted from the byte after the wrapper rather than from the start of the file, so a reader adds `0x0C` to every one of them. And the vertex data is not here at all -- it lives in the companion `.mdx`, addressed by byte offsets that are relative to *that* file.

| Block | Size | Located by |
|---|---|---|
| **Wrapper** | 12 bytes | Always at `0x00` |
| **Geometry header** | 80 bytes | Content `+0x00`, so file `0x0C` |
| **Model header** | 116 bytes | Content `+0x50`, immediately after the geometry header |
| **Node tree** | varies | `root_node_ptr` at content `+0x28`, then each node's own child array |
| **Animation headers** | 136 bytes each | The animation array at content `+0x58` |
| **Animation node trees** | varies | Each animation header's own root pointer |
| **Name offset array** | 4 bytes per entry | `name_offsets_ptr` at content `+0xB8`, `name_count` entries |
| **Name strings** | NUL-terminated | Each entry of the name offset array |
| **Vertex data** | `mdx_size` bytes | The separate `.mdx` file, per mesh via `mdx_data_offset` |

That chain is not a guess about how the blocks are usually arranged. Followed on every model indexed by a retail `chitin.key`, it closes on all of them: the content size accounts for the file exactly, both arrays land inside it, every name offset reaches a terminated string, and the node tree walks to completion without a pointer leaving the file.

> [!NOTE]
> **What "retail model" means on this page**
> Every measurement here was taken over the models indexed by `chitin.key`. The module RIM archives also carry MDL resources, and those were checked separately: each one is a same-named copy of a model already in the base archives, and **every one is byte-identical to it**. So the module archives contribute no distinct model bytes and the claims below cover the shipped set rather than one archive of it.
>
> Saves contain no models at all, so nothing here speaks to them and nothing needs to.

> [!IMPORTANT]
> **The file and the loaded struct are not the same map.**
> The engine does not parse MDL field by field. It copies the blob into memory and then rewrites relative offsets into absolute pointers in place, which means several offsets hold one thing on disk and a different thing once resident. `+0x4C` is the clearest case: a plain `2` in the file, and `GetType() | 0x80` after load. `+0x00`, `+0x04` and `+0x48` carry nothing meaningful on disk at all and are filled in by the loader.
>
> Every offset on this page describes **the file**. The [deep dive](../../internals/mdl_deep_dive.md) documents the loaded form and says so in its own heading. Reading one map as though it were the other produces contradictions that are artefacts of the mix-up rather than facts about the format.
>
> **Which is awkward, because the per-node-type layouts are only on that page.** This page's tables stop at the node base, so anyone implementing a Light or a Skin has to read the loaded map and use it against a file. That is safe, and here is the rule that makes it safe.
>
> **Offsets are identical in both maps. Only the contents of certain words differ.** The engine copies the blob whole and then rewrites pointers in place, so nothing moves. Within a node's type-specific record, a word differs between the two forms only if it is one of these:
>
> - **A relocated pointer.** On disk it is an offset from the blob's origin; in memory it is an absolute address. Every `CExoArrayList` header's pointer word, and every standalone pointer field, is one of these.
> - **A field the loader fills in.** Populated at load and meaningless on disk.
>
> **Everything else is the same bytes in the same place**, scalars included. So a Light's seven tail scalars or a Skin's counts read identically from a file and from memory, while the array-header pointers beside them do not. The deep dive's per-type tables carry a relocation column naming exactly which words fall in the first group, which is what makes them usable against a file.

### Wrapper (12 bytes)

| Offset | Field | Type | Notes |
|---|---|---|---|
| `0x00` | `zero_marker` | `u32` | Always `0`. This is what distinguishes binary from ASCII, since an ASCII model starts with a keyword. |
| `0x04` | `mdl_content_size` | `u32` | Bytes following the wrapper. Plus 12 it is the file length, exactly, in every retail model. |
| `0x08` | `mdx_file_size` | `u32` | Length of the companion `.mdx`. |

### Geometry header (80 bytes, content `+0x00`)

| Offset | Field | Type | Notes |
|---|---|---|---|
| `+0x00` | function pointers | `u32` x 2 | Toolset vtable pointers left in the file. Meaningless as stored. |
| `+0x08` | `model_name` | `char[32]` | NUL-terminated. |
| `+0x28` | `root_node_ptr` | `u32` | Content-relative. Entry point for the whole node tree. |
| `+0x2C` | `node_count` | `u32` | **Not the number of nodes in this file.** See the note below. |
| `+0x30` | runtime arrays | 24 bytes | Zero in every retail model. |
| `+0x48` | `ref_count` | `u32` | Zero on disk; the loader puts a resource handle here. |
| `+0x4C` | `model_type` | `u8` | `2` for geometry in every retail model. Becomes `GetType() \| 0x80` once loaded. |
| `+0x4D` | padding | 3 bytes | Genuinely uninitialised rather than zeroed, so a writer should not assume it can validate them. |

### Model header (116 bytes, content `+0x50`)

| Offset | Field | Type | Notes |
|---|---|---|---|
| `+0x50` | `classification` | `u8` | A bit flag. See below. |
| `+0x51` | `subclassification` | `u8` | |
| `+0x52` | unknown | `u8` | Zero in every retail model. |
| `+0x53` | `affected_by_fog` | `u8` | `0` or `1`. |
| `+0x54` | `num_child_models` | `u32` | Zero in every retail model. |
| `+0x58` | animation array | `u32` x 3 | Pointer, count, capacity. The capacity is a runtime field. |
| `+0x64` | `supermodel_ref` | `u32` | A leaked pointer, not a file value. See below. |
| `+0x68` | `bounding_min` | `f32` x 3 | |
| `+0x74` | `bounding_max` | `f32` x 3 | |
| `+0x80` | `radius` | `f32` | Bounding sphere. |
| `+0x84` | `animation_scale` | `f32` | |
| `+0x88` | `supermodel_name` | `char[32]` | NUL-terminated, spanning `+0x88..+0xA8`. Uses the literal string `NULL` for "none". |
| `+0xA8` | `off_anim_root` | `u32` | Content-relative. Equals `root_node_ptr` in the large majority of models. |
| `+0xAC` | padding | `u32` | Zero in every retail model. |
| `+0xB0` | `mdx_size` | `u32` | Matches the companion file's real length in every retail model. |
| `+0xB4` | `mdx_offset` | `u32` | Zero in every retail model. |
| `+0xB8` | `name_offsets_ptr` | `u32` | Content-relative, to an array of `u32` string offsets. |
| `+0xBC` | `name_count` | `u32` | |

### Node header (80 bytes, every node type)

Every node begins with this, and type-specific data follows it.

| Offset | Field | Type | Notes |
|---|---|---|---|
| `+0x00` | `type_flags` | `u16` | Bit field selecting what follows. See below. |
| `+0x02` | `node_number` | `u16` | |
| `+0x04` | `name_index` | `u16` | Index into the name table. |
| `+0x06` | padding | `u16` | |
| `+0x08` | `off_root` | `u32` | Zero on disk. |
| `+0x0C` | `off_parent` | `u32` | Content-relative. |
| `+0x10` | `position` | `f32` x 3 | |
| `+0x1C` | `orientation` | `f32` x 4 | Quaternion, `w` first. |
| `+0x2C` | child array | `u32` x 3 | Pointer, count, capacity. Recursing this is how the tree is walked. |
| `+0x38` | controller keys | `u32` x 3 | |
| `+0x44` | controller data | `u32` x 3 | |

#### Node type flags

The low bit marks a node header and the rest select attached data. Retail models use nine combinations and nothing else:

| Flags | Node kind |
|---|---|
| `0x0001` | Dummy, a bare transform |
| `0x0003` | Light |
| `0x0005` | Emitter |
| `0x0011` | Reference |
| `0x0021` | Trimesh |
| `0x0061` | Skin |
| `0x0121` | Dangly mesh |
| `0x0221` | AABB walkmesh |
| `0x0821` | Saber |

Animation node trees are different in kind: every node in one is a bare `0x0001`, carrying a transform and controllers and nothing else.

Two defined bits appear in no retail model at all. `0x0008` marks a camera node and `0x0080` an animated mesh; both are real engine flags with no vanilla asset using them, so a reader will not meet either in shipped content and should still handle them rather than reject them.

#### Classification

`classification` at `+0x50` is a bit flag rather than a small enumeration, which is why its values jump. All eight defined bits are attested in retail models:

| Value | Meaning |
|---|---|
| `0x00` | Other |
| `0x01` | Effect |
| `0x02` | Tile |
| `0x04` | Character |
| `0x08` | Door |
| `0x10` | Lightsaber |
| `0x20` | Placeable |
| `0x40` | Flyer |

No retail model combines two of them, so in practice the byte reads as a single selection even though the encoding would permit more.

> [!WARNING]
> **`node_count` counts the supermodel chain, not this file**
> A reader that validates `node_count` against the nodes it can actually reach will reject every retail model that names a supermodel -- hundreds of correct files.
>
> For a model whose `supermodel_name` is `NULL`, the field does equal the number of reachable nodes, exactly. For a model naming a real supermodel it equals its own reachable nodes plus the supermodel's `node_count` plus one, with no exceptions anywhere in retail content. Since the supermodel's own count is itself cumulative, the value describes the whole resolved inheritance chain rather than anything present in the file holding it.
>
> Treat it as a hint about the assembled model, not as a checksum over the bytes in front of you.

> [!NOTE]
> **`supermodel_ref` at `+0x64` is not a file field**
> It holds a heap pointer left behind by whatever built the model, non-zero in about one retail model in eight, and it is non-zero for exactly the models that name a real supermodel. There is nothing to validate and nothing to preserve: the loader overwrites it with the result of its own lookup. A writer should emit zero and a reader should ignore it.

> [!NOTE]
> **`NULL` is a name, not an absence**
> Every retail model writes `supermodel_name`, and the overwhelming majority write the four characters `NULL` rather than leaving the field empty. A reader testing for an empty string to mean "no supermodel" will try to resolve a model called `NULL`.

### Node types

Which of these a node is comes from the type flags above, and the flags also
decide how many bytes the node occupies. Two of the eleven are defined by the
engine and used by no retail model.

| Type | What it is |
|---|---|
| **Base** | A node with no geometry, used as a group or a pivot. |
| **Light** | A light source, with lens flare and shadow settings. |
| **Emitter** | A particle system: fountains, single shots, lightning, explosions. |
| **Camera** | A viewport anchor for dialogue cinematics. Defined by the engine, used by no retail model. |
| **Reference** | An attachment point naming another model to load at it. |
| **TriMesh** | Triangle geometry with static vertex arrays. |
| **SkinMesh** | A mesh deformed at runtime by skeleton bone weights. |
| **AnimMesh** | A mesh carrying per-vertex animation sampled into the file. Defined by the engine, used by no retail model. |
| **DanglyMesh** | A mesh driven by swing constraints: displacement, tightness, period. |
| **AABB** | A collision tree holding the model's own walkmesh. |
| **Saber** | Quad arrays used only for lightsaber blade trails. |

## Engine Audits & Decompilation

> **Deep Dive**: For an exhaustive archive of the Ghidra decompilation notes detailing the exact byte-level layout of the binary MDL format and engine loading pipeline, refer to the [MDL & MDX Deep Dive](../../internals/mdl_deep_dive.md).

The following information documents the engine's exact load sequence for genuine Binary MDL models. All behavior was mapped from natively analyzing `swkotor.exe` execution pipelines via Ghidra.

#### Loading and Wrapper Validation
Read initially via `Input::Read` (`0x004a14b0`).

| Pipeline Event | Ghidra Provenance & Engine Behavior |
|---|---|
| **Binary vs ASCII Detection** | The engine checks the exact *first byte* of the file. If it hits a `\0` (NULL), it dispatches the asset entirely to the `InputBinary` track. If it hits text (`"filedependancy"` or `"newmodel"`), it loops into the `FuncInterp` ASCII parser track. |
| **Wrapper Mapping** | The Binary format evaluates the initial 12 bytes as an abstract Wrapper block defining explicit sizes for the `.MDL` and the associated `.MDX` geometry. | 
| **In-Memory Heap Dump** | The engine allocates the sizes noted in the wrapper, runs `memcpy` on both the `.MDL` and `.MDX` assets blindly into memory, and then runs the recursive `Reset` path to relocate spatial internal pointer offsets to absolute memory addresses. |

#### Node Dispatch Architecture
Read initially via `InputBinary::ResetMdlNode` (`0x004a0900`). The engine recursively navigates downwards matching against a constant 16-bit node-type flag lookup spanning from `0x0001` (Base Node) to `0x0821` (Lightsaber). 

| Mapped Property | Engine Behavior |
|---|---|
| **Sub-node Allocation Sizes** | Nodes are dynamically allocated varying byte lengths strictly based on their type-mask. A root Base node only evaluates 80 contiguous bytes, but an Emitter allocates 304, and a Skin allocates 512. |
| **Parent/Child Graph Resolution** | Engine structures evaluate nodes continuously downward via embedded raw pointer arrays. These arrays branch a group of distinct sub-children implicitly off their master parent. At load time, the engine must safely rewrite all relative file offsets into absolute physical memory locations, otherwise the entire hierarchy will instantly detach. |

#### Mapped Behavior Quirks
| Mapped Property | Ghidra Provenance & Engine Behavior |
|---|---|
| **LOD Suffix Generation** | The engine natively evaluates if the `cullWithLOD` property is set. If true, it explicitly triggers string concatenations for `FindModel(name + "_x")` and `FindModel(name + "_z")` sequentially to dynamically attach lower-quality auxiliary geometry instances based on viewport distance. |
| **Animation Bone Binding** | When building the live hierarchy tree for a rendering sequence, the engine explicitly ignores the node's textual string name. Instead, it rigidly evaluates physical pairings against a mapped `node_id` integer. If the bone isn't properly sequenced to that numeric ID array, it detaches from the runtime arrays entirely. |
| **Self-Describing Keyframes** | Unlike older properties that rely on rigid dictionaries, KOTOR determines how an animation was saved dynamically by reading the keyframe's controller type integer. It applies a bitwise AND check against the type's lowest hex digit (`& 0x0F`) to instantly dictate whether the loaded keyframe is a single float (like scaling), 3 floats (like an XYZ positional vector), or 4 floats (for a Slerp quaternion rotation). |


## Proposed Linter Rules (Rakata-Lint)

While `rakata-lint` currently only evaluates GFF formats and does not yet parse `.mdl` models dynamically, the engine behaviors above hint at some suggested lint diagnostics:

**Planned Lint Diagnostics:**

1. **Skeleton / Animation Tracing:** Flags animation nodes where the internal skeletal `node_number` binding parameter implicitly equals `0`, ensuring the mesh does not hard freeze via pointing to the rigid root spine.
2. **Controller Mask Encoding:** Validates that generic Controller properties properly bit-mask against the Bezier indicator (`0x10`) rather than reading explicitly raw quaternion values (which causes cascading loop failures through the rest of the array block).
3. **Emitter Detonation Allocation:** Flags interactive `Emitter` nodes attempting to bind the `detonate` key (Controller `502`) while structurally mis-identifying as `"Fountain"`. The engine native only maps controller 502 data to strict `"Explosion"` memory paths, resulting in an aggressive Access Violation engine crash otherwise.
4. **Name Graph Sanitization:** Notifies developers if the node graph contains artificially un-referenced graph pointers mapped under the unified Name Table. (BioWare notoriously shipped identical shared name tables compiling `.pwk` and `.wok` models into `.mdl` nodes natively throughout the 2003 pipeline).
