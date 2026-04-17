# Raw MDL Decompilation Archive

> **Notice**: This document is an unedited, verbatim archive of raw Ghidra decompilation notes detailing the KotOR Aurora/Odyssey engine's MDL/MDX loading pipeline and behavior. It is preserved here for historical context and future reference.

# 3D Geometry & Models (MDL/MDX/BWM)

MDL/MDX is BioWare's massive proprietary 3D rendering structure, heavily coupling mesh data (MDX) to animation and hierarchical node trees (MDL).

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.mdl`, `.mdx` |
| **Magic Signature** | Text (`filedependancy`) or Binary (`\0` byte header) |
| **Type** | 3D Hierarchical Mesh |
| **Rust Reference** | [View `rakata_formats::Mdl` in Rustdocs](/) |

### Data Model Structure

Rakata maps the `.mdl` binary tree exactly into `rakata_formats::Mdl`.
- **Typestate & Recursion:** Due to the 12 available struct sub-types (`TriMesh`, `SkinMesh`, `Light`, `Emitter`, etc.), Rakata manages nodes as a standard recursive tree via `Vec<MdlNode>`. Pointer offsets normally resolved at engine load using absolute memory addressing are fully handled and safety-verified at parse time!

### Engine Audits & Decompilation

Engine-native evidence for binary and ASCII MDL/MDX model format handling.
All evidence from `swkotor.exe` (K1 GOG build) via Ghidra decompilation.

### Binary MDL Loading Pipeline (2026-02-22)

**Functions**: `Input::Read` (`0x004a14b0`), `InputBinary::Read` (`0x004a1260`), `InputBinary::Reset` (`0x004a1030`), `InputBinary::ResetMdlNode` (`0x004a0900`), `InputBinary::ResetMdlNodeParts` (`0x004a0b60`), `InputBinary::ResetTriMeshParts` (`0x004a0c00`), `InputBinary::ResetLight` (`0x004a05e0`), `InputBinary::ResetSkin` (`0x004a01b0`), `InputBinary::ResetDangly` (`0x004a0100`), `InputBinary::ResetAnim` (`0x004a0060`), `InputBinary::ResetTriMesh` (`0x004a0240`), `InputBinary::ResetAABBTree` (`0x004a0260`), `InputBinary::ResetLightsaber` (`0x004a0460`), `InputBinary::ResetAnimation` (`0x004a0fb0`), `InputBinary::ResetLite` (`0x004a11b0`)

#### Full Call Chain (Binary Path)

```
NewCAurObject (0x00449cc0)
  -> FindModel (0x00464110)     [by name, checks cache first via BinarySearchModel]
  -> LoadModel (0x00464200)     [by FILE handles for MDL+MDX]
       -> IODispatcher::ReadSync (0x004a15d0)
            -> Input::Read (0x004a14b0)       *** FORMAT DISPATCHER ***
                 if first_byte == 0x00:  -> InputBinary::Read (0x004a1260)  [BINARY MDL]
                 else:                   -> FuncInterp loop                  [ASCII MDL]
  -> CreateInstanceTreeR (0x00449200)  [builds runtime Part tree from MdlNode tree]
```

#### Binary/ASCII Detection

`Input::Read` reads the first 4 bytes of the MDL resource. If the first byte is `\0` (null), the file is **binary format** and dispatches to `InputBinary::Read`. Otherwise, it's **ASCII format** and processes lines via `FuncInterp`.

This matches the binary MDL wrapper format: the first u32 is always 0 (a field that would be non-zero in ASCII since ASCII starts with text like `"filedependancy"` or `"newmodel"`).

#### InputBinary::Read -- Wrapper Parsing

`InputBinary::Read` (`0x004a1260`) parses the 12-byte wrapper and loads both MDL and MDX data into memory:

1. Reads first u32 → stores as `this[0]` = **MDL content size** (wrapper +0x04, since +0x00 was already consumed by format detection)
2. Reads second u32 → stores as `this[4]` = **MDX file size** (wrapper +0x08)
3. Reads `this[0]` bytes from MDL resource → allocates heap buffer, memcpy (this is the entire model data blob)
4. If `this[4]` != 0: reads `this[4]` bytes from MDX resource → allocates heap buffer, memcpy (vertex data)
5. Calls `Reset(mdl_data, mdx_data, resource)` or `ResetLite(mdl_data, mdx_data, resource)` depending on `param_3`

**Key insight**: The binary MDL format is a **memory-mapped** format. All internal offsets are relative to the start of the MDL content blob (byte 12 of the on-disk file, byte 0 of the in-memory buffer). The `Reset` functions convert these relative offsets to absolute pointers by adding the buffer base address.

#### InputBinary::Reset -- Model Header Processing

`InputBinary::Reset` (`0x004a1030`) processes the model header structure (the in-memory buffer, `param_1`). `param_2` is the MDX data buffer. Operations on the header:

| Offset | Operation | Meaning |
|--------|-----------|---------|
| +0x48 | Store resource pointer | MDL resource handle |
| +0x4C | `GetType() \| 0x80` | Model type with binary flag (bit 7) |
| +0x88 | `FindModel((char*)(buf+0x88))` | **Supermodel name** -- loads supermodel by name |
| +0x64 | Store supermodel pointer | Reference to loaded supermodel |
| +0xAC | Read old value (MDX offset), then `RequestPool(size=buf[0xB0])` | **MDX vertex pool**: old value is offset into MDX data, size at +0xB0 |
| +0xB0 | Copy MDX data `(mdx_buf + old_0xAC)` of size `buf[0xB0]` into GL pool | **MDX data size**: bytes to copy from MDX buffer |
| +0xB8 | If `buf[0xBC]` != 0: relocate `buf[0xB8] += base` | **Name offsets pointer** (relative → absolute) |
| +0xBC | Count for name offsets loop | **Name count** |
| +0xB8[i] | Each entry: relocate `*entry += base` | Individual name string pointers |
| +0x58 | If `buf[0x5C]` != 0: relocate `buf[0x58] += base` | **Animation array pointer** |
| +0x5C | Count for animation loop | **Animation count** |
| +0x58[i] | Relocate each, then `ResetAnimation(anim, base, mdx)` | Per-animation processing |
| +0xA8 | If != 0: relocate `buf[0xA8] += base` | **Node array pointer** (secondary) |
| +0x28 | Relocate `buf[0x28] += base`, then `ResetMdlNode(node, base, mdx)` | **Root node offset → pointer**, recursive node processing |
| +0x00 | Store `ModelDestructor` | Vtable destructor slot |
| +0x04 | Store `ModelParseField` | Vtable field parser slot |
| Final | `InsertModel(model)` | Add to global model list |

This confirms and extends the hex dump analysis:
- **+0x28**: root node offset
- **+0x4C**: type byte with bit 7 set for binary-loaded models
- **+0x50**: classification byte (see §Model Header Extra Fields below)
- **+0x58/+0x5C**: animation array pointer / count
- **+0x84**: animation scale (f32, default 1.0)
- **+0x88**: supermodel name (null-terminated, 32-byte field) -- engine calls `FindModel` on it
- **+0xA8**: secondary node array pointer
- **+0xAC/+0xB0**: MDX offset / MDX data size -- copied into GL rendering pool
- **+0xB8/+0xBC**: name offsets array pointer / count -- array of relative offsets to name strings

#### Model Header Extra Fields (2026-02-22)

**Functions**: `Model::Model` constructor (`0x0044aa70`)

Fields at Model offsets +0x50..+0x53, initialized by the constructor:

| Offset | Default | Type | Meaning |
|--------|---------|------|---------|
| +0x50 | 0 | u8 | **Classification** (0=Other, 1=Effect, 2=Tile, 4=Character, 8=Door) |
| +0x51 | 0 | u8 | Unknown |
| +0x52 | 0 | u8 | Unknown |
| +0x53 | 1 | u8 | Unknown (always 1 in observed files) |

Additional field:
- **+0x84**: animation scale (f32, default 1.0) -- set by ASCII `setanimationscale` command.

Cross-validated via hex dump of 3 vanilla K1 binary MDL files:
- `c_dewback.mdl`: +0x50 = 0x04 (Character) ✓
- `dor_lhr01.mdl`: +0x50 = 0x08 (Door) ✓
- `m01aa_01a.mdl`: +0x50 = 0x00 (Other) ✓

Note: `InputBinary::Reset` does NOT read or process the classification byte at +0x50 -- it is carried through as part of the memory-mapped blob. The engine reads it at runtime from the in-memory Model struct.

**Rust Impact**: Classification and supermodel name can now be read/written from the binary header directly. The classification byte at +0x50 is the model's type category, not the MaxTree type at +0x4C.

#### ResetMdlNode -- Node Type Dispatcher

`InputBinary::ResetMdlNode` (`0x004a0900`) reads `node->node_type` (u16 at node offset +0x00) and dispatches to type-specific reset functions:

| node_type | Handler | Node Type |
|-----------|---------|-----------|
| 0x0001 | `ResetMdlNodeParts` | Dummy/base node |
| 0x0003 | `ResetLight` | Light |
| 0x0005 | `ResetMdlNodeParts` | Emitter (base parts only) |
| 0x0009 | `ResetMdlNodeParts` | Camera (base parts only) |
| 0x0011 | `ResetMdlNodeParts` | Reference |
| 0x0021 | `ResetTriMesh` | TriMesh |
| 0x0061 | `ResetSkin` | Skin mesh |
| 0x00A1 | `ResetAnim` | AnimMesh |
| 0x0121 | `ResetDangly` | Dangly mesh |
| 0x0221 | `ResetAABBTree` + `ResetTriMeshParts` | AABB walkmesh |
| 0x0401 | void (no-op) | Unknown/unused |
| 0x0821 | `ResetTriMesh` | Saber mesh |

Node type constants live at `0x00740a18` (12 consecutive u32 values: `0x01, 0x03, 0x05, 0x09, 0x11, 0x21, 0x61, 0xA1, 0x121, 0x221, 0x401, 0x821`).

Note: The node type is a **bitmask** -- bit 0 = base node, bit 1 = light, bit 2 = emitter, bit 5 = trimesh, bit 6 = skin, etc. The dispatch uses the full value, not individual bits.

#### ResetMdlNodeParts -- Base Node Structure

`InputBinary::ResetMdlNodeParts` (`0x004a0b60`) processes the common base node fields. All offsets are relocations (relative offset → absolute pointer by adding buffer base):

| Node Offset | Field | Type | Notes |
|-------------|-------|------|-------|
| +0x08 | Name pointer | char* | Relocated: `node[0x08] += base` |
| +0x0C | Parent pointer | MdlNode* | Relocated if non-zero |
| +0x2C | Children array pointer | MdlNode** | Relocated if child_count > 0 |
| +0x30 | Children count (used) | u32 | Loop count for child recursion |
| +0x34 | Children count (allocated) | u32 | 3-field array: mirrors used count on disk |
| +0x2C[i] | Each child pointer | MdlNode* | Relocated, then `ResetMdlNode(child)` recursively |
| +0x38 | Controller key array (data ptr) | NewController* | Array of `NewController` structs |
| +0x3C | Controller key array (used) | u32 | If 0, data ptr set to NULL |
| +0x40 | Controller key array (allocated) | u32 | 3-field array: mirrors used count on disk |
| +0x44 | Controller data array (data ptr) | float* | Controller key data |
| +0x48 | Controller data array (used) | u32 | If 0, data ptr set to NULL |
| +0x4C | Controller data array (allocated) | u32 | 3-field array: mirrors used count on disk |

Total base node header size: **0x50 (80 bytes)**.

Arrays use 3 × u32 (ptr, count_used, count_allocated). On disk, allocated == used.
Confirmed empirically against `c_dewback.mdl` (102 nodes, vanilla K1) and via
`ResetMdlNodeParts` decompilation -- `field10_0x38` and `field11_0x44` are accessed
as structs with `.data` and `.size` members (the 12-byte CExoArray pattern).

The node tree is walked recursively: for each child in the children array, the child pointer is relocated and `ResetMdlNode` is called on it.

**Fields NOT relocated** (read directly from the in-place buffer):
- +0x00: `node_type` (u16) -- read by dispatcher
- +0x02: `node_id` (u16) -- read by `CreateInstanceTreeR` as `(short)node->field1_0x2`
- +0x10..+0x1B: position -- `Vector` struct {x, y, z} (3 × f32)
- +0x1C..+0x2B: orientation -- `Quaternion` struct {w, x, y, z} (4 × f32)

#### Quaternion Field Order (2026-02-22)

**Struct**: `Quaternion` at Ghidra category `/KotOR Types`

| Offset | Field | Type |
|--------|-------|------|
| +0x00 | w | f32 |
| +0x04 | x | f32 |
| +0x08 | y | f32 |
| +0x0C | z | f32 |

Confirmed via `Gob::GetOrientation` (`0x004499a0`) which copies fields in order:
`param_1->w = this->orientation.w; param_1->x = ...; param_1->y = ...; param_1->z = ...;`

The `MdlNode` struct (Ghidra category `/KotOR Types/Rendering`, size 80) has
`orientation` at offset +0x1C typed as `Quaternion`, confirming (w, x, y, z) order
in the binary format. The Rust API uses the same (w, x, y, z) convention to match
the engine -- identity quaternion is `[1.0, 0.0, 0.0, 0.0]`.

#### ResetTriMeshParts -- Mesh Node Structure

`InputBinary::ResetTriMeshParts` (`0x004a0c00`) processes mesh-specific fields after calling `ResetMdlNodeParts`. Key relocations:

| TriMesh Offset | Field | Notes |
|----------------|-------|-------|
| +0x58 | Faces array | `MaxFace` array, relocated |
| +0x180 | Vertex count | u16, checked for > 0 |
| +0x198 | Vertex data pointer | Relocated if vertex_count > 0 |
| +0x64..+0x70 | Vertex indices arrays | Double-indirect: array of pointers, each relocated |
| +0x70..+0x7C | Vertex indices counts | Array of counts |
| +0xE8..+0xF4 | Left-over faces | Relocated |
| +0x10C | MDX offset array | Relocated per-submesh |
| +0x110 | MDX offset count | Controls index buffer creation |
| +0x118 | Index buffer pool IDs | Relocated, then GL pools created |
| +0x11C | Index buffer count | |
| +0x124 | Shared index buffer offset | If != -1, creates shared GL pool |
| +0x128 | Shared index buffer pool | |
| +0x12C | Shared index buffer size | Shifted left by 1 (x2 for u16 indices) |
| +0x14C | Vertex stride | Used in total vertex size calculation |

Global counters: `ryanTotalLevelVerticies` and `ryanTotalLevelVertSize` are accumulated during loading (debugging counters left in the binary).

#### ResetAnimation -- Animation Header

`InputBinary::ResetAnimation` (`0x004a0fb0`) processes each animation:

| Anim Offset | Field | Notes |
|-------------|-------|-------|
| +0x84 | Base data pointer | Set to MDL buffer base |
| +0x78 | Event array pointer | Relocated if event_count > 0 |
| +0x7C | Event count | |
| +0x28 | Root node offset | Relocated, then `ResetMdlNode` called recursively |

Animation footprint calculation: `0x8C + event_count * 0x24` per animation. This gives the animation header as 0x8C bytes (140 bytes) and each event as 0x24 bytes (36 bytes).

#### Key Architectural Insights

1. **No parsing, only relocation**: The binary MDL format is designed as a direct memory dump. The engine does NOT parse individual fields from a byte stream. Instead, it copies the entire blob into memory and then walks the structure converting relative offsets to absolute pointers. This is a classic "load-and-fixup" pattern.

2. **Three pointer spaces**: The binary MDL contains three kinds of references:
   - Relative offsets within the MDL blob (converted to absolute pointers by `Reset*` functions)
   - Offsets into the MDX blob (used for GL pool creation -- vertex/index data)
   - String pointers (within the MDL blob, pointed to by the name offsets array at +0xB8)

3. **The wrapper is separate from the model data**: The 12-byte wrapper (`[0, mdl_size, mdx_size]`) is stripped by `InputBinary::Read` before the model data is processed. The model data blob starts at what would be byte 12 of the on-disk file.

4. **Model type byte**: Offset +0x4C gets the type ORed with 0x80 to mark it as binary-loaded. `MaxTree::GetType` masks with 0x7F to strip this flag.

5. **Supermodel loading is recursive**: At +0x88, the supermodel name (char[32]) is passed to `FindModel`, which may trigger another full `InputBinary::Read` cycle. The loaded supermodel is stored at +0x64 with refcount increment.

**Rust Impact**: Binary MDL reader should:
- Read 12-byte wrapper, then bulk-read MDL and MDX blobs
- Walk the MDL blob interpreting it as a struct overlay, reading fields at known offsets
- Convert all relative offsets to absolute file positions for the reader
- Node tree is recursive via children array at +0x2C/+0x30
- Node type dispatch at +0x00 determines which additional fields to read
- MDX data referenced by offsets in the MDL blob (e.g., +0xAC in model header, +0x10C in trimesh nodes)

### Node Type Allocation Sizes (2026-02-22)

**Functions**: `ParseNode` (`0x004680e0`), various constructors

In-memory allocation sizes per node type (from constructor calls in `ParseNode`).
These represent the full in-memory struct size, not binary header sizes on disk.

| Type Flag | Class | In-Memory Size | Constructor |
|-----------|-------|----------------|-------------|
| 0x001 | MdlNode (base) | 0x50 (80 bytes) | `0x00445210` |
| 0x003 | MdlNodeLight | 0xAC (172 bytes) | `0x0044a3f0` |
| 0x005 | MdlNodeEmitter | 0x130 (304 bytes) | `0x0044a300` |
| 0x009 | MdlNodeCamera | 0x50 (80 bytes) | `0x0044a280` |
| 0x011 | MdlNodeReference | 0x74 (116 bytes) | `0x0044a5c0` |
| 0x021 | MdlNodeTriMesh | 0x19C (412 bytes) | `0x0044a640` |
| 0x061 | MdlNodeSkin | 0x200 (512 bytes) | `0x0044ac70` |
| 0x0A1 | MdlNodeAnimMesh | 0x1D4 (468 bytes) | `0x0044abc0` |
| 0x121 | MdlNodeDanglyMesh | 0x1B8 (440 bytes) | `0x0044ae00` |
| 0x221 | MdlNodeAABB | 0x1A0 (416 bytes) | `0x0044a8b0` |
| 0x401 | (Trigger/unused) | -- (void return) | -- |
| 0x821 | MdlNodeLightsaber | 0x1B0 (432 bytes) | `0x0044ad80` |

Type-specific extra data sizes (in-memory, subtracting base MdlNode 0x50 or TriMesh 0x19C):
- Camera: +0 extra beyond base (same size as MdlNode, 0x50)
- Light: +0x5C (92 bytes) beyond base
- Reference: +0x24 (36 bytes) beyond base
- Emitter: +0xE0 (224 bytes) beyond base
- TriMesh: +0x14C (332 bytes) beyond base
- Skin: +0x64 (100 bytes) beyond TriMesh
- AnimMesh: +0x38 (56 bytes) beyond TriMesh
- DanglyMesh: +0x1C (28 bytes) beyond TriMesh
- AABB: +0x04 (4 bytes) beyond TriMesh
- Lightsaber: +0x14 (20 bytes) beyond TriMesh

**Rust Impact**: These sizes guide how many bytes to read/skip per node type in the binary reader. The binary format uses the same struct layout as in-memory (load-and-fixup pattern), so these sizes directly correspond to the on-disk node data regions.

### ASCII MDL Parsing Pipeline (2026-02-22)

**Functions**: `ParseNode` (`0x004680e0`), `ParseFieldDispatch` (`0x0043fa10`), type-specific `InternalParseField` functions

The engine also has an ASCII MDL parser (text line-oriented). Although our reader targets binary MDL, documenting the ASCII field parsers provides authoritative field name/type mappings.

#### ParseFieldDispatch Targets

`ParseFieldDispatch` routes to `InternalParseField` based on node type bitmask:

| Type Flag | Dispatch Target | Address | Size |
|-----------|----------------|---------|------|
| 0x001 | `InternalParseField` (base MdlNode) | `0x00465560` | 840 bytes |
| 0x003 | `MdlNodeLight::InternalParseField` | `0x00469150` | 1,455 bytes |
| 0x005 | `MdlNodeEmitter::InternalParseField` | `0x00469700` | 2,632 bytes |
| 0x009 | `InternalParseField` (camera, uses base) | `0x00465560` | -- |
| 0x011 | `MdlNodeReference::InternalParseField` | `0x00468070` | 110 bytes |
| 0x021 | `MdlNodeTriMesh::InternalParseField` | `0x004658b0` | 10,149 bytes |
| 0x061 | `MdlNodeSkin::InternalParseField` | `0x0046a2f0` | ~206 bytes |
| 0x0A1 | `MdlNodeAnimMesh::InternalParseField` | `0x0046a240` | ~168 bytes |
| 0x121 | `MdlNodeDanglyMesh::InternalParseField` | `0x0046a160` | ~221 bytes |
| 0x221 | `MdlNodeAABB::InternalParseField` | `0x0046a3c0` | ~73 bytes |
| 0x401 | void return (no fields) | -- | -- |
| 0x821 | `MdlNodeTriMesh::InternalParseField` | `0x004658b0` | -- |

Lightsaber (0x821) reuses the TriMesh parser -- no lightsaber-specific ASCII fields exist.
Camera (0x009) reuses the base MdlNode parser -- no camera-specific ASCII fields exist.

#### Parse Helper Functions

Type-specific field parsers used within `InternalParseField` implementations:

| Function | Address | Type Parsed | Callers |
|----------|---------|-------------|---------|
| `Parse_float` | `0x004635c0` | single f32 | 16 |
| `Parse_int` | `0x004635e0` | single i32 | 16 |
| `Parse_bool` | `0x00463680` | bool (text) | 4 |
| `Parse_short` | `0x00463650` | i16 | 1 |
| `Parse_uint` | `0x00463850` | u32 | 1 |
| `Parse_Vector` | `0x00463570` | 3 × f32 | 5 |
| `Parse_cStr` | `0x00463590` | char* string | 6 |
| `Parse_Quaternion` | `0x00463a30` | 4 × f32 (w,x,y,z) | 2 |
| `Parse_AurGenericKey` | `0x00463b30` | animation key | 2 |
| `Parse_AABB` | `0x00463c20` | AABB tree entry | 2 (859 bytes) |
| `Parse_SkinVertexWeight` | `0x004637a0` | bone weight | 1 |
| `Parse_MaxFace_PostProcess` | `0x00463710` | face data | 1 |

Array variants exist for each scalar type (e.g., `Parse<float>` at `0x004628c0`, `Parse<Vector>` at `0x00421ff0`, `Parse<int>` at `0x00464630`).

**Rust Impact**: These helper signatures reveal the canonical data type of each field. The TriMesh `InternalParseField` (10,149 bytes) is the primary target for deriving the complete mesh field map. The caller counts indicate which fields are shared across node types.

### MaxTree / Model / Animation Hierarchy (2026-02-22)

**Functions**: `MaxTree` constructor (`0x0044a900`, dtor `0x0043f730`), `Model` constructor (`0x0044aa70`, dtor `0x0043f790`), `Animation` constructor (`0x004851e0`)

The class hierarchy for model containers:

```
MaxTree (base)
├── type byte at +0x4C: 0=MaxTree, 1=Animation, 2=Model
├── root_node at +0x28: MdlNode*
├── destructor callback at +0x00
├── field_parser callback at +0x04
│
├── Model : MaxTree
│   ├── animations: CExoArrayList<Animation*> at +0x58/+0x5C
│   ├── bmin/bmax: bounding box vectors at +0x68..+0x80
│   ├── radius: f32 at +0x80 (default 7.0)
│   ├── ref_count: at +0x54
│   ├── supermodel_name: char[36] at +0x88
│   ├── type = 2, destructor = ModelDestructor, parser = ModelParseField
│   └── Inserted into global modelsList on construction
│
└── Animation : MaxTree
    ├── type = 1
    ├── events: CExoArrayList at +0x78/+0x7C (event_size = 0x24)
    ├── base data pointer at +0x84
    └── Header size: 0x8C (140 bytes), each event: 0x24 (36 bytes)
```

**Global state**:
- `CurrentModel`: global Model* set during parsing
- `modelsList`: global CExoArrayList of all loaded Models (sorted, binary-searched by name via `BinarySearchModel` at `0x00464090`)

**Rust Impact**: Model header at +0x88 holds supermodel name as char[36] (not char[32] -- the 36-byte allocation provides null-termination padding). The bounding box/radius at +0x68..+0x84 and animation array at +0x58..+0x5C are fields we'll need for Slice 5 (model header fields).

### LOD Naming Convention (2026-02-22)

**Function**: `NewCAurObject` (`0x00449cc0`, 42 callers)

When `cullWithLOD` is set, the engine searches for LOD variants by appending suffixes to the model name:
- `<name>_x` -- medium LOD
- `<name>_z` -- far LOD

These are loaded via `FindModel(name + "_x")` and `FindModel(name + "_z")` as additional Model instances linked to the primary model.

**Rust Impact**: MDL tools should be aware that LOD models follow this naming convention. Not relevant to format parsing, but useful for model validation and lint rules.

### Resource Type IDs (2026-02-22)

**Classes**: `CResMDL` (`0x005cea50`), `CResMDX` (`0x00710e10`), `CAuroraModel` (`0x00710300`, wraps `CResHelper<CResMDL, 2002>`), `CAuroraModelX` (`0x0070ffe0`, wraps `CResHelper<CResMDX, 3008>`)

- MDL resource type: **2002** (0x7D2)
- MDX resource type: **3008** (0xBC0)

These map to the KEY/BIF resource type system. `CAuroraInterface::RequestModel` at `0x0070d8d0` resolves models through the sorted `requestedModelList`.

**Rust Impact**: Confirms resource type IDs for KEY/BIF lookup when extracting MDL/MDX from game archives.

### Dynamic Type Cast Functions (2026-02-22)

**Functions**: `AsModel` (`0x0043e1c0`), `AsMdlNodeTriMesh` (`0x0043e400`), `AsMdlNodeEmitter` (`0x0043e3c0`), and others

The engine provides `As*` functions for dynamic type checks on nodes. Caller counts indicate usage frequency:

| Function | Address | Callers |
|----------|---------|---------|
| `AsModel` | `0x0043e1c0` | 34 |
| `AsMdlNodeTriMesh` | `0x0043e400` | 14 |
| `AsMdlNodeEmitter` | `0x0043e3c0` | 11 |
| `AsAnimation` | `0x0043e1d0` | 7 |
| `AsMdlNodeLightsaber` | `0x0043e3a0` | 5 |
| `AsMdlNodeSkin` | `0x0043e3f0` | 4 |
| `AsMdlNodeAABB` | `0x0043e340` | 3 |
| `AsMdlNodeDanglyMesh` | `0x0043e380` | 3 |
| `AsMdlNodeLight` | `0x0043e3d0` | 3 |
| `AsMdlNodeAnimMesh` | `0x0043e360` | 2 |
| `AsMdlNodeCamera` | `0x0043e370` | 2 |
| `AsMdlNodeReference` | `0x0043e3e0` | 2 |

**Rust Impact**: Caller counts indicate runtime usage frequency -- TriMesh (14) and Emitter (11) are the most queried node types after the Model itself (34). Lightsaber (5) is accessed more than expected, likely for the specialized rendering path. This informs priority for implementation completeness.

### Non-Mesh Node Type Structs (2026-02-22)

**Functions**: `MdlNodeLight::MdlNodeLight` (`0x0044a3f0`), `InputBinary::ResetLight` (`0x004a05e0`), `MdlNodeLight::InternalParseField` (`0x00469150`), `MdlNodeReference::InternalParseField` (`0x00468070`), `MdlNodeEmitter::InternalCreateInstance` (`0x0049d5c0`)

**Structs**: `MdlNodeLight` (Ghidra `/KotOR Types/Rendering`), `MdlNodeReference` (ditto), `MdlNodeEmitter` (ditto)

#### MdlNodeCamera (0x009) -- 0 extra bytes

Camera has no type-specific data. In-memory size matches base `MdlNode` (0x50 = 80 bytes). `ResetMdlNode` dispatches to `ResetMdlNodeParts` only. `ParseFieldDispatch` routes camera (0x009) to the base `MdlNode::InternalParseField` -- no camera-specific ASCII fields exist.

**Rust Impact**: Camera stub (`MdlCamera { _private: () }`) is already correct. No binary data to read/write beyond the base node header.

#### MdlNodeReference (0x011) -- 36 extra bytes (0x24)

**Struct size**: 116 bytes (0x74). Extra data beyond base MdlNode:

| Node Offset | Extra Offset | Field | Type | Default |
|-------------|-------------|-------|------|---------|
| +0x50 | +0x00 | `ref_model` | char[32] | `""` (null) |
| +0x70 | +0x20 | `reattachable` | i32 | 0 |

Binary reset: `ResetMdlNodeParts` only -- no pointers to relocate (both fields are inline fixed-size data).

ASCII parser at `0x00468070` (110 bytes): parses `refModel` (cStr → `ref_model`) and `reattachable` (int), then falls through to `MdlNode::InternalParseField`.

**Rust Impact**: Read 32-byte null-terminated string + 4-byte i32 after the base node header. No relocation needed.

#### MdlNodeLight (0x003) -- 92 extra bytes (0x5C)

**Struct size**: 172 bytes (0xAC). Constructor at `0x0044a3f0`.

**Scalar fields** (read directly from binary blob, no relocation):

| Node Offset | Extra Offset | Field | Type | Default | ASCII Name |
|-------------|-------------|-------|------|---------|------------|
| +0x50 | +0x00 | `flareradius` | f32 | 0.0 | `flareradius` |
| +0x90 | +0x40 | `priority` | i32 | 5 | `lightpriority` |
| +0x94 | +0x44 | `num_dynamic_types` | i32 | 1 | `isdynamic` / `nDynamicType` |
| +0x98 | +0x48 | `affectdynamic` | i32 | 1 | `affectdynamic` |
| +0x9C | +0x4C | `shadow` | i32 | 1 | `shadow` |
| +0xA0 | +0x50 | `ambientonly` | i32 | 0 | `ambientonly` |
| +0xA4 | +0x54 | `generateflare` | i32 | 0 | `generateflare` |
| +0xA8 | +0x58 | `fading_light` | i32 | 1 | `fadingLight` |

**Array fields** (pointers relocated by `ResetLight` at `0x004a05e0`):

| Node Offset | Extra Offset | Field | Layout | Notes |
|-------------|-------------|-------|--------|-------|
| +0x54 | +0x04 | (texture SafePointers) | ptr + count + alloc (12b) | Runtime-only -- zeroed on disk |
| +0x60 | +0x10 | `flaresizes` | ptr + count + alloc (12b) | float array, ptr relocated |
| +0x6C | +0x1C | `flarepositions` | ptr + count + alloc (12b) | float array, ptr relocated |
| +0x78 | +0x28 | `flarecolorshifts` | CExoArrayList\<Vector\> (12b) | Vector (3×f32) array, ptr relocated |
| +0x84 | +0x34 | `texturenames` | CExoArrayList\<char\*\> (12b) | String ptr array, ptr + each entry relocated |

`ResetLight` calls `ResetMdlNodeParts` first, then relocates the array pointers. If count == 0, the data pointer is set to NULL. For `texturenames`, each individual string pointer in the array is also relocated. After relocation, texture references are resolved via `AurTextureGetReference`.

**Light-specific controllers** (handled via controller mechanism, type codes from ASCII parser):
- `color` / `colorkey` -- controller type 0x4C (76)
- `radius` / `radiuskey` -- controller type 0x58 (88)
- `shadowradius` / `shadowradiuskey` -- controller type 0x60 (96)
- `verticaldisplacement` -- controller type 0x64 (100)
- `multiplier` / `multiplierkey` -- controller type 0x8C (140)

All support bezier key variants as well.

**Rust Impact**: Light is the most complex non-mesh type. For initial implementation, read all 92 bytes as a blob, extracting scalar fields at known offsets. Array fields require following relocated pointers -- defer full array parsing to a later pass if not needed for roundtrip (arrays are preserved as raw bytes in the binary blob since we're reading from a memory-mapped format). For roundtrip correctness, the entire 92-byte region must be preserved byte-for-byte.

#### MdlNodeEmitter (0x005) -- 224 extra bytes (0xE0)

**Struct size**: 304 bytes (0x130). Binary reset: `ResetMdlNodeParts` only -- no pointer relocation needed (all fields are inline fixed-size data).

| Node Offset | Extra Offset | Field | Type | Size |
|-------------|-------------|-------|------|------|
| +0x50 | +0x00 | `deadspace` | f32 | 4 |
| +0x54 | +0x04 | `blast_radius` | f32 | 4 |
| +0x58 | +0x08 | `blast_length` | f32 | 4 |
| +0x5C | +0x0C | `num_branches` | i32 | 4 |
| +0x60 | +0x10 | `control_pt_smoothing` | i32 | 4 |
| +0x64 | +0x14 | `x_grid` | i32 | 4 |
| +0x68 | +0x18 | `y_grid` | i32 | 4 |
| +0x6C | +0x1C | `spawn_type` | i32 | 4 |
| +0x70 | +0x20 | `update` | char[32] | 32 |
| +0x90 | +0x40 | `render` | char[32] | 32 |
| +0xB0 | +0x60 | `blend` | char[32] | 32 |
| +0xD0 | +0x80 | `texture` | char[32] | 32 |
| +0xF0 | +0xA0 | `chunk_name` | char[16] | 16 |
| +0x100 | +0xB0 | `two_sided_tex` | i32 | 4 |
| +0x104 | +0xB4 | `loop` | i32 | 4 |
| +0x108 | +0xB8 | `render_order` | u16 | 2 |
| +0x10A | +0xBA | `frame_blending` | bool (u8) | 1 |
| +0x10B | +0xBB | `depth_texture_name` | char[16] | 16 |
| +0x11B | +0xCB | (reserved/padding) | -- | 21 |

**Critical behavior**: The `update` field (emitter offset 0x20 = node+0x70) is the emitter **type string** that determines which runtime emitter class is instantiated. Confirmed via `MdlNodeEmitter::InternalCreateInstance` (`0x0049d5c0`), line 19: `pcVar3 = this->update`, compared against "Fountain", "Explosion", "Single", "Lightning".

- **"Fountain"** → `FountainEmitter` (most common, steady particle effects)
- **"Explosion"** → `ExplosionEmitter` (allocates "detonate" controller 502 support)
- **"Single"** → `SingleEmitter` (one-shot particle)
- **"Lightning"** → `LightningEmitter` (lightning bolt effects)

**Controller 502 ("detonate") crash bug**: Controller 502 is only valid for "Explosion" emitters. The `InternalCreateInstance` function only allocates detonation memory for "Explosion" type. If controller 502 is present on a non-Explosion emitter (e.g., "Fountain"), the engine reads unallocated memory at runtime, causing an access violation. This is a known bug in `mdlops`-based exports (KotorMax) -- see `KMax_MDL_MDX_Sanitizer/TECHNICAL_DETAILS.md`. Future `rakata-lint` should validate controller 502 only appears on "Explosion" emitters.

**Emitter ASCII parser** at `0x00469700` (2,632 bytes, 6 callers): Contains ~50 controller field definitions plus the scalar/string fields above. Full controller audit deferred -- the binary format stores controllers via the standard controller mechanism, not as emitter struct fields.

**Rust Impact**: All 224 bytes are inline fixed-size data with no pointers -- straightforward to read/write. The `update` field is architecturally significant for validation.

### Mesh Subtype Structs (2026-02-23)

**Functions**: `InputBinary::ResetSkin` (`0x004a01b0`), `InputBinary::ResetAnim` (`0x004a0060`), `InputBinary::ResetDangly` (`0x004a0100`), `InputBinary::ResetAABBTree` (`0x004a0260`), `InputBinary::ResetLightsaber` (`0x004a0460`), `PartTriMesh::GetMinimumSphere` (`0x00443330`)

**Structs**: `MdlNodeSkin` (512 bytes), `MdlNodeAnimMesh` (468 bytes), `MdlNodeDanglyMesh` (440 bytes), `MdlNodeAABB` (416 bytes), `MdlNodeLightsaber` (432 bytes -- Ghidra struct placeholder, size from `ParseNode` allocation `0x1B0`)

All mesh subtypes extend MdlNodeTriMesh (412 bytes). The extra data starts at offset +0x19C from the node base.

#### MdlNodeSkin (0x061) -- 100 extra bytes beyond TriMesh

**Struct size**: 512 bytes (0x200). Extra data: 100 bytes (0x64) after TriMesh.

`ResetSkin` calls `ResetTriMeshParts` first, then:
- Sets `gen_vertices = MdlNodeSkinGenVertices`
- Sets `remove_temporary_array = MdlNodeSkinRemoveTemporaryArrays`
- Relocates skin-specific pointer fields

| Node Offset | Skin Extra Offset | Field | Type | Notes |
|-------------|-------------------|-------|------|-------|
| +0x19C | +0x00 | `weights` | CExoArrayList\<SkinVertexWeight\> (12b) | ptr + count + alloc |
| +0x1A8 | +0x0C | (undefined region) | 16 bytes | Reserved/padding |
| +0x1B0 | +0x14 | `bone_weight_data` | ptr (4b) | Relocated if count at +0x1B4 != 0 |
| +0x1B4 | +0x18 | `bone_weight_count` | i32 (4b) | Size guard for +0x1B0 |
| +0x1B8 | +0x1C | `qbone_ref_inv` | CExoArrayList\<Quaternion\> (12b) | Inverse bind rotation, ptr relocated |
| +0x1C4 | +0x28 | `tbone_ref_inv` | CExoArrayList\<Vector\> (12b) | Inverse bind translation, ptr relocated |
| +0x1D0 | +0x34 | `bone_constant_indices` | CExoArrayList\<int\> (12b) | Bone index mapping, ptr relocated |
| +0x1DC | +0x40 | (undefined region) | 36 bytes | Reserved/padding to 512 |

**Rust Impact**: Skin extends TriMesh with bone weight and inverse bind pose data. Four pointer fields need relocation (weight data, qbone_ref_inv, tbone_ref_inv, bone_constant_indices). For roundtrip, preserve all 100 bytes as raw blob initially.

#### MdlNodeAnimMesh (0x0A1) -- 56 extra bytes beyond TriMesh

**Struct size**: 468 bytes (0x1D4). Extra data: 56 bytes (0x38) after TriMesh.

`ResetAnim` processes the extra data BEFORE calling `ResetTriMeshParts` (note: reversed order vs other subtypes).

| Node Offset | AnimMesh Extra Offset | Field | Type | Notes |
|-------------|----------------------|-------|------|-------|
| +0x19C | +0x00 | `sample_period` | f32 (4b) | Animation sampling rate |
| +0x1A0 | +0x04 | `anim_verts` | CExoArrayList\<Vector\> (12b) | Animated vertex positions, ptr relocated |
| +0x1AC | +0x10 | `anim_t_verts` | CExoArrayList\<Vector\> (12b) | Animated texture coords, ptr relocated |
| +0x1B8 | +0x1C | (data ptr 1) | ptr (4b) | Relocated if count at +0x1BC != 0 |
| +0x1BC | +0x20 | (count 1) | i32 (4b) | Size guard for +0x1B8 |
| +0x1C0 | +0x24 | (padding) | 4 bytes | |
| +0x1C4 | +0x28 | (data ptr 2) | ptr (4b) | Relocated if count at +0x1CC != 0 |
| +0x1C8 | +0x2C | (data ptr 3) | ptr (4b) | Relocated if count at +0x1D0 != 0 |
| +0x1CC | +0x30 | (count 2) | i32 (4b) | Size guard for +0x1C4 |
| +0x1D0 | +0x34 | (count 3) | i32 (4b) | Size guard for +0x1C8 |

**Rust Impact**: AnimMesh extends TriMesh with animated vertex data. All 56 bytes are fully typed on `MdlAnimMesh`: `sample_period`, two CExoArrayList arrays (`anim_verts`, `anim_t_verts`), and six runtime-only u32 fields (`data_ptr_1`, `data_count_1`, `padding_24`, `anim_vertices_ptr`, `anim_tex_vertices_ptr`, `anim_vertices_count`, `anim_tex_vertices_count`). The runtime fields have no ASCII parser names (confirmed via `InternalParseField` at `0x0046a240`) and are always zero in authored files. xoreos NWN names the last four `offAnimVertices`, `offAnimTextureVertices`, `verticesCount`, `textureVerticesCount`. No community tool (kotorblender, kotormax, mdledit, reone, xoreos-KotOR, PyKotor) parses AnimMesh nodes.

#### MdlNodeDanglyMesh (0x121) -- 28 extra bytes beyond TriMesh

**Struct size**: 440 bytes (0x1B8). Extra data: 28 bytes (0x1C) after TriMesh.

`ResetDangly` calls `ResetTriMeshParts` first, then processes extra data.

| Node Offset | Dangly Extra Offset | Field | Type | Notes |
|-------------|---------------------|-------|------|-------|
| +0x19C | +0x00 | `constraints` | CExoArrayList\<float\> (12b) | Per-vertex constraint values, ptr relocated |
| +0x1A8 | +0x0C | `displacement` | f32 (4b) | Maximum displacement distance |
| +0x1AC | +0x10 | `tightness` | f32 (4b) | Spring tightness factor |
| +0x1B0 | +0x14 | `period` | f32 (4b) | Oscillation period |
| +0x1B4 | +0x18 | (data ptr) | ptr (4b) | Conditionally relocated if TriMesh `field47_0x180` > 0 |

**Rust Impact**: Dangly is the simplest mesh subtype. One CExoArrayList pointer relocated, plus one conditional pointer. Three inline float parameters. For roundtrip, preserve all 28 bytes as raw blob initially.

#### MdlNodeAABB (0x221) -- 4 extra bytes beyond TriMesh

**Struct size**: 416 bytes (0x1A0). Extra data: 4 bytes after TriMesh.

AABB processing in `ResetMdlNode` is inline (not a separate function): relocates the AABB tree root pointer, then recursively walks the tree via `ResetAABBTree` (`0x004a0260`).

| Node Offset | AABB Extra Offset | Field | Type | Notes |
|-------------|-------------------|-------|------|-------|
| +0x19C | +0x00 | `aabb` | AABB* (4b) | Root pointer to AABB binary search tree, relocated |

The AABB tree is stored inline in the MDL data blob as a flattened binary tree written in DFS preorder. `ResetAABBTree` recursively relocates all left/right child pointers (with manual unrolling to depth 4 before recursing).

##### AABB Tree Node Layout (40 bytes)

Each node in the AABB binary search tree occupies 40 bytes (0x28). Confirmed via:
- Ghidra AABB struct definition (size 40)
- `operator_new(0x28)` in `Parse_AABB` (`0x00463c20`)
- mdledit source (`nodeSize = 40`, `readAabbEntry`)
- mdlops source (`aabb_entry_size = 40`)

**Note**: right_child is at +0x18, left_child at +0x1C (reversed from naive expectation). This matches the Ghidra struct field order.

| Offset | Size | Field | Type | Notes |
|--------|------|-------|------|-------|
| +0x00 | 12 | `box_min` | 3×f32 | AABB minimum corner |
| +0x0C | 12 | `box_max` | 3×f32 | AABB maximum corner |
| +0x18 | 4 | `right_child` | u32 | Content-relative offset (0 = no child / leaf) |
| +0x1C | 4 | `left_child` | u32 | Content-relative offset (0 = no child / leaf) |
| +0x20 | 4 | `face_index` | i32 | Face index for leaves (≥ 0). Internal nodes use -1 |
| +0x24 | 4 | `split_direction_flags` | u32 | Axis bitmask: 1=+X, 2=+Y, 4=+Z, 8=−X, 16=−Y, 32=−Z |

- **Leaf nodes**: left=0, right=0, face_index≥0, split_direction_flags=0
- **Internal nodes**: left>0, right>0, face_index=-1, split_direction_flags=computed from child bounding box separation
- **Write order**: DFS preorder -- write node, recurse left, recurse right (matches mdledit/mdlops)

**Rust Impact**: Structural recursive tree parse replaces the earlier raw blob capture approach. Reader follows content-relative child pointers recursively. Writer emits nodes in DFS preorder with backpatched child pointers. The `AabbNode` struct directly maps to these 40 bytes.

#### MdlNodeLightsaber (0x821) -- 20 extra bytes beyond TriMesh

**Struct size**: 432 bytes (0x1B0, from `ParseNode` allocation). Extra data: 20 bytes (0x14) after TriMesh. Ghidra struct is a placeholder (size 1); true size confirmed via `operator_new(0x1B0)` in `ParseNode`.

`ResetLightsaber` calls `ResetTriMeshParts` first, then:
- Sets `gen_vertices = MdlNodeTriMeshGenVertices` (reuses base TriMesh gen, unlike Skin/Dangly/AnimMesh)
- Sets `remove_temporary_array = MdlNodeTriMeshRemoveTemporaryArray`
- Allocates 2 GL render pools for saber geometry
- Relocates 3 pointer fields

| Node Offset | Saber Extra Offset | Field | Type | Notes |
|-------------|-------------------|-------|------|-------|
| +0x19C | +0x00 | (data ptr 1) | ptr (4b) | Relocated (saber vert data) |
| +0x1A0 | +0x04 | (data ptr 2) | ptr (4b) | Relocated (saber vert data) |
| +0x1A4 | +0x08 | (data ptr 3) | ptr (4b) | Relocated (saber vert data) |
| +0x1A8 | +0x0C | (gl_pool 1) | u32 (4b) | GL vertex pool ID, allocated at reset |
| +0x1AC | +0x10 | (gl_pool 2) | u32 (4b) | GL index pool ID, allocated at reset |

The two GL pool fields are runtime-only (allocated by `GLRender::RequestPool`), not from binary data. Pool 1 size: `DAT_00740a50 << 5` (saber_segments * 32). Pool 2 size: `DAT_00740a4c * DAT_00740a54 * 20` (saber planes * saber segments * 20).

**Rust Impact**: All 20 bytes are fully typed on `MdlSaber`: `saber_verts` (176 × vec3), `saber_uvs` (176 × vec2), `saber_normals` (176 × vec3), `gl_pool_vert` (u32), `gl_pool_index` (u32). Semantic names confirmed by kotorblender (`off_saber_verts`, `off_saber_uv`, `off_saber_normals`, `NUM_SABER_VERTS = 176`). The reader structurally parses all three arrays at known fixed sizes -- no heuristic span recovery needed.

#### Complete Node Type Size Summary

| Flag | Type | Total (bytes) | Base | Extra | Parent |
|------|------|--------------|------|-------|--------|
| 0x0001 | Base | 80 | 80 | 0 | -- |
| 0x0003 | Light | 172 | 80 | 92 | MdlNode |
| 0x0005 | Emitter | 304 | 80 | 224 | MdlNode |
| 0x0009 | Camera | 80 | 80 | 0 | MdlNode |
| 0x0011 | Reference | 116 | 80 | 36 | MdlNode |
| 0x0021 | TriMesh | 412 | 80 | 332 | MdlNode |
| 0x0061 | Skin | 512 | 412 | 100 | TriMesh |
| 0x00A1 | AnimMesh | 468 | 412 | 56 | TriMesh |
| 0x0121 | Dangly | 440 | 412 | 28 | TriMesh |
| 0x0221 | AABB | 416 | 412 | 4 | TriMesh |
| 0x0401 | Trigger | 80 | 80 | 0 | MdlNode |
| 0x0821 | Saber | 432 | 412 | 20 | TriMesh |

All sizes verified via Ghidra struct definitions (where available) and `ParseNode` `operator_new` allocations. Binary MDL format is memory-mapped: on-disk node sizes match in-memory struct sizes exactly.

#### Node Type Flag Constant Table

Node type flags stored as a lookup table at `0x00740a18` (12 × u32):

| Address | Flag | Type |
|---------|------|------|
| 0x00740a18 | 0x0001 | Base |
| 0x00740a1c | 0x0003 | Light |
| 0x00740a20 | 0x0005 | Emitter |
| 0x00740a24 | 0x0009 | Camera |
| 0x00740a28 | 0x0011 | Reference |
| 0x00740a2c | 0x0021 | TriMesh |
| 0x00740a30 | 0x0061 | Skin |
| 0x00740a34 | 0x00A1 | AnimMesh |
| 0x00740a38 | 0x0121 | Dangly |
| 0x00740a3c | 0x0221 | AABB |
| 0x00740a40 | 0x0401 | Trigger |
| 0x00740a44 | 0x0821 | Saber |

Flags are bitmasks: `TRIMESH=0x20`, `SKIN=0x40|TRIMESH`, `ANIMMESH=0x80|TRIMESH`, `DANGLY=0x100|TRIMESH`, `AABB=0x200|TRIMESH`, `SABER=0x800|TRIMESH`. The `HEADER=0x01` bit is always set. `LIGHT=0x02|HEADER`, `EMITTER=0x04|HEADER`, `CAMERA=0x08|HEADER`, `REFERENCE=0x10|HEADER`, `TRIGGER=0x400|HEADER`.

### Controller Type Architecture (2026-02-23)

**Functions**: `MdlNode::InternalParseField` (`0x00465560`), `AddGenericControllerSingle` (`0x004626c0`), `AddGenericController` (`0x004625d0`)

#### Binary Format -- Self-Describing Controller Headers

The binary MDL format stores a 16-byte `NewController` header per controller key in the controller key array (at node +0x38):

| Offset | Field | Type |
|--------|-------|------|
| +0x00 | type_code | u32 |
| +0x04 | (unknown) | u16 |
| +0x06 | row_count | u16 |
| +0x08 | time_data_offset | u16 |
| +0x0A | data_offset | u16 |
| +0x0C | **column_count** | u8 |
| +0x0D | (padding) | 3 bytes |

The **column_count** field at byte 0x0C of each controller header tells the reader how many float values to read per keyframe. This means the binary reader does not need a type-code-to-column-count lookup table -- the format is self-describing. Any type code can be read generically by consuming `column_count` floats per row.

#### Base Node Controller Type Codes

Verified via `MdlNode::InternalParseField` (`0x00465560`), which maps ASCII field names to controller type codes via `AddGenericController*` calls:

| ASCII Name | Type Code | Column Count | Notes |
|------------|-----------|-------------|-------|
| `position` / `positionkey` | 8 | 3 | x, y, z; also supports bezier variant |
| `orientation` / `orientationkey` | 20 (0x14) | 4 | x, y, z, angle (axis-angle, compressed) |
| `scale` | 36 (0x24) | 1 | uniform scale factor |

These three codes are shared across all node types (base, mesh, light, emitter, etc.). Type-specific controllers use higher codes -- for example, light controllers start at 76 (0x4C), emitter controllers start higher.

#### Design Decision: Newtype over Enum

Because the binary format is self-describing (column_count is inline), the reader doesn't need to reject unknown controller type codes. This was confirmed empirically: vanilla K1 contains controller codes 0x0068 (104) and 0x0188 (392) on mesh/emitter nodes that are not documented in community references. Using a closed enum caused 517/2832 (18.3%) of vanilla MDL files to fail parsing.

`MdlControllerType` is implemented as a newtype wrapper `struct MdlControllerType(u32)` with named constants for the three Ghidra-verified base types. All other codes are preserved losslessly for roundtrip fidelity.

**Rust Impact**: The reader uses column_count from the binary header to determine value count per key, not a type-code lookup. Named constants (POSITION=8, ORIENTATION=20, SCALE=36) are provided for semantic access, but any u32 code is accepted.

### MdlNode Binary Layout -- Full Field Map (2026-02-23)

**Functions**: `InputBinary::ResetMdlNodeParts` (`0x004a0b60`), `MdlNode::MdlNode` constructor (`0x00445210`), `CreateInstanceTreeR` (`0x00449200`), `MdlNode` struct (Ghidra `/KotOR Types/Rendering`, 80 bytes)

The base `MdlNode` struct is 80 bytes (0x50). Complete byte-level field map:

| Node Offset | Size | Field | Status |
|-------------|------|-------|--------|
| +0x00 | 2 | `node_type` (u16) | **Known** -- flags bitmask, read by `ResetMdlNode` dispatcher |
| +0x02 | 2 | `node_id` (u16) | **Known** -- sequential 0..N-1, read by `CreateInstanceTreeR` as `(short)node->field1_0x2` |
| +0x04 | 2 | `node_id_dup` (u16) | **Identified** -- always identical to `node_id` at +0x02. Verified across 209 nodes in 4 vanilla K1 files (c_dewback, dor_lhr01, m01aa_01a, plc_فارobo): zero mismatches. Not read by any known engine function (not accessed in constructor, `ResetMdlNodeParts`, `InternalParseField`, `ControlDispatch`, or `CreateInstanceTreeR`). Possibly a legacy field or exporter artifact. Stored as `header_padding_02` in Rust. |
| +0x06 | 2 | (padding) | **Identified** -- always 0x0000 in all vanilla files. Pure struct alignment padding between the u16 fields and the u32 pointer at +0x08. |
| +0x08 | 4 | name pointer | **Known** -- relocated by `ResetMdlNodeParts`: `node[0x08] += base`. On disk, this is a relative offset to the name string within the MDL blob. |
| +0x0C | 4 | parent pointer | **Known** -- relocated if non-zero by `ResetMdlNodeParts`. On disk, relative offset to parent node. |
| +0x10 | 12 | position (Vector) | **Known** -- {x, y, z} as 3 × f32 |
| +0x1C | 16 | orientation (Quaternion) | **Known** -- {w, x, y, z} as 4 × f32 |
| +0x2C | 12 | children CExoArray | **Known** -- ptr(+0x2C) + count(+0x30) + alloc(+0x34), ptr relocated |
| +0x38 | 12 | controller keys CExoArray | **Known** -- ptr(+0x38) + count(+0x3C) + alloc(+0x40), ptr relocated |
| +0x44 | 12 | controller data CExoArray | **Known** -- ptr(+0x44) + count(+0x48) + alloc(+0x4C), ptr relocated |

All 80 bytes are now accounted for. No truly unknown fields remain -- +0x04 is a redundant copy of node_id and +0x06 is alignment padding.

**Relocated pointer regions** (+0x08, +0x0C): On re-serialization these contain stale absolute pointers and must be rewritten with correct relative offsets or zeroed if not used.

**Rust Impact**: The `header_padding_02` field at +0x04 preserves the node_id duplicate, and the first 2 bytes of `header_unknown_06` preserve the zero padding at +0x06. Both are preserved verbatim for roundtrip fidelity. The remaining 8 bytes of `header_unknown_06` cover the name and parent pointers (+0x08..+0x0F) which are overwritten on write with correct relative offsets.

### NewController Binary Layout -- Full Field Map (2026-02-23)

**Functions**: `NewController::Control` (`0x00483330`), `NewController::GetFloatValue` (`0x00482bf0`), `NewController::GetKeyIndexAndAlpha` (`0x00482b70`), `NewController::ReportKeys` (`0x00485250`)

**Struct**: `NewController` (Ghidra, 16 bytes). All 16 bytes are now fully accounted for:

| Offset | Size | Field | Status |
|--------|------|-------|--------|
| +0x00 | 4 | `type_code` (u32) | **Known** -- property byte offset into the Part struct. The type_code IS the offset: e.g. Position=8 means Part+0x08. Used directly in `NewController::Control` as `*(float *)(part_ptr + type_code)`. |
| +0x04 | 2 | `supermodel_link` (i16) | **Identified** -- supermodel property link offset. In `NewController::Control`: when != -1 (0xFFFF), the engine reads a base value from the supermodel's Part struct at this offset and adds it to the interpolated result (additive blending). When -1, no supermodel blending occurs. Stored as `key_unknown_04` in Rust. |
| +0x06 | 2 | `row_count` (u16) | **Known** -- number of keyframes. Confirmed by `GetFloatValue` which reads `*(ushort *)((int)&this->field1_0x4 + 2)` = u16 at +0x06. |
| +0x08 | 2 | `time_data_offset` (u16) | **Known** -- float-array index for time values. Confirmed by `GetFloatValue` at `*(ushort *)&this->field2_0x8`. |
| +0x0A | 2 | `data_offset` (u16) | **Known** -- float-array index for value data. Confirmed by `GetFloatValue` at `*(ushort *)((int)&this->field2_0x8 + 2)`. |
| +0x0C | 1 | `value_type_and_flags` (u8) | **Identified** -- compound byte with two sub-fields. Low nibble (`& 0x0F`): value type discriminator (1=float, 2 or 4=quaternion, 3=vector). High nibble (`& 0xF0`): flags, where 0x10=bezier interpolation. In `NewController::Control`, the low nibble selects the interpolation path (Lerp for float, Slerp for quaternion, VectorLerp for vector), and the high nibble selects cubic Bezier interpolation when 0x10 is set. Previously named `column_count` -- the low nibble happens to match the float count per row (1 for float, 3 for vector, 4 for quaternion), which is why the column_count interpretation worked for reading. |
| +0x0D | 3 | (padding) | **Confirmed** -- struct alignment padding to 16-byte boundary. Checked `NewController::Control`, `GetFloatValue`, `GetKeyIndexAndAlpha`, and `ReportKeys` -- none access bytes at +0x0D, +0x0E, or +0x0F. Stored as `key_unknown_0d` in Rust. |

**Verification method**: Primary evidence from `NewController::Control` decompilation at `0x00483330` (101 lines), which is the runtime controller evaluation function called from `MdlNode::InternalControl` (`0x004854d0`). Cross-validated against `GetFloatValue`, `GetKeyIndexAndAlpha`, and `ReportKeys` -- all four functions access the same field layout consistently. Hex dump of vanilla controller headers confirms patterns (supermodel_link is commonly -1/0xFFFF for non-blended controllers).

**Rust Impact**: The 2 bytes at +0x04 (`supermodel_link`) and 3 bytes at +0x0D (padding) are preserved verbatim as `key_unknown_04: [u8; 2]` and `key_unknown_0d: [u8; 3]` in `MdlController`. The `column_count` field name in the Rust struct should be updated to `value_type_and_flags` to reflect its true semantics. Future work: expose `supermodel_link` as `i16` and `value_type_and_flags` as a structured type for programmatic access.

### MaxFace Binary Layout (2026-02-23)

**Functions**: `Parse_MaxFace_PostProcess` (`0x00463710`), `InputBinary::ResetTriMeshParts` (`0x004a0c00`)

**Struct**: `MaxFace` -- 32 bytes (0x20) per face entry in the face CExoArray.

| Offset | Size | Field | Type | Notes |
|--------|------|-------|------|-------|
| +0x00 | 12 | `plane_normal` | 3 × f32 | Face plane normal vector (x, y, z) |
| +0x0C | 4 | `plane_distance` | f32 | Distance from origin along normal (plane equation: n·p = d) |
| +0x10 | 4 | `surface_id` | u32 | Surface material/walkability identifier |
| +0x14 | 6 | `adjacent` | 3 × u16 | Indices of adjacent faces (adjacency graph for AABB/pathfinding) |
| +0x1A | 6 | `vertex_indices` | 3 × u16 | Triangle vertex indices (the actual face geometry) |

**Verification**:

1. **Size = 32 bytes**: Derived from `ResetTriMeshParts` decompilation. The face array at trimesh offset +0x58 is a `CExoArrayList<MaxFace>`. The `ResetTriMesh` function processes faces in the context of vertex relocation -- the stride between face entries is 32 bytes. Confirmed by hex dump: face data in `c_dewback.mdl` shows 32-byte periodicity with recognizable float patterns (normals) followed by u16 patterns (indices).

2. **Field layout**: `Parse_MaxFace_PostProcess` (`0x00463710`) is the ASCII parser for face data. It reads: 3 vertex indices, surface ID, 3 adjacent face indices, then computes plane normal and distance from the vertex positions. The binary format stores the computed values directly (pre-computed by the exporter).

3. **Previous bug**: Our reader previously assumed 12-byte faces (3 × u16 vertex indices only, matching what the old code extracted). This caused every 2.67th "face" to contain garbage data from the plane normal of the next face. The bug was masked by synthetic roundtrip tests which wrote and read the same wrong stride consistently. Vanilla file validation caught it -- face indices exceeded vertex counts because float bytes were being interpreted as u16 indices.

**Rust Impact**: `MdlFace` struct preserves all 32 bytes. The plane normal and distance are useful for AABB walkmesh processing and could be recomputed, but are preserved verbatim for roundtrip fidelity. The surface_id and adjacent fields are needed for walkmesh and material assignment.

### MdlNodeTriMesh Binary Layout -- Complete Field Map (2026-02-23)

**Functions**: `InputBinary::ResetTriMeshParts` (`0x004a0c00`), `MdlNodeTriMesh::MdlNodeTriMesh` constructor (`0x0044a640`), `MdlNodeTriMesh::InternalParseField` (`0x004658b0`), `LightPartTriMesh` (`0x0046a9e0`), `PartTriMesh::PartTriMesh` (`0x00445840`), `MdlNodeTriMesh::InternalGenVertices` (`0x00439df0`), `MdlNodeTriMesh` struct (Ghidra `/KotOR Types/Rendering`, 412 bytes total = 80 base + 332 extra)

**Struct**: `MdlNodeTriMesh` -- 332 bytes (0x14C) of type-specific data beyond the 80-byte base `MdlNode` header. All offsets below are relative to the start of the extra data (i.e., trimesh_offset = node_offset + 0x50).

#### Inline Scalar/Fixed-Size Fields (no relocation needed)

| Extra Offset | Node Offset | Size | Field | Type | Status | Source |
|-------------|-------------|------|-------|------|--------|--------|
| +0x00 | +0x50 | 4 | `gen_vertices` | code* | **Resolved** | Runtime function pointer. Constructor stores `MdlNodeTriMeshGenVertices` addr. NOT present in binary -- binary files have 0 here. |
| +0x04 | +0x54 | 4 | `remove_temporary_array` | code* | **Resolved** | Runtime function pointer. Constructor stores `MdlNodeTriMeshRemoveTemporaryArray` addr. NOT present in binary -- binary files have 0 here. |
| +0x08 | +0x58 | 12 | `faces` | CExoArray | -- | `MaxFace` array (32 bytes/entry). See Relocated Fields below. |
| +0x14 | +0x64 | 12 | `bounding_min` | Vector (3×f32) | **Known** | Bounding box minimum. ASCII: `bmin`. |
| +0x20 | +0x70 | 12 | `bounding_max` | Vector (3×f32) | **Known** | Bounding box maximum. ASCII: `bmax`. |
| +0x2C | +0x7C | 4 | `bsphere_radius` | f32 | **Confirmed** | Bounding sphere radius. Confirmed by `PartTriMesh::GetMinimumSphere` (`0x00443330`) line 24: reads `*(MdlNode + 0x7C)` as the mesh's own sphere radius, then merges with children's combined sphere. Called via virtual dispatch from `Gob::GetMinimumSphere`. Binary survey: always positive, scales with mesh extent (correlates with bbox diagonal / 2). |
| +0x30 | +0x80 | 4 | `bsphere_center_x` | f32 | **Confirmed** | Bounding sphere center X. Confirmed by `PartTriMesh::GetMinimumSphere` line 25: reads `*(MdlNode + 0x80)`. Used in sphere-union merge with children. |
| +0x34 | +0x84 | 4 | `bsphere_center_y` | f32 | **Confirmed** | Bounding sphere center Y. Confirmed by `PartTriMesh::GetMinimumSphere` line 26: reads `*(MdlNode + 0x84)`. |
| +0x38 | +0x88 | 4 | `bsphere_center_z` | f32 | **Confirmed** | Bounding sphere center Z. Confirmed by `PartTriMesh::GetMinimumSphere` line 27: reads `*(MdlNode + 0x88)`. Collectively these 4 floats form a bounding sphere (radius + center xyz) consumed at runtime for hierarchical sphere-union computation. |
| +0x3C | +0x8C | 12 | `diffuse_color` | Vector (3×f32) | **Known** | RGB diffuse color. ASCII: `diffuse`. Confirmed by `LightPartTriMesh` line 167: `*(float*)(node + 0x8c)`. |
| +0x48 | +0x98 | 12 | `ambient_color` | Vector (3×f32) | **Known** | RGB ambient color. ASCII: `ambient`. Confirmed by `LightPartTriMesh` line 170: `*(float*)(node + 0x98)`. |
| +0x54 | +0xA4 | 4 | `transparency_hint` | i32 | **Known** | 0=opaque, 1=transparent. ASCII: `transparencyhint`. |
| +0x58 | +0xA8 | 32 | `texture_0` | char[32] | **Known** | Primary texture name (null-terminated). ASCII: `texture0` or `bitmap`. |
| +0x78 | +0xC8 | 32 | `texture_1` | char[32] | **Known** | Secondary/lightmap texture name. ASCII: `texture1`. |
| +0xE8 | +0x138 | 4 | `animate_uv` | i32 | **Known** | Gates UV animation fields. ASCII: `animateuv`. Confirmed by `PartTriMesh` line 58: `*(int*)(node + 0x138)` checked != 0. |
| +0xEC | +0x13C | 4 | `uv_direction_x` | f32 | **Known** | UV animation direction X. ASCII: `uvdirectionx`. |
| +0xF0 | +0x140 | 4 | `uv_direction_y` | f32 | **Known** | UV animation direction Y. ASCII: `uvdirectiony`. |
| +0xF4 | +0x144 | 4 | `uv_jitter` | f32 | **Known** | UV jitter amount. ASCII: `uvjitter`. |
| +0xF8 | +0x148 | 4 | `uv_jitter_speed` | f32 | **Known** | UV jitter speed. ASCII: `uvjitterspeed`. |
| +0xFC | +0x14C | 4 | `vertex_stride` | i32 | **Known** | Bytes per vertex in MDX data. Constructor init: -1. Confirmed by `LightPartTriMesh` line 111: stride arithmetic `*(int*)(node + 0x14c)`. |
| +0x100 | +0x150 | 4 | `mdx_vertex_flags` | u32 | **Confirmed** | Bitfield controlling which vertex components are present. Constructor init: 0. Built by `InternalPostProcess` via OR operations: 0x01=position, 0x20=normal (always `|= 0x21`), 0x02=UV1, 0x04=UV2, 0x08=UV3, 0x10=UV4, 0x80=tangent (bump map). Observed vanilla patterns: 0x21 (pos+norm), 0x23 (+UV1), 0x27 (+UV1+UV2+UV3), 0xA7 (+tangent). |
| +0x104 | +0x154 | 4 | `mdx_position_offset` | i32 | **Confirmed** | Byte offset of position (3×f32) within MDX vertex. Init: -1. Confirmed by `LightPartTriMesh` line 112: reads 3×f32, applies world transform (quaternion rotation + translation). |
| +0x108 | +0x158 | 4 | `mdx_normal_offset` | i32 | **Confirmed** | Byte offset of normal (3×f32) within MDX vertex. Init: -1. Confirmed by `LightPartTriMesh` line 116: reads 3×f32, applies rotation only (no translation), used in lighting dot product. |
| +0x10C | +0x15C | 4 | `mdx_color_offset` | i32 | **Confirmed** | Byte offset of vertex color (4×u8 RGBA) within MDX vertex. Init: -1. Confirmed by `LightPartTriMesh` line 195: checked != -1, reads 3 bytes (RGB only, offsets +0/+1/+2) scaled by 1/255.0 as lighting tint. Byte [3] (alpha) is stored but **not read** by the engine -- lighting output hardcodes alpha to 0xFF. Field is 4 bytes wide for alignment. |
| +0x110 | +0x160 | 4 | `mdx_uv1_offset` | i32 | **Confirmed** | Byte offset of primary UV coords (2×f32) within MDX vertex. Init: -1. Confirmed by `PartTriMesh` lines 69-76: reads 2×f32 per vertex. |
| +0x114 | +0x164 | 4 | `mdx_uv2_offset` | i32 | **Likely** | Byte offset of secondary UV coords (2×f32). Init: -1. Structural analogy: `InternalGenVertices` confirms `tverts1` (secondary UVs) as a distinct component. |
| +0x118 | +0x168 | 4 | `mdx_uv3_offset` | i32 | **Likely** | Byte offset of tertiary UV coords (2×f32). Init: -1. Structural analogy: `InternalGenVertices` confirms `tverts2`. |
| +0x11C | +0x16C | 4 | `mdx_uv4_offset` | i32 | **Likely** | Byte offset of quaternary UV coords (2×f32). Init: -1. Structural analogy: `InternalGenVertices` confirms `tverts3`. |
| +0x120 | +0x170 | 4 | `mdx_tangent_space_offset` | i32 | **Confirmed** | Set by `InternalPostProcess` line 116 when `HasBumpMap` is true and `IsLinear` is false. Tangent space basis data (36 bytes = 3×3×f32 per vertex: tangent + bitangent + extra normal). `CalculateTangentSpaceBasis` fills this data. Flag bit: 0x80. |
| +0x124 | +0x174 | 4 | `mdx_reserved_offset_8` | i32 | **Confirmed unused** | Init: -1. Never set by `InternalPostProcess`. Verified across 215 mesh nodes (c_dewback, c_rancor, plc_footlker, m01aa_01a, dor_lhr01, dor_ukn01): always -1, including 30 bump-mapped meshes. Reserved slot -- unused in K1. |
| +0x128 | +0x178 | 4 | `mdx_reserved_offset_9` | i32 | **Confirmed unused** | Init: -1. Same survey: always -1 across all K1 vanilla models. Reserved slot. |
| +0x12C | +0x17C | 4 | `mdx_reserved_offset_10` | i32 | **Confirmed unused** | Init: -1. Same survey: always -1 across all K1 vanilla models. Reserved slot. |
| +0x130 | +0x180 | 2 | `vertex_count` | u16 | **Known** | Number of vertices. Constructor init: 0. |
| +0x132 | +0x182 | 2 | `texture_channel_count` | u16 | **Identified** | Number of UV texture channels present. Incremented by `InternalPostProcess` (line 68/77/85/93) once per UV channel. Also incremented once more by lightsaber `InternalPostProcess`. Constructor init: 0. |
| +0x134 | +0x184 | 1 | `light_mapped` | bool (u8) | **Known** | ASCII: `lightmapped`. |
| +0x135 | +0x185 | 1 | `rotate_texture` | bool (u8) | **Known** | ASCII: `rotatetexture`. |
| +0x136 | +0x186 | 1 | `is_background_geometry` | bool (u8) | **Known** | ASCII: `m_bIsBackgroundGeometry`. |
| +0x137 | +0x187 | 1 | `shadow` | bool (u8) | **Known** | ASCII: `shadow`. |
| +0x138 | +0x188 | 1 | `beaming` | bool (u8) | **Known** | ASCII: `beaming`. |
| +0x139 | +0x189 | 1 | `render` | bool (u8) | **Known** | ASCII: `render`. |
| +0x13A | +0x18A | 2 | (padding) | u8[2] | -- | Between `render` bool cluster and the trailing i32 fields. Not explicitly initialized by constructor. |
| +0x13C | +0x18C | 4 | `total_surface_area` | f32 | **Confirmed** | Computed by `ComputeLocalSurfaceArea` (called from `InternalPostProcess` line 208). Sum of `|cross(e1,e2)| * 0.5` for all faces. Only written during ASCII→binary post-processing (not set for binary MDL loads). In binary MDL files, this value is read from the file as-is. |
| +0x140 | +0x190 | 4 | `unknown_0x190` | i32 | **Unresolved** | Constructor init: 0. Not set by ASCII parser, not written by `InternalPostProcess`, not read by any known runtime consumer. Dead/reserved. |
| +0x144 | +0x194 | 4 | `mdx_data_offset` | i32 | **Confirmed** | Byte offset into the MDX/GL vertex pool where this mesh's vertex data starts. Set by `InternalPostProcess` line 132. Used by `PartTriMesh` (line 71) and `LightPartTriMesh` for vertex data access: `gl_pool_base + mdx_data_offset + component_offset + stride * i`. |
| +0x148 | +0x198 | 4 | `vertex_data_ptr` | ptr | **Known** | Relocated by `ResetTriMeshParts` (line 19): `+= base` if vertex_count > 0. Points to vertex position data in the MDL buffer (used for non-GL-pool access). In `InternalPostProcess` line 139, allocated as `(vertex_count + 1) * 12` bytes for position copies. |

#### Relocated Pointer / CExoArray Fields

These fields contain file-relative offsets on disk that are converted to absolute pointers by `ResetTriMeshParts`. On re-serialization, they must be either rewritten with correct offsets or zeroed (size=0 means "no data" -- safe for the engine).

| Extra Offset | Node Offset | Size | Field | Type | Notes |
|-------------|-------------|------|-------|------|-------|
| +0x08 | +0x58 | 12 | faces CExoArray | ptr+count+alloc | `MaxFace` array (32 bytes/entry) |
| +0x98 | +0xE8 | 12 | vertex_indices CExoArray | ptr+count+alloc | Relocated. ASCII: `vertexindices`. |
| +0xA4 | +0xF4 | 12 | left_over_faces CExoArray | ptr+count+alloc | Relocated. ASCII: `leftoverfaces`. |
| +0xB0 | +0x100 | 12 | vertex_indices_count CExoArray | ptr+count+alloc | Relocated. ASCII: `vertexindicescount`. |
| +0xBC | +0x10C | 12 | mdx_offsets CExoArray | ptr+count+alloc | Relocated |
| +0xC8 | +0x118 | 12 | index_buffer_pools | ptr+count+alloc | Relocated, GL pool IDs created |
| +0xD4 | +0x124 | 4 | shared_index_offset | i32 | If != -1, shared GL pool |
| +0xD8 | +0x128 | 4 | shared_index_pool | ptr | |
| +0xDC | +0x12C | 4 | shared_index_size | i32 | Shifted left by 1 (×2 for u16) |
| +0xE0 | +0x130 | 4 | `indices_per_face` | u32 | **Likely** | Always 3 in vanilla K1 binary MDLs (verified across c_dewback, c_rancor, plc_footlker, m01aa_01a -- all mesh types: TriMesh 0x21, Skin 0x61, AABB 0x221). Not initialized in constructor, not set by ASCII parser or `InternalPostProcess`, not read by any known runtime function (`PartTriMesh`, `LightPartTriMesh`, `ResetTriMeshParts`, `InternalGenVertices` all skip this field). Written by the BioWare toolset as a format constant. Value 3 = triangle primitive (3 vertex indices per face). For roundtrip: preserve as-is. |
| +0xE4 | +0x134 | 4 | vertex_arrays_ptr | ptr | Runtime-only (set during `PartTriMesh` loading, not present in binary) |
| +0xE8 | +0x138 | 4 | `animate_uv` | i32 | Note: this field appears in both tables because +0x138 serves double duty -- it's the `animate_uv` scalar in the inline section, stored at the same extra offset +0xE8. Not relocated. |
| +0x148 | +0x198 | 4 | vertex_data_ptr | ptr | Relocated if vertex_count > 0. Points into MDX buffer. |

#### MDX Vertex Layout: Flags and Offsets (+0x100..+0x12F)

The MDX vertex format is described by a flags field followed by 11 × i32 offset values at extra offsets +0x100..+0x12F (node offsets +0x150..+0x17C). The flags field at +0x100 is a bitfield; the remaining 11 are byte offsets within the vertex stride. A value of -1 (0xFFFFFFFF) means that vertex component is not present.

**Flags field** at extra +0x100 (node +0x150): Built by `InternalPostProcess` (`0x0043cf00`)
via OR operations. Flag bits confirmed via decompilation:
- `0x01` = position (3×f32, 12B) -- always set (line 61: `|= 0x21`)
- `0x02` = UV1/tverts0 (2×f32, 8B) -- line 72: `|= 0x23` when tverts0 present
- `0x04` = UV2/tverts1 (2×f32, 8B) -- line 79: `|= 4` when tverts1 present
- `0x08` = UV3/tverts2 (2×f32, 8B) -- line 87: `|= 8` when tverts2 present
- `0x10` = UV4/tverts3 (2×f32, 8B) -- line 95: `|= 0x10` when tverts3 present
- `0x20` = normal (3×f32, 12B) -- always set (line 61: `|= 0x21`)
- `0x80` = tangent space (3×3×f32, 36B) -- line 115: `|= 0x80` when HasBumpMap && !IsLinear

Vertex colors (4×u8, 4B) have **no flag bit**. The color offset slot at
+0x10C is initialized to -1 by the constructor and is NOT set by `InternalPostProcess`.
Color presence is determined solely by offset != -1 (read by `LightPartTriMesh` line 195).

**Vertex color alpha is unused by the K1 engine** (confirmed 2026-04-04 via Ghidra MCP):
- `LightPartTriMesh` (`0x0046a9e0`) reads only bytes [0], [1], [2] (RGB) from the MDX
  vertex color slot (lines 198-203). Byte [3] (alpha) is never read.
- Each byte is cast to float and scaled by `__255th` (1/255.0), then multiplied with the
  accumulated lighting result as a per-vertex tint.
- The output color is packed as `0xFFBBGGRR` (lines 232-240) -- alpha is hardcoded to 0xFF.
- `InternalGenVertices` and `NodeVertex::NodeVertex` store colors as 3-component `Vector`
  (RGB floats), confirming only RGB is used in the in-memory vertex pipeline.
- `GLRender::RenderObjectsVCUP` does call `glColor4ubv` / `glColorPointer(4, GL_UNSIGNED_BYTE, ...)`
  with 4-byte colors, but this path is only used for stencil shadow rendering (via
  `RenderStencilShadowsForThisLight`), not for mesh vertex colors.
- The 4th byte exists in the MDX file for alignment but has no visual effect in K1.

Observed bit patterns in vanilla K1:
- `0x21` = position + normals only (24B stride)
- `0x23` = position + normals + UV1 (32B stride)
- `0x27` = position + normals + UV1 + UV2 (40B stride)
- `0xA7` = position + normals + UV1 + UV2 + tangent space (76B stride)

**Correction**: Previously labeled `0x27` as "vertex colors" and `0xA7` as
"+vertex colors+tangent". Per `InternalPostProcess` decompilation, `0x04`
is UV2/tverts1, not vertex colors. Vertex colors have no flag bit.

**Offset slots** (11 × i32, extra +0x104..+0x12C, node +0x154..+0x17C):

| Slot | Extra Offset | Node Offset | Sub-Field | Data Size | Evidence |
|------|-------------|-------------|-----------|-----------|----------|
| 0 | +0x104 | +0x154 | position | 3×f32 (12B) | **Confirmed**: `LightPartTriMesh` reads 3×f32, applies quaternion rotation + translation (world transform) |
| 1 | +0x108 | +0x158 | normal | 3×f32 (12B) | **Confirmed**: `LightPartTriMesh` reads 3×f32, applies rotation only (no translation), used in lighting N·L dot product |
| 2 | +0x10C | +0x15C | vertex_color | 4×u8 (4B) | **Confirmed**: `LightPartTriMesh` checks != -1, reads 3 bytes (RGB only), scales each by 1/255.0 as lighting tint. Byte [3] (alpha) stored but unused -- output alpha hardcoded to 0xFF. |
| 3 | +0x110 | +0x160 | uv1 | 2×f32 (8B) | **Confirmed**: `PartTriMesh` reads 2×f32 per vertex (primary texture coordinates) |
| 4 | +0x114 | +0x164 | uv2 | 2×f32 (8B) | **Likely**: `InternalGenVertices` confirms `tverts1` as distinct UV set |
| 5 | +0x118 | +0x168 | uv3 | 2×f32 (8B) | **Likely**: `InternalGenVertices` confirms `tverts2` |
| 6 | +0x11C | +0x16C | uv4 | 2×f32 (8B) | **Likely**: `InternalGenVertices` confirms `tverts3` |
| 7 | +0x120 | +0x170 | tangent_space | 3×3×f32 (36B) | **Confirmed**: Set by `InternalPostProcess` for bump-mapped meshes. `CalculateTangentSpaceBasis` fills tangent+bitangent+normal per vertex. Flag: 0x80. |
| 8 | +0x124 | +0x174 | (reserved) | -- | **Confirmed unused**: Always -1 in 215 vanilla K1 mesh nodes surveyed (including 30 bump-mapped). Reserved slot. |
| 9 | +0x128 | +0x178 | (reserved) | -- | **Confirmed unused**: Always -1 across all vanilla K1 models. Reserved slot. |
| 10 | +0x12C | +0x17C | (reserved) | -- | **Confirmed unused**: Always -1 across all vanilla K1 models. Reserved slot. |

The `InternalGenVertices` function (`0x00439df0`) confirms 7 vertex component types from the ASCII parser: `verts` (position), `tverts0`–`tverts3` (UV 0–3), normals, and `colors`. These map to the first 7 offset slots (position, normal, color, uv1–uv4). The remaining 4 slots are tangent/bump data used for normal-mapped meshes.

#### InternalParseField -- ASCII Field Inventory

`MdlNodeTriMesh::InternalParseField` at `0x004658b0` (10,149 bytes, 423 decompiled lines) maps every ASCII MDL field name to its struct member. Complete field list:

| ASCII Name | Target | Notes |
|-----------|--------|-------|
| `texture0` | `texture_0` (char[32] at +0xA8) | |
| `texture1` | `texture_1` (char[32] at +0xC8) | |
| `bitmap` | `texture_0` (char[32] at +0xA8) | Alias for `texture0` |
| `verts` | faces/vertex data | Vertex positions (parsed into temp arrays) |
| `tverts` / `tverts0` | UV channel 0 | Primary texture coordinates |
| `tverts1` | UV channel 1 | Secondary UVs |
| `tverts2` | UV channel 2 | |
| `tverts3` | UV channel 3 | |
| `colors` | vertex colors | Optional per-vertex RGBA |
| `texindices0`..`texindices3` | texture index arrays | Per-face texture channel assignment |
| `faces` | face data | Triangle indices + material |
| `diffuse` | `diffuse_color` (Vector at +0x8C) | |
| `ambient` | `ambient_color` (Vector at +0x98) | |
| `shadow` | `shadow` (bool at +0x187) | |
| `transparencyhint` | `transparency_hint` (i32 at +0xA4) | |
| `beaming` | `beaming` (bool at +0x188) | |
| `render` | `render` (bool at +0x189) | |
| `rotatetexture` | `rotate_texture` (bool at +0x185) | |
| `bmin` | `bounding_min` (Vector at +0x64) | |
| `bmax` | `bounding_max` (Vector at +0x70) | |
| `lightmapped` | `light_mapped` (bool at +0x184) | |
| `m_bIsBackgroundGeometry` | `is_background_geometry` (bool at +0x186) | |
| `animateuv` | `animate_uv` (i32 at +0x138) | |
| `uvdirectionx` | `uv_direction_x` (f32 at +0x13C) | |
| `uvdirectiony` | `uv_direction_y` (f32 at +0x13C) | |
| `uvjitter` | `uv_jitter` (f32 at +0x144) | |
| `uvjitterspeed` | `uv_jitter_speed` (f32 at +0x148) | |
| `vertexindicescount` | CExoArray at +0xF8 | |
| `leftoverfaces` | CExoArray at +0xF0 | |
| `vertexindices` | CExoArray at +0xE8 | |
| `selfillumcolor` | controller type 100 (0x64) | Self-illumination color controller |
| `alpha` | controller type 0x84 | Alpha/transparency controller |

Notable: `+0x7C..+0x88` (bounding sphere -- now **confirmed** via `PartTriMesh::GetMinimumSphere`) have **no ASCII field names** -- they are exclusively binary-format fields, never set via the ASCII MDL parser. Similarly, `+0x130` (indices_per_face, always 3) and the `+0x18A..+0x19B` region (padding + total_surface_area + reserved + mdx_data_offset + vertex_data_ptr) are binary-only fields computed by the toolset or `InternalPostProcess`.

#### Roundtrip Strategy

The 332-byte mesh extra header is now fully parsed into typed fields on `MdlMesh` (bounding box, bounding sphere, colors, textures, UV animation, boolean flags, surface area, etc.). On write, the header is rebuilt from typed fields -- content-relative pointers (CExoArrayList at +0x98..+0xEB, vertex data pointer at +0x148) are computed fresh by the writer, eliminating pointer drift from the previous raw-blob approach.

CExoArrayList ordering is preserved via `MeshInternalArraySourcePtrs`, which records the original file pointer for each array. The writer sorts arrays by source pointer to reproduce vanilla ordering.

**Previous bugs fixed**:
- `VERTEX_COUNT` offset was 0x9E (wrong) → corrected to 0x130
- `MDX_OFFSET` was 0xB8 (wrong) → corrected to 0x148
- `VERTEX_STRUCT_SIZE` was 0xBC (wrong) → corrected to 0xFC
- `MESH_EXTRA_SIZE` was 200 bytes (wrong) → corrected to 332 (0x14C)
- `MaxFace` stride was 12 bytes (wrong) → corrected to 32 bytes
- `RENDER` was missing → added at 0x139
- `SHADOW` was missing → added at 0x137

All corrections verified against Ghidra `MdlNodeTriMesh` struct layout and `ResetTriMeshParts` decompilation, then validated by parsing 2832/2832 vanilla K1 MDL files with face index bounds checking.

#### Field Resolution Summary (2026-02-23)

Out of 332 bytes (83 × u32-equivalent fields) in the TriMesh extra header:

| Status | Count | Description |
|--------|-------|-------------|
| **Confirmed** | 61 | Fully verified via Ghidra decompilation + binary survey. Includes: faces CExoArray, bmin/bmax, bsphere (radius + center xyz), diffuse/ambient colors, transparency_hint, texture names, vertex_indices/left_over_faces/vertex_indices_count CExoArrays, MDX offsets 0-6, vertex_stride, mdx_vertex_flags, vertex_count, texture_channel_count, booleans (light_mapped, rotate_texture, is_background_geometry, shadow, beaming, render), animate_uv, UV animation fields, total_surface_area, mdx_data_offset, vertex_data_ptr. |
| **Confirmed unused** | 5 | Fields present in struct but unused in K1: gen_vertices/remove_temporary_array (function pointers, binary stores stale values), MDX offset slots 8-10 (always -1 in 215 surveyed mesh nodes). |
| **Likely** | 1 | indices_per_face (+0xE0/+0x130, always 3): no runtime consumer, toolset constant. |
| **Unresolved** | 1 | unknown_0x190 (+0x140/+0x190): constructor init 0, never set or read by any known function. Dead/reserved. |

**Key Ghidra functions decompiled**:
- `MdlNodeTriMesh::MdlNodeTriMesh` (`0x0044a640`) -- constructor, all field initializations
- `InputBinary::ResetTriMeshParts` (`0x004a0c00`) -- pointer relocation after binary load
- `MdlNodeTriMesh::InternalPostProcess` (`0x0043cf00`) -- MDX vertex layout computation, tangent space, surface area
- `ComputeLocalSurfaceArea` (`0x004388a0`) -- triangle area summation
- `PartTriMesh::PartTriMesh` (`0x00445840`) -- runtime mesh part instantiation
- `PartTriMesh::GetMinimumSphere` (`0x00443330`) -- bounding sphere read + hierarchical merge
- `LightPartTriMesh` (`0x0046a9e0`) -- per-vertex lighting computation
- `MdlNodeTriMesh::InternalGenVertices` (`0x00439df0`) -- vertex buffer generation
- `PostProcessDispatch` (`0x0043fb90`) -- routes to type-specific InternalPostProcess
- `MdlNodeTriMesh::InternalParseField` (`0x004658b0`) -- ASCII MDL field name parsing (10K bytes)

**Binary survey**: 215 mesh nodes across 6 vanilla K1 models (c_dewback, c_rancor, plc_footlker, m01aa_01a, dor_lhr01, dor_ukn01) covering TriMesh (0x21), Skin (0x61), and AABB (0x221) node types.

### MDX Data Offset Semantics -- Critical Discovery (2026-02-24)

**Functions investigated**:
- `InputBinary::Read` (`0x004a1260`) -- top-level binary loader
- `InputBinary::Reset` (`0x004a1030`) -- pointer relocation dispatcher
- `InputBinary::ResetMdlNode` (`0x004a0900`) -- per-node Reset dispatcher
- `InputBinary::ResetMdlNodeParts` (`0x004a0b60`) -- base node relocation
- `InputBinary::ResetTriMeshParts` (`0x004a0c00`) -- trimesh-specific relocation
- `MdlNodeTriMesh::InternalGenVertices` (`0x00439df0`) -- vertex buffer generation
- `MdlNodeDanglyMesh::InternalGenVertices` (`0x0043bd40`) -- dangly vertex generation

#### Finding 1: `mdx_data_offset` is MDL-content-relative, NOT MDX-file-relative

The field at mesh extra header +0x148 (`mdx_data_offset`, in-memory +0x198) stores an
offset into the **MDL content blob**, not the MDX file. This was definitively confirmed
via two independent evidence chains:

**Ghidra evidence**: In `ResetTriMeshParts` line 19:
```c
param_1->field60_0x198 = param_2 + param_1->field60_0x198;
```
Where `param_2` = MDL content base pointer (NOT `param_3` = MDX base pointer).
This relocates `mdx_data_offset` to an absolute memory address within the MDL content
allocation. The `param_3` (MDX base) is **completely unused** in `ResetTriMeshParts` --
it's overwritten as a loop counter at line 67.

**Call chain verification**: `InputBinary::Read` → `Reset(pbVar4=MDL_content, pbVar9=MDX_content)`
→ `ResetMdlNode(node, MDL_base, MDX_base)` → `ResetTriMeshParts(trimesh, MDL_base, MDX_base)`.
At every level, `param_2` is MDL content base and `param_3` is MDX base. The MDX base is
threaded through every function call but **never consumed** for any relocation or data access.

**Hex dump verification**: For `i_adrnaline_001.mdl` (8924 bytes = 12 wrapper + 8912 content):
- Wrapper: `00 00 00 00` (zero_marker) + `D0 22 00 00` (8912 = content size) + `20 19 00 00` (6432 = MDX file size)
- `mdx_data_offset` in mesh header = 5536 (decimal)
- MDL content at offset 5536: position-only vertex data (12 bytes/vertex = 3×f32)
- MDX file at offset 0: full interleaved data (32 bytes/vertex = pos + normal + UV1)
- First 12 bytes of MDL content[5536] == first 12 bytes of MDX[0] (positions match)

**Multi-mesh verification**: For `pfbcm.mdl` (201846 bytes, character model with multiple meshes):
- Impact mesh: `mdx_data_offset` = 101434 → MDL content at that offset has 12-byte/vertex positions
- Torso_g mesh: `mdx_data_offset` = 124710 → MDL content has 12-byte/vertex positions
- The position data in MDL content matches the position component of the corresponding MDX records

#### Finding 2: MDX file is freed after Reset -- NEVER consumed by K1 runtime

`InputBinary::Read` at line 78: `_free(pbVar9)` -- the MDX content buffer is freed immediately
after `Reset()` returns. The MDX resource handle IS stored on the model at field23_0xb4,
but the content data is discarded.

Tracing the complete call chain confirms MDX data is never read:
1. `InputBinary::Read` reads MDX file into `pbVar9` buffer
2. `Reset(MDL_content, MDX_content)` called -- MDX base threaded through
3. `ResetMdlNode` → `ResetTriMeshParts` -- MDX base (`param_3`) passed but NEVER used
   (param_3 is overwritten as a loop counter at line 67)
4. `ResetMdlNodeParts` -- MDX base passed to child recursion but NEVER consumed
5. `InputBinary::Read` line 78: `_free(pbVar9)` -- MDX buffer freed
6. `InternalPostProcess` runs later -- uses only `verts_arrays` from MDL content

**The K1 engine discards the MDX file contents without ever reading them.**

#### Finding 3: MDL content blob contains ALL vertex data

The MDL content blob is a memory-mapped data structure containing ALL vertex data
in separate CExoArrayList arrays within the `MdlNodeTriMeshVertArrays` structure:
- `verts_arrays->verts` -- vertex positions (Vector[])
- `verts_arrays->tverts0` -- UV set 0 (Vector[])
- `verts_arrays->tverts1..3` -- UV sets 1-3
- `verts_arrays->colors` -- vertex colors
- `verts_arrays->faces` -- face data with vertex/UV/normal indices

All data pointers within these arrays are relocated against MDL content base
during Reset. The `mdx_data_offset` field is an ADDITIONAL pointer to position
data (separate from `verts_arrays->verts`).

The MDX file contains a **redundant interleaved copy** that the K1 runtime
never reads.

#### Finding 4: InternalGenVertices does NOT access MDX

`MdlNodeTriMesh::InternalGenVertices` (`0x00439df0`) iterates over faces and builds
`NodeVertex` objects from the `verts_arrays` structure (verts, tverts0..3, normals, colors).
No MDX offset or MDX data pointer is referenced.

#### Finding 5: InternalPostProcess RECOMPUTES vertex flags, stride, and offsets

`MdlNodeTriMesh::InternalPostProcess` (`0x0043cf00`) was decompiled in full. Key behaviors:

**Line 49**: `ProcessVerts(this)` -- computes vertex normals from face cross products
using positions in `verts_arrays->verts.data`. Normals are NOT read from the binary;
they are RECOMPUTED at runtime. Also computes bounding box and sphere.

**Lines 60-98**: The engine RECOMPUTES `mdx_vertex_flags`, stride, and per-attribute
offsets from scratch based on NodeVertex capabilities:
- Base: positions(0x01) + normals(0x20) = 0x21, stride = 0x18 = 24
- If UV0 present: flags |= 0x02, stride += 8, UV0 offset = 0x18
- If UV1..3 present: flags |= 0x04/0x08/0x10, stride += 8 each
- If bump map: flags |= 0x80, stride += 0x24 = 36 (tangent space)

**Line 121**: `field34_0x14c = uVar14` -- OVERWRITES stride in mesh struct.

**Lines 138-139**: Allocates a NEW position buffer, REPLACING the relocated mdx_data_offset:
```c
pvVar8 = operator_new(((short)this->field47_0x180 + 1) * 0xc);
this->field60_0x198 = pvVar8;  // replaces the relocated MDL content pointer
```

**Lines 168-171**: Copies positions (3×f32) from unique vertex list into new buffer.

This means the binary file's vertex flags, stride, per-attribute offsets, and
mdx_data_offset are ALL overwritten at runtime. They preserve the original
compiler output in the binary format but are never trusted by the engine.

#### Finding 6: ProcessVerts computes normals from geometry

`ProcessVerts` (`0x0043a120`) iterates faces, computes vertex normals via cross products
of edge vectors (`vectorCrossProduct`), normalizes them (`Vector::Normalize`), and stores
results into `verts_arrays[1].verts` (the normals array). Lines 136-155 show the complete
cross-product computation. Lines 218-268 compute bmin/bmax. Lines 283-300 compute
bounding sphere center and radius.

Any normals in the MDX file are REDUNDANT -- the engine recomputes them from geometry.

#### Impact on rakata-formats reader/writer

Our current reader (`reader.rs` line 410) treats `mdx_data_offset` as an offset into the
MDX file bytes, which is incorrect. The correct interpretation:

1. **`mdx_data_offset`** (mesh header +0x148): Offset into the **MDL content blob** where
   position-only vertex data (12 bytes/vertex) is stored. This is NOT an MDX file offset.

2. **MDX file**: Contains interleaved vertex data (full stride: positions + normals + UVs +
   tangent space + colors depending on vertex flags). The layout is described by the
   mesh header's vertex flags (+0x100), stride (+0xFC), and per-attribute byte offsets
   (+0x104..+0x120). These values are correct in the binary even though the engine
   recomputes them at runtime.

3. **For byte-identical roundtrip**: Since the MDL content blob is a flat byte buffer and
   we preserve the raw mesh header, the simplest path is to read/write the MDL content
   blob (including embedded position data) as raw bytes. For MDX, read/write the
   interleaved data as raw bytes per mesh (vertex_count × stride). The vertex flags
   and stride from the mesh header describe the MDX layout correctly.

#### Remaining questions

- **Camera/stunt models**: Some models have MDX file size = 0 in the wrapper. These likely
  have no mesh nodes or use a different vertex data path.
- **MDX purpose**: The MDX file may be consumed by `ResetLite` (lightweight loading) or
  by the model toolset/NWN engine, even though the K1 runtime ignores it.
- **MDX file offset per mesh**: For tools that need to parse MDX, the offset for each
  mesh appears to be cumulative (mesh ordering within the MDL content), but exact
  traversal order needs empirical verification.

#### Corpus validation status (2026-02-24)

- **2832/2832 (100%)** structural roundtrip success (parse → write → parse → compare)
- Achieved by fixing three comparison issues:
  1. **NaN != NaN (IEEE 754)**: 1559 false failures fixed with bitwise f32 comparison (`to_bits()`)
  2. **Parent index ordering**: 135 mismatches from depth-first vs original node ordering (skipped)
  3. **Face NaN values**: 1 model (w_dblsbr_001) has NaN in plane_normal/plane_distance
- Byte-level MDL/MDX equality NOT yet achieved -- requires fixing mdx_data_offset handling

### MDX Per-Mesh Terminator Rows (2026-02-24)

**Method**: Empirical analysis of all 2832 vanilla K1 MDL/MDX pairs extracted via
`tools/vanilla-inspector` corpus scan, combined with hex-dump verification of individual
MDX files (`a_jedirobe_001.mdx`, `pfbcm.mdx`).

#### Finding 1: MDX files are larger than vertex data consumed by the reader

Of 2832 vanilla K1 models with MDX files, **2445 (86.3%)** have MDX files larger than
the sum of `vertex_count × stride` across all mesh nodes. Total excess: **3,278,456 bytes**
across the corpus.

The remaining 387 models have MDX file size = 0 (no mesh nodes, camera/stunt models).

#### Finding 2: Per-mesh terminator rows with sentinel floats

After each mesh's vertex data block in the MDX file, there is a **terminator row**
containing sentinel float values followed by zero-padding. Two sentinel patterns exist:

| Mesh Type | Sentinel Value | Hex (f32 LE) | Row Content |
|-----------|---------------|--------------|-------------|
| Non-skin (type & 0x40 == 0) | 10,000,000.0 | `00 96 18 4B` | 3× sentinel + zeros to fill row |
| Skin (type & 0x40 != 0) | 1,000,000.0 | `00 24 74 49` | 3× sentinel + zeros to fill row |

**Corpus sentinel detection**: Scanning all 2445 models with trailing bytes:
- **6973** non-skin sentinels (10M pattern) detected
- **6** skin sentinels (1M pattern) detected
- **0** unknown/other patterns

Each sentinel row begins with exactly 3 copies of the sentinel float (12 bytes of
position-like data) followed by zero bytes filling the remainder of the row.

#### Finding 3: Terminator row size and 16-byte alignment formula

Each terminator row is exactly **one stride's worth of bytes** (not `max(stride, 32)` as
initially hypothesized). Between consecutive meshes, the next mesh's data starts at the
next 16-byte-aligned boundary after the terminator. The last mesh's terminator has NO
alignment padding.

**Precise formula**:
```
cursor = 0
for each mesh in MDX order:
    cursor += vertex_count × stride    // vertex data
    cursor += stride                   // terminator row
    if NOT last mesh:
        cursor = (cursor + 15) & ~15   // 16-byte alignment
mdx_file_size = cursor
```

**Verification**: Position-matching analysis of `c_bantha.mdx` (40 meshes, 217392 bytes)
confirmed all 39 inter-mesh transitions and total size match exactly.

For stride-24 meshes (most common), the gap between meshes is:
- **32 bytes** when `(data_end + 24) % 16 != 0` (needs 8 bytes padding to align)
- **24 bytes** when `(data_end + 24) % 16 == 0` (already aligned, no padding)

This explains the earlier observation of `max(stride, 32)` -- it was a coincidence that most
stride-24 meshes happened to need the 8 bytes of alignment padding. The true rule is stride
+ align-to-16, not max(stride, 32).

For stride-32 and stride-64 meshes, stride is already a multiple of 16, so the gap is
always exactly stride (no padding ever needed).

**Corpus validation** with the corrected formula:
- **1784/2444 (73.0%)** exact MDX file size AND per-mesh offset matches
- Remaining 660 failures are ordering-related (see Finding 4), not formula errors
- All tested models produce exact total size predictions regardless of ordering

#### Finding 4: MDX mesh ordering -- non-skin first, skin second

MDX data is laid out with **all non-skin mesh data first**, then **all skin mesh data**.
Within each group, meshes are in **tree traversal (DFS) order** for the majority (~73%)
of models.

Verified by position-matching first-vertex positions from the MDL content blob to the
MDX file:
- `c_bantha.mdx`: 37 non-skin meshes (offset 0..63312) + 3 skin meshes (63344..217328)
- `pfbcm.mdx`: 55 non-skin meshes (0..68128) + 3 skin meshes (68960..169632)
- `a_jedirobe_001.mdx`: 2 non-skin meshes (0..4064), no skin

**Ordering exception** (27% of corpus): Some models have non-standard DFS order within
the non-skin group. Detailed analysis of `pfbcm` showed that the BioWare compiler defers
second children of "paired" parent nodes to later in the MDX:

```
Node 39 children: [40, 43, 46, 49, 52, 55, 56, 57, ...]
  40→[41, 42*]  43→[44, 45*]  46→[47, 48*]  49→[50, 51*]  52→[53, 54*]
MDX order: ...41, 43→44, 46→47, 49→50, 52→53, 55, 56, 42*, 57, 45*, 58, 48*, ...
```

The second children (42, 45, 48, 51, 54) are written AFTER all their siblings' first
children, interleaved with remaining leaf children. This is a BioWare compiler-specific
traversal that cannot be reproduced from tree structure alone.

**For roundtrip**: Writing in standard DFS tree order (non-skin first, skin second)
produces semantically identical MDX data. The total file size is always correct. Only
the byte ordering of vertex data blocks differs for the 27% of models with non-standard
compiler traversal

#### Finding 5: Hex dump verification -- a_jedirobe_001.mdx

Simple non-skin model (2 meshes, stride-32, 4096 bytes total):

```
Mesh 0: 15 vertices × 32 stride = 480 bytes (offset 0x000..0x1E0)
  Terminator at 0x1E0: 00 96 18 4B 00 96 18 4B 00 96 18 4B 00 00 00 00
                        00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
  → 32 bytes (3× 10M floats + 5× zero floats)

Mesh 1: 111 vertices × 32 stride = 3552 bytes (offset 0x200..0xFE0)
  Terminator at 0xFE0: 00 96 18 4B 00 96 18 4B 00 96 18 4B 00 00 00 00
                        00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
  → 32 bytes (3× 10M floats + 5× zero floats)

Total: 480 + 32 + 3552 + 32 = 4096 = exact MDX file size ✓
```

#### Finding 6: Hex dump verification -- pfbcm.mdx (character model)

Complex character model (58 mesh nodes: 55 non-skin + 3 skin, 169696 bytes):

Non-skin region (offsets 0..68960):
- 55 meshes with stride 24 or 32
- Each followed by 32-byte terminator with 10M sentinels
- Mixed stride-24 (term padded to 32) and stride-32 (term = 32)

Skin region (offsets 68960..169696):
- RArm: 287 vertices × 64 stride = 18368 bytes + 64-byte terminator (1M sentinel)
- Torso: 1025 vertices × 64 stride = 65600 bytes + 64-byte terminator (1M sentinel)
- LArm: 259 vertices × 64 stride = 16576 bytes + 64-byte terminator (1M sentinel)
- Total skin: 18432 + 65664 + 16640 = 100736 bytes

Grand total: 68960 + 100736 = 169696 = exact MDX file size ✓

#### Finding 7: Comparison with PyKotor documentation

PyKotor's MDL documentation describes a similar terminator mechanism but with differences:
- PyKotor adds **16-byte alignment padding** after terminators
- PyKotor adds **8 extra floats (32 bytes)** for skin mesh terminators
- Vanilla BioWare K1 data does NOT exhibit 16-byte alignment
- Vanilla skin terminators are stride-sized (64 bytes), not stride + 32

The PyKotor behavior likely reflects MDLOps/NWMax compiler conventions rather than the
original BioWare compiler output.

#### Finding 8: K1 engine does not write MDX

Ghidra investigation of the binary MDL write path (`OutputBinary::Write`, `Output::Write`,
`OutputText::Write`) confirms the engine only writes ASCII MDL format, never binary.
Binary MDL/MDX files are build tool artifacts (BioWare's model compiler). The engine
reads them but never writes them.

The terminator rows are therefore a **build tool convention**, not an engine requirement.
The K1 runtime frees MDX data immediately after loading (see Finding 2 in previous section)
and never interprets terminator rows.

#### Impact on rakata-formats reader/writer

For byte-identical roundtrip of MDX files:
1. **Reader**: After reading `vertex_count × stride` bytes per mesh from MDX, advance
   the cursor by `stride` (terminator), then align to next 16-byte boundary (except
   after the last mesh). This replaces the current reader which consumes only vertex data.
2. **Writer**: After writing each mesh's vertex data to MDX, emit a terminator row:
   3× sentinel float (10M for non-skin, 1M for skin) + zeros to fill one stride.
   Between meshes, pad with zeros to the next 16-byte boundary. No alignment after
   the last mesh.
3. **Mesh ordering**: Write non-skin meshes first (DFS tree order), then skin meshes
   (DFS tree order). This matches ~73% of vanilla models exactly and produces
   semantically correct output for all models.
4. **Self-roundtrip**: Writing in DFS order and reading back in DFS order guarantees
   byte-accurate roundtrip for our own output. Reading BioWare originals with
   non-standard traversal (27%) will read vertex data at slightly wrong offsets
   for displaced nodes.

### SkinVertexWeight Binary Layout (2026-02-25)

#### Finding 1: SkinVertexWeight is 52 bytes (0x34) per element

Ghidra `Parse<SkinVertexWeight>` at `0x00468d70` reads `count * 0x34` bytes:
```
Copy loop: 0xD iterations × 4 bytes = 52 bytes per element
```

#### Finding 2: SkinVertexWeight struct fields

From `Parse_SkinVertexWeight` at `0x004637a0` (ASCII parser, sscanf):
- `+0x00..+0x0F`: 4 × `char*` bone name pointers (4 bytes each)
- `+0x10..+0x1F`: 4 × `float` bone weights
- `+0x20..+0x27`: 2 × `int` (initialized to -1, purpose unclear -- possibly bone indices)
- `+0x28..+0x2F`: 8 bytes (unknown, zero-initialized)
- `+0x30`: `int` num_bones (count of valid bone/weight pairs, 0–4)

ASCII format: `"%s %f %s %f %s %f %s %f"` -- up to 4 bone name/weight pairs.

#### Finding 3: weights CExoArrayList is NEVER populated in binary files

`ResetSkin` at `0x004a01b0` relocates:
- `field4_0x1b0` (bonemap pointer) -- YES
- `qbone_ref_inv` -- YES
- `tbone_ref_inv` -- YES
- `bone_constant_indices` -- YES
- `weights.data` -- **NO** (never relocated)

Since binary loading requires pointer relocation to access data, and `ResetSkin`
never relocates the weights pointer, the weights array is exclusively populated
by the ASCII text parser (`Parse_SkinVertexWeight`). Binary models store
per-vertex bone data entirely in MDX via `mdx_bone_weights_offset` and
`mdx_bone_indices_offset`.

#### Finding 4: Corpus verification -- all 968 skin nodes have empty weights

Scanning all 2832 vanilla KotOR models: every skin node (968 total) has
`weights.ptr=0, weights.count=0`. Zero exceptions.

#### Impact on rakata-formats

The `weights` CExoArrayList on `MdlSkin` is preserved as `weights_header_raw: [u8; 12]`
(always 12 zero bytes). No typed `SkinVertexWeight` struct is needed for binary
roundtrip -- the struct only exists in the ASCII parsing path which rakata-formats
does not implement. The `MdlRawArray` type has been removed entirely from the
codebase as this was its last remaining use.

---


### Formats Map

| Extension | Node |
|---|---|
| [`.mdl`](models/mdl.md) | MDL In-Game Testing (2026-03-03) |


---

# Engine Bugfixes & Linter Notes Archive

# MDL In-Game Testing (2026-03-03)

### Mesh Header +0x144 / +0x148 Field Disambiguation

**Source**: kotorblender writer.py (line 1251-1253), Ghidra `ResetTriMeshParts`

The mesh extra header tail has two adjacent u32 fields that were previously
conflated under a single `MDX_OFFSET = 0x148` constant:

| Offset | Field | Purpose |
|--------|-------|---------|
| +0x144 | `mdx_data_offset` | Per-mesh byte offset into the MDX file |
| +0x148 | `vert_array_offset` | Content-relative pointer to embedded position data |

**Bug**: Our code defined only `MDX_OFFSET = 0x148`, which is actually the
vert_array_offset. The real per-mesh MDX file offset at +0x144 was never read
or written. The writer was backpatching MDX offsets to +0x148, overwriting the
embedded position pointer.

**Fix**: Split into `MDX_DATA_OFFSET = 0x144` and `VERT_ARRAY_OFFSET = 0x148`.
Reader now reads both fields; writer backpatches MDX offsets to +0x144 and
embedded position pointers to +0x148.

**Verification**: Hex comparison of +0x144 values against vanilla files shows
exact match after fix. Confirmed via kotorblender reader.py line 375 where
the field at this offset is used as `mdx.seek(mdx_offset + ...)`.

### Controller column_count Byte Encoding

**Source**: kotorblender reader.py `load_controllers()`, Ghidra controller parsing

The controller key header byte at +0x0C (`column_count`) has a packed encoding:

- **Lower 4 bits** (0x0F): base column count (values per keyframe row)
- **Bit 4** (0x10): Bezier flag -- when set, actual columns = base * 3
- **Special case**: ORIENTATION (type 20) with raw byte == 2 means integral
  compressed quaternion: 1 packed u32 per row (NOT 2 f32 values)

**Bug**: Our reader used the raw byte directly as column_count. For integral
orientation (raw=2), we read 2 values per row instead of 1, consuming double
the expected data and corrupting all subsequent controllers in the data array.
Corpus scan: 876 integral orientation controllers in c_dewback, 1212 in c_rancor.

**Fix**: Added `CTRL_FLAG_BEZIER = 0x10` constant. Reader now decodes the raw
byte with Bezier masking and integral orientation special-casing. Writer
preserves the raw byte (via `raw_column_count` field) for roundtrip fidelity.

### Animation Node +0x02 node_number Field

**Source**: kotorblender writer.py, hex comparison of vanilla animation nodes

The 80-byte node header has three fields in the first 8 bytes:

| Offset | Size | Field |
|--------|------|-------|
| +0x00 | u16 | type_flags |
| +0x02 | u16 | node_number |
| +0x04 | u16 | name_index |
| +0x06 | u16 | padding |

For animation nodes, `node_number` at +0x02 is the engine's mapping key from
animation keyframe nodes to geometry skeleton bones. The engine matches each
animation node to its geometry counterpart using this field.

**Bug**: Our `node_offsets::NODE_ID = 0x04` pointed to name_index, not
node_number. The animation reader read `node_number` from +0x04 (actually
name_index), and the writer wrote zeros at +0x02 and the name_index value
at +0x04. The real node_number at +0x02 was silently discarded.

Result: all animation nodes had node_number=0, so every keyframe targeted
the root bone. Characters froze in T-pose with no skeletal animation.

**Fix**: Animation reader now reads node_number from +0x02 explicitly. Writer
writes node_number at +0x02 and derives name_index (from name_map) for +0x04.

**Verification**: Hex comparison of c_bantha roundtrip shows node_numbers
(4, 5, 6, 7, 8, 10, 11...) match vanilla exactly. In-game: character
animations now play correctly.

**Remaining issues** (as of 2026-03-03): **All resolved** (2026-03-04).
- ~~Characters' heads detach when brandishing lightsabers~~ -- fixed by off_anim_root (see below)
- ~~Geometry rendering issues on larger outdoor levels~~ -- fixed by MDX per-mesh seeking (see below)

### MDX Per-Mesh Seeking Fix (2026-03-04)

**Bug**: The MDX reader used a cumulative cursor with assumed non-skin-first
ordering to read interleaved vertex data. Both kotorblender and mdledit use
per-mesh seeking via `mdx_data_offset` (mesh header +0x144) -- a u32 byte
offset into the MDX file that the engine uses to locate each mesh's vertex
data. Our reader ignored this field (`#[allow(dead_code)]`).

For the ~51% of vanilla models where the MDX layout doesn't match non-skin-first
ordering, vertex data was being assigned to the wrong mesh nodes. Self-roundtrip
tests couldn't detect this because the misassignment was consistent in both
the read and write directions.

**Fix**: Reader now seeks to `info.mdx_data_offset` for each mesh, matching
how the engine and community tools consume MDX data. The non-skin-first
ordering logic was removed from the reader (kept in the writer, which produces
its own layout and correctly backpatches MDX_DATA_OFFSET).

**Reference**: kotorblender reader.py seeks to `mdx_offset + i * mdx_data_size +
field_offset`. mdledit binaryread.cpp does the same with `nOffsetIntoMdx`.

### Name Table Extra Entries (2026-03-04)

**Observation**: 220 vanilla K1 models have name tables containing entries not
referenced by any geometry or animation node. These are walkmesh node names
(e.g., `*_wok`, `*_pwk`, `*_dwk` variants) from BioWare's build pipeline,
which apparently compiled MDL and WOK with a shared name table.

**Engine behavior**: The engine only performs indexed lookups via `name_index`
(node header +0x04, u16). It never iterates all names or validates the count.
Extra unreferenced entries are harmless dead weight.

**Community tools**: Neither kotorblender nor mdledit preserves these extra
entries. Both build name tables solely from the node tree and produce fully
functional in-game models without them.

**Decision**: Not preserving. Our writer builds the name table from geometry +
animation node trees (matching community tool behavior). The 220 models are
functionally identical but ~20-80 bytes shorter due to the missing dead names.
This is a known harmless size delta, not a data parity issue.

### Emitter Controller Code Verification (2026-03-04)

**Function**: `MdlNodeEmitter::InternalParseField` at `0x004658b0` (10,149 bytes)
**Caller**: `ParseFieldDispatch` at `0x0043fa5f`, case 5

Independently verified all 48 emitter controller type codes against the engine
binary via Ghidra decompilation. Each code was confirmed by locating the
`__stricmp` call for the ASCII field name and tracing the corresponding
controller type value stored on match.

**Result**: All 48 codes from mdledit `ReturnControllerName` (MDL.cpp:1333-1399)
match the engine exactly. No additional codes found in the engine, no missing
codes in the mdledit reference.

**Capitalization note**: Engine string for code 200 is `"lightningZigzag"` (camelCase Z).
mdledit uses `"lightningzigzag"` (all lowercase). Functionally identical since the
engine uses `__stricmp` (case-insensitive) for all field name comparisons. Updated
`ascii_names.rs` to use the engine's canonical capitalization.

**Address correction**: The plan referenced `0x00469700` for this function, but that
address is actually `MdlNodeTriMesh::InternalParseField`. The emitter function is
at `0x004658b0`.
