//! Node-specific data types for the MDL hierarchy.
//!
//! Each MDL node carries a base header (name, transform, controllers) plus
//! type-specific data determined by the node's bitflags. This module defines
//! the [`MdlNodeData`] enum that discriminates between node types, along with
//! the concrete structs for each variant.
//!
//! ## Node Type Hierarchy
//!
//! The engine uses a class hierarchy rooted at `MdlNode`:
//! - `MdlNode` (base) → `MdlNodeData::Base`
//! - `MdlNodeLight` → `MdlNodeData::Light`
//! - `MdlNodeEmitter` → `MdlNodeData::Emitter`
//! - `MdlNodeCamera` → `MdlNodeData::Camera`
//! - `MdlNodeReference` → `MdlNodeData::Reference`
//! - `MdlNodeTriMesh` → `MdlNodeData::Mesh`
//! - `MdlNodeSkin` (extends TriMesh) → `MdlNodeData::Skin`
//! - `MdlNodeAnimMesh` (extends TriMesh) → `MdlNodeData::AnimMesh`
//! - `MdlNodeDanglyMesh` (extends TriMesh) → `MdlNodeData::Dangly`
//! - `MdlNodeAABB` (extends TriMesh) → `MdlNodeData::Aabb`
//! - `MdlNodeSaber` (extends TriMesh) → `MdlNodeData::Saber`
//!
//! See `docs/notes/evidence_log.md` §Model Formats for Ghidra-verified
//! allocation sizes and field layouts.

/// Type-specific payload for an MDL node.
///
/// Determined at parse time from the node's [`super::node_flags`] bitfield.
/// Mesh-derived variants (Skin, AnimMesh, Dangly, Aabb, Saber) each contain
/// an [`MdlMesh`] plus type-specific extension fields.
#[derive(Debug, Clone)]
pub enum MdlNodeData {
    /// Pure hierarchy node with no type-specific data (flags = 0x0001).
    Base,
    /// Light node (flags & 0x0002).
    Light(MdlLight),
    /// Emitter node (flags & 0x0004).
    Emitter(MdlEmitter),
    /// Camera node (flags & 0x0008).
    Camera(MdlCamera),
    /// Reference to an external model (flags & 0x0010).
    Reference(MdlReference),
    /// Triangle mesh node (flags & 0x0020, no subtype flags).
    Mesh(MdlMesh),
    /// Skinned mesh with bone weights (flags & 0x0060).
    Skin(MdlSkin),
    /// Animated mesh with per-frame vertex sets (flags & 0x00A0).
    AnimMesh(MdlAnimMesh),
    /// Dangly mesh with physics constraints (flags & 0x0120).
    Dangly(MdlDangly),
    /// AABB walkmesh tree (flags & 0x0220).
    Aabb(MdlAabb),
    /// Lightsaber blade mesh (flags & 0x0820).
    Saber(MdlSaber),
}

impl MdlNodeData {
    /// Returns the binary flags for this node type.
    ///
    /// These are the on-disk bitflags written at node offset `0x00`.
    /// Derived from the variant rather than stored independently, ensuring
    /// the type system and binary representation stay in sync.
    ///
    /// See [`super::node_flags`] for the individual flag constants.
    pub fn flags(&self) -> u32 {
        use super::node_flags;
        match self {
            MdlNodeData::Base => node_flags::HEADER,
            MdlNodeData::Light(_) => node_flags::HEADER | node_flags::LIGHT,
            MdlNodeData::Emitter(_) => node_flags::HEADER | node_flags::EMITTER,
            MdlNodeData::Camera(_) => node_flags::HEADER | node_flags::CAMERA,
            MdlNodeData::Reference(_) => node_flags::HEADER | node_flags::REFERENCE,
            MdlNodeData::Mesh(_) => node_flags::HEADER | node_flags::MESH,
            MdlNodeData::Skin(_) => node_flags::HEADER | node_flags::MESH | node_flags::SKIN,
            MdlNodeData::AnimMesh(_) => node_flags::HEADER | node_flags::MESH | node_flags::ANIM,
            MdlNodeData::Dangly(_) => node_flags::HEADER | node_flags::MESH | node_flags::DANGLY,
            MdlNodeData::Aabb(_) => node_flags::HEADER | node_flags::MESH | node_flags::AABB,
            MdlNodeData::Saber(_) => node_flags::HEADER | node_flags::MESH | node_flags::SABER,
        }
    }

    /// Returns a reference to the contained mesh, if this is a mesh-derived variant.
    pub fn mesh(&self) -> Option<&MdlMesh> {
        match self {
            MdlNodeData::Mesh(m) => Some(m),
            MdlNodeData::Skin(s) => Some(&s.mesh),
            MdlNodeData::AnimMesh(a) => Some(&a.mesh),
            MdlNodeData::Dangly(d) => Some(&d.mesh),
            MdlNodeData::Aabb(a) => Some(&a.mesh),
            MdlNodeData::Saber(s) => Some(&s.mesh),
            _ => None,
        }
    }

    /// Returns a mutable reference to the contained mesh, if this is a mesh-derived variant.
    pub fn mesh_mut(&mut self) -> Option<&mut MdlMesh> {
        match self {
            MdlNodeData::Mesh(m) => Some(m),
            MdlNodeData::Skin(s) => Some(&mut s.mesh),
            MdlNodeData::AnimMesh(a) => Some(&mut a.mesh),
            MdlNodeData::Dangly(d) => Some(&mut d.mesh),
            MdlNodeData::Aabb(a) => Some(&mut a.mesh),
            MdlNodeData::Saber(s) => Some(&mut s.mesh),
            _ => None,
        }
    }
}

/// A triangle mesh contained within a node.
#[derive(Debug, Clone)]
pub struct MdlMesh {
    /// Vertex positions read from MDX data.
    pub vertices: Vec<[f32; 3]>,
    /// Triangular faces (indices into the vertex array).
    pub faces: Vec<[u16; 3]>,
    /// Number of vertices declared in the mesh header.
    pub vertex_count: u16,
    /// Is this mesh renderable?
    pub render: bool,
    /// Does this mesh cast shadows?
    pub shadow: bool,
}

/// Light node data. Stub — fields will be populated in Slice 6a.
#[derive(Debug, Clone)]
pub struct MdlLight {
    // Placeholder for Slice 6a.
    _private: (),
}

impl MdlLight {
    /// Creates a stub light node (fields unparsed).
    pub(crate) fn stub() -> Self {
        MdlLight { _private: () }
    }
}

/// Emitter node data. Stub — fields will be populated in Slice 6d.
#[derive(Debug, Clone)]
pub struct MdlEmitter {
    // Placeholder for Slice 6d.
    _private: (),
}

impl MdlEmitter {
    /// Creates a stub emitter node (fields unparsed).
    pub(crate) fn stub() -> Self {
        MdlEmitter { _private: () }
    }
}

/// Camera node data.
///
/// Camera nodes have no type-specific binary data beyond the base 80-byte
/// node header. Confirmed via `ParseFieldDispatch` dispatch table — camera
/// (0x009) routes to the base `MdlNode::InternalParseField`, not a
/// camera-specific parser.
///
/// See `docs/notes/evidence_log.md` Non-Mesh Node Type Structs.
#[derive(Debug, Clone)]
pub struct MdlCamera {
    _private: (),
}

impl MdlCamera {
    /// Creates a camera node (no type-specific data).
    pub fn new() -> Self {
        MdlCamera { _private: () }
    }
}

impl Default for MdlCamera {
    fn default() -> Self {
        Self::new()
    }
}

/// Reference node data.
///
/// References an external model by name, with an optional reattachment flag.
/// Binary layout: 36 extra bytes after the base node header.
///
/// Verified via `MdlNodeReference::InternalParseField` (`0x00468070`) and
/// Ghidra struct `MdlNodeReference` (116 bytes total = 80 base + 36 extra).
/// See `docs/notes/evidence_log.md` §Non-Mesh Node Type Structs.
#[derive(Debug, Clone)]
pub struct MdlReference {
    /// Referenced model name (up to 32 chars). Extra offset +0x00.
    pub ref_model: String,
    /// Whether this reference can be reattached (default 0). Extra offset +0x20.
    pub reattachable: i32,
}

/// Skinned mesh with bone weight data.
///
/// Extends [`MdlMesh`] with bone indices and weights per vertex.
/// Stub — extension fields will be populated in Slice 7.
#[derive(Debug, Clone)]
pub struct MdlSkin {
    /// The base triangle mesh.
    pub mesh: MdlMesh,
}

/// Animated mesh with per-frame vertex sets.
///
/// Extends [`MdlMesh`] with animation vertex data.
/// Stub — extension fields will be populated in Slice 7.
#[derive(Debug, Clone)]
pub struct MdlAnimMesh {
    /// The base triangle mesh.
    pub mesh: MdlMesh,
}

/// Dangly mesh with physics constraints.
///
/// Extends [`MdlMesh`] with constraint and displacement data.
/// Stub — extension fields will be populated in Slice 7.
#[derive(Debug, Clone)]
pub struct MdlDangly {
    /// The base triangle mesh.
    pub mesh: MdlMesh,
}

/// AABB walkmesh tree node.
///
/// Extends [`MdlMesh`] with a bounding-volume hierarchy.
/// Stub — extension fields will be populated in Slice 7.
#[derive(Debug, Clone)]
pub struct MdlAabb {
    /// The base triangle mesh.
    pub mesh: MdlMesh,
}

/// Lightsaber blade mesh.
///
/// Extends [`MdlMesh`] with saber-specific geometry.
/// Stub — extension fields will be populated in Slice 7.
#[derive(Debug, Clone)]
pub struct MdlSaber {
    /// The base triangle mesh.
    pub mesh: MdlMesh,
}
