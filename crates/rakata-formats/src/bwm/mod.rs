//! BWM/WOK binary reader and writer.
//!
//! BWM is KotOR's binary walkmesh container format. The same binary layout is
//! used by `.wok` (area walkmesh), `.pwk` (placeable walkmesh), and `.dwk`
//! (door walkmesh) resources.
//!
//! This module provides lossless table-level parsing and deterministic
//! serialization for the binary `BWM V1.0` layout.
//!
//! ## Shape of the container
//!
//! A 136-byte header and nine data blocks, each located by its own offset out
//! of that header rather than by following on from the block before it.
//!
//! One `face_count` sizes four of the nine: indices, materials, normals and
//! planar distances are parallel arrays over the same faces, not independent
//! tables. Vertices, AABB nodes, adjacency, edges and perimeters each carry
//! their own count.
//!
//! ## What is and is not verified here
//!
//! The counts and offsets from `0x48` onward are confirmed against a real file:
//! the block chain closes exactly, each block starting where the last ends and
//! the final one reaching the file's exact length.
//!
//! The header before `0x48` is confirmed too, though not by the fixtures, which
//! zero the whole region and are unrepresentative: across 1,554 vanilla
//! walkmeshes the hook fields are populated in 81% of them, and `0x08` turns
//! out to be a kind discriminator rather than any kind of count. The format
//! page's engine audit reads these bytes differently and is refuted by that
//! measurement; see `docs/src/formats/models/walkmesh.md`.
//!
//! What remains open is the tail: every file is contiguous, but a fifth of
//! `.wok` and a third of `.pwk` carry bytes past the last populated block, and
//! nobody has established whether that is padding or content. Preserve it.

use num_enum::{IntoPrimitive, TryFromPrimitive};
use thiserror::Error;

use crate::binary::{self, DecodeBinary, EncodeBinary};

/// ASCII reader.
pub mod ascii_reader;
/// ASCII writer.
pub mod ascii_writer;
mod reader;
mod writer;

pub use ascii_reader::{read_bwm_ascii, BwmAsciiError};
pub use ascii_writer::write_bwm_ascii;
pub use reader::{read_bwm, read_bwm_from_bytes};
pub use writer::{write_bwm, write_bwm_to_vec};

/// Binary BWM header size.
pub(super) const FILE_HEADER_SIZE: usize = 136;
/// Vertex row size (`x, y, z` float32).
pub(super) const VERTEX_ENTRY_SIZE: usize = 12;
/// Face-index row size (`i1, i2, i3` u32).
pub(super) const FACE_INDEX_ENTRY_SIZE: usize = 12;
/// Face-material row size (`material_id` u32).
pub(super) const MATERIAL_ENTRY_SIZE: usize = 4;
/// Face-normal row size (`x, y, z` float32).
pub(super) const NORMAL_ENTRY_SIZE: usize = 12;
/// Planar-distance row size (`distance` float32).
pub(super) const DISTANCE_ENTRY_SIZE: usize = 4;
/// AABB-node row size.
pub(super) const AABB_ENTRY_SIZE: usize = 44;
/// Adjacency row size (`edge_ref[3]` i32).
pub(super) const ADJACENCY_ENTRY_SIZE: usize = 12;
/// Edge row size (`edge_index`, `transition`) i32.
pub(super) const EDGE_ENTRY_SIZE: usize = 8;
/// Perimeter row size (`edge_table_index`) u32.
pub(super) const PERIMETER_ENTRY_SIZE: usize = 4;
/// BWM magic.
pub(super) const BWM_MAGIC: [u8; 4] = *b"BWM ";
/// BWM version used by KotOR.
pub(super) const BWM_VERSION_V10: [u8; 4] = *b"V1.0";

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

pub(super) fn checked_mul(
    lhs: usize,
    rhs: usize,
    field: &'static str,
) -> Result<usize, BwmBinaryError> {
    lhs.checked_mul(rhs)
        .ok_or(BwmBinaryError::ValueOverflow(field))
}

pub(super) fn checked_add(
    lhs: usize,
    rhs: usize,
    field: &'static str,
) -> Result<usize, BwmBinaryError> {
    lhs.checked_add(rhs)
        .ok_or(BwmBinaryError::ValueOverflow(field))
}

pub(super) fn usize_to_u32(value: usize, field: &'static str) -> Result<u32, BwmBinaryError> {
    u32::try_from(value).map_err(|_| BwmBinaryError::ValueOverflow(field))
}
