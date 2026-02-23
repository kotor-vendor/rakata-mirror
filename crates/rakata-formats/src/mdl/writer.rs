//! MDL binary writer.

use std::collections::HashMap;
use std::io::{Cursor, Seek, SeekFrom, Write};

use crate::binary::{write_f32, write_u16, write_u32};

use super::controllers::MdlController;
use super::types::MdlNodeData;
use super::{header_offsets, mesh_offsets, node_offsets, Mdl, MdlError, MdlNode, NODE_HEADER_SIZE};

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
    let bytes = writer.write(mdl)?;
    crate::trace_debug!(bytes_len = bytes.len(), "serialized mdl to vec");
    Ok(bytes)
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

        // Reserve Node Header (0x44 = 68 bytes)
        let header_pos = self.buffer.position();
        self.buffer.write_all(&[0u8; NODE_HEADER_SIZE])?;

        // Write type-specific headers based on node_data variant.
        // Non-mesh types with stub headers come first (matching binary packing order),
        // then mesh header if this is a mesh-derived variant.
        match &node.node_data {
            MdlNodeData::Light(_) => {
                // Light Header (96 bytes)
                self.buffer.write_all(&[0u8; 96])?;
            }
            MdlNodeData::Emitter(_) => {
                // Emitter: no extra header written (matches read_node behavior)
            }
            MdlNodeData::Camera(_) => {
                // Camera: 0 extra bytes (Ghidra-verified, evidence_log.md Non-Mesh Node Type Structs)
            }
            MdlNodeData::Reference(reference) => {
                self.write_reference_header(reference)?;
            }
            _ => {}
        }

        // Write Mesh Header if this is a mesh-derived variant
        if let Some(mesh) = node.node_data.mesh() {
            self.write_mesh_header(mesh)?;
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

        write_u16(&mut self.buffer, node.node_data.flags() as u16)?; // 0x00
        self.buffer.seek(SeekFrom::Current(2))?; // 0x02 padding

        let node_id = *self.name_map.get(&node.name).unwrap_or(&0);
        write_u16(&mut self.buffer, node_id)?; // 0x04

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

    fn write_mesh_header(&mut self, mesh: &super::MdlMesh) -> Result<(), MdlError> {
        // Reserve Mesh Header (200 bytes)
        let header_pos = self.buffer.position();
        self.buffer.write_all(&[0u8; 200])?;

        let vertex_count = mesh.vertex_count as u32;
        let face_count = mesh.faces.len() as u32;
        let mut face_offset = 0;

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

        // Backpatch Mesh Header
        let save_end = self.buffer.position();

        self.buffer
            .set_position(header_pos + mesh_offsets::FACE_ARRAY_OFFSET as u64);
        write_u32(&mut self.buffer, face_offset)?;
        write_u32(&mut self.buffer, face_count)?;

        self.buffer
            .set_position(header_pos + mesh_offsets::VERTEX_COUNT as u64);
        write_u16(&mut self.buffer, vertex_count as u16)?;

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

    /// Writes a Reference node header (36 bytes).
    fn write_reference_header(
        &mut self,
        reference: &super::MdlReference,
    ) -> Result<(), MdlError> {
        // ref_model: char[32] at +0x00
        self.write_fixed_string(&reference.ref_model, 32)?;
        // reattachable: i32 at +0x20
        write_u32(&mut self.buffer, reference.reattachable as u32)?;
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
