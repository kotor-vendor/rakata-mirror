//! BWM/WOK binary reader and writer.
//!
//! BWM is KotOR's binary walkmesh container format. The same binary layout is
//! used by `.wok` (area walkmesh), `.pwk` (placeable walkmesh), and `.dwk`
//! (door walkmesh) resources.
//!
//! This module provides lossless table-level parsing and deterministic
//! serialization for the binary `BWM V1.0` layout.
//!
//! ## Format Layout
//! ```text
//! +------------------------------+ 0x0000
//! | Header (136 bytes)           |
//! | "BWM " + "V1.0" +            |
//! | properties + counts/offsets  |
//! +------------------------------+ vertex_offset
//! | Vertices                     |
//! | 12 bytes * vertex_count      |
//! +------------------------------+ face_indices_offset
//! | Face indices                 |
//! | 12 bytes * face_count        |
//! +------------------------------+ materials_offset
//! | Face materials               |
//! | 4 bytes * face_count         |
//! +------------------------------+ normals_offset
//! | Face normals                 |
//! | 12 bytes * face_count        |
//! +------------------------------+ planar_distances_offset
//! | Planar distances             |
//! | 4 bytes * face_count         |
//! +------------------------------+ aabb_offset
//! | AABB nodes                   |
//! | 44 bytes * aabb_count        |
//! +------------------------------+ adjacency_offset
//! | Adjacency table              |
//! | 12 bytes * adjacency_count   |
//! +------------------------------+ edges_offset
//! | Edge transitions             |
//! | 8 bytes * edge_count         |
//! +------------------------------+ perimeters_offset
//! | Perimeter entries            |
//! | 4 bytes * perimeter_count    |
//! +------------------------------+
//! ```

use num_enum::{IntoPrimitive, TryFromPrimitive};
use std::io::{Cursor, Read, Write};
use thiserror::Error;

use crate::binary::{self, write_f32, write_u32, DecodeBinary, EncodeBinary};

/// Binary BWM header size.
const FILE_HEADER_SIZE: usize = 136;
/// Vertex row size (`x, y, z` float32).
const VERTEX_ENTRY_SIZE: usize = 12;
/// Face-index row size (`i1, i2, i3` u32).
const FACE_INDEX_ENTRY_SIZE: usize = 12;
/// Face-material row size (`material_id` u32).
const MATERIAL_ENTRY_SIZE: usize = 4;
/// Face-normal row size (`x, y, z` float32).
const NORMAL_ENTRY_SIZE: usize = 12;
/// Planar-distance row size (`distance` float32).
const DISTANCE_ENTRY_SIZE: usize = 4;
/// AABB-node row size.
const AABB_ENTRY_SIZE: usize = 44;
/// Adjacency row size (`edge_ref[3]` i32).
const ADJACENCY_ENTRY_SIZE: usize = 12;
/// Edge row size (`edge_index`, `transition`) i32.
const EDGE_ENTRY_SIZE: usize = 8;
/// Perimeter row size (`edge_table_index`) u32.
const PERIMETER_ENTRY_SIZE: usize = 4;
/// BWM magic.
const BWM_MAGIC: [u8; 4] = *b"BWM ";
/// BWM version used by KotOR.
const BWM_VERSION_V10: [u8; 4] = *b"V1.0";

/// ASCII reader.
pub mod ascii_reader;
/// ASCII writer.
pub mod ascii_writer;

pub use ascii_reader::{read_bwm_ascii, BwmAsciiError};
pub use ascii_writer::write_bwm_ascii;

/// Surface material IDs used in walkmeshes.
///
/// These correspond to row indices in `surfacemat.2DA`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, IntoPrimitive, TryFromPrimitive)]
#[repr(u32)]
pub enum SurfaceMaterial {
    /// Undefined material.
    Undefined = 0,
    /// Dirt.
    Dirt = 1,
    /// Obscuring (Grass).
    Obscuring = 2,
    /// Stone.
    Stone = 3,
    /// Wood.
    Wood = 4,
    /// Water.
    Water = 5,
    /// Non-walkable.
    NonWalk = 6,
    /// Transparent.
    Transparent = 7,
    /// Carpet.
    Carpet = 8,
    /// Metal.
    Metal = 9,
    /// Puddles.
    Puddles = 10,
    /// Swamp.
    Swamp = 11,
    /// Mud.
    Mud = 12,
    /// Leaves.
    Leaves = 13,
    /// Lava.
    Lava = 14,
    /// Bottomless Pit.
    BottomlessPit = 15,
    /// Deep Water.
    DeepWater = 16,
    /// Door.
    Door = 17,
    /// Non-walkable (Grass).
    NonWalkGrass = 18,
    /// Non-walkable (Stone).
    NonWalkStone = 19,
    /// Non-walkable (Wood).
    NonWalkWood = 20,
    /// Non-walkable (Water).
    NonWalkWater = 21,
    /// Non-walkable (Glass).
    NonWalkGlass = 22,
    /// Non-walkable (Carpet).
    NonWalkCarpet = 23,
    /// Non-walkable (Metal).
    NonWalkMetal = 24,
    /// Non-walkable (Puddles).
    NonWalkPuddles = 25,
    /// Non-walkable (Swamp).
    NonWalkSwamp = 26,
    /// Non-walkable (Mud).
    NonWalkMud = 27,
    /// Non-walkable (Leaves).
    NonWalkLeaves = 28,
    /// Non-walkable (Lava).
    NonWalkLava = 29,
    /// Non-walkable (Bottomless Pit).
    NonWalkBottomlessPit = 30,
}

impl SurfaceMaterial {
    /// Returns true if this material is typically walkable.
    ///
    /// This mimics the `Walk` column in `surfacemat.2DA`.
    pub fn is_walkable(self) -> bool {
        !matches!(
            self,
            Self::NonWalk
                | Self::BottomlessPit
                | Self::DeepWater
                | Self::NonWalkGrass
                | Self::NonWalkStone
                | Self::NonWalkWood
                | Self::NonWalkWater
                | Self::NonWalkGlass
                | Self::NonWalkCarpet
                | Self::NonWalkMetal
                | Self::NonWalkPuddles
                | Self::NonWalkSwamp
                | Self::NonWalkMud
                | Self::NonWalkLeaves
                | Self::NonWalkLava
                | Self::NonWalkBottomlessPit
        )
    }
}

/// Known walkmesh type values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, IntoPrimitive, TryFromPrimitive)]
#[repr(u32)]
pub enum BwmType {
    /// Placeable/door walkmesh (`PWK`/`DWK`) in local coordinates.
    PlaceableOrDoor = 0,
    /// Area walkmesh (`WOK`) in world coordinates.
    AreaModel = 1,
}

/// Lossless walkmesh-type wrapper.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BwmTypeCode(u32);

impl BwmTypeCode {
    /// Creates a type code from a raw on-disk value.
    pub const fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    /// Returns the raw on-disk value.
    pub const fn raw(self) -> u32 {
        self.0
    }

    /// Returns the known walkmesh type for this code when available.
    pub fn known(self) -> Option<BwmType> {
        BwmType::try_from(self.0).ok()
    }
}

impl From<BwmType> for BwmTypeCode {
    fn from(value: BwmType) -> Self {
        Self(u32::from(value))
    }
}

/// Three-dimensional vector value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BwmVec3 {
    /// X component.
    pub x: f32,
    /// Y component.
    pub y: f32,
    /// Z component.
    pub z: f32,
}

impl BwmVec3 {
    /// Creates a vector from components.
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
}

/// One face row assembled from index/material/normal/distance tables.
#[derive(Debug, Clone, PartialEq)]
pub struct BwmFace {
    /// Vertex indices into [`Bwm::vertices`].
    pub vertex_indices: [u32; 3],
    /// Surface material ID.
    pub material_id: u32,
    /// Face normal vector.
    pub normal: BwmVec3,
    /// Plane distance coefficient.
    pub planar_distance: f32,
}

/// One AABB-node row.
#[derive(Debug, Clone, PartialEq)]
pub struct BwmAabbNode {
    /// Bounding-box minimum.
    pub bb_min: BwmVec3,
    /// Bounding-box maximum.
    pub bb_max: BwmVec3,
    /// Face index or `0xFFFF_FFFF` when this node is interior-only.
    pub face_index: u32,
    /// Unknown node field (commonly `4`).
    pub unknown: u32,
    /// Split-plane axis/value identifier.
    pub split_axis: u32,
    /// Left-child node index or `0xFFFF_FFFF`.
    pub left_child: u32,
    /// Right-child node index or `0xFFFF_FFFF`.
    pub right_child: u32,
}

/// One adjacency row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BwmAdjacency {
    /// Edge references (`face_index * 3 + edge_index`), or `-1` for none.
    pub edge_refs: [i32; 3],
}

/// One edge-transition row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BwmEdge {
    /// Edge index (`face_index * 3 + edge_index`).
    pub edge_index: i32,
    /// Transition index or `-1` when absent.
    pub transition: i32,
}

/// In-memory binary BWM container.
#[derive(Debug, Clone, PartialEq)]
pub struct Bwm {
    /// Walkmesh type code.
    pub walkmesh_type: BwmTypeCode,
    /// Relative hook position #1.
    pub relative_hook1: BwmVec3,
    /// Relative hook position #2.
    pub relative_hook2: BwmVec3,
    /// Absolute hook position #1.
    pub absolute_hook1: BwmVec3,
    /// Absolute hook position #2.
    pub absolute_hook2: BwmVec3,
    /// Walkmesh position.
    pub position: BwmVec3,
    /// Unknown header field at offset `0x6C`.
    pub unknown: u32,
    /// Vertex array.
    pub vertices: Vec<BwmVec3>,
    /// Face rows.
    pub faces: Vec<BwmFace>,
    /// AABB nodes.
    pub aabb_nodes: Vec<BwmAabbNode>,
    /// Adjacency rows.
    pub adjacencies: Vec<BwmAdjacency>,
    /// Edge rows.
    pub edges: Vec<BwmEdge>,
    /// Perimeter entries (1-based edge-table indexes in canonical files).
    pub perimeters: Vec<u32>,
}

impl Default for Bwm {
    fn default() -> Self {
        Self {
            walkmesh_type: BwmTypeCode::from(BwmType::AreaModel),
            relative_hook1: BwmVec3::new(0.0, 0.0, 0.0),
            relative_hook2: BwmVec3::new(0.0, 0.0, 0.0),
            absolute_hook1: BwmVec3::new(0.0, 0.0, 0.0),
            absolute_hook2: BwmVec3::new(0.0, 0.0, 0.0),
            position: BwmVec3::new(0.0, 0.0, 0.0),
            unknown: 0,
            vertices: Vec::new(),
            faces: Vec::new(),
            aabb_nodes: Vec::new(),
            adjacencies: Vec::new(),
            edges: Vec::new(),
            perimeters: Vec::new(),
        }
    }
}

impl Bwm {
    /// Creates an empty walkmesh container.
    pub fn new() -> Self {
        Self::default()
    }
}

impl DecodeBinary for Bwm {
    type Error = BwmBinaryError;

    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error> {
        read_bwm_from_bytes(bytes)
    }
}

impl EncodeBinary for Bwm {
    type Error = BwmBinaryError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_bwm_to_vec(self)
    }
}

/// Errors produced while parsing or serializing BWM binary data.
#[derive(Debug, Error)]
pub enum BwmBinaryError {
    /// I/O read/write failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Header signature is not `BWM `.
    #[error("invalid BWM magic: {0:?}")]
    InvalidMagic([u8; 4]),
    /// Header version is unsupported.
    #[error("invalid BWM version: {0:?}")]
    InvalidVersion([u8; 4]),
    /// Header/body layout is invalid or truncated.
    #[error("invalid BWM header: {0}")]
    InvalidHeader(String),
    /// Walkmesh content is structurally invalid.
    #[error("invalid BWM data: {0}")]
    InvalidData(String),
    /// Value cannot fit on-disk integer width.
    #[error("value overflow while writing field `{0}`")]
    ValueOverflow(&'static str),
}

impl From<binary::BinaryLayoutError> for BwmBinaryError {
    fn from(error: binary::BinaryLayoutError) -> Self {
        Self::InvalidHeader(error.to_string())
    }
}

/// Reads BWM data from a reader.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_bwm<R: Read>(reader: &mut R) -> Result<Bwm, BwmBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_bwm_from_bytes(&bytes)
}

/// Reads BWM data from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_bwm_from_bytes(bytes: &[u8]) -> Result<Bwm, BwmBinaryError> {
    if bytes.len() < FILE_HEADER_SIZE {
        return Err(BwmBinaryError::InvalidHeader(
            "file smaller than BWM header".to_string(),
        ));
    }

    let magic = binary::read_fourcc(bytes, 0)?;
    binary::expect_fourcc(magic, BWM_MAGIC).map_err(BwmBinaryError::InvalidMagic)?;
    let version = binary::read_fourcc(bytes, 4)?;
    binary::expect_fourcc(version, BWM_VERSION_V10).map_err(BwmBinaryError::InvalidVersion)?;

    // --- Header properties (0x08..0x48) ---
    let walkmesh_type = BwmTypeCode::from_raw(binary::read_u32(bytes, 8)?); // 0x08
    let relative_hook1 = read_vec3(bytes, 12)?; // 0x0C
    let relative_hook2 = read_vec3(bytes, 24)?; // 0x18
    let absolute_hook1 = read_vec3(bytes, 36)?; // 0x24
    let absolute_hook2 = read_vec3(bytes, 48)?; // 0x30
    let position = read_vec3(bytes, 60)?; // 0x3C

    // --- Table counts and offsets (0x48..0x88) ---
    let vertex_count = binary::checked_to_usize(binary::read_u32(bytes, 72)?, "vertex_count")?; // 0x48
    let vertex_offset = binary::checked_to_usize(binary::read_u32(bytes, 76)?, "vertex_offset")?; // 0x4C
    let face_count = binary::checked_to_usize(binary::read_u32(bytes, 80)?, "face_count")?; // 0x50
    let face_indices_offset =
        binary::checked_to_usize(binary::read_u32(bytes, 84)?, "face_indices_offset")?; // 0x54
    let materials_offset =
        binary::checked_to_usize(binary::read_u32(bytes, 88)?, "materials_offset")?; // 0x58
    let normals_offset = binary::checked_to_usize(binary::read_u32(bytes, 92)?, "normals_offset")?; // 0x5C
    let planar_distances_offset =
        binary::checked_to_usize(binary::read_u32(bytes, 96)?, "planar_distances_offset")?; // 0x60
    let aabb_count = binary::checked_to_usize(binary::read_u32(bytes, 100)?, "aabb_count")?; // 0x64
    let aabb_offset = binary::checked_to_usize(binary::read_u32(bytes, 104)?, "aabb_offset")?; // 0x68
    let unknown = binary::read_u32(bytes, 108)?; // 0x6C
    let adjacency_count =
        binary::checked_to_usize(binary::read_u32(bytes, 112)?, "adjacency_count")?; // 0x70
    let adjacency_offset =
        binary::checked_to_usize(binary::read_u32(bytes, 116)?, "adjacency_offset")?; // 0x74
    let edge_count = binary::checked_to_usize(binary::read_u32(bytes, 120)?, "edge_count")?; // 0x78
    let edges_offset = binary::checked_to_usize(binary::read_u32(bytes, 124)?, "edges_offset")?; // 0x7C
    let perimeter_count =
        binary::checked_to_usize(binary::read_u32(bytes, 128)?, "perimeter_count")?; // 0x80
    let perimeters_offset =
        binary::checked_to_usize(binary::read_u32(bytes, 132)?, "perimeters_offset")?; // 0x84

    // --- Validate all table extents fit within the file ---
    let vertices_size = checked_mul(vertex_count, VERTEX_ENTRY_SIZE, "vertices_size")?;
    binary::check_slice_in_bounds(bytes, vertex_offset, vertices_size, "vertices")?;
    let face_indices_size = checked_mul(face_count, FACE_INDEX_ENTRY_SIZE, "face_indices_size")?;
    binary::check_slice_in_bounds(
        bytes,
        face_indices_offset,
        face_indices_size,
        "face_indices",
    )?;
    let materials_size = checked_mul(face_count, MATERIAL_ENTRY_SIZE, "materials_size")?;
    binary::check_slice_in_bounds(bytes, materials_offset, materials_size, "materials")?;
    let normals_size = checked_mul(face_count, NORMAL_ENTRY_SIZE, "normals_size")?;
    binary::check_slice_in_bounds(bytes, normals_offset, normals_size, "normals")?;
    let distances_size = checked_mul(face_count, DISTANCE_ENTRY_SIZE, "distances_size")?;
    binary::check_slice_in_bounds(
        bytes,
        planar_distances_offset,
        distances_size,
        "planar_distances",
    )?;
    let aabb_size = checked_mul(aabb_count, AABB_ENTRY_SIZE, "aabb_size")?;
    binary::check_slice_in_bounds(bytes, aabb_offset, aabb_size, "aabb_nodes")?;
    let adjacency_size = checked_mul(adjacency_count, ADJACENCY_ENTRY_SIZE, "adjacency_size")?;
    binary::check_slice_in_bounds(bytes, adjacency_offset, adjacency_size, "adjacencies")?;
    let edge_size = checked_mul(edge_count, EDGE_ENTRY_SIZE, "edge_size")?;
    binary::check_slice_in_bounds(bytes, edges_offset, edge_size, "edges")?;
    let perimeter_size = checked_mul(perimeter_count, PERIMETER_ENTRY_SIZE, "perimeter_size")?;
    binary::check_slice_in_bounds(bytes, perimeters_offset, perimeter_size, "perimeters")?;

    // --- Read vertex table ---
    let mut vertices = Vec::with_capacity(vertex_count);
    for index in 0..vertex_count {
        let base = vertex_offset + index * VERTEX_ENTRY_SIZE;
        vertices.push(read_vec3(bytes, base)?);
    }

    // --- Read face tables (indices, materials, normals, planar distances) ---
    let mut faces = Vec::with_capacity(face_count);
    for index in 0..face_count {
        let indices_base = face_indices_offset + index * FACE_INDEX_ENTRY_SIZE;
        let i1 = binary::read_u32(bytes, indices_base)?;
        let i2 = binary::read_u32(bytes, indices_base + 4)?;
        let i3 = binary::read_u32(bytes, indices_base + 8)?;
        for (slot, value) in [i1, i2, i3].iter().enumerate() {
            let vertex_index = binary::checked_to_usize(*value, "face_vertex_index")?;
            if vertex_index >= vertices.len() {
                return Err(BwmBinaryError::InvalidData(format!(
                    "faces[{index}].vertex_indices[{slot}]={value} out of bounds for {} vertices",
                    vertices.len()
                )));
            }
        }

        let material_base = materials_offset + index * MATERIAL_ENTRY_SIZE;
        let material_id = binary::read_u32(bytes, material_base)?;
        let normal_base = normals_offset + index * NORMAL_ENTRY_SIZE;
        let normal = read_vec3(bytes, normal_base)?;
        let distance_base = planar_distances_offset + index * DISTANCE_ENTRY_SIZE;
        let planar_distance = binary::read_f32(bytes, distance_base)?;

        faces.push(BwmFace {
            vertex_indices: [i1, i2, i3],
            material_id,
            normal,
            planar_distance,
        });
    }

    // --- Read AABB tree nodes ---
    let mut aabb_nodes = Vec::with_capacity(aabb_count);
    for index in 0..aabb_count {
        let base = aabb_offset + index * AABB_ENTRY_SIZE;
        aabb_nodes.push(BwmAabbNode {
            bb_min: read_vec3(bytes, base)?,
            bb_max: read_vec3(bytes, base + 12)?,
            face_index: binary::read_u32(bytes, base + 24)?,
            unknown: binary::read_u32(bytes, base + 28)?,
            split_axis: binary::read_u32(bytes, base + 32)?,
            left_child: binary::read_u32(bytes, base + 36)?,
            right_child: binary::read_u32(bytes, base + 40)?,
        });
    }

    // --- Read adjacency, edge, and perimeter tables ---
    let mut adjacencies = Vec::with_capacity(adjacency_count);
    for index in 0..adjacency_count {
        let base = adjacency_offset + index * ADJACENCY_ENTRY_SIZE;
        adjacencies.push(BwmAdjacency {
            edge_refs: [
                read_i32(bytes, base)?,
                read_i32(bytes, base + 4)?,
                read_i32(bytes, base + 8)?,
            ],
        });
    }

    let mut edges = Vec::with_capacity(edge_count);
    for index in 0..edge_count {
        let base = edges_offset + index * EDGE_ENTRY_SIZE;
        edges.push(BwmEdge {
            edge_index: read_i32(bytes, base)?,
            transition: read_i32(bytes, base + 4)?,
        });
    }

    let mut perimeters = Vec::with_capacity(perimeter_count);
    for index in 0..perimeter_count {
        let base = perimeters_offset + index * PERIMETER_ENTRY_SIZE;
        perimeters.push(binary::read_u32(bytes, base)?);
    }

    Ok(Bwm {
        walkmesh_type,
        relative_hook1,
        relative_hook2,
        absolute_hook1,
        absolute_hook2,
        position,
        unknown,
        vertices,
        faces,
        aabb_nodes,
        adjacencies,
        edges,
        perimeters,
    })
}

/// Writes BWM data to a writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, bwm))
)]
pub fn write_bwm<W: Write>(writer: &mut W, bwm: &Bwm) -> Result<(), BwmBinaryError> {
    let vertex_count = bwm.vertices.len();
    let face_count = bwm.faces.len();
    let aabb_count = bwm.aabb_nodes.len();
    let adjacency_count = bwm.adjacencies.len();
    let edge_count = bwm.edges.len();
    let perimeter_count = bwm.perimeters.len();

    for (index, face) in bwm.faces.iter().enumerate() {
        for (slot, vertex_index) in face.vertex_indices.iter().enumerate() {
            let vertex_index = binary::checked_to_usize(*vertex_index, "face_vertex_index")?;
            if vertex_index >= vertex_count {
                return Err(BwmBinaryError::InvalidData(format!(
                    "faces[{index}].vertex_indices[{slot}] out of bounds for {vertex_count} vertices"
                )));
            }
        }
    }

    // --- Compute contiguous table offsets (each table follows the previous) ---
    let vertex_offset = FILE_HEADER_SIZE;
    let vertex_size = checked_mul(vertex_count, VERTEX_ENTRY_SIZE, "vertex_size")?;
    let face_indices_offset = checked_add(vertex_offset, vertex_size, "face_indices_offset")?;
    let face_indices_size = checked_mul(face_count, FACE_INDEX_ENTRY_SIZE, "face_indices_size")?;
    let materials_offset = checked_add(face_indices_offset, face_indices_size, "materials_offset")?;
    let materials_size = checked_mul(face_count, MATERIAL_ENTRY_SIZE, "materials_size")?;
    let normals_offset = checked_add(materials_offset, materials_size, "normals_offset")?;
    let normals_size = checked_mul(face_count, NORMAL_ENTRY_SIZE, "normals_size")?;
    let planar_distances_offset =
        checked_add(normals_offset, normals_size, "planar_distances_offset")?;
    let distances_size = checked_mul(face_count, DISTANCE_ENTRY_SIZE, "distances_size")?;
    let aabb_offset = checked_add(planar_distances_offset, distances_size, "aabb_offset")?;
    let aabb_size = checked_mul(aabb_count, AABB_ENTRY_SIZE, "aabb_size")?;
    let adjacency_offset = checked_add(aabb_offset, aabb_size, "adjacency_offset")?;
    let adjacency_size = checked_mul(adjacency_count, ADJACENCY_ENTRY_SIZE, "adjacency_size")?;
    let edges_offset = checked_add(adjacency_offset, adjacency_size, "edges_offset")?;
    let edge_size = checked_mul(edge_count, EDGE_ENTRY_SIZE, "edge_size")?;
    let perimeters_offset = checked_add(edges_offset, edge_size, "perimeters_offset")?;

    // --- Write header: magic + version (0x00..0x08) ---
    writer.write_all(&BWM_MAGIC)?;
    writer.write_all(&BWM_VERSION_V10)?;

    // --- Write header: properties (0x08..0x48) ---
    write_u32(writer, bwm.walkmesh_type.raw())?; // 0x08
    write_vec3(writer, bwm.relative_hook1)?; // 0x0C
    write_vec3(writer, bwm.relative_hook2)?; // 0x18
    write_vec3(writer, bwm.absolute_hook1)?; // 0x24
    write_vec3(writer, bwm.absolute_hook2)?; // 0x30
    write_vec3(writer, bwm.position)?; // 0x3C

    // --- Write header: table counts and offsets (0x48..0x88) ---
    write_u32(writer, usize_to_u32(vertex_count, "vertex_count")?)?; // 0x48
    write_u32(writer, usize_to_u32(vertex_offset, "vertex_offset")?)?; // 0x4C
    write_u32(writer, usize_to_u32(face_count, "face_count")?)?; // 0x50
    write_u32(
        writer,
        usize_to_u32(face_indices_offset, "face_indices_offset")?,
    )?; // 0x54
    write_u32(writer, usize_to_u32(materials_offset, "materials_offset")?)?; // 0x58
    write_u32(writer, usize_to_u32(normals_offset, "normals_offset")?)?; // 0x5C
    write_u32(
        writer,
        usize_to_u32(planar_distances_offset, "planar_distances_offset")?,
    )?; // 0x60
    write_u32(writer, usize_to_u32(aabb_count, "aabb_count")?)?; // 0x64
    write_u32(writer, usize_to_u32(aabb_offset, "aabb_offset")?)?; // 0x68
    write_u32(writer, bwm.unknown)?; // 0x6C
    write_u32(writer, usize_to_u32(adjacency_count, "adjacency_count")?)?; // 0x70
    write_u32(writer, usize_to_u32(adjacency_offset, "adjacency_offset")?)?; // 0x74
    write_u32(writer, usize_to_u32(edge_count, "edge_count")?)?; // 0x78
    write_u32(writer, usize_to_u32(edges_offset, "edges_offset")?)?; // 0x7C
    write_u32(writer, usize_to_u32(perimeter_count, "perimeter_count")?)?; // 0x80
    write_u32(
        writer,
        usize_to_u32(perimeters_offset, "perimeters_offset")?,
    )?; // 0x84

    // --- Write vertex table ---
    for vertex in &bwm.vertices {
        write_vec3(writer, *vertex)?;
    }

    // --- Write face tables (indices, materials, normals, planar distances) ---
    for face in &bwm.faces {
        write_u32(writer, face.vertex_indices[0])?;
        write_u32(writer, face.vertex_indices[1])?;
        write_u32(writer, face.vertex_indices[2])?;
    }
    for face in &bwm.faces {
        write_u32(writer, face.material_id)?;
    }
    for face in &bwm.faces {
        write_vec3(writer, face.normal)?;
    }
    for face in &bwm.faces {
        write_f32(writer, face.planar_distance)?;
    }

    // --- Write AABB tree nodes ---
    for node in &bwm.aabb_nodes {
        write_vec3(writer, node.bb_min)?;
        write_vec3(writer, node.bb_max)?;
        write_u32(writer, node.face_index)?;
        write_u32(writer, node.unknown)?;
        write_u32(writer, node.split_axis)?;
        write_u32(writer, node.left_child)?;
        write_u32(writer, node.right_child)?;
    }

    // --- Write adjacency, edge, and perimeter tables ---
    for adjacency in &bwm.adjacencies {
        // i32 → u32 cast preserves LE bit pattern for signed edge references
        write_u32(writer, adjacency.edge_refs[0] as u32)?;
        write_u32(writer, adjacency.edge_refs[1] as u32)?;
        write_u32(writer, adjacency.edge_refs[2] as u32)?;
    }
    for edge in &bwm.edges {
        write_u32(writer, edge.edge_index as u32)?;
        write_u32(writer, edge.transition as u32)?;
    }
    for perimeter in &bwm.perimeters {
        write_u32(writer, *perimeter)?;
    }

    Ok(())
}

/// Serializes BWM data to a byte vector.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(bwm)))]
pub fn write_bwm_to_vec(bwm: &Bwm) -> Result<Vec<u8>, BwmBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_bwm(&mut cursor, bwm)?;
    Ok(cursor.into_inner())
}

fn read_i32(bytes: &[u8], offset: usize) -> Result<i32, BwmBinaryError> {
    let raw = binary::read_u32(bytes, offset)?;
    Ok(i32::from_le_bytes(raw.to_le_bytes()))
}

fn read_vec3(bytes: &[u8], offset: usize) -> Result<BwmVec3, BwmBinaryError> {
    Ok(BwmVec3 {
        x: binary::read_f32(bytes, offset)?,
        y: binary::read_f32(bytes, offset + 4)?,
        z: binary::read_f32(bytes, offset + 8)?,
    })
}

fn write_vec3<W: Write>(writer: &mut W, value: BwmVec3) -> Result<(), BwmBinaryError> {
    write_f32(writer, value.x)?;
    write_f32(writer, value.y)?;
    write_f32(writer, value.z)?;
    Ok(())
}

fn checked_mul(lhs: usize, rhs: usize, field: &'static str) -> Result<usize, BwmBinaryError> {
    lhs.checked_mul(rhs)
        .ok_or(BwmBinaryError::ValueOverflow(field))
}

fn checked_add(lhs: usize, rhs: usize, field: &'static str) -> Result<usize, BwmBinaryError> {
    lhs.checked_add(rhs)
        .ok_or(BwmBinaryError::ValueOverflow(field))
}

fn usize_to_u32(value: usize, field: &'static str) -> Result<u32, BwmBinaryError> {
    u32::try_from(value).map_err(|_| BwmBinaryError::ValueOverflow(field))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PYKOTOR_TEST_WOK: &[u8] = include_bytes!("../../../fixtures/test.wok");
    const PYKOTOR_TOOLSET_WOK: &[u8] = include_bytes!("../../../fixtures/zio006j.wok");

    fn synthetic_bwm() -> Bwm {
        Bwm {
            walkmesh_type: BwmTypeCode::from(BwmType::AreaModel),
            relative_hook1: BwmVec3::new(1.0, 2.0, 3.0),
            relative_hook2: BwmVec3::new(4.0, 5.0, 6.0),
            absolute_hook1: BwmVec3::new(7.0, 8.0, 9.0),
            absolute_hook2: BwmVec3::new(10.0, 11.0, 12.0),
            position: BwmVec3::new(13.0, 14.0, 15.0),
            unknown: 4,
            vertices: vec![
                BwmVec3::new(0.0, 0.0, 0.0),
                BwmVec3::new(1.0, 0.0, 0.0),
                BwmVec3::new(0.0, 1.0, 0.0),
            ],
            faces: vec![BwmFace {
                vertex_indices: [0, 1, 2],
                material_id: 1,
                normal: BwmVec3::new(0.0, 0.0, 1.0),
                planar_distance: 0.0,
            }],
            aabb_nodes: vec![BwmAabbNode {
                bb_min: BwmVec3::new(0.0, 0.0, 0.0),
                bb_max: BwmVec3::new(1.0, 1.0, 0.0),
                face_index: 0,
                unknown: 4,
                split_axis: 0,
                left_child: 0xFFFF_FFFF,
                right_child: 0xFFFF_FFFF,
            }],
            adjacencies: vec![BwmAdjacency {
                edge_refs: [-1, -1, -1],
            }],
            edges: vec![BwmEdge {
                edge_index: 0,
                transition: -1,
            }],
            perimeters: vec![1],
        }
    }

    #[test]
    fn roundtrip_synthetic_bwm() {
        let bwm = synthetic_bwm();
        let bytes = write_bwm_to_vec(&bwm).expect("write should succeed");
        let parsed = read_bwm_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed, bwm);
    }

    #[test]
    fn writer_is_deterministic_for_synthetic_bwm() {
        let bwm = synthetic_bwm();
        let first = write_bwm_to_vec(&bwm).expect("first write should succeed");
        let second = write_bwm_to_vec(&bwm).expect("second write should succeed");
        assert_eq!(first, second);
    }

    #[test]
    fn parses_pykotor_wok_fixture() {
        let bwm = read_bwm_from_bytes(PYKOTOR_TEST_WOK).expect("fixture should parse");
        assert_eq!(bwm.walkmesh_type.known(), Some(BwmType::AreaModel));
        assert_eq!(bwm.vertices.len(), 114);
        assert_eq!(bwm.faces.len(), 195);
        assert!(!bwm.aabb_nodes.is_empty());
    }

    #[test]
    fn parses_toolset_wok_fixture() {
        let bwm = read_bwm_from_bytes(PYKOTOR_TOOLSET_WOK).expect("fixture should parse");
        assert_eq!(bwm.walkmesh_type.known(), Some(BwmType::AreaModel));
        assert!(!bwm.vertices.is_empty());
        assert!(!bwm.faces.is_empty());
    }

    #[test]
    fn read_write_roundtrip_preserves_fixture_semantics() {
        let parsed = read_bwm_from_bytes(PYKOTOR_TEST_WOK).expect("fixture should parse");
        let bytes = write_bwm_to_vec(&parsed).expect("write should succeed");
        let reparsed = read_bwm_from_bytes(&bytes).expect("re-read should succeed");
        assert_eq!(reparsed, parsed);
    }

    #[test]
    fn rejects_invalid_magic() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(b"NOPE");
        bytes[4..8].copy_from_slice(&BWM_VERSION_V10);
        let err = read_bwm_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, BwmBinaryError::InvalidMagic(_)));
    }

    #[test]
    fn rejects_invalid_version() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(&BWM_MAGIC);
        bytes[4..8].copy_from_slice(b"V9.9");
        let err = read_bwm_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, BwmBinaryError::InvalidVersion(_)));
    }

    #[test]
    fn rejects_truncated_header() {
        let bytes = vec![0_u8; FILE_HEADER_SIZE - 1];
        let err = read_bwm_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, BwmBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn rejects_out_of_bounds_vertex_table() {
        let mut bytes = write_bwm_to_vec(&synthetic_bwm()).expect("write");
        bytes[76..80].copy_from_slice(&0xFFFF_FFFF_u32.to_le_bytes()); // vertex_offset
        let err = read_bwm_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, BwmBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn rejects_face_vertex_index_out_of_bounds() {
        let mut bytes = write_bwm_to_vec(&synthetic_bwm()).expect("write");
        // face_indices_offset defaults to 172 for synthetic layout.
        let face_indices_offset = u32::from_le_bytes([bytes[84], bytes[85], bytes[86], bytes[87]]);
        let face_indices_offset = usize::try_from(face_indices_offset).expect("offset fits");
        bytes[face_indices_offset..face_indices_offset + 4].copy_from_slice(&99_u32.to_le_bytes());

        let err = read_bwm_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, BwmBinaryError::InvalidData(_)));
    }

    #[test]
    fn decode_encode_traits_roundtrip() {
        let bwm = synthetic_bwm();
        let bytes = bwm.encode_binary().expect("encode");
        let decoded = Bwm::decode_binary(&bytes).expect("decode");
        assert_eq!(decoded, bwm);
    }
}
