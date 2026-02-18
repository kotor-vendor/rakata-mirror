//! MDL binary reader and inspector.
//!
//! MDL is the model format used by the Odyssey engine (KotOR/KotOR2).
//!
//! This module implements a "Grey Box" inspection parser focused on
//! reading the node hierarchy and names, verifying structure against `swkotor.exe`.
//! It currently supports parsing the tree structure, node transforms, and identification
//! of node types (Mesh, Light, Emitter, etc.) via flags.
//!
//! Full geometry (vertices, faces) and animation parsing is planned for future phases.
//!
//! ## Format Layout (Inspection Baseline)
//!
//! The file structure uses a 12-byte wrapper/preamble. All internal offsets are relative
//! to the end of this wrapper (byte 12).
//!
//! ```text
//! +------------------------------+ 0x0000 (File 0x000C)
//! | Model Header (172+ bytes)    |
//! | - Root Node Offset (0x28)    |
//! | - Node Count (0x2C)          |
//! | - Name Offsets Ptr (0xB8)    |
//! +------------------------------+
//! | ...                          |
//! +------------------------------+ Name Offsets Ptr
//! | Name Offset Array            |
//! | (u32 * Name Count)           |
//! +------------------------------+
//! | ...                          |
//! +------------------------------+ Root Node Offset
//! | Root Node Header             |
//! | - Flags (0x00)               |
//! | - Node ID (0x04)             |
//! | - Transform (0x10..0x2C)     |
//! | - Child Array Ptr (0x2C)     |
//! | - Controller Key Ptr (0x34)  |
//! | - Controller Data Ptr (0x3C) |
//! | ... Children ...             |
//! +------------------------------+
//! ```

use std::collections::HashMap;
use std::io::{Cursor, Read, Seek, SeekFrom, Write};

use crate::binary::{
    check_slice_in_bounds, read_f32, read_u16, read_u32, read_u8, write_u16, write_u32,
    BinaryLayoutError, EncodeBinary,
};

/// MDL file signature (wrapper).
const MDL_WRAPPER_SIZE: u64 = 12;

/// Offsets within the Model Header (relative to wrapper end).
mod header_offsets {
    /// Offset to the root node structure.
    pub const ROOT_NODE_PTR: usize = 0x28;
    /// Total number of nodes in the model.
    pub const NODE_COUNT: usize = 0x2C;
    /// Offset to the array of name string pointers.
    pub const NAME_OFFSETS_PTR: usize = 0xB8;
    /// Number of names in the name table.
    pub const NAME_COUNT: usize = 0xBC;
}

/// Offsets within a Node Header.
mod node_offsets {
    /// Node type flags (u16).
    pub const FLAGS: usize = 0x00;
    /// Node index (u16) used for name lookup.
    pub const NODE_ID: usize = 0x04;
    /// Local position X coordinate (f32).
    pub const POS_X: usize = 0x10;
    /// Local rotation X coordinate (f32).
    pub const ROT_X: usize = 0x1C;
    /// Offset to the array of child node pointers.
    pub const CHILD_ARRAY_PTR: usize = 0x2C;
    /// Number of child nodes.
    pub const CHILD_COUNT: usize = 0x30;
    /// Offset to the array of controller key headers.
    pub const CONTROLLER_KEY_PTR: usize = 0x34;
    /// Number of controller keys.
    pub const CONTROLLER_KEY_COUNT: usize = 0x38;
    /// Offset to the array of controller data (floats).
    pub const CONTROLLER_DATA_PTR: usize = 0x3C;
    /// Number of controller data elements (floats).
    pub const CONTROLLER_DATA_COUNT: usize = 0x40;
}

/// Offsets within a TriMesh Header (after Node Header).
/// Based on xoreos `ModelNode_KotOR::readMesh`.
mod mesh_offsets {
    // Relative to the start of the Mesh Header (which follows Node Header).
    // Note: Xoreos skips 8 bytes (function pointers) at start.
    // 0x00: Function Pointer 1 (u32)
    // 0x04: Function Pointer 2 (u32)
    // 0x08: Faces Offset (u32)
    // 0x0C: Faces Count (u32)

    pub const FACE_ARRAY_OFFSET: usize = 0x08;
    pub const FACE_COUNT: usize = 0x0C;

    // ... Bounding Box (24 bytes) ...
    // ... Radius (4 bytes) ...
    // ... Average Point (12 bytes) ...
    // ... Diffuse/Ambient/Specular (36 bytes?) ...

    // Offsets based on PyKotor/Xoreos analysis:
    pub const VERTEX_COUNT: usize = 0x9E; // u16
                                          // pub const TEXTURE_COUNT: usize = 0xA0; // u16

    // 0xA4: Shadow Flag (u8) ?
    // 0xA6: Render Flag (u8) ?

    pub const MDX_OFFSET: usize = 0xB8; // u32 - Offset into MDX buffer for vertex data?
    pub const VERTEX_STRUCT_SIZE: usize = 0xBC; // u32 ? No, let's verify.
}

/// Bitflags for [`MdlNode::flags`] identifying the node type and contents.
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

/// Known controller types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, num_enum::TryFromPrimitive)]
#[repr(u32)]
pub enum MdlControllerType {
    /// Controls the position of the node.
    Position = 8,
    /// Controls the orientation (rotation) of the node.
    Orientation = 20,
    /// Controls the uniform scale of the node.
    Scale = 36,
    /// Controls the color of the node (e.g. for lights/emitters).
    Color = 76,
    /// Controls the alpha transparency end value.
    AlphaEnd = 80,
    /// Controls the alpha transparency start value.
    AlphaStart = 84,
    /// Controls the radius (Lights) or BirthRate (Emitters).
    RadiusBirthRate = 88,
    /// Controls the bounce coefficient.
    BounceCo = 92,
    /// Controls the shadow radius (Lights) or ColorEnd (Emitters).
    ShadowRadiusColorEnd = 96,
    /// Controls the vertical displacement.
    VerticalDisplacement = 100,
    /// Controls the color start value.
    ColorStart = 108,
    /// Controls the combination time.
    CombineTime = 120,
    /// Controls the drag coefficient.
    Drag = 124,
    /// Controls the frames per second.
    Fps = 128,
    /// Controls the end frame.
    FrameEnd = 132,
    /// Controls the start frame.
    FrameStart = 136,
    /// Controls the multiplier or gravity.
    MultiplierGrav = 140,
    /// Controls the life expectancy.
    LifeExp = 144,
    /// Controls the mass.
    Mass = 148,
    /// Controls the P2P Bezier 2 parameter.
    P2pBezier2 = 152,
    /// Controls the P2P Bezier 3 parameter.
    P2pBezier3 = 156,
    /// Controls the particle rotation.
    ParticleRot = 160,
    /// Controls the random velocity.
    RandVel = 164,
    /// Controls the start size.
    SizeStart = 168,
    /// Controls the end size.
    SizeEnd = 172,
    /// Controls the start size (Y-axis).
    SizeStartY = 176,
    /// Controls the end size (Y-axis).
    SizeEndY = 180,
    /// Controls the spread.
    Spread = 184,
    /// Controls the threshold.
    Threshold = 188,
}

/// MDL binary parsing error type.
#[derive(Debug, thiserror::Error)]
pub enum MdlError {
    /// An I/O error occurred.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    /// A binary layout error occurred (e.g. out of bounds).
    #[error("binary layout error: {0}")]
    Binary(#[from] BinaryLayoutError),

    /// A specific string encoding error.
    #[error("string encoding error: {0}")]
    Encoding(String),
}

/// A triangle mesh contained within a node.
#[derive(Debug, Clone)]
pub struct MdlMesh {
    /// Vertices (Positions).
    pub vertices: Vec<[f32; 3]>,
    /// Triangular faces (indices into the vertex array).
    pub faces: Vec<[u16; 3]>,
    /// Number of vertices.
    pub vertex_count: u16,
    /// Is this mesh renderable?
    pub render: bool,
    /// Does this mesh cast shadows?
    pub shadow: bool,
}

/// A controller definition for a node.
/// Defines a set of animation keys.
#[derive(Debug, Clone)]
pub struct MdlController {
    /// The type of property being controlled (Position, Orientation, etc.).
    pub controller_type: MdlControllerType,
    /// The animation keys (time + values).
    pub keys: Vec<MdlKey>,
}

/// A single animation keyframe.
#[derive(Debug, Clone)]
pub struct MdlKey {
    /// Time of the keyframe.
    pub time: f32,
    /// Values associated with this key (e.g., [x, y, z] for Position).
    pub values: Vec<f32>,
}

/// A node in the MDL hierarchy.
#[derive(Debug, Clone)]
pub struct MdlNode {
    /// Name of the node resolved from the model's name table.
    pub name: String,
    /// Parent index (if any).
    pub parent_index: Option<u16>,
    /// Child nodes attached to this node.
    pub children: Vec<MdlNode>,
    /// Local position (x, y, z).
    pub position: [f32; 3],
    /// Local rotation (x, y, z, w quaternion).
    pub rotation: [f32; 4],
    /// Node flags identifying the type and content (e.g. Mesh, Light).
    ///
    /// See [`node_flags`] for available flags.
    pub flags: u32,
    /// Optional mesh data (if `flags & MESH`).
    pub mesh: Option<MdlMesh>,
    /// Controllers attached to this node.
    pub controllers: Vec<MdlController>,
}

impl MdlNode {
    /// Checks if this node contains mesh geometry (Flag 0x0020).
    pub fn is_mesh(&self) -> bool {
        (self.flags & node_flags::MESH) != 0
    }

    /// Checks if this node contains light data (Flag 0x0002).
    pub fn is_light(&self) -> bool {
        (self.flags & node_flags::LIGHT) != 0
    }

    /// Checks if this node contains emitter data (Flag 0x0004).
    pub fn is_emitter(&self) -> bool {
        (self.flags & node_flags::EMITTER) != 0
    }

    /// Checks if this node is a reference to another model (Flag 0x0010).
    pub fn is_reference(&self) -> bool {
        (self.flags & node_flags::REFERENCE) != 0
    }

    /// Checks if this node contains skinning weights (Flag 0x0040).
    pub fn is_skin(&self) -> bool {
        (self.flags & node_flags::SKIN) != 0
    }

    /// Checks if this node contains animation data (Flag 0x0080).
    pub fn is_anim(&self) -> bool {
        (self.flags & node_flags::ANIM) != 0
    }

    /// Checks if this node contains dangly mesh physics (Flag 0x0100).
    pub fn is_dangly(&self) -> bool {
        (self.flags & node_flags::DANGLY) != 0
    }

    /// Checks if this node contains an AABB walkmesh tree (Flag 0x0200).
    pub fn is_aabb(&self) -> bool {
        (self.flags & node_flags::AABB) != 0
    }
}

/// The high-level MDL container.
#[derive(Debug, Clone)]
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

impl EncodeBinary for Mdl {
    type Error = MdlError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_mdl_to_vec(self)
    }
}

/// Writes an MDL file structure to a writer.
pub fn write_mdl<W: Write>(writer: &mut W, mdl: &Mdl) -> Result<(), MdlError> {
    let bytes = write_mdl_to_vec(mdl)?;
    writer.write_all(&bytes)?;
    Ok(())
}

/// Writes an MDL file structure to a byte vector.
pub fn write_mdl_to_vec(mdl: &Mdl) -> Result<Vec<u8>, MdlError> {
    let writer = MdlWriter::new();
    writer.write(mdl)
}

struct MdlWriter {
    buffer: Cursor<Vec<u8>>,
    names: Vec<String>,
    name_map: HashMap<String, u16>,
}

impl MdlWriter {
    fn new() -> Self {
        MdlWriter {
            buffer: Cursor::new(Vec::new()),
            names: Vec::new(),
            name_map: HashMap::new(),
        }
    }

    fn write(mut self, mdl: &Mdl) -> Result<Vec<u8>, MdlError> {
        // 1. Gather Names
        self.collect_names(&mdl.root_node);

        // 2. Write Wrapper (12 bytes zeros)
        self.buffer.write_all(&[0u8; 12])?;

        // 3. Reserve Header (172+ bytes, let's use 196 to be safe/align)
        let header_start = self.buffer.position();
        self.buffer.write_all(&[0u8; 196])?;

        // 4. Write Name Table
        // Names are stored as an array of offsets, followed by the strings.
        let name_offsets_ptr = self.buffer.position() as u32 - 12;
        let name_count = self.names.len() as u32;

        // Reserve name offsets array
        let name_offsets_start = self.buffer.position();
        for _ in 0..name_count {
            write_u32(&mut self.buffer, 0)?;
        }

        // Write strings and record offsets
        let mut current_offset_pos = name_offsets_start;
        for name in &self.names {
            let str_start = self.buffer.position() as u32 - 12;

            // Go back and write the offset for this string
            let save_pos = self.buffer.position();
            self.buffer.set_position(current_offset_pos);
            write_u32(&mut self.buffer, str_start)?;
            self.buffer.set_position(save_pos);
            current_offset_pos += 4;

            // Write string + null terminator
            self.buffer.write_all(name.as_bytes())?;
            self.buffer.write_all(&[0u8])?;
        }

        // 5. Write Nodes Recursively
        let root_node_offset = self.write_node(&mdl.root_node)?;

        // 6. Backpatch Header
        self.buffer
            .set_position(header_start + header_offsets::ROOT_NODE_PTR as u64);
        write_u32(&mut self.buffer, root_node_offset)?;

        self.buffer
            .set_position(header_start + header_offsets::NODE_COUNT as u64);
        write_u32(&mut self.buffer, mdl.node_count)?;

        self.buffer
            .set_position(header_start + header_offsets::NAME_OFFSETS_PTR as u64);
        write_u32(&mut self.buffer, name_offsets_ptr)?;

        self.buffer
            .set_position(header_start + header_offsets::NAME_COUNT as u64);
        write_u32(&mut self.buffer, name_count)?;

        Ok(self.buffer.into_inner())
    }

    fn collect_names(&mut self, node: &MdlNode) {
        if !self.name_map.contains_key(&node.name) {
            let index = self.names.len() as u16;
            self.name_map.insert(node.name.clone(), index);
            self.names.push(node.name.clone());
        }
        for child in &node.children {
            self.collect_names(child);
        }
    }

    fn write_node(&mut self, node: &MdlNode) -> Result<u32, MdlError> {
        // Current position relative to wrapper end (byte 12 is offset 0)
        let node_start_offset = self.buffer.position() as u32 - 12;

        // Reserve Node Header (64 bytes)
        let header_pos = self.buffer.position();
        self.buffer.write_all(&[0u8; 64])?;

        // Write Specific Headers based on flags (order matters: Light -> Emitter -> Camera -> Reference)
        if (node.flags & node_flags::LIGHT) != 0 {
            // Light Header (96 bytes)
            self.buffer.write_all(&[0u8; 96])?;
        }
        if (node.flags & node_flags::EMITTER) != 0 {
            // Emitter Header (Variable? Treat as unknown/unsafe, or write zero if we must)
            // read_node skips nothing for emitter, which implies it might be embedded differently or unsupported.
            // We'll skip writing anything specific for Emitter to match read_node behavior (it does nothing).
        }
        if (node.flags & node_flags::CAMERA) != 0 {
            // Camera Header (36 bytes)
            self.buffer.write_all(&[0u8; 36])?;
        }
        if (node.flags & node_flags::REFERENCE) != 0 {
            // Reference Header (24 bytes)
            self.buffer.write_all(&[0u8; 24])?;
        }

        // Write Mesh Header if present
        if (node.flags & node_flags::MESH) != 0 {
            // Mesh Header is approx 190 bytes based on read_mesh_header checks
            // We will write a basic header.
            self.write_mesh_header(node)?;
        }

        // Write Controllers
        let (key_ptr, key_count, data_ptr, data_count) =
            self.write_controllers(&node.controllers)?;

        // Write Children
        let child_count = node.children.len() as u32;
        let mut child_array_ptr = 0;

        if child_count > 0 {
            // Reserve Child Pointer Array
            let array_start = self.buffer.position();
            child_array_ptr = array_start as u32 - 12;
            self.buffer
                .write_all(&vec![0u8; (child_count * 4) as usize])?;

            // Recurse for each child
            for (i, child) in node.children.iter().enumerate() {
                let child_offset = self.write_node(child)?;

                // Backpatch pointer
                let save = self.buffer.position();
                self.buffer.set_position(array_start + (i as u64 * 4));
                write_u32(&mut self.buffer, child_offset)?;
                self.buffer.set_position(save);
            }
        }

        // Backpatch Node Header
        let save_end = self.buffer.position();
        self.buffer.set_position(header_pos);

        write_u16(&mut self.buffer, node.flags as u16)?; // 0x00
                                                         // 0x02 Padding?
        self.buffer.seek(SeekFrom::Current(2))?;

        let node_id = *self.name_map.get(&node.name).unwrap_or(&0);
        write_u16(&mut self.buffer, node_id)?; // 0x04 (Wait, node_id is at 0x04?)
                                               // Let's check offsets:
                                               // FLAGS: 0x00 (u16? read_u16 says yes)
                                               // NODE_ID: 0x04 (u16)
                                               // So 0x02 is padding.

        self.buffer
            .set_position(header_pos + node_offsets::POS_X as u64);
        self.write_f32(node.position[0])?;
        self.write_f32(node.position[1])?;
        self.write_f32(node.position[2])?;

        self.buffer
            .set_position(header_pos + node_offsets::ROT_X as u64);
        self.write_f32(node.rotation[0])?;
        self.write_f32(node.rotation[1])?;
        self.write_f32(node.rotation[2])?;
        self.write_f32(node.rotation[3])?;

        self.buffer
            .set_position(header_pos + node_offsets::CHILD_ARRAY_PTR as u64);
        write_u32(&mut self.buffer, child_array_ptr)?;
        write_u32(&mut self.buffer, child_count)?;

        self.buffer
            .set_position(header_pos + node_offsets::CONTROLLER_KEY_PTR as u64);
        write_u32(&mut self.buffer, key_ptr)?;
        write_u32(&mut self.buffer, key_count)?;

        self.buffer
            .set_position(header_pos + node_offsets::CONTROLLER_DATA_PTR as u64);
        write_u32(&mut self.buffer, data_ptr)?;
        write_u32(&mut self.buffer, data_count)?;

        self.buffer.set_position(save_end);
        Ok(node_start_offset)
    }

    fn write_mesh_header(&mut self, node: &MdlNode) -> Result<(), MdlError> {
        // Reserve Mesh Header (approx 190 bytes used in reader)
        // We'll reserve 200 to be safe/aligned.
        let header_pos = self.buffer.position();
        self.buffer.write_all(&[0u8; 200])?;

        let mut face_offset = 0;
        let mut face_count = 0;
        let mut vertex_count = 0;

        if let Some(mesh) = &node.mesh {
            vertex_count = mesh.vertex_count as u32;
            face_count = mesh.faces.len() as u32;

            if face_count > 0 {
                // Write Faces
                face_offset = self.buffer.position() as u32 - 12;
                for face in &mesh.faces {
                    write_u16(&mut self.buffer, face[0])?;
                    write_u16(&mut self.buffer, face[1])?;
                    write_u16(&mut self.buffer, face[2])?;
                    write_u16(&mut self.buffer, 0)?; // Material (placeholder)
                    write_u32(&mut self.buffer, 0)?; // Adjacency (placeholder)
                }
            }
        }

        // Backpatch Mesh Header
        let save_end = self.buffer.position();
        self.buffer.set_position(header_pos);

        // Fill fields based on mesh_offsets
        // FACE_ARRAY_OFFSET: 0x08
        self.buffer
            .set_position(header_pos + mesh_offsets::FACE_ARRAY_OFFSET as u64);
        write_u32(&mut self.buffer, face_offset)?;
        write_u32(&mut self.buffer, face_count)?;

        // VERTEX_COUNT: 0x9E (u16)
        self.buffer
            .set_position(header_pos + mesh_offsets::VERTEX_COUNT as u64);
        write_u16(&mut self.buffer, vertex_count as u16)?;

        // MDX_OFFSET: 0xB8
        // VERTEX_STRUCT_SIZE: 0xBC
        // We leave MDX offset as 0 (embedded/none) for now.

        self.buffer.set_position(save_end);
        Ok(())
    }

    fn write_controllers(
        &mut self,
        controllers: &[MdlController],
    ) -> Result<(u32, u32, u32, u32), MdlError> {
        if controllers.is_empty() {
            return Ok((0, 0, 0, 0));
        }

        // Calculate controller headers
        // Each header: Type(4), pad(2), RowCount(2), TimeIndex(2), DataIndex(2), ColCount(1), pad(3)
        // Total 16 bytes.

        let key_ptr = self.buffer.position() as u32 - 12;
        let key_count = controllers.len() as u32;

        // Reserve headers
        let headers_start = self.buffer.position();
        self.buffer
            .write_all(&vec![0u8; (key_count * 16) as usize])?;

        // Write Data (Later)

        self.buffer
            .set_position(headers_start + (key_count as u64 * 16));
        // Or better: clear the flat_data and do it right, then write.

        // Correct Strategy:
        // For each controller:
        //   Allocate `times` block.
        //   Allocate `values` block.
        //   Record indices.

        let mut master_float_data = Vec::new();
        let mut controller_indices = Vec::new(); // (time_idx, data_idx)

        for c in controllers {
            let time_idx = master_float_data.len();
            for key in &c.keys {
                master_float_data.push(key.time);
            }

            let data_idx = master_float_data.len();
            for key in &c.keys {
                master_float_data.extend_from_slice(&key.values);
            }

            controller_indices.push((time_idx, data_idx));
        }

        // Write Float Data
        // Truncate/overwrite previous bad data write attempt
        // We were at `headers_start + size`.
        let data_start_pos = headers_start + (key_count as u64 * 16);
        self.buffer.set_position(data_start_pos);

        // Recalculate data_ptr based on this new position
        let real_data_ptr = data_start_pos as u32 - 12;

        for val in &master_float_data {
            self.write_f32(*val)?;
        }
        let real_data_count = master_float_data.len() as u32;

        // Fill Headers
        let final_end = self.buffer.position();
        self.buffer.set_position(headers_start);

        for (i, c) in controllers.iter().enumerate() {
            let row_count = c.keys.len() as u16;
            let col_count = if !c.keys.is_empty() {
                c.keys[0].values.len() as u8
            } else {
                0
            };
            let (t_idx, d_idx) = controller_indices[i];

            write_u32(&mut self.buffer, c.controller_type as u32)?; // 0x00

            // 0x04: Padding(2) + RowCount(2)
            self.buffer.write_all(&[0u8; 2])?;
            write_u16(&mut self.buffer, row_count)?;

            // 0x08: TimeIndex(2) + DataIndex(2)
            write_u16(&mut self.buffer, t_idx as u16)?;
            write_u16(&mut self.buffer, d_idx as u16)?;

            // 0x0C: ColumnCount(1) + Padding(3)
            self.buffer.write_all(&[col_count])?;
            self.buffer.write_all(&[0u8; 3])?;
        }

        self.buffer.set_position(final_end);

        Ok((key_ptr, key_count, real_data_ptr, real_data_count))
    }

    fn write_f32(&mut self, val: f32) -> Result<(), MdlError> {
        self.buffer.write_all(&val.to_le_bytes())?;
        Ok(())
    }
}

/// Reads an MDL file from the given reader.
///
/// This buffers the entire stream to memory.
pub fn read_mdl<R: Read>(reader: &mut R, mdx_bytes: Option<&[u8]>) -> Result<Mdl, MdlError> {
    let mut buffer = Vec::new();
    reader.read_to_end(&mut buffer)?;
    read_mdl_from_bytes(&buffer, mdx_bytes)
}

/// Reads an MDL file from the given byte slice.
///
/// Accepts an optional `mdx_bytes` slice for external geometry data.
/// This currently supports reading the node hierarchy, names, transforms,
/// and basic mesh headers (vertex counts).
pub fn read_mdl_from_bytes(bytes: &[u8], mdx_bytes: Option<&[u8]>) -> Result<Mdl, MdlError> {
    read_mdl_from_cursor(&mut Cursor::new(bytes), mdx_bytes)
}

fn read_mdl_from_cursor<R: Read + Seek>(
    reader: &mut R,
    mdx_bytes: Option<&[u8]>,
) -> Result<Mdl, MdlError> {
    // 1. Skip 12-byte preamble/wrapper.
    let len = reader.seek(SeekFrom::End(0))?;
    if len < MDL_WRAPPER_SIZE {
        return Err(BinaryLayoutError::UnexpectedEof("preamble").into());
    }
    reader.seek(SeekFrom::Start(MDL_WRAPPER_SIZE))?;

    // Read remaining content (treating byte 12 as offset 0)
    let mut content = Vec::new();
    reader.read_to_end(&mut content)?;
    let bytes = &content;

    // 2. Parse Header
    if bytes.len() < 196 {
        return Err(BinaryLayoutError::UnexpectedEof("header").into());
    }

    let root_node_offset = crate::binary::checked_to_usize(
        read_u32(bytes, header_offsets::ROOT_NODE_PTR)?,
        "root_offset",
    )?;
    let node_count = read_u32(bytes, header_offsets::NODE_COUNT)?;
    let name_offsets_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, header_offsets::NAME_OFFSETS_PTR)?,
        "name_offsets",
    )?;
    let name_count = read_u32(bytes, header_offsets::NAME_COUNT)?;

    // 3. Name Resolution
    let mut names = Vec::new();
    if name_offsets_ptr > 0 && name_offsets_ptr < bytes.len() {
        for i in 0..name_count {
            let ptr_offset = name_offsets_ptr + (i as usize * 4);
            if ptr_offset + 4 > bytes.len() {
                break;
            }

            let name_offset =
                crate::binary::checked_to_usize(read_u32(bytes, ptr_offset)?, "name_ptr")?;

            if name_offset < bytes.len() {
                let mut name_bytes = Vec::new();
                let mut cursor = name_offset;
                while cursor < bytes.len() {
                    let b = bytes[cursor];
                    if b == 0 {
                        break;
                    }
                    name_bytes.push(b);
                    cursor += 1;
                }
                names.push(String::from_utf8_lossy(&name_bytes).to_string());
            } else {
                names.push(format!("Node_{}", i));
            }
        }
    }

    // 4. Recursive Tree Traversal
    let root = read_node(bytes, root_node_offset, &names, mdx_bytes)?;

    Ok(Mdl {
        root_node: root,
        supermodel_name: "TODO".to_string(), // Placeholder
        node_count,
        classification: 0, // Placeholder
    })
}

fn read_node(
    bytes: &[u8],
    offset: usize,
    names: &[String],
    mdx_bytes: Option<&[u8]>,
) -> Result<MdlNode, MdlError> {
    // Basic Node Header check (64 bytes min for fields we access)
    check_slice_in_bounds(bytes, offset, 64, "node_header")?;

    let flags = read_u16(bytes, offset + node_offsets::FLAGS)? as u32;
    let node_id = read_u16(bytes, offset + node_offsets::NODE_ID)? as usize;

    let px = read_f32(bytes, offset + node_offsets::POS_X)?;
    let py = read_f32(bytes, offset + node_offsets::POS_X + 4)?;
    let pz = read_f32(bytes, offset + node_offsets::POS_X + 8)?;

    // Rotation (Quaternion x,y,z,w)
    let rx = read_f32(bytes, offset + node_offsets::ROT_X)?;
    let ry = read_f32(bytes, offset + node_offsets::ROT_X + 4)?;
    let rz = read_f32(bytes, offset + node_offsets::ROT_X + 8)?;
    let rw = read_f32(bytes, offset + node_offsets::ROT_X + 12)?;

    let child_offset_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + node_offsets::CHILD_ARRAY_PTR)?,
        "child_offset",
    )?;
    let child_count = read_u32(bytes, offset + node_offsets::CHILD_COUNT)? as usize;

    let controller_key_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + node_offsets::CONTROLLER_KEY_PTR)?,
        "controller_key_ptr",
    )?;
    let controller_key_count =
        read_u32(bytes, offset + node_offsets::CONTROLLER_KEY_COUNT)? as usize;

    let controller_data_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + node_offsets::CONTROLLER_DATA_PTR)?,
        "controller_data_ptr",
    )?;
    let controller_data_count =
        read_u32(bytes, offset + node_offsets::CONTROLLER_DATA_COUNT)? as usize;

    let name = if node_id < names.len() {
        names[node_id].clone()
    } else {
        format!("Node_{}", node_id)
    };

    // Read Controller Data (Floats)
    // We assume data is floats for now. Compressed quaternions (i16) logic to be added if needed.
    // Reading whole array as f32 first.
    let mut controller_data = Vec::with_capacity(controller_data_count);
    if controller_data_count > 0 && controller_data_ptr > 0 {
        // Bounds check
        check_slice_in_bounds(
            bytes,
            controller_data_ptr,
            controller_data_count * 4,
            "controller_data",
        )?;
        for i in 0..controller_data_count {
            let val = read_f32(bytes, controller_data_ptr + (i * 4))?;
            controller_data.push(val);
        }
    }

    // Read Controllers
    let mut controllers = Vec::with_capacity(controller_key_count);
    if controller_key_count > 0 && controller_key_ptr > 0 {
        // Each controller key header is 16 bytes
        for i in 0..controller_key_count {
            let key_offset = controller_key_ptr + (i * 16);
            if key_offset + 16 > bytes.len() {
                break;
            }

            let type_code = read_u32(bytes, key_offset)?;
            // Attempt to map type_code to enum, fallback to Position (dummy) or handle error?
            // Using TryFromPrimitive would be better, but for now unsafe cast or unwrap_or
            let controller_type =
                MdlControllerType::try_from(type_code).unwrap_or(MdlControllerType::Position);

            let row_count = read_u16(bytes, key_offset + 6)? as usize;
            let time_index = read_u16(bytes, key_offset + 8)? as usize;
            let data_index = read_u16(bytes, key_offset + 10)? as usize;
            let column_count = read_u8(bytes, key_offset + 12)? as usize;

            // Reconstruct Keys
            let mut keys = Vec::with_capacity(row_count);
            // Stride depends on column count.
            // Standard: data[time_index + row] = time
            //           data[data_index + row * col_count + col] = value

            // Safety check indices
            if time_index + row_count <= controller_data.len() {
                for r in 0..row_count {
                    let time = controller_data[time_index + r];
                    let mut values = Vec::with_capacity(column_count);

                    let data_start = data_index + (r * column_count);
                    if data_start + column_count <= controller_data.len() {
                        for c in 0..column_count {
                            values.push(controller_data[data_start + c]);
                        }
                    }
                    keys.push(MdlKey { time, values });
                }
            }

            controllers.push(MdlController {
                controller_type,
                keys,
            });
        }
    }

    // Sequential Header Parsing
    // We assume standard packing order: Light -> Emitter -> Camera -> Reference -> Mesh -> Skin
    // WARNING: This assumes fixed sizes which is brittle. Real parser needs exact struct sizes.
    // For Phase 2, we implement a naive skip based on observation of c_dewback.

    let mut current_offset = offset + 64; // End of Node Header

    if (flags & node_flags::LIGHT) != 0 {
        current_offset += 96; // Approximate Light Header size
    }
    if (flags & node_flags::EMITTER) != 0 {
        // Emitter size is variable or large. Skipping is dangerous without full parsing.
    }
    if (flags & node_flags::CAMERA) != 0 {
        current_offset += 36;
    }
    if (flags & node_flags::REFERENCE) != 0 {
        current_offset += 24;
    }

    let mesh = if (flags & node_flags::MESH) != 0 {
        // Attempt to read mesh header
        Some(
            read_mesh_header(bytes, current_offset, mdx_bytes).unwrap_or(MdlMesh {
                vertices: vec![],
                faces: vec![],
                vertex_count: 0,
                render: false,
                shadow: false,
            }),
        )
    } else {
        None
    };

    let mut children = Vec::with_capacity(child_count);
    if child_count > 0 && child_offset_ptr > 0 {
        for i in 0..child_count {
            let ptr_loc = child_offset_ptr + (i * 4);
            let child_ptr =
                crate::binary::checked_to_usize(read_u32(bytes, ptr_loc)?, "child_ptr")?;
            let child_node = read_node(bytes, child_ptr, names, mdx_bytes)?;
            children.push(child_node);
        }
    }

    Ok(MdlNode {
        name,
        parent_index: None,
        children,
        position: [px, py, pz],
        rotation: [rx, ry, rz, rw],
        flags,
        mesh,
        controllers,
    })
}

fn read_mesh_header(
    bytes: &[u8],
    offset: usize,
    mdx_bytes: Option<&[u8]>,
) -> Result<MdlMesh, MdlError> {
    // Basic bounds check for Mesh Header fields we access (up to ~190 bytes)
    check_slice_in_bounds(bytes, offset, 190, "mesh_header")?;

    let face_offset = crate::binary::checked_to_usize(
        read_u32(bytes, offset + mesh_offsets::FACE_ARRAY_OFFSET)?,
        "face_offset",
    )?;
    let face_count = read_u32(bytes, offset + mesh_offsets::FACE_COUNT)? as usize;

    // Read Vertex Info
    let vertex_count = read_u16(bytes, offset + mesh_offsets::VERTEX_COUNT)? as usize;
    // let texture_count = read_u16(bytes, offset + mesh_offsets::TEXTURE_COUNT)?;

    let mdx_data_offset = read_u32(bytes, offset + mesh_offsets::MDX_OFFSET)? as usize;
    let vertex_stride = read_u32(bytes, offset + mesh_offsets::VERTEX_STRUCT_SIZE)?;

    // Read Faces
    let mut faces = Vec::with_capacity(face_count);
    if face_count > 0 && face_offset > 0 {
        // Face Structure: v1(u16), v2(u16), v3(u16), mat(u16), adj(u32) = 12 bytes
        let stride = 12;
        // Verify bounds
        if face_offset + (face_count * stride) <= bytes.len() {
            for i in 0..face_count {
                let curr = face_offset + (i * stride);
                let v1 = read_u16(bytes, curr)?;
                let v2 = read_u16(bytes, curr + 2)?;
                let v3 = read_u16(bytes, curr + 4)?;
                // Skip material (2) and adjacency (4)
                faces.push([v1, v2, v3]);
            }
        }
    }

    // Read Vertices from MDX if available
    let mut vertices = Vec::with_capacity(vertex_count);
    if let Some(mdx) = mdx_bytes {
        if vertex_count > 0 && mdx_data_offset < mdx.len() {
            let stride = if vertex_stride > 0 {
                vertex_stride as usize
            } else {
                32
            };

            for i in 0..vertex_count {
                let v_offset = mdx_data_offset + (i * stride);
                if v_offset + 12 > mdx.len() {
                    break;
                }
                let x = read_f32(mdx, v_offset)?;
                let y = read_f32(mdx, v_offset + 4)?;
                let z = read_f32(mdx, v_offset + 8)?;
                vertices.push([x, y, z]);
            }
        }
    }

    Ok(MdlMesh {
        vertices,
        faces,
        vertex_count: vertex_count as u16,
        render: true, // TODO: Read flags
        shadow: true,
    })
}
