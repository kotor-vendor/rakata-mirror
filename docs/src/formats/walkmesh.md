# Walkmesh (BWM)

Engine-native evidence for walkmesh format handling (BWM binary and ASCII).
All evidence from `swkotor.exe` (K1 GOG build) via Ghidra decompilation.

### BWM Binary (2026-02-18)

**Functions**: `CSWCollisionMesh::LoadMeshBinary` (`0x00597120`), `CSWRoomSurfaceMesh::LoadMeshBinary` (`0x005807c0`)

Memory-mapped format using direct pointer arithmetic into header + payload regions.

- Header offsets accessed: `+0x08` (vertex_count), `+0x0C`–`+0x18` (face/material/walk-edge counts), `+0x18`–`+0x24` (adjacency counts), `+0x3C`–`+0x48` (payload offsets), `+0x48`–`+0x6C`, `+0x6C`–`+0x84` (AABB/peripheral offsets).
- **Unaccessed gaps**: `+0x24..+0x3C` (24 bytes), `+0x64..+0x6C` (8 bytes).
- Magic/version consumed by separate validation step, not these functions.
- No write path.

**Rust Impact**: Gap regions stored verbatim for byte-exact roundtrip.

### BWM ASCII (2026-02-17, 2026-02-20)

**Functions**: `CSWRoomSurfaceMesh::LoadMeshText` (`0x00582d70`), `CSWCollisionMesh::LoadMeshString` (`0x005968a0`)

- Checks `node`, `verts`, `faces`, `aabb` via `_strncmp`.
- Face format: `_sscanf("%d %d %d %d %d %d %d %d")` — 8 integer fields; adjacency parsed then discarded (recomputed post-load).
- Normal computation: `LoadMeshText` does NOT compute normals; deferred to `ComputeTriangleAdjacency`.
- AABB epsilon: bit pattern `0x3C23D70A` ≈ `0.01`. Min expanded by −0.01, max by +0.01 per axis.
- AABB face index remapping: after walkable-first reorder, builds remap table for AABB leaf indices.
- Face reordering: `surfacemat.2da` "Walk" column determines walkable vs unwalkable split.
- Line buffer: 256-byte limit (`param_4 = 0x100`).

**Rust Impact**: 8-field face format correct. Rust ASCII reader must compute normals (engine defers). AABB epsilon `0.01` confirmed. Remapping limitation documented for binary→ASCII→game path.

