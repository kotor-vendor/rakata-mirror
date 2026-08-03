# Walkmesh (BWM / WOK)

Walkmeshes govern physical collision and pathfinding across an area. They dictate exactly where a character can stand, what slopes they can climb, and what physical materials block their path.

---

## BWM Binary 

The binary implementation of the Walkmesh is entirely designed to be dumped straight into memory. Instead of smoothly parsing the file piece-by-piece, the engine constantly jumps around the file using a complex array of offsets located at the very top.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.bwm`, `.wok` |
| **Magic Signature** | None standard header block |
| **Type** | Memory-Mapped Collision Net |
| **Rust Reference** | [View `rakata_formats::Bwm` in Rustdocs](/rakata/api/rakata_formats/bwm/) |

### File Layout

A 136-byte header, then nine data blocks, each located by its own offset out of that header. The blocks are contiguous in practice but nothing requires it, since every one is addressed independently.

| Block | Entry size | Located by |
|---|---|---|
| **Vertices** | 12 bytes | `vertex_offset`, counted by `vertex_count` |
| **Face indices** | 12 bytes | `face_indices_offset`, counted by `face_count` |
| **Face materials** | 4 bytes | `materials_offset`, `face_count` again |
| **Face normals** | 12 bytes | `normals_offset`, `face_count` |
| **Planar distances** | 4 bytes | `planar_distances_offset`, `face_count` |
| **AABB nodes** | 44 bytes | `aabb_offset`, counted by `aabb_count` |
| **Adjacency** | 12 bytes | `adjacency_offset`, counted by `adjacency_count` |
| **Edge transitions** | 8 bytes | `edges_offset`, counted by `edge_count` |
| **Perimeters** | 4 bytes | `perimeters_offset`, counted by `perimeter_count` |

Note that one `face_count` sizes four separate blocks. Indices, materials, normals and planar distances are parallel arrays over the same faces rather than independent tables.

#### Header, counts and offsets (`0x48`–`0x88`)

| Offset | Field | Offset | Field |
|---|---|---|---|
| `0x48` | `vertex_count` | `0x4C` | `vertex_offset` |
| `0x50` | `face_count` | `0x54` | `face_indices_offset` |
| `0x58` | `materials_offset` | `0x5C` | `normals_offset` |
| `0x60` | `planar_distances_offset` | `0x64` | `aabb_count` |
| `0x68` | `aabb_offset` | `0x6C` | unknown |
| `0x70` | `adjacency_count` | `0x74` | `adjacency_offset` |
| `0x78` | `edge_count` | `0x7C` | `edges_offset` |
| `0x80` | `perimeter_count` | `0x84` | `perimeters_offset` |

This half of the header is **verified against a real file rather than assumed**. In `test.wok`, `vertex_offset` is 136, exactly the header size, and every subsequent block begins precisely where the previous one ends: 6 vertices at 12 bytes reach 208, which is `face_indices_offset`; 4 faces reach 256, which is `materials_offset`; and the chain continues through all nine blocks to end at byte 440, exactly the file's length. A misread field map does not close like that.

#### Header, leading region (`0x00`–`0x48`)

| Offset | Field | Type | Notes |
|---|---|---|---|
| `0x00` | `magic` | `BWM ` | |
| `0x04` | `version` | `V1.0` | |
| `0x08` | walkmesh kind | `u32` | `1` for `.wok`, `0` for `.pwk` and `.dwk` |
| `0x0C`, `0x18`, `0x24`, `0x30` | four hook positions | `vec3` each | Populated on doors and placeables, zero on area meshes |
| `0x3C` | position | `vec3` | |

Both halves are now measured across **1,554 vanilla walkmeshes** pulled from the base archives -- 1,202 `.wok`, 196 `.pwk` and 156 `.dwk` -- rather than from the two fixtures.

`0x08` is a **kind discriminator**, not a count: it holds `1` in all 1,202 `.wok` and `0` in every one of the 352 `.pwk` and `.dwk`, invariant within kind and unrelated to any file's vertex count. And the hook region is populated in **81% of vanilla walkmeshes** (156 of 156 `.dwk`, 191 of 196 `.pwk`, 973 of 1,202 `.wok`), so the fixtures that show it zeroed are the outliers. A door walkmesh such as `dor_lda010` yields five planar `vec3`s across `0x0C`–`0x44`, exactly the four-hooks-plus-position shape above, and a placeable populates only the first two, which is consistent with a placeable carrying fewer attachment points than a door.

> [!WARNING]
> **The Offset Extraction and Bounding Box Offsets rows below are refuted by this data and have not been re-audited**
> They place `vertex_count` at `+0x08`, which holds a kind discriminator invariant across 1,554 files and unrelated to vertex counts in any of them. They assign `+0x48..+0x6C` to AABB trees, where the block chain above resolves the geometry counts and offsets in every file tested. Both rows are retained rather than rewritten, because they are a separate audit's work and may rest on context this measurement does not have -- but **the tables above are what to implement against.**

> [!NOTE]
> **One thing the measurement did not settle**
> Every one of the 1,554 files is fully contiguous, but not all of them *close*: 980 of 1,202 `.wok` and 122 of 196 `.pwk` end exactly at the last populated block, while the rest carry trailing bytes past it. All 156 `.dwk` close. Whether that tail is alignment padding or content nobody has read is open, and a writer should preserve it rather than assume either.

### Engine Audits & Decompilation

The following documents the engine's exact load sequence and field requirements for Binary Walkmeshes mapped from `swkotor.exe`.

*(Decompilation logic for this section was entirely audited and verified via native Ghidra pipeline against `swkotor.exe`, explicitly pulling from `CSWCollisionMesh::LoadMeshBinary` at `0x00597120`.)*

| Pipeline Event | Ghidra Provenance & Engine Behavior |
|---|---|
| **Pointer Jumping** | The engine doesn't read the file linearly from top to bottom. Instead, it uses direct memory math (pointer arithmetic) to aggressively jump between the header and the raw data payload. |
| **Offset Extraction** | The beginning of the file contains exact byte locations the engine uses to orient itself:<br>• `+0x08` yields the total `vertex_count`<br>• `+0x0C..+0x18` provides the maximum limits for faces, materials, and walk-edges<br>• `+0x18..+0x24` yields adjacency boundaries<br>• `+0x3C..+0x48` stores the direct starting addresses for the geometry data |
| **Bounding Box Offsets** | The spans immediately following (`+0x48..+0x6C` and `+0x6C..+0x84`) are reserved specifically for tracking offsets that point to the Axis-Aligned Bounding Box (AABB) collision trees. |
| **Ignoring the Magic ID** | **Magic bypass:** Magic and version identifiers (`BWM `) are actually ignored natively during the `LoadMeshBinary` process. It relies on a different system entirely to verify file signatures beforehand. |
| **Read-Only Format** | **One-Way Flow:** Vanilla KOTOR contains strictly read-only capabilities for BWM binaries. Developers removed any functionality needed to compile or save collision data dynamically! |

> [!TIP]
> **Orphaned Memory Gaps:** The engine entirely skips reading two massive blocks of bytes off the disk: `+0x24..+0x3C` (24 bytes) and `+0x64..+0x6C` (8 bytes). For a byte-perfect roundtrip toolset, these gaps must absolutely be preserved verbatim!

---

## BWM ASCII

For tooling purposes, BioWare engine modules support a raw ASCII readable version of the walkmesh that can be dynamically parsed at runtime at a massive performance cost.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.bwm` (ASCII formatted) |
| **Magic Signature** | ASCII Text Directives |
| **Type** | Uncompiled Collision Text |

### Engine Audits & Decompilation

The following documents the engine's exact load sequence and constraints for ASCII text walkmeshes mapped from `swkotor.exe`.

*(Decompilation logic for this section was audited and verified via native Ghidra pipeline against `swkotor.exe`, explicitly pulling from `CSWRoomSurfaceMesh::LoadMeshText` at `0x00582d70`.)*

| Pipeline Event | Ghidra Provenance & Engine Behavior |
|---|---|
| **Searching for Keywords** | The engine scans the text file reading line-by-line to look for the specific keywords `node`, `verts`, `faces`, and `aabb`. |
| **Strict Face Formatting** | Every defined face string must strictly format exactly 8 numbers separated by spaces. Interestingly, while the engine reads the adjacency input, it immediately deletes it! The engine forces adjacency math to be physically recomputed from scratch post-load to prevent geometric errors from old assets. |
| **Line Length Limits** | The engine will aggressively truncate or glitch if any single text line stretches beyond 256 characters (`0x100` bytes). |
| **Face Reordering** | Using the `surfacemat.2da` file, the engine completely shuffles the order of the faces while loading. It essentially groups every geometry face marked "walkable" at the absolute top of the array, and pushes all non-walkable geometry straight to the bottom. |
| **Fudging the Boundaries** | When figuring out the Axis-Aligned Bounding Box (AABB) limits, the text loader artificially stretches the box outwards by roughly `0.01` across every axis. Due to the face reordering mentioned above, the engine also has to build a temporary remap table under the hood just to keep track of where everything moved! |

> [!WARNING]
> Because the ASCII face-reordering mechanism radically shuffles the root array indexes from walkable to unwalkable clusters via the LoadMeshText routine, it is impossible to do a clean 1-to-1 binary-to-ASCII-to-binary round trip of a KOTOR walkmesh without completely losing the original face indexing format!
