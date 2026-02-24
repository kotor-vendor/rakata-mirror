//! MDL binary model reader and writer.
//!
//! MDL is the model format used by the Odyssey engine (KotOR/KotOR2).
//! The binary variant uses a 12-byte wrapper followed by a memory-mapped
//! data blob where all internal offsets are relative to the wrapper end
//! (byte 12 of the on-disk file, byte 0 of the in-memory buffer).
//!
//! ## Format Layout
//!
//! ```text
//! +------------------------------+ 0x0000 (on-disk)
//! | Wrapper (12 bytes)           |
//! | - zero_marker (u32)          |
//! | - mdl_content_size (u32)     |
//! | - mdx_file_size (u32)        |
//! +------------------------------+ 0x000C (File) = offset 0x0000 (content)
//! | Model Header (~196 bytes)    |
//! | - Root Node Offset (0x28)    |
//! | - Node Count (0x2C)          |
//! | - Type byte (0x4C)           |
//! | - Supermodel Name (0x88)     |
//! | - Name Offsets Ptr (0xB8)    |
//! | - Name Count (0xBC)          |
//! +------------------------------+
//! | Name Offset Array            |
//! | Name Strings (null-term)     |
//! +------------------------------+
//! | Node Tree (recursive)        |
//! | - Base header (64 bytes)     |
//! | - Type-specific header       |
//! | - Controllers                |
//! | - Children array + recurse   |
//! +------------------------------+
//! ```
//!
//! Binary format offsets verified against `swkotor.exe` via Ghidra
//! decompilation - see `docs/notes/evidence_log.md` Model Formats.

/// MDL controller types and keyframe structures.
pub mod controllers;
/// MDL binary reader.
pub mod reader;
/// Node-specific data types.
pub mod types;
/// MDL binary writer.
pub mod writer;

pub use controllers::{MdlController, MdlControllerType, MdlKey};
pub use reader::{read_mdl, read_mdl_from_bytes};
pub use types::{
    MdlAabb, MdlAnimMesh, MdlCamera, MdlDangly, MdlEmitter, MdlFace, MdlLight, MdlMesh,
    MdlNodeData, MdlReference, MdlSaber, MdlSkin,
};
pub use writer::{write_mdl, write_mdl_to_vec, write_mdl_with_mdx_to_vec};

use crate::binary::{DecodeBinary, EncodeBinary};

/// MDL file wrapper size (12 bytes: zero_marker + mdl_size + mdx_size).
pub(crate) const MDL_WRAPPER_SIZE: u64 = 12;

/// Offsets within the Model Header (relative to wrapper end).
///
/// Verified against `InputBinary::Reset` (`0x004a1030`) and `Model::Model`
/// (`0x0044aa70`) in `swkotor.exe`, cross-validated via hex dump of
/// `c_dewback.mdl` (Character=4), `dor_lhr01.mdl` (Door=8),
/// and `m01aa_01a.mdl` (Other=0).
///
/// See `docs/notes/evidence_log.md` Binary MDL Loading Pipeline.
pub(crate) mod header_offsets {
    /// Offset to the root node structure.
    pub const ROOT_NODE_PTR: usize = 0x28;
    /// Total number of nodes in the model.
    pub const NODE_COUNT: usize = 0x2C;
    /// Model classification byte (0=Other, 1=Effect, 2=Tile, 4=Character, 8=Door).
    ///
    /// Verified via `Model::Model` constructor (`0x0044aa70`): field at +0x50,
    /// default 0. Cross-validated against 3 vanilla K1 models.
    pub const CLASSIFICATION: usize = 0x50;
    /// Animation scale factor (f32, default 1.0).
    ///
    /// Verified via `Model::Model` constructor: field at +0x84, initialized to 1.0.
    /// Not yet used - reserved for future implementation.
    #[allow(dead_code)]
    pub const ANIMATION_SCALE: usize = 0x84;
    /// Supermodel name (null-terminated string, up to 32 chars within 36-byte field).
    ///
    /// Verified via `InputBinary::Reset`: `FindModel((char*)(buf+0x88))`.
    /// Constructor initializes to `'\0'` (empty string = no supermodel).
    pub const SUPERMODEL_NAME: usize = 0x88;
    /// Size of the supermodel name field in the binary header.
    pub const SUPERMODEL_NAME_SIZE: usize = 32;
    /// Offset to the array of name string pointers.
    pub const NAME_OFFSETS_PTR: usize = 0xB8;
    /// Number of names in the name table.
    pub const NAME_COUNT: usize = 0xBC;
}

/// Size of the base node header in the binary format (bytes 0x00–0x4F).
///
/// The binary format uses 3-field arrays (ptr, count_used, count_allocated)
/// for children, controller keys, and controller data - verified empirically
/// against `c_dewback.mdl` extracted from vanilla K1 via `vanilla-inspector`.
pub(crate) const NODE_HEADER_SIZE: usize = 0x50;

/// Extra header size for Light nodes (92 bytes).
///
/// Verified via Ghidra struct `MdlNodeLight` (172 total − 80 base = 92).
/// See `docs/notes/evidence_log.md` Non-Mesh Node Type Structs.
pub(crate) const LIGHT_EXTRA_SIZE: usize = 0x5C;

/// Extra header size for Reference nodes (36 bytes = char[32] + i32).
///
/// Verified via Ghidra struct `MdlNodeReference` (116 total − 80 base = 36).
/// See `docs/notes/evidence_log.md` Non-Mesh Node Type Structs.
pub(crate) const REFERENCE_EXTRA_SIZE: usize = 0x24;

/// Extra header size for Emitter nodes (224 bytes).
///
/// All inline fixed-size data - no pointer relocation needed.
/// Verified via Ghidra struct `MdlNodeEmitter` (304 total − 80 base = 224).
/// See `docs/notes/evidence_log.md` Non-Mesh Node Type Structs.
pub(crate) const EMITTER_EXTRA_SIZE: usize = 0xE0;

/// Offsets within a Node Header (0x50 = 80 bytes).
///
/// Array fields use 3 × u32 (ptr, count_used, count_allocated) - the allocated
/// count mirrors used count on disk and is ignored during reading.
///
/// Empirically verified against `c_dewback.mdl` (102 nodes, vanilla K1).
/// See `docs/notes/evidence_log.md` ResetMdlNodeParts.
pub(crate) mod node_offsets {
    /// Node type flags (u16).
    pub const FLAGS: usize = 0x00;
    /// Node index (u16) used for name lookup.
    pub const NODE_ID: usize = 0x04;
    /// Local position X coordinate (f32).
    pub const POS_X: usize = 0x10;
    /// Orientation quaternion W component (f32). Layout: w, x, y, z.
    ///
    /// Verified via `Quaternion` struct in Ghidra: field order is {w, x, y, z}.
    pub const ORIENTATION_W: usize = 0x1C;
    /// Offset to the array of child node pointers.
    pub const CHILD_ARRAY_PTR: usize = 0x2C;
    /// Number of child nodes (used count).
    pub const CHILD_COUNT: usize = 0x30;
    // 0x34: child array allocated count (ignored)
    /// Offset to the array of controller key headers.
    pub const CONTROLLER_KEY_PTR: usize = 0x38;
    /// Number of controller keys (used count).
    pub const CONTROLLER_KEY_COUNT: usize = 0x3C;
    // 0x40: controller key array allocated count (ignored)
    /// Offset to the array of controller data (floats).
    pub const CONTROLLER_DATA_PTR: usize = 0x44;
    /// Number of controller data elements (floats, used count).
    pub const CONTROLLER_DATA_COUNT: usize = 0x48;
    // 0x4C: controller data array allocated count (ignored)
}

/// Extra header size for TriMesh nodes (332 bytes = 0x14C).
///
/// MdlNodeTriMesh is 412 bytes total; the base MdlNode is 80 bytes.
/// Verified via Ghidra struct `MdlNodeTriMesh` (412 bytes total).
/// See `docs/notes/evidence_log.md` §MdlNodeTriMesh.
pub(crate) const MESH_EXTRA_SIZE: usize = 0x14C;

/// Extra header size for Skin nodes beyond TriMesh (100 bytes = 0x64).
///
/// MdlNodeSkin is 512 bytes total (412 TriMesh + 100 extra).
/// Verified via Ghidra struct `MdlNodeSkin` and `InputBinary::ResetSkin`
/// (`0x004a01b0`). See `docs/notes/evidence_log.md` §Mesh Subtype Structs.
pub(crate) const SKIN_EXTRA_SIZE: usize = 0x64;

/// Extra header size for AnimMesh nodes beyond TriMesh (56 bytes = 0x38).
///
/// MdlNodeAnimMesh is 468 bytes total (412 TriMesh + 56 extra).
/// Verified via Ghidra struct `MdlNodeAnimMesh` and `InputBinary::ResetAnim`
/// (`0x004a0060`). See `docs/notes/evidence_log.md` §Mesh Subtype Structs.
pub(crate) const ANIM_MESH_EXTRA_SIZE: usize = 0x38;

/// Extra header size for AABB nodes beyond TriMesh (4 bytes).
///
/// MdlNodeAABB is 416 bytes total (412 TriMesh + 4 extra).
/// The 4-byte extra is a root pointer to the AABB binary search tree,
/// which is stored inline in the MDL content blob as a flattened binary tree.
///
/// Verified via `ResetMdlNode` inline processing and `ResetAABBTree`
/// (`0x004a0260`). See `docs/notes/evidence_log.md` §Mesh Subtype Structs.
pub(crate) const AABB_EXTRA_SIZE: usize = 0x04;

/// Extra header size for Saber nodes beyond TriMesh (20 bytes = 0x14).
///
/// MdlNodeLightsaber is 432 bytes total (412 TriMesh + 20 extra).
/// Contains 3 relocated data pointers and 2 runtime GL pool IDs.
///
/// Verified via `InputBinary::ResetLightsaber` (`0x004a0460`) and
/// `ParseNode` allocation (`operator_new(0x1B0)`).
/// See `docs/notes/evidence_log.md` §Mesh Subtype Structs.
pub(crate) const SABER_EXTRA_SIZE: usize = 0x14;

/// Extra header size for DanglyMesh nodes beyond TriMesh (28 bytes = 0x1C).
///
/// MdlNodeDanglyMesh is 440 bytes total (412 TriMesh + 28 extra).
/// Verified via Ghidra struct `MdlNodeDanglyMesh` and `InputBinary::ResetDangly`
/// (`0x004a0100`). See `docs/notes/evidence_log.md` §Mesh Subtype Structs.
pub(crate) const DANGLY_EXTRA_SIZE: usize = 0x1C;

/// Size of a single MaxFace entry in the face array (32 bytes).
///
/// Layout: plane_normal(3×f32) + plane_distance(f32) + surface_id(u32)
/// + adjacent(3×u16) + vertex_indices(3×u16).
///
/// Verified via Ghidra struct `MaxFace` (32 bytes) and the `0x1A` vertex-index
/// offset constant in `InternalGenVertices` functions.
/// See `docs/notes/evidence_log.md` §MdlNodeTriMesh.
pub(crate) const MAX_FACE_SIZE: usize = 32;

/// Offsets within a TriMesh extra header (relative to mesh extra start, i.e.
/// `MdlNodeTriMesh` absolute offset 0x50).
///
/// Verified against `InputBinary::ResetTriMeshParts` (`0x004a0c00`)
/// and Ghidra struct `MdlNodeTriMesh` (412 bytes).
/// See `docs/notes/evidence_log.md` §MdlNodeTriMesh.
pub(crate) mod mesh_offsets {
    /// Face CExoArrayList data pointer (u32, relocated). Extra +0x08.
    pub const FACE_ARRAY_OFFSET: usize = 0x08;
    /// Number of faces (u32, CExoArrayList.size). Extra +0x0C.
    pub const FACE_COUNT: usize = 0x0C;

    /// Per-vertex stride in MDX data (u32).
    ///
    /// At MdlNodeTriMesh absolute +0x14C, mesh extra offset +0xFC.
    /// Verified via `ResetTriMeshParts`: `field34_0x14c * vertex_count`
    /// computes total vertex data size.
    pub const VERTEX_STRUCT_SIZE: usize = 0xFC;

    /// Number of vertices (u16).
    ///
    /// At MdlNodeTriMesh absolute +0x180, mesh extra offset +0x130.
    /// Verified via `ResetTriMeshParts`: `field47_0x180` cast to `(short)`.
    pub const VERTEX_COUNT: usize = 0x130;

    /// Shadow flag (bool/u8). MdlNodeTriMesh absolute +0x187, extra +0x137.
    pub const SHADOW: usize = 0x137;

    /// Render flag (bool/u8). MdlNodeTriMesh absolute +0x189, extra +0x139.
    pub const RENDER: usize = 0x139;

    /// Offset into MDX buffer for vertex data (u32, relocated).
    ///
    /// At MdlNodeTriMesh absolute +0x198, mesh extra offset +0x148.
    /// Verified via `ResetTriMeshParts`: `field60_0x198` relocated as
    /// `param_2 + offset`.
    pub const MDX_OFFSET: usize = 0x148;

    // --- MDX vertex attribute layout fields ---
    // These fields control which vertex attributes are present in the MDX
    // companion file and where each attribute sits within each vertex's stride.
    //
    // Verified via Ghidra struct `MdlNodeTriMesh` and vanilla K1 hex dumps.
    // See `docs/notes/evidence_log.md` §MDX Vertex Layout.

    /// MDX vertex attribute flags bitfield (u32). Extra +0x100.
    ///
    /// Bits: 0x01=position, 0x02=UV1, 0x04=UV2, 0x08=UV3, 0x10=UV4,
    /// 0x20=normal, 0x80=tangent_space. Vertex colors have no flag bit
    /// (presence determined by offset != -1).
    pub const MDX_VERTEX_FLAGS: usize = 0x100;
    /// Byte offset of position data within each MDX vertex (i32). Extra +0x104.
    /// Value -1 (0xFFFFFFFF) means not present.
    pub const MDX_POSITION_OFFSET: usize = 0x104;
    /// Byte offset of normal data within each MDX vertex (i32). Extra +0x108.
    pub const MDX_NORMAL_OFFSET: usize = 0x108;
    /// Byte offset of vertex color data within each MDX vertex (i32). Extra +0x10C.
    pub const MDX_COLOR_OFFSET: usize = 0x10C;
    /// Byte offset of UV1 texture coordinates within each MDX vertex (i32). Extra +0x110.
    pub const MDX_UV1_OFFSET: usize = 0x110;
    /// Byte offset of UV2 texture coordinates within each MDX vertex (i32). Extra +0x114.
    pub const MDX_UV2_OFFSET: usize = 0x114;
    /// Byte offset of UV3 texture coordinates within each MDX vertex (i32). Extra +0x118.
    pub const MDX_UV3_OFFSET: usize = 0x118;
    /// Byte offset of UV4 texture coordinates within each MDX vertex (i32). Extra +0x11C.
    pub const MDX_UV4_OFFSET: usize = 0x11C;
    /// Byte offset of tangent space data within each MDX vertex (i32). Extra +0x120.
    /// Tangent space is 3×3 floats (tangent, bitangent, cross product) = 36 bytes.
    pub const MDX_TANGENT_SPACE_OFFSET: usize = 0x120;
}

/// Offsets within a Skin extra header (relative to skin extra start,
/// i.e. byte 0x19C from the node base, immediately after the TriMesh header).
///
/// Verified via `InputBinary::ResetSkin` (`0x004a01b0`) and Ghidra struct
/// `MdlNodeSkin` (512 bytes total).
/// See `docs/notes/evidence_log.md` §Mesh Subtype Structs.
pub(crate) mod skin_offsets {
    /// Weights CExoArrayList pointer (u32, relocated). Extra +0x00.
    ///
    /// Points to an array of `SkinVertexWeight` structures.
    /// Contains per-vertex bone weight assignments.
    #[allow(dead_code)]
    pub const WEIGHTS_PTR: usize = 0x00;
    /// Number of weight entries (u32, CExoArrayList.size). Extra +0x04.
    #[allow(dead_code)]
    pub const WEIGHTS_COUNT: usize = 0x04;
    // 0x08: CExoArrayList allocated count (ignored)
    // 0x0C..0x13: 8 bytes undefined region (reserved/padding)
    /// Bone weight data pointer (u32, relocated if count at +0x18 != 0). Extra +0x14.
    #[allow(dead_code)]
    pub const BONE_WEIGHT_DATA_PTR: usize = 0x14;
    /// Bone weight data count (i32, size guard for +0x14). Extra +0x18.
    #[allow(dead_code)]
    pub const BONE_WEIGHT_COUNT: usize = 0x18;
    /// Inverse bind rotation CExoArrayList pointer (u32, relocated). Extra +0x1C.
    ///
    /// Points to an array of Quaternion (4 × f32 = 16 bytes each).
    /// One entry per bone — transforms from bone space to model space.
    pub const QBONE_REF_INV_PTR: usize = 0x1C;
    /// Number of inverse bind rotations (u32, CExoArrayList.size). Extra +0x20.
    pub const QBONE_REF_INV_COUNT: usize = 0x20;
    // 0x24: CExoArrayList allocated count (ignored)
    /// Inverse bind translation CExoArrayList pointer (u32, relocated). Extra +0x28.
    ///
    /// Points to an array of Vector (3 × f32 = 12 bytes each).
    /// One entry per bone — translation from bone space to model space.
    pub const TBONE_REF_INV_PTR: usize = 0x28;
    /// Number of inverse bind translations (u32, CExoArrayList.size). Extra +0x2C.
    pub const TBONE_REF_INV_COUNT: usize = 0x2C;
    // 0x30: CExoArrayList allocated count (ignored)
    /// Bone constant indices CExoArrayList pointer (u32, relocated). Extra +0x34.
    ///
    /// Maps local bone index to global skeleton node index.
    pub const BONE_CONSTANT_INDICES_PTR: usize = 0x34;
    /// Number of bone constant indices (u32, CExoArrayList.size). Extra +0x38.
    pub const BONE_CONSTANT_INDICES_COUNT: usize = 0x38;
    // 0x3C: CExoArrayList allocated count (ignored)
    // 0x40..0x63: 36 bytes undefined region (reserved/padding to 512)
}

/// Offsets within an AnimMesh extra header (relative to anim extra start,
/// i.e. byte 0x19C from the node base, immediately after the TriMesh header).
///
/// Verified via `InputBinary::ResetAnim` (`0x004a0060`) and Ghidra struct
/// `MdlNodeAnimMesh` (468 bytes total).
/// See `docs/notes/evidence_log.md` §Mesh Subtype Structs.
pub(crate) mod anim_mesh_offsets {
    /// Animation sampling period (f32). Extra +0x00.
    pub const SAMPLE_PERIOD: usize = 0x00;
    /// Animated vertex positions CExoArrayList pointer (u32, relocated). Extra +0x04.
    ///
    /// Points to an array of Vector (3 × f32 = 12 bytes each).
    pub const ANIM_VERTS_PTR: usize = 0x04;
    /// Number of animated vertex positions (u32, CExoArrayList.size). Extra +0x08.
    pub const ANIM_VERTS_COUNT: usize = 0x08;
    // 0x0C: CExoArrayList allocated count (ignored)
    /// Animated texture coordinates CExoArrayList pointer (u32, relocated). Extra +0x10.
    ///
    /// Points to an array of Vector (3 × f32 = 12 bytes each).
    pub const ANIM_T_VERTS_PTR: usize = 0x10;
    /// Number of animated texture coordinates (u32, CExoArrayList.size). Extra +0x14.
    pub const ANIM_T_VERTS_COUNT: usize = 0x14;
    // 0x18: CExoArrayList allocated count (ignored)
    // +0x1C..+0x37: 3 data pointers with size guards + padding (28 bytes)
    //   Preserved as raw header bytes for roundtrip fidelity.
}

/// Offsets within a DanglyMesh extra header (relative to dangly extra start,
/// i.e. byte 0x19C from the node base, immediately after the TriMesh header).
///
/// Verified via `InputBinary::ResetDangly` (`0x004a0100`) and Ghidra struct
/// `MdlNodeDanglyMesh` (440 bytes total).
/// See `docs/notes/evidence_log.md` §Mesh Subtype Structs.
pub(crate) mod dangly_offsets {
    /// Per-vertex constraint values CExoArrayList pointer (u32, relocated). Extra +0x00.
    pub const CONSTRAINTS_PTR: usize = 0x00;
    /// Number of constraint values (u32, CExoArrayList.size). Extra +0x04.
    pub const CONSTRAINTS_COUNT: usize = 0x04;
    // 0x08: CExoArrayList allocated count (ignored on read)
    /// Maximum displacement distance (f32). Extra +0x0C.
    pub const DISPLACEMENT: usize = 0x0C;
    /// Spring tightness factor (f32). Extra +0x10.
    pub const TIGHTNESS: usize = 0x10;
    /// Oscillation period (f32). Extra +0x14.
    pub const PERIOD: usize = 0x14;
    /// Conditional data pointer (u32, relocated if vertex_count > 0). Extra +0x18.
    ///
    /// Not yet used — reserved for future implementation.
    #[allow(dead_code)]
    pub const DATA_PTR: usize = 0x18;
}

/// Bitflags for node type identification in the on-disk binary format.
///
/// Node type constants verified at `0x00740a18` in `swkotor.exe`:
/// `0x01, 0x03, 0x05, 0x09, 0x11, 0x21, 0x61, 0xA1, 0x121, 0x221, 0x401, 0x821`.
/// See `docs/notes/evidence_log.md` ResetMdlNode.
pub mod node_flags {
    /// Node has a header (always set).
    pub const HEADER: u32 = 0x0001;
    /// Node contains light data.
    pub const LIGHT: u32 = 0x0002;
    /// Node contains emitter data.
    pub const EMITTER: u32 = 0x0004;
    /// Node contains camera data.
    pub const CAMERA: u32 = 0x0008;
    /// Node is a reference to another model.
    pub const REFERENCE: u32 = 0x0010;
    /// Node contains mesh geometry.
    pub const MESH: u32 = 0x0020;
    /// Node contains skinning weights.
    pub const SKIN: u32 = 0x0040;
    /// Node contains animation data.
    pub const ANIM: u32 = 0x0080;
    /// Node contains dangly mesh physics.
    pub const DANGLY: u32 = 0x0100;
    /// Node contains an AABB tree (walkmesh).
    pub const AABB: u32 = 0x0200;
    /// Node contains saber blade data.
    pub const SABER: u32 = 0x0800;
}

/// MDL binary parsing error type.
#[derive(Debug, thiserror::Error)]
pub enum MdlError {
    /// An I/O error occurred.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    /// A binary layout error occurred (e.g. out of bounds).
    #[error("binary layout error: {0}")]
    Binary(#[from] crate::binary::BinaryLayoutError),

    /// The MDL header is structurally invalid.
    #[error("invalid MDL header: {0}")]
    InvalidHeader(String),

    /// The MDL data is structurally invalid.
    #[error("invalid MDL data: {0}")]
    InvalidData(String),

    /// A value exceeds the on-disk field width during writing.
    #[error("value overflow while writing field `{0}`")]
    ValueOverflow(&'static str),
}

/// A node in the MDL hierarchy.
#[derive(Debug, Clone, PartialEq)]
pub struct MdlNode {
    /// Name of the node resolved from the model's name table.
    pub name: String,
    /// Parent index (if any).
    pub parent_index: Option<u16>,
    /// Child nodes attached to this node.
    pub children: Vec<MdlNode>,
    /// Local position (x, y, z).
    pub position: [f32; 3],
    /// Local orientation quaternion (w, x, y, z).
    ///
    /// Matches the engine's `Quaternion` struct field order (Ghidra-verified).
    /// Identity quaternion is `[1.0, 0.0, 0.0, 0.0]`.
    pub rotation: [f32; 4],
    /// Type-specific node data (determines node type and carries type-specific fields).
    ///
    /// Use [`MdlNodeData::flags()`] to get the binary flags for serialization.
    pub node_data: MdlNodeData,
    /// Controllers attached to this node.
    pub controllers: Vec<MdlController>,
    /// Padding bytes from node header +0x02..+0x03 (between flags and node_id).
    ///
    /// Preserved verbatim for roundtrip fidelity per the reserved field rule.
    /// Zero for newly constructed nodes.
    pub header_padding_02: [u8; 2],
    /// Unknown bytes from node header +0x06..+0x0F (between node_id and position).
    ///
    /// Contains two 4-byte fields at +0x08 and +0x0C that are relocated as
    /// pointers by `ResetMdlNodeParts` (`0x004a0b60`). On disk these contain
    /// file-relative offsets; in memory they become absolute pointers.
    ///
    /// Preserved verbatim for roundtrip fidelity per the reserved field rule.
    /// Zero for newly constructed nodes.
    pub header_unknown_06: [u8; 10],
}

impl MdlNode {
    /// Checks if this node contains mesh geometry (Flag 0x0020).
    pub fn is_mesh(&self) -> bool {
        self.node_data.mesh().is_some()
    }

    /// Checks if this node contains light data (Flag 0x0002).
    pub fn is_light(&self) -> bool {
        matches!(self.node_data, MdlNodeData::Light(_))
    }

    /// Checks if this node contains emitter data (Flag 0x0004).
    pub fn is_emitter(&self) -> bool {
        matches!(self.node_data, MdlNodeData::Emitter(_))
    }

    /// Checks if this node is a reference to another model (Flag 0x0010).
    pub fn is_reference(&self) -> bool {
        matches!(self.node_data, MdlNodeData::Reference(_))
    }

    /// Checks if this node contains skinning weights (Flag 0x0040).
    pub fn is_skin(&self) -> bool {
        matches!(self.node_data, MdlNodeData::Skin(_))
    }

    /// Checks if this node contains animation data (Flag 0x0080).
    pub fn is_anim(&self) -> bool {
        matches!(self.node_data, MdlNodeData::AnimMesh(_))
    }

    /// Checks if this node contains dangly mesh physics (Flag 0x0100).
    pub fn is_dangly(&self) -> bool {
        matches!(self.node_data, MdlNodeData::Dangly(_))
    }

    /// Checks if this node contains an AABB walkmesh tree (Flag 0x0200).
    pub fn is_aabb(&self) -> bool {
        matches!(self.node_data, MdlNodeData::Aabb(_))
    }

    /// Checks if this node contains camera data (Flag 0x0008).
    pub fn is_camera(&self) -> bool {
        matches!(self.node_data, MdlNodeData::Camera(_))
    }

    /// Checks if this node contains saber blade data (Flag 0x0800).
    pub fn is_saber(&self) -> bool {
        matches!(self.node_data, MdlNodeData::Saber(_))
    }
}

/// The high-level MDL container.
#[derive(Debug, Clone, PartialEq)]
pub struct Mdl {
    /// The root node of the model hierarchy.
    pub root_node: MdlNode,
    /// The supermodel name (from header).
    pub supermodel_name: String,
    /// Total node count (from header).
    pub node_count: u32,
    /// Classification (from header).
    pub classification: u8,
}

/// Result of writing an MDL model with its companion MDX vertex data.
///
/// The MDL and MDX files are always written as a pair — the MDL contains
/// header references to vertex data stored in the MDX buffer.
#[derive(Debug, Clone)]
pub struct MdlWriteResult {
    /// The MDL binary data.
    pub mdl_bytes: Vec<u8>,
    /// The MDX vertex data.
    pub mdx_bytes: Vec<u8>,
}

impl DecodeBinary for Mdl {
    type Error = MdlError;

    /// Decodes an MDL model from raw bytes without MDX vertex data.
    ///
    /// For models with companion MDX data, use [`read_mdl_from_bytes`] directly
    /// with the `mdx_bytes` parameter.
    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error> {
        read_mdl_from_bytes(bytes, None)
    }
}

impl EncodeBinary for Mdl {
    type Error = MdlError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_mdl_to_vec(self)
    }
}
