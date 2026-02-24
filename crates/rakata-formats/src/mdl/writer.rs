//! MDL binary writer.

use std::collections::HashMap;
use std::io::{Cursor, Write};

use crate::binary::{write_f32, write_u16, write_u32};

use super::controllers::MdlController;
use super::types::MdlNodeData;
use super::{
    anim_mesh_offsets, dangly_offsets, header_offsets, mesh_offsets, node_offsets, skin_offsets,
    Mdl, MdlError, MdlNode, AABB_EXTRA_SIZE, ANIM_MESH_EXTRA_SIZE, DANGLY_EXTRA_SIZE,
    MESH_EXTRA_SIZE, NODE_HEADER_SIZE, SABER_EXTRA_SIZE, SKIN_EXTRA_SIZE,
};

/// Writes an MDL file structure to a writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, mdl))
)]
pub fn write_mdl<W: Write>(writer: &mut W, mdl: &Mdl) -> Result<(), MdlError> {
    let bytes = write_mdl_to_vec(mdl)?;
    crate::trace_debug!(bytes_len = bytes.len(), "wrote mdl to writer");
    writer.write_all(&bytes)?;
    Ok(())
}

/// Writes an MDL file structure to a byte vector.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(mdl)))]
pub fn write_mdl_to_vec(mdl: &Mdl) -> Result<Vec<u8>, MdlError> {
    let writer = MdlWriter::new();
    let (bytes, _) = writer.write(mdl)?;
    crate::trace_debug!(bytes_len = bytes.len(), "serialized mdl to vec");
    Ok(bytes)
}

/// Writes an MDL model and its companion MDX vertex data to byte vectors.
///
/// Unlike [`write_mdl_to_vec`], this function computes the MDX vertex buffer
/// layout (stride, flags, per-attribute offsets) from the mesh vertex data and
/// writes interleaved vertex attributes into a separate MDX buffer.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(mdl)))]
pub fn write_mdl_with_mdx_to_vec(mdl: &Mdl) -> Result<super::MdlWriteResult, MdlError> {
    let writer = MdlWriter::new_with_mdx();
    let (mdl_bytes, mdx_bytes) = writer.write(mdl)?;
    crate::trace_debug!(
        mdl_bytes_len = mdl_bytes.len(),
        mdx_bytes_len = mdx_bytes.len(),
        "serialized mdl+mdx to vec"
    );
    Ok(super::MdlWriteResult {
        mdl_bytes,
        mdx_bytes,
    })
}

struct MdlWriter {
    buffer: Cursor<Vec<u8>>,
    mdx_buffer: Cursor<Vec<u8>>,
    write_mdx: bool,
    names: Vec<String>,
    name_map: HashMap<String, u16>,
    /// Content-relative byte offset of each name string (indexed by node_id).
    name_string_offsets: Vec<u32>,
}

impl MdlWriter {
    fn new() -> Self {
        MdlWriter {
            buffer: Cursor::new(Vec::new()),
            mdx_buffer: Cursor::new(Vec::new()),
            write_mdx: false,
            names: Vec::new(),
            name_map: HashMap::new(),
            name_string_offsets: Vec::new(),
        }
    }

    fn new_with_mdx() -> Self {
        MdlWriter {
            buffer: Cursor::new(Vec::new()),
            mdx_buffer: Cursor::new(Vec::new()),
            write_mdx: true,
            names: Vec::new(),
            name_map: HashMap::new(),
            name_string_offsets: Vec::new(),
        }
    }

    fn write(mut self, mdl: &Mdl) -> Result<(Vec<u8>, Vec<u8>), MdlError> {
        // 1. Gather Names
        self.collect_names(&mdl.root_node);

        // 2. Write Wrapper (12 bytes zeros)
        self.buffer.write_all(&[0u8; 12])?;

        // 3. Reserve Header (196 bytes)
        let header_start = self.buffer.position();
        self.buffer.write_all(&[0u8; 196])?;

        // 4. Write Name Table
        let name_offsets_ptr = self.buffer.position() as u32 - 12;
        let name_count = self.names.len() as u32;

        // Reserve name offsets array
        let name_offsets_start = self.buffer.position();
        for _ in 0..name_count {
            write_u32(&mut self.buffer, 0)?;
        }

        // Write strings and record offsets
        self.name_string_offsets = Vec::with_capacity(self.names.len());
        let mut current_offset_pos = name_offsets_start;
        for name in &self.names {
            let str_start = self.buffer.position() as u32 - 12;
            self.name_string_offsets.push(str_start);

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
        let root_node_offset = self.write_node(&mdl.root_node, None)?;

        // 6. Backpatch Header
        self.buffer
            .set_position(header_start + header_offsets::ROOT_NODE_PTR as u64);
        write_u32(&mut self.buffer, root_node_offset)?;

        self.buffer
            .set_position(header_start + header_offsets::NODE_COUNT as u64);
        write_u32(&mut self.buffer, mdl.node_count)?;

        // Classification byte at +0x50, unknown defaults at +0x51..+0x53
        self.buffer
            .set_position(header_start + header_offsets::CLASSIFICATION as u64);
        self.buffer.write_all(&[mdl.classification, 0, 0, 1])?; // +0x50..+0x53

        // Supermodel name at +0x88 (null-terminated, 32-byte field)
        self.buffer
            .set_position(header_start + header_offsets::SUPERMODEL_NAME as u64);
        let name_bytes = mdl.supermodel_name.as_bytes();
        let write_len = name_bytes
            .len()
            .min(header_offsets::SUPERMODEL_NAME_SIZE - 1);
        self.buffer.write_all(&name_bytes[..write_len])?;
        // Null terminator (rest of the 32-byte field is already zeroed from header init)
        self.buffer.write_all(&[0])?;

        self.buffer
            .set_position(header_start + header_offsets::NAME_OFFSETS_PTR as u64);
        write_u32(&mut self.buffer, name_offsets_ptr)?;

        self.buffer
            .set_position(header_start + header_offsets::NAME_COUNT as u64);
        write_u32(&mut self.buffer, name_count)?;

        let mdl_bytes = self.buffer.into_inner();
        let mdx_bytes = self.mdx_buffer.into_inner();
        Ok((mdl_bytes, mdx_bytes))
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

    fn write_node(
        &mut self,
        node: &MdlNode,
        parent_node_offset: Option<u32>,
    ) -> Result<u32, MdlError> {
        // Current position relative to wrapper end (byte 12 is offset 0)
        let node_start_offset = self.buffer.position() as u32 - 12;

        // Reserve Node Header (0x44 = 68 bytes)
        let header_pos = self.buffer.position();
        self.buffer.write_all(&[0u8; NODE_HEADER_SIZE])?;

        // Write type-specific headers based on node_data variant.
        // Non-mesh types with stub headers come first (matching binary packing order),
        // then mesh header if this is a mesh-derived variant.
        match &node.node_data {
            MdlNodeData::Light(light) => {
                self.write_light_header(light)?;
            }
            MdlNodeData::Emitter(emitter) => {
                self.write_emitter_header(emitter)?;
            }
            MdlNodeData::Camera(_) => {
                // Camera: 0 extra bytes (Ghidra-verified, evidence_log.md Non-Mesh Node Type Structs)
            }
            MdlNodeData::Reference(reference) => {
                self.write_reference_header(reference)?;
            }
            _ => {}
        }

        // Phase 1: Write all headers contiguously (mesh + subtype).
        // The binary format requires headers to be contiguous, with array
        // data following separately (pointed to by CExoArrayList pointers).
        let mesh_header_pos = if let Some(mesh) = node.node_data.mesh() {
            Some(self.write_mesh_header(mesh)?)
        } else {
            None
        };

        // Write mesh subtype extra headers (immediately after TriMesh header).
        let skin_header_pos = if let MdlNodeData::Skin(skin) = &node.node_data {
            Some(self.write_skin_header(skin)?)
        } else {
            None
        };
        let anim_header_pos = if let MdlNodeData::AnimMesh(anim) = &node.node_data {
            Some(self.write_anim_mesh_header(anim)?)
        } else {
            None
        };
        let dangly_header_pos = if let MdlNodeData::Dangly(dangly) = &node.node_data {
            Some(self.write_dangly_header(dangly)?)
        } else {
            None
        };
        if let MdlNodeData::Aabb(aabb) = &node.node_data {
            self.write_aabb_header(aabb)?;
        }
        if let MdlNodeData::Saber(saber) = &node.node_data {
            self.write_saber_header(saber)?;
        }

        // Phase 2: Write array data (faces, constraints, bones, verts, etc.) after all headers.
        if let (Some(mesh), Some(mhp)) = (node.node_data.mesh(), mesh_header_pos) {
            self.write_mesh_arrays(mesh, mhp)?;
        }
        if let (MdlNodeData::Skin(skin), Some(shp)) = (&node.node_data, skin_header_pos) {
            self.write_skin_arrays(skin, shp)?;
        }
        if let (MdlNodeData::AnimMesh(anim), Some(ahp)) = (&node.node_data, anim_header_pos) {
            self.write_anim_mesh_arrays(anim, ahp)?;
        }
        if let (MdlNodeData::Dangly(dangly), Some(dhp)) = (&node.node_data, dangly_header_pos) {
            self.write_dangly_arrays(dangly, dhp)?;
        }

        // Phase 3: Write MDX vertex data (if enabled).
        if self.write_mdx {
            if let (Some(mesh), Some(mhp)) = (node.node_data.mesh(), mesh_header_pos) {
                self.write_mesh_mdx_data(mesh, mhp)?;
            }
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
                let child_offset = self.write_node(child, Some(node_start_offset))?;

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

        write_u16(&mut self.buffer, node.node_data.flags() as u16)?; // 0x00
        self.buffer.write_all(&node.header_padding_02)?; // 0x02..0x03

        let node_id = *self.name_map.get(&node.name).unwrap_or(&0);
        write_u16(&mut self.buffer, node_id)?; // 0x04

        // +0x06: struct alignment padding.
        self.buffer.write_all(&node.header_padding_06)?; // 0x06..0x07

        // +0x08: name string offset (content-relative, relocated pointer).
        // See evidence_log.md §MdlNode Binary Layout.
        let name_str_offset = self
            .name_string_offsets
            .get(node_id as usize)
            .copied()
            .unwrap_or(0);
        write_u32(&mut self.buffer, name_str_offset)?; // 0x08..0x0B

        // +0x0C: parent node offset (content-relative, relocated if non-zero).
        // Root nodes have no parent (0). See evidence_log.md §MdlNode Binary Layout.
        write_u32(&mut self.buffer, parent_node_offset.unwrap_or(0))?; // 0x0C..0x0F

        self.buffer
            .set_position(header_pos + node_offsets::POS_X as u64);
        write_f32(&mut self.buffer, node.position[0])?;
        write_f32(&mut self.buffer, node.position[1])?;
        write_f32(&mut self.buffer, node.position[2])?;

        // Orientation quaternion (w, x, y, z) — direct, no swizzle
        self.buffer
            .set_position(header_pos + node_offsets::ORIENTATION_W as u64);
        write_f32(&mut self.buffer, node.rotation[0])?; // w
        write_f32(&mut self.buffer, node.rotation[1])?; // x
        write_f32(&mut self.buffer, node.rotation[2])?; // y
        write_f32(&mut self.buffer, node.rotation[3])?; // z

        // 3-field arrays: ptr, count_used, count_allocated (alloc = used on disk)
        self.buffer
            .set_position(header_pos + node_offsets::CHILD_ARRAY_PTR as u64);
        write_u32(&mut self.buffer, child_array_ptr)?;
        write_u32(&mut self.buffer, child_count)?; // used
        write_u32(&mut self.buffer, child_count)?; // allocated

        self.buffer
            .set_position(header_pos + node_offsets::CONTROLLER_KEY_PTR as u64);
        write_u32(&mut self.buffer, key_ptr)?;
        write_u32(&mut self.buffer, key_count)?; // used
        write_u32(&mut self.buffer, key_count)?; // allocated

        self.buffer
            .set_position(header_pos + node_offsets::CONTROLLER_DATA_PTR as u64);
        write_u32(&mut self.buffer, data_ptr)?;
        write_u32(&mut self.buffer, data_count)?; // used
        write_u32(&mut self.buffer, data_count)?; // allocated

        self.buffer.set_position(save_end);
        Ok(node_start_offset)
    }

    /// Writes the 332-byte mesh extra header only (no array data).
    ///
    /// Returns the header position for deferred backpatching by
    /// [`write_mesh_arrays`]. All CExoArrayList pointer regions are zeroed
    /// to avoid stale offsets; they get backpatched when the arrays are written.
    fn write_mesh_header(&mut self, mesh: &super::MdlMesh) -> Result<u64, MdlError> {
        let header_pos = self.buffer.position();
        if mesh.mesh_header_raw.len() == MESH_EXTRA_SIZE {
            self.buffer.write_all(&mesh.mesh_header_raw)?;
        } else {
            self.buffer.write_all(&[0u8; MESH_EXTRA_SIZE])?;
        }

        // Zero all CExoArrayList/pointer regions that contain file-relative
        // offsets. After re-serialization these would be stale, so we zero
        // them to avoid corrupt pointers. The engine regenerates runtime data
        // from the face/vertex arrays.
        //
        // +0x98..+0xEB: vertex_indices, left_over_faces, vertex_indices_count,
        //               internal array pointers, verts_arrays pointer
        let save = self.buffer.position();
        self.buffer.set_position(header_pos + 0x98);
        self.buffer.write_all(&[0u8; 0xEC - 0x98])?;
        // +0x148..+0x14B: MDX data offset (relocated pointer)
        self.buffer
            .set_position(header_pos + mesh_offsets::MDX_OFFSET as u64);
        self.buffer.write_all(&[0u8; 4])?;
        self.buffer.set_position(save);

        // Vertex count and flags are written now (not deferred) since they
        // don't depend on array positions.
        let save2 = self.buffer.position();
        self.buffer
            .set_position(header_pos + mesh_offsets::VERTEX_COUNT as u64);
        write_u16(&mut self.buffer, mesh.vertex_count)?;
        self.buffer
            .set_position(header_pos + mesh_offsets::SHADOW as u64);
        self.buffer.write_all(&[if mesh.shadow { 1 } else { 0 }])?;
        self.buffer
            .set_position(header_pos + mesh_offsets::RENDER as u64);
        self.buffer.write_all(&[if mesh.render { 1 } else { 0 }])?;
        self.buffer.set_position(save2);

        Ok(header_pos)
    }

    /// Writes face array data and backpatches the mesh header's face pointer.
    ///
    /// Must be called after all contiguous headers (mesh + subtype) are written,
    /// so the array data sits after the header block — matching the binary format
    /// layout where headers are contiguous and data follows.
    fn write_mesh_arrays(
        &mut self,
        mesh: &super::MdlMesh,
        mesh_header_pos: u64,
    ) -> Result<(), MdlError> {
        let face_count = mesh.faces.len() as u32;
        let mut face_offset = 0u32;

        if face_count > 0 {
            face_offset = self.buffer.position() as u32 - 12;
            for face in &mesh.faces {
                write_f32(&mut self.buffer, face.plane_normal[0])?;
                write_f32(&mut self.buffer, face.plane_normal[1])?;
                write_f32(&mut self.buffer, face.plane_normal[2])?;
                write_f32(&mut self.buffer, face.plane_distance)?;
                write_u32(&mut self.buffer, face.surface_id)?;
                write_u16(&mut self.buffer, face.adjacent[0])?;
                write_u16(&mut self.buffer, face.adjacent[1])?;
                write_u16(&mut self.buffer, face.adjacent[2])?;
                write_u16(&mut self.buffer, face.vertex_indices[0])?;
                write_u16(&mut self.buffer, face.vertex_indices[1])?;
                write_u16(&mut self.buffer, face.vertex_indices[2])?;
            }
        }

        // Backpatch face CExoArrayList: ptr, count, alloc
        let save_end = self.buffer.position();
        self.buffer
            .set_position(mesh_header_pos + mesh_offsets::FACE_ARRAY_OFFSET as u64);
        write_u32(&mut self.buffer, face_offset)?;
        write_u32(&mut self.buffer, face_count)?;
        write_u32(&mut self.buffer, face_count)?; // alloc = count on disk
        self.buffer.set_position(save_end);

        Ok(())
    }

    /// Writes vertex attribute data into the MDX buffer and backpatches the mesh
    /// header's MDX-related fields (stride, flags, attribute offsets, MDX offset).
    ///
    /// The canonical layout order follows the engine's `InternalPostProcess`:
    /// position → normal → vertex_colors → UV1 → UV2 → UV3 → UV4 → tangent_space.
    fn write_mesh_mdx_data(
        &mut self,
        mesh: &super::MdlMesh,
        mesh_header_pos: u64,
    ) -> Result<(), MdlError> {
        let vertex_count = mesh.vertex_count as usize;
        if vertex_count == 0 {
            return Ok(());
        }

        // Validate that all present attribute arrays have at least vertex_count elements.
        // Without this check, the interleaved write loop below would panic on index OOB.
        macro_rules! validate_attr {
            ($arr:expr, $name:expr) => {
                if !$arr.is_empty() && $arr.len() < vertex_count {
                    return Err(MdlError::InvalidData(format!(
                        "mesh {}: {} has {} elements but vertex_count is {}",
                        $name,
                        stringify!($arr),
                        $arr.len(),
                        vertex_count
                    )));
                }
            };
        }
        validate_attr!(mesh.positions, "positions");
        validate_attr!(mesh.normals, "normals");
        validate_attr!(mesh.vertex_colors, "vertex_colors");
        validate_attr!(mesh.uv1, "uv1");
        validate_attr!(mesh.uv2, "uv2");
        validate_attr!(mesh.uv3, "uv3");
        validate_attr!(mesh.uv4, "uv4");
        validate_attr!(mesh.tangent_space, "tangent_space");

        // Determine which attributes are present.
        let has_pos = !mesh.positions.is_empty();
        let has_norm = !mesh.normals.is_empty();
        let has_color = !mesh.vertex_colors.is_empty();
        let has_uv1 = !mesh.uv1.is_empty();
        let has_uv2 = !mesh.uv2.is_empty();
        let has_uv3 = !mesh.uv3.is_empty();
        let has_uv4 = !mesh.uv4.is_empty();
        let has_tangent = !mesh.tangent_space.is_empty();

        // Compute canonical layout: position → normal → color → UV1..4 → tangent.
        // Each attribute gets a byte offset within the per-vertex stride.
        let mut current_byte = 0u32;

        let pos_off: i32 = if has_pos {
            let o = current_byte as i32;
            current_byte += 12;
            o
        } else {
            -1
        };
        let norm_off: i32 = if has_norm {
            let o = current_byte as i32;
            current_byte += 12;
            o
        } else {
            -1
        };
        let color_off: i32 = if has_color {
            let o = current_byte as i32;
            current_byte += 4;
            o
        } else {
            -1
        };
        let uv1_off: i32 = if has_uv1 {
            let o = current_byte as i32;
            current_byte += 8;
            o
        } else {
            -1
        };
        let uv2_off: i32 = if has_uv2 {
            let o = current_byte as i32;
            current_byte += 8;
            o
        } else {
            -1
        };
        let uv3_off: i32 = if has_uv3 {
            let o = current_byte as i32;
            current_byte += 8;
            o
        } else {
            -1
        };
        let uv4_off: i32 = if has_uv4 {
            let o = current_byte as i32;
            current_byte += 8;
            o
        } else {
            -1
        };
        let tangent_off: i32 = if has_tangent {
            let o = current_byte as i32;
            current_byte += 36;
            o
        } else {
            -1
        };

        let stride = current_byte;

        // Compute flags (vertex colors have no flag bit — presence is
        // determined by offset != -1, per InternalPostProcess evidence).
        let mut flags = 0u32;
        if has_pos {
            flags |= 0x01;
        }
        if has_norm {
            flags |= 0x20;
        }
        if has_uv1 {
            flags |= 0x02;
        }
        if has_uv2 {
            flags |= 0x04;
        }
        if has_uv3 {
            flags |= 0x08;
        }
        if has_uv4 {
            flags |= 0x10;
        }
        if has_tangent {
            flags |= 0x80;
        }

        if stride == 0 {
            return Ok(()); // No attributes to write
        }

        // Record MDX buffer position for this mesh's vertex data.
        let mdx_data_start = self.mdx_buffer.position() as u32;

        // Write vertex data interleaved into MDX buffer.
        for i in 0..vertex_count {
            if has_pos {
                let p = &mesh.positions[i];
                write_f32(&mut self.mdx_buffer, p[0])?;
                write_f32(&mut self.mdx_buffer, p[1])?;
                write_f32(&mut self.mdx_buffer, p[2])?;
            }
            if has_norm {
                let n = &mesh.normals[i];
                write_f32(&mut self.mdx_buffer, n[0])?;
                write_f32(&mut self.mdx_buffer, n[1])?;
                write_f32(&mut self.mdx_buffer, n[2])?;
            }
            if has_color {
                let c = &mesh.vertex_colors[i];
                self.mdx_buffer.write_all(c)?;
            }
            if has_uv1 {
                let u = &mesh.uv1[i];
                write_f32(&mut self.mdx_buffer, u[0])?;
                write_f32(&mut self.mdx_buffer, u[1])?;
            }
            if has_uv2 {
                let u = &mesh.uv2[i];
                write_f32(&mut self.mdx_buffer, u[0])?;
                write_f32(&mut self.mdx_buffer, u[1])?;
            }
            if has_uv3 {
                let u = &mesh.uv3[i];
                write_f32(&mut self.mdx_buffer, u[0])?;
                write_f32(&mut self.mdx_buffer, u[1])?;
            }
            if has_uv4 {
                let u = &mesh.uv4[i];
                write_f32(&mut self.mdx_buffer, u[0])?;
                write_f32(&mut self.mdx_buffer, u[1])?;
            }
            if has_tangent {
                let t = &mesh.tangent_space[i];
                for row in t {
                    write_f32(&mut self.mdx_buffer, row[0])?;
                    write_f32(&mut self.mdx_buffer, row[1])?;
                    write_f32(&mut self.mdx_buffer, row[2])?;
                }
            }
        }

        // Backpatch mesh header with MDX layout fields.
        let save = self.buffer.position();

        // Stride at +0xFC
        self.buffer
            .set_position(mesh_header_pos + mesh_offsets::VERTEX_STRUCT_SIZE as u64);
        write_u32(&mut self.buffer, stride)?;

        // Flags at +0x100
        self.buffer
            .set_position(mesh_header_pos + mesh_offsets::MDX_VERTEX_FLAGS as u64);
        write_u32(&mut self.buffer, flags)?;

        // Per-attribute byte offsets at +0x104..+0x120 (contiguous)
        self.buffer
            .set_position(mesh_header_pos + mesh_offsets::MDX_POSITION_OFFSET as u64);
        write_u32(&mut self.buffer, pos_off as u32)?;
        write_u32(&mut self.buffer, norm_off as u32)?;
        write_u32(&mut self.buffer, color_off as u32)?;
        write_u32(&mut self.buffer, uv1_off as u32)?;
        write_u32(&mut self.buffer, uv2_off as u32)?;
        write_u32(&mut self.buffer, uv3_off as u32)?;
        write_u32(&mut self.buffer, uv4_off as u32)?;
        write_u32(&mut self.buffer, tangent_off as u32)?;

        // MDX data offset at +0x148
        self.buffer
            .set_position(mesh_header_pos + mesh_offsets::MDX_OFFSET as u64);
        write_u32(&mut self.buffer, mdx_data_start)?;

        self.buffer.set_position(save);
        Ok(())
    }

    /// Writes the 100-byte Skin extra header (inline data only).
    ///
    /// Returns the header position for deferred backpatching of the three
    /// CExoArrayList pointers by [`write_skin_arrays`].
    fn write_skin_header(&mut self, skin: &super::MdlSkin) -> Result<u64, MdlError> {
        let header_pos = self.buffer.position();

        // Start with raw header if available (preserves the weights CExoArrayList,
        // bone_weight_data pointer, and reserved regions for roundtrip fidelity).
        if skin.skin_header_raw.len() == SKIN_EXTRA_SIZE {
            self.buffer.write_all(&skin.skin_header_raw)?;
        } else {
            self.buffer.write_all(&[0u8; SKIN_EXTRA_SIZE])?;
        }

        Ok(header_pos)
    }

    /// Writes the three bone data arrays and backpatches the skin header pointers.
    fn write_skin_arrays(
        &mut self,
        skin: &super::MdlSkin,
        skin_header_pos: u64,
    ) -> Result<(), MdlError> {
        // Write qbone_ref_inv (Quaternion = 4 × f32 each)
        let qbone_count = skin.qbone_ref_inv.len() as u32;
        let mut qbone_ptr = 0u32;
        if qbone_count > 0 {
            qbone_ptr = self.buffer.position() as u32 - 12;
            for q in &skin.qbone_ref_inv {
                write_f32(&mut self.buffer, q[0])?;
                write_f32(&mut self.buffer, q[1])?;
                write_f32(&mut self.buffer, q[2])?;
                write_f32(&mut self.buffer, q[3])?;
            }
        }

        // Write tbone_ref_inv (Vector = 3 × f32 each)
        let tbone_count = skin.tbone_ref_inv.len() as u32;
        let mut tbone_ptr = 0u32;
        if tbone_count > 0 {
            tbone_ptr = self.buffer.position() as u32 - 12;
            for t in &skin.tbone_ref_inv {
                write_f32(&mut self.buffer, t[0])?;
                write_f32(&mut self.buffer, t[1])?;
                write_f32(&mut self.buffer, t[2])?;
            }
        }

        // Write bone_constant_indices (i32 each)
        let bone_idx_count = skin.bone_constant_indices.len() as u32;
        let mut bone_idx_ptr = 0u32;
        if bone_idx_count > 0 {
            bone_idx_ptr = self.buffer.position() as u32 - 12;
            for &idx in &skin.bone_constant_indices {
                write_u32(&mut self.buffer, idx as u32)?;
            }
        }

        // Backpatch CExoArrayList headers: ptr, count, alloc
        let save_end = self.buffer.position();

        // qbone_ref_inv at skin extra +0x1C
        self.buffer
            .set_position(skin_header_pos + skin_offsets::QBONE_REF_INV_PTR as u64);
        write_u32(&mut self.buffer, qbone_ptr)?;
        write_u32(&mut self.buffer, qbone_count)?;
        write_u32(&mut self.buffer, qbone_count)?; // alloc = count on disk

        // tbone_ref_inv at skin extra +0x28
        self.buffer
            .set_position(skin_header_pos + skin_offsets::TBONE_REF_INV_PTR as u64);
        write_u32(&mut self.buffer, tbone_ptr)?;
        write_u32(&mut self.buffer, tbone_count)?;
        write_u32(&mut self.buffer, tbone_count)?; // alloc = count on disk

        // bone_constant_indices at skin extra +0x34
        self.buffer
            .set_position(skin_header_pos + skin_offsets::BONE_CONSTANT_INDICES_PTR as u64);
        write_u32(&mut self.buffer, bone_idx_ptr)?;
        write_u32(&mut self.buffer, bone_idx_count)?;
        write_u32(&mut self.buffer, bone_idx_count)?; // alloc = count on disk

        self.buffer.set_position(save_end);
        Ok(())
    }

    /// Writes the 56-byte AnimMesh extra header (inline scalar + raw blob).
    ///
    /// Returns the header position for deferred backpatching of the two
    /// CExoArrayList pointers by [`write_anim_mesh_arrays`].
    fn write_anim_mesh_header(&mut self, anim: &super::MdlAnimMesh) -> Result<u64, MdlError> {
        let header_pos = self.buffer.position();

        // Start with raw header if available (preserves the unnamed data
        // pointers at +0x1C..+0x37 for roundtrip fidelity).
        if anim.anim_header_raw.len() == ANIM_MESH_EXTRA_SIZE {
            self.buffer.write_all(&anim.anim_header_raw)?;
        } else {
            self.buffer.write_all(&[0u8; ANIM_MESH_EXTRA_SIZE])?;
        }

        // Write sample_period inline (doesn't need deferred backpatching).
        let save = self.buffer.position();
        self.buffer
            .set_position(header_pos + anim_mesh_offsets::SAMPLE_PERIOD as u64);
        write_f32(&mut self.buffer, anim.sample_period)?;
        self.buffer.set_position(save);

        Ok(header_pos)
    }

    /// Writes the two animated vertex arrays and backpatches the anim header pointers.
    fn write_anim_mesh_arrays(
        &mut self,
        anim: &super::MdlAnimMesh,
        anim_header_pos: u64,
    ) -> Result<(), MdlError> {
        // Write anim_verts (Vector = 3 × f32 each)
        let anim_verts_count = anim.anim_verts.len() as u32;
        let mut anim_verts_ptr = 0u32;
        if anim_verts_count > 0 {
            anim_verts_ptr = self.buffer.position() as u32 - 12;
            for v in &anim.anim_verts {
                write_f32(&mut self.buffer, v[0])?;
                write_f32(&mut self.buffer, v[1])?;
                write_f32(&mut self.buffer, v[2])?;
            }
        }

        // Write anim_t_verts (Vector = 3 × f32 each)
        let anim_t_verts_count = anim.anim_t_verts.len() as u32;
        let mut anim_t_verts_ptr = 0u32;
        if anim_t_verts_count > 0 {
            anim_t_verts_ptr = self.buffer.position() as u32 - 12;
            for v in &anim.anim_t_verts {
                write_f32(&mut self.buffer, v[0])?;
                write_f32(&mut self.buffer, v[1])?;
                write_f32(&mut self.buffer, v[2])?;
            }
        }

        // Backpatch CExoArrayList headers: ptr, count, alloc
        let save_end = self.buffer.position();

        // anim_verts at anim extra +0x04
        self.buffer
            .set_position(anim_header_pos + anim_mesh_offsets::ANIM_VERTS_PTR as u64);
        write_u32(&mut self.buffer, anim_verts_ptr)?;
        write_u32(&mut self.buffer, anim_verts_count)?;
        write_u32(&mut self.buffer, anim_verts_count)?; // alloc = count on disk

        // anim_t_verts at anim extra +0x10
        self.buffer
            .set_position(anim_header_pos + anim_mesh_offsets::ANIM_T_VERTS_PTR as u64);
        write_u32(&mut self.buffer, anim_t_verts_ptr)?;
        write_u32(&mut self.buffer, anim_t_verts_count)?;
        write_u32(&mut self.buffer, anim_t_verts_count)?; // alloc = count on disk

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

        let key_ptr = self.buffer.position() as u32 - 12;
        let key_count = controllers.len() as u32;

        // Reserve headers
        let headers_start = self.buffer.position();
        self.buffer
            .write_all(&vec![0u8; (key_count * 16) as usize])?;

        // Build flat data array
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
        let data_start_pos = headers_start + (key_count as u64 * 16);
        self.buffer.set_position(data_start_pos);

        let real_data_ptr = data_start_pos as u32 - 12;

        for val in &master_float_data {
            write_f32(&mut self.buffer, *val)?;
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

            write_u32(&mut self.buffer, c.controller_type.raw())?; // 0x00

            // 0x04: Unknown(2) + RowCount(2)
            self.buffer.write_all(&c.key_unknown_04)?;
            write_u16(&mut self.buffer, row_count)?;

            // 0x08: TimeIndex(2) + DataIndex(2)
            write_u16(&mut self.buffer, t_idx as u16)?;
            write_u16(&mut self.buffer, d_idx as u16)?;

            // 0x0C: ColumnCount(1) + Unknown(3)
            self.buffer.write_all(&[col_count])?;
            self.buffer.write_all(&c.key_unknown_0d)?;
        }

        self.buffer.set_position(final_end);

        Ok((key_ptr, key_count, real_data_ptr, real_data_count))
    }

    /// Writes a Light node header (92 bytes).
    fn write_light_header(&mut self, light: &super::MdlLight) -> Result<(), MdlError> {
        // flareradius: f32 at +0x00
        write_f32(&mut self.buffer, light.flareradius)?;
        // Raw array headers (60 bytes at +0x04..+0x40)
        self.buffer.write_all(&light.flare_arrays_raw)?;
        // Scalar fields at +0x40..+0x5C
        write_u32(&mut self.buffer, light.priority as u32)?;
        write_u32(&mut self.buffer, light.num_dynamic_types as u32)?;
        write_u32(&mut self.buffer, light.affectdynamic as u32)?;
        write_u32(&mut self.buffer, light.shadow as u32)?;
        write_u32(&mut self.buffer, light.ambientonly as u32)?;
        write_u32(&mut self.buffer, light.generateflare as u32)?;
        write_u32(&mut self.buffer, light.fading_light as u32)?;
        Ok(())
    }

    /// Writes a Reference node header (36 bytes).
    fn write_reference_header(&mut self, reference: &super::MdlReference) -> Result<(), MdlError> {
        // ref_model: char[32] at +0x00
        self.write_fixed_string(&reference.ref_model, 32)?;
        // reattachable: i32 at +0x20
        write_u32(&mut self.buffer, reference.reattachable as u32)?;
        Ok(())
    }

    /// Writes an Emitter node header (224 bytes).
    fn write_emitter_header(&mut self, emitter: &super::MdlEmitter) -> Result<(), MdlError> {
        // Scalars: +0x00..+0x20 (8 fields × 4 bytes = 32 bytes)
        write_f32(&mut self.buffer, emitter.deadspace)?;
        write_f32(&mut self.buffer, emitter.blast_radius)?;
        write_f32(&mut self.buffer, emitter.blast_length)?;
        write_u32(&mut self.buffer, emitter.num_branches as u32)?;
        write_u32(&mut self.buffer, emitter.control_pt_smoothing as u32)?;
        write_u32(&mut self.buffer, emitter.x_grid as u32)?;
        write_u32(&mut self.buffer, emitter.y_grid as u32)?;
        write_u32(&mut self.buffer, emitter.spawn_type as u32)?;

        // Strings: 4 × char[32] + 1 × char[16] = 144 bytes
        self.write_fixed_string(&emitter.update, 32)?; // +0x20
        self.write_fixed_string(&emitter.render, 32)?; // +0x40
        self.write_fixed_string(&emitter.blend, 32)?; // +0x60
        self.write_fixed_string(&emitter.texture, 32)?; // +0x80
        self.write_fixed_string(&emitter.chunk_name, 16)?; // +0xA0

        // Trailing scalars: +0xB0..+0xBB (10 bytes)
        write_u32(&mut self.buffer, emitter.two_sided_tex as u32)?;
        write_u32(&mut self.buffer, emitter.loop_emitter as u32)?;
        write_u16(&mut self.buffer, emitter.render_order)?;
        self.buffer
            .write_all(&[if emitter.frame_blending { 1 } else { 0 }])?;

        // depth_texture_name: char[16] at +0xBB
        self.write_fixed_string(&emitter.depth_texture_name, 16)?;

        // Reserved: 21 bytes at +0xCB..+0xE0 — write verbatim
        self.buffer.write_all(&emitter.reserved)?;

        Ok(())
    }

    /// Writes the 28-byte DanglyMesh extra header (inline scalars only).
    ///
    /// Returns the header position for deferred backpatching of the constraint
    /// array pointer by [`write_dangly_arrays`].
    fn write_dangly_header(&mut self, dangly: &super::MdlDangly) -> Result<u64, MdlError> {
        let header_pos = self.buffer.position();

        // Start with raw header if available (preserves the conditional data
        // pointer at +0x18 for roundtrip fidelity).
        if dangly.dangly_header_raw.len() == DANGLY_EXTRA_SIZE {
            self.buffer.write_all(&dangly.dangly_header_raw)?;
        } else {
            self.buffer.write_all(&[0u8; DANGLY_EXTRA_SIZE])?;
        }

        // Write inline scalar fields now (they don't need deferred backpatching).
        let save = self.buffer.position();
        self.buffer
            .set_position(header_pos + dangly_offsets::DISPLACEMENT as u64);
        write_f32(&mut self.buffer, dangly.displacement)?;
        write_f32(&mut self.buffer, dangly.tightness)?;
        write_f32(&mut self.buffer, dangly.period)?;
        self.buffer.set_position(save);

        Ok(header_pos)
    }

    /// Writes the constraint float array and backpatches the dangly header pointer.
    fn write_dangly_arrays(
        &mut self,
        dangly: &super::MdlDangly,
        dangly_header_pos: u64,
    ) -> Result<(), MdlError> {
        let constraints_count = dangly.constraints.len() as u32;
        let mut constraints_ptr = 0u32;

        if constraints_count > 0 {
            constraints_ptr = self.buffer.position() as u32 - 12;
            for &val in &dangly.constraints {
                write_f32(&mut self.buffer, val)?;
            }
        }

        // Backpatch CExoArrayList: ptr, count, alloc
        let save_end = self.buffer.position();
        self.buffer
            .set_position(dangly_header_pos + dangly_offsets::CONSTRAINTS_PTR as u64);
        write_u32(&mut self.buffer, constraints_ptr)?;
        write_u32(&mut self.buffer, constraints_count)?;
        write_u32(&mut self.buffer, constraints_count)?; // alloc = count on disk
        self.buffer.set_position(save_end);

        Ok(())
    }

    /// Writes the 4-byte AABB extra header (raw blob only).
    ///
    /// Contains the AABB tree root pointer. Tree data is not actively parsed —
    /// the raw header is preserved for roundtrip fidelity. No array backpatching
    /// is needed since there are no CExoArrayList fields.
    fn write_aabb_header(&mut self, aabb: &super::MdlAabb) -> Result<(), MdlError> {
        if aabb.aabb_header_raw.len() == AABB_EXTRA_SIZE {
            self.buffer.write_all(&aabb.aabb_header_raw)?;
        } else {
            self.buffer.write_all(&[0u8; AABB_EXTRA_SIZE])?;
        }
        Ok(())
    }

    /// Writes the 20-byte Saber extra header (raw blob only).
    ///
    /// Contains 3 relocated data pointers and 2 runtime GL pool IDs.
    /// All fields are preserved as raw bytes — no array backpatching needed.
    fn write_saber_header(&mut self, saber: &super::MdlSaber) -> Result<(), MdlError> {
        if saber.saber_header_raw.len() == SABER_EXTRA_SIZE {
            self.buffer.write_all(&saber.saber_header_raw)?;
        } else {
            self.buffer.write_all(&[0u8; SABER_EXTRA_SIZE])?;
        }
        Ok(())
    }

    /// Writes a null-terminated string into a fixed-size field, zero-padded.
    fn write_fixed_string(&mut self, s: &str, field_size: usize) -> Result<(), MdlError> {
        let mut buf = vec![0u8; field_size];
        let bytes = s.as_bytes();
        let write_len = bytes.len().min(field_size - 1); // leave room for null terminator
        buf[..write_len].copy_from_slice(&bytes[..write_len]);
        self.buffer.write_all(&buf)?;
        Ok(())
    }
}
