//! MDL binary writer.

use std::collections::HashMap;
use std::io::{Cursor, Write};

use crate::binary::{write_f32, write_u16, write_u32};

use super::controllers::MdlController;
use super::types::MdlNodeData;
use super::{
    aabb_offsets, anim_mesh_offsets, dangly_offsets, header_offsets, light_offsets, mesh_offsets,
    node_offsets, saber_offsets, skin_offsets, Mdl, MdlError, MdlNode, AABB_EXTRA_SIZE,
    ANIM_MESH_EXTRA_SIZE, DANGLY_EXTRA_SIZE, LIGHT_EXTRA_SIZE, MDL_WRAPPER_SIZE, MESH_EXTRA_SIZE,
    NODE_HEADER_SIZE, SABER_EXTRA_SIZE, SKIN_EXTRA_SIZE,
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

/// Entry for deferred MDX writing. Collected during the node DFS traversal,
/// then flushed in non-skin-first/skin-second order to match the BioWare
/// engine's canonical MDX layout.
struct DeferredMdxEntry {
    /// Position of the mesh extra header in the MDL buffer (for backpatching).
    mesh_header_pos: u64,
    /// Whether this mesh belongs to a Skin node.
    is_skin: bool,
    /// DFS encounter index (for stable sort within each group).
    dfs_index: usize,
}

struct MdlWriter {
    buffer: Cursor<Vec<u8>>,
    mdx_buffer: Cursor<Vec<u8>>,
    write_mdx: bool,
    names: Vec<String>,
    name_map: HashMap<String, u16>,
    /// Content-relative byte offset of each name string (indexed by node_id).
    name_string_offsets: Vec<u32>,
    /// MDX position right after the last terminator, before alignment padding.
    /// Used to trim trailing alignment from the final mesh.
    mdx_pre_align_pos: u64,
    /// Deferred MDX write entries, collected during DFS node traversal.
    deferred_mdx: Vec<DeferredMdxEntry>,
    /// When true, writes node IDs from source-preserved header bytes.
    use_source_node_ids: bool,
    /// Source name-table indices keyed by node name (supports duplicates).
    source_name_indices: HashMap<String, Vec<u16>>,
    /// Per-name cursor for duplicate source-name index assignment.
    source_name_next: HashMap<String, usize>,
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
            mdx_pre_align_pos: 0,
            deferred_mdx: Vec::new(),
            use_source_node_ids: false,
            source_name_indices: HashMap::new(),
            source_name_next: HashMap::new(),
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
            mdx_pre_align_pos: 0,
            deferred_mdx: Vec::new(),
            use_source_node_ids: false,
            source_name_indices: HashMap::new(),
            source_name_next: HashMap::new(),
        }
    }

    fn write(mut self, mdl: &Mdl) -> Result<(Vec<u8>, Vec<u8>), MdlError> {
        // 1. Gather Names
        if let Some(source_names) = Self::read_source_name_table(mdl) {
            self.names = source_names;
            self.use_source_node_ids = true;
            self.source_name_indices.clear();
            self.source_name_next.clear();
            for (idx, name) in self.names.iter().enumerate() {
                let idx = u16::try_from(idx).map_err(|_| MdlError::ValueOverflow("name_index"))?;
                self.name_map.entry(name.clone()).or_insert(idx);
                self.source_name_indices
                    .entry(name.clone())
                    .or_default()
                    .push(idx);
            }
        } else {
            self.collect_names(&mdl.root_node);
        }

        // 2. Write Wrapper placeholder (12 bytes, backpatched at end).
        // Preserve source zero-marker when available.
        let wrapper_zero_marker = mdl
            .source_mdl_bytes
            .as_deref()
            .and_then(|bytes| bytes.get(..4))
            .map(|marker| u32::from_le_bytes(marker.try_into().expect("slice len checked")))
            .unwrap_or(0);
        self.buffer.write_all(&[0u8; MDL_WRAPPER_SIZE as usize])?;

        // 3. Reserve Header (196 bytes), seeded from source header when present.
        let header_start = self.buffer.position();
        let header_len = 196usize;
        if let Some(source_mdl) = mdl
            .source_mdl_bytes
            .as_deref()
            .filter(|bytes| bytes.len() >= MDL_WRAPPER_SIZE as usize + header_len)
        {
            let start = MDL_WRAPPER_SIZE as usize;
            self.buffer
                .write_all(&source_mdl[start..start + header_len])?;
        } else {
            self.buffer.write_all(&[0u8; 196])?;
        }

        // 4. Write pre-root section.
        //
        // For vanilla/source-backed roundtrip, preserve the full source pre-root
        // blob (header end .. root node start) exactly. This includes the source
        // name table and any additional opaque pre-root payload.
        //
        // For synthetic/new models (no source bytes), synthesize the name table.
        let (name_offsets_ptr, name_count) =
            if let Some((prefix, ptr, count)) = Self::read_source_pre_root_section(mdl) {
                self.buffer.write_all(&prefix)?;
                (ptr, count)
            } else {
                let name_offsets_ptr = self.buffer.position() as u32 - 12;
                let name_count = self.names.len() as u32;

                // Reserve name offsets array.
                let name_offsets_start = self.buffer.position();
                for _ in 0..name_count {
                    write_u32(&mut self.buffer, 0)?;
                }

                // Write strings and record offsets.
                self.name_string_offsets = Vec::with_capacity(self.names.len());
                let mut current_offset_pos = name_offsets_start;
                for name in &self.names {
                    let str_start = self.buffer.position() as u32 - 12;
                    self.name_string_offsets.push(str_start);

                    // Go back and write the offset for this string.
                    let save_pos = self.buffer.position();
                    self.buffer.set_position(current_offset_pos);
                    write_u32(&mut self.buffer, str_start)?;
                    self.buffer.set_position(save_pos);
                    current_offset_pos += 4;

                    // Write string + null terminator.
                    self.buffer.write_all(name.as_bytes())?;
                    self.buffer.write_all(&[0u8])?;
                }

                (name_offsets_ptr, name_count)
            };

        // 5. Write Nodes Recursively
        let root_node_offset = self.write_node(&mdl.root_node, None)?;

        // 5b. Flush deferred MDX writes in canonical order:
        // non-skin meshes first (DFS order), then skin meshes (DFS order).
        // See evidence_log.md §MDX Per-Mesh Terminator Rows (Finding 4).
        if self.write_mdx && !self.deferred_mdx.is_empty() {
            self.write_deferred_mdx(&mdl.root_node)?;
        }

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

        let mut mdl_bytes = self.buffer.into_inner();
        let mut mdx_bytes = self.mdx_buffer.into_inner();

        // Trim trailing 16-byte alignment padding from the last mesh's
        // terminator. The MDX file ends right after the last terminator,
        // without alignment padding. The writer tracks the pre-alignment
        // position so we can truncate precisely.
        // See evidence_log.md §MDX Per-Mesh Terminator Rows (Finding 3).
        let trim_to = self.mdx_pre_align_pos as usize;
        if trim_to > 0 && trim_to < mdx_bytes.len() {
            mdx_bytes.truncate(trim_to);
        }

        // Backpatch wrapper sizes:
        // +0x00 zero marker, +0x04 MDL content size, +0x08 MDX file size.
        let mdl_content_size = mdl_bytes
            .len()
            .checked_sub(MDL_WRAPPER_SIZE as usize)
            .ok_or_else(|| {
                MdlError::InvalidData("serialized MDL shorter than wrapper".to_string())
            })?;
        let mdl_content_size_u32 = u32::try_from(mdl_content_size)
            .map_err(|_| MdlError::ValueOverflow("mdl_content_size"))?;
        let mdx_size_u32 =
            u32::try_from(mdx_bytes.len()).map_err(|_| MdlError::ValueOverflow("mdx_file_size"))?;
        mdl_bytes[0..4].copy_from_slice(&wrapper_zero_marker.to_le_bytes());
        mdl_bytes[4..8].copy_from_slice(&mdl_content_size_u32.to_le_bytes());
        mdl_bytes[8..12].copy_from_slice(&mdx_size_u32.to_le_bytes());

        Ok((mdl_bytes, mdx_bytes))
    }

    /// Flush deferred MDX writes in canonical order: non-skin meshes first
    /// (DFS order), then skin meshes (DFS order). Each mesh gets its vertex
    /// data written followed by a terminator row with 16-byte alignment
    /// (except the very last mesh, whose trailing alignment is trimmed by
    /// the caller).
    ///
    /// The DFS-order mesh references are obtained by walking the node tree
    /// in the same pre-order traversal used by `write_node`.
    fn write_deferred_mdx(&mut self, root: &MdlNode) -> Result<(), MdlError> {
        // Collect mesh node references in DFS order.
        let mut mesh_refs: Vec<(&super::MdlMesh, bool)> = Vec::new();
        Self::collect_mesh_refs(root, &mut mesh_refs);

        // Sanity check: deferred entries must match mesh refs 1:1.
        debug_assert_eq!(mesh_refs.len(), self.deferred_mdx.len());

        // Build ordered indices: non-skin first, then skin (both in DFS order).
        // DFS order is preserved because `deferred_mdx` was populated in DFS
        // order and we use a stable partition.
        let entries: Vec<DeferredMdxEntry> = std::mem::take(&mut self.deferred_mdx);
        let mut non_skin: Vec<usize> = Vec::new();
        let mut skin: Vec<usize> = Vec::new();
        for (i, entry) in entries.iter().enumerate() {
            if entry.is_skin {
                &mut skin
            } else {
                &mut non_skin
            }
            .push(i);
        }

        let ordered: Vec<usize> = non_skin.into_iter().chain(skin).collect();

        for idx in &ordered {
            let entry = &entries[*idx];
            let (mesh, is_skin) = &mesh_refs[entry.dfs_index];

            let stride = self.write_mesh_mdx_data(mesh, entry.mesh_header_pos)?;
            self.write_mdx_terminator(stride, *is_skin)?;
        }

        Ok(())
    }

    /// Collect mesh references from the node tree in pre-order DFS, matching
    /// the traversal order of `write_node`. Returns `(mesh_ref, is_skin)`.
    fn collect_mesh_refs<'a>(node: &'a MdlNode, out: &mut Vec<(&'a super::MdlMesh, bool)>) {
        if let Some(mesh) = node.node_data.mesh() {
            out.push((mesh, node.is_skin()));
        }
        for child in &node.children {
            Self::collect_mesh_refs(child, out);
        }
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

    fn next_source_node_id(&mut self, node_name: &str) -> Option<u16> {
        let next = *self.source_name_next.get(node_name).unwrap_or(&0);
        let id = self
            .source_name_indices
            .get(node_name)
            .and_then(|ids| ids.get(next))
            .copied();
        if id.is_some() {
            self.source_name_next
                .insert(node_name.to_string(), next.saturating_add(1));
        }
        id
    }

    fn read_source_pre_root_section(mdl: &Mdl) -> Option<(Vec<u8>, u32, u32)> {
        let source = mdl.source_mdl_bytes.as_deref()?;
        if source.len() < (MDL_WRAPPER_SIZE as usize + 196) {
            return None;
        }

        let content = &source[MDL_WRAPPER_SIZE as usize..];
        let root_ptr = u32::from_le_bytes(content.get(0x28..0x2C)?.try_into().ok()?) as usize;
        if root_ptr < 196 || root_ptr > content.len() {
            return None;
        }

        let name_offsets_ptr = u32::from_le_bytes(
            content
                .get(header_offsets::NAME_OFFSETS_PTR..header_offsets::NAME_OFFSETS_PTR + 4)?
                .try_into()
                .ok()?,
        );
        let name_count = u32::from_le_bytes(
            content
                .get(header_offsets::NAME_COUNT..header_offsets::NAME_COUNT + 4)?
                .try_into()
                .ok()?,
        );

        Some((
            content[196..root_ptr].to_vec(),
            name_offsets_ptr,
            name_count,
        ))
    }

    fn read_source_name_table(mdl: &Mdl) -> Option<Vec<String>> {
        let source = mdl.source_mdl_bytes.as_deref()?;
        if source.len() < MDL_WRAPPER_SIZE as usize + 196 {
            return None;
        }
        let content = &source[MDL_WRAPPER_SIZE as usize..];
        let name_offsets_ptr = u32::from_le_bytes(
            content
                .get(header_offsets::NAME_OFFSETS_PTR..header_offsets::NAME_OFFSETS_PTR + 4)?
                .try_into()
                .ok()?,
        ) as usize;
        let name_count = u32::from_le_bytes(
            content
                .get(header_offsets::NAME_COUNT..header_offsets::NAME_COUNT + 4)?
                .try_into()
                .ok()?,
        ) as usize;
        if name_count == 0 {
            return None;
        }

        let mut names = Vec::with_capacity(name_count);
        for i in 0..name_count {
            let ptr_loc = name_offsets_ptr + (i * 4);
            if ptr_loc + 4 > content.len() {
                names.push(format!("Node_{}", i));
                continue;
            }
            let name_ptr = u32::from_le_bytes(
                content[ptr_loc..ptr_loc + 4]
                    .try_into()
                    .expect("slice len checked"),
            ) as usize;
            if name_ptr >= content.len() {
                names.push(format!("Node_{}", i));
                continue;
            }
            let end = content[name_ptr..]
                .iter()
                .position(|b| *b == 0)
                .map(|rel| name_ptr + rel)
                .unwrap_or(content.len());
            names.push(String::from_utf8_lossy(&content[name_ptr..end]).to_string());
        }
        Some(names)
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
        let light_header_pos = match &node.node_data {
            MdlNodeData::Light(light) => Some(self.write_light_header(light)?),
            _ => None,
        };
        match &node.node_data {
            MdlNodeData::Light(_) => {} // header already written above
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
        let aabb_header_pos = if let MdlNodeData::Aabb(_) = &node.node_data {
            Some(self.write_aabb_header()?)
        } else {
            None
        };
        let saber_header_pos = if let MdlNodeData::Saber(saber) = &node.node_data {
            Some(self.write_saber_header(saber)?)
        } else {
            None
        };

        // Phase 2: Write array data (faces, constraints, bones, verts, etc.) after all headers.
        //
        // Light flare arrays are written first (non-mesh type with CExoArrayList data).
        if let (MdlNodeData::Light(light), Some(lhp)) = (&node.node_data, light_header_pos) {
            self.write_light_arrays(light, lhp)?;
        }
        // Skin nodes are ordered specially: skin-bone arrays are emitted before
        // TriMesh internal arrays in vanilla binaries. This ordering affects
        // TriMesh pointer fields (+0xB0/+0xBC/+0xC8) and must match for
        // roundtrip parity.
        if let (MdlNodeData::Skin(skin), Some(shp)) = (&node.node_data, skin_header_pos) {
            self.write_skin_arrays(skin, shp)?;
        }
        if let (MdlNodeData::Saber(saber), Some(shp)) = (&node.node_data, saber_header_pos) {
            self.write_saber_arrays(saber, shp)?;
        }
        if let (MdlNodeData::Dangly(dangly), Some(dhp)) = (&node.node_data, dangly_header_pos) {
            self.write_dangly_arrays(dangly, dhp)?;
            self.write_dangly_pre_mesh_payload(dangly, dhp)?;
        }
        if let (MdlNodeData::Aabb(aabb), Some(ahp)) = (&node.node_data, aabb_header_pos) {
            self.write_aabb_arrays(aabb, ahp)?;
        }
        let embedded_pos_ptr =
            if let (Some(mesh), Some(mhp)) = (node.node_data.mesh(), mesh_header_pos) {
                self.write_mesh_arrays(mesh, mhp)?
            } else {
                None
            };
        if let (MdlNodeData::AnimMesh(anim), Some(ahp)) = (&node.node_data, anim_header_pos) {
            self.write_anim_mesh_arrays(anim, ahp)?;
        }
        // Phase 2b: Write position-only vertex data into MDL content blob.
        // `mdx_data_offset` (+0x148) is an MDL content-relative offset pointing
        // to position data (12 bytes/vertex), NOT an MDX file offset.
        // See evidence_log.md §MDX Data Offset Semantics.
        if let (Some(mesh), Some(mhp)) = (node.node_data.mesh(), mesh_header_pos) {
            self.write_mesh_content_positions(mesh, mhp, embedded_pos_ptr)?;
        }

        // Phase 3: Defer MDX vertex data (if enabled).
        // MDX data is written after all MDL nodes are complete, in canonical
        // order: non-skin meshes first, then skin meshes (both in DFS order).
        // See evidence_log.md §MDX Per-Mesh Terminator Rows (Finding 4).
        if self.write_mdx {
            if let Some(mhp) = mesh_header_pos {
                if node.node_data.mesh().is_some() {
                    let dfs_index = self.deferred_mdx.len();
                    self.deferred_mdx.push(DeferredMdxEntry {
                        mesh_header_pos: mhp,
                        is_skin: node.is_skin(),
                        dfs_index,
                    });
                }
            }
        }

        // Write Children (pointer table + recursive child payloads) before
        // controller arrays to match vanilla binary node packing.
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

        // Write Controllers after child payloads.
        let (key_ptr, key_count, data_ptr, data_count) =
            self.write_controllers(&node.controllers)?;

        // Backpatch Node Header
        let save_end = self.buffer.position();
        self.buffer.set_position(header_pos);

        write_u16(&mut self.buffer, node.node_data.flags() as u16)?; // 0x00
        self.buffer.write_all(&node.header_padding_02)?; // 0x02..0x03

        let node_id = if self.use_source_node_ids {
            self.next_source_node_id(&node.name)
                .or_else(|| self.name_map.get(&node.name).copied())
                .unwrap_or(0)
        } else {
            *self.name_map.get(&node.name).unwrap_or(&0)
        };
        write_u16(&mut self.buffer, node_id)?; // 0x04

        // +0x06: struct alignment padding.
        self.buffer.write_all(&node.header_padding_06)?; // 0x06..0x07

        // +0x08: binary MDL files preserve this slot as 0 in vanilla assets.
        // Node naming is resolved via node_id + global name table.
        write_u32(&mut self.buffer, 0)?; // 0x08..0x0B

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
        let child_ptr_field = if child_count > 0 {
            child_array_ptr
        } else if key_count > 0 {
            // Vanilla binaries often mirror controller-key pointer here even
            // when child_count is zero.
            key_ptr
        } else {
            0
        };
        write_u32(&mut self.buffer, child_ptr_field)?;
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

    /// Writes a f32 at `header_pos + field_offset` without moving the cursor.
    fn write_f32_at(
        &mut self,
        header_pos: u64,
        field_offset: usize,
        val: f32,
    ) -> Result<(), MdlError> {
        let save = self.buffer.position();
        self.buffer.set_position(header_pos + field_offset as u64);
        write_f32(&mut self.buffer, val)?;
        self.buffer.set_position(save);
        Ok(())
    }

    /// Writes a u32 at `header_pos + field_offset` without moving the cursor.
    fn write_u32_at(
        &mut self,
        header_pos: u64,
        field_offset: usize,
        val: u32,
    ) -> Result<(), MdlError> {
        let save = self.buffer.position();
        self.buffer.set_position(header_pos + field_offset as u64);
        write_u32(&mut self.buffer, val)?;
        self.buffer.set_position(save);
        Ok(())
    }

    /// Writes a 3×f32 vector at `header_pos + field_offset` without moving the cursor.
    fn write_vec3_at(
        &mut self,
        header_pos: u64,
        field_offset: usize,
        v: &[f32; 3],
    ) -> Result<(), MdlError> {
        let save = self.buffer.position();
        self.buffer.set_position(header_pos + field_offset as u64);
        write_f32(&mut self.buffer, v[0])?;
        write_f32(&mut self.buffer, v[1])?;
        write_f32(&mut self.buffer, v[2])?;
        self.buffer.set_position(save);
        Ok(())
    }

    /// Writes a null-terminated string at `header_pos + field_offset`,
    /// padded with zeros to `max_len` bytes.
    fn write_string_at(
        &mut self,
        header_pos: u64,
        field_offset: usize,
        s: &str,
        max_len: usize,
    ) -> Result<(), MdlError> {
        let save = self.buffer.position();
        self.buffer.set_position(header_pos + field_offset as u64);
        let bytes = s.as_bytes();
        let write_len = bytes.len().min(max_len - 1); // leave room for null
        self.buffer.write_all(&bytes[..write_len])?;
        // Pad remainder with zeros (including null terminator)
        let pad = max_len - write_len;
        self.buffer.write_all(&vec![0u8; pad])?;
        self.buffer.set_position(save);
        Ok(())
    }

    /// Writes the 332-byte mesh extra header from typed fields.
    ///
    /// Returns the header position for deferred backpatching by
    /// [`write_mesh_arrays`].
    fn write_mesh_header(&mut self, mesh: &super::MdlMesh) -> Result<u64, MdlError> {
        let header_pos = self.buffer.position();
        // Start with zeros (fills runtime-only and reserved fields).
        self.buffer.write_all(&[0u8; MESH_EXTRA_SIZE])?;

        // Toolset function pointer stubs (extra +0x00, +0x04).
        self.write_u32_at(
            header_pos,
            mesh_offsets::FN_PTR_GEN_VERTICES,
            mesh.fn_ptr_gen_vertices,
        )?;
        self.write_u32_at(
            header_pos,
            mesh_offsets::FN_PTR_REMOVE_TEMP_ARRAY,
            mesh.fn_ptr_remove_temp_array,
        )?;

        // Bounding box and sphere.
        self.write_vec3_at(header_pos, mesh_offsets::BOUNDING_MIN, &mesh.bounding_min)?;
        self.write_vec3_at(header_pos, mesh_offsets::BOUNDING_MAX, &mesh.bounding_max)?;
        self.write_f32_at(
            header_pos,
            mesh_offsets::BSPHERE_RADIUS,
            mesh.bsphere_radius,
        )?;
        self.write_vec3_at(
            header_pos,
            mesh_offsets::BSPHERE_CENTER,
            &mesh.bsphere_center,
        )?;

        // Colors.
        self.write_vec3_at(header_pos, mesh_offsets::DIFFUSE_COLOR, &mesh.diffuse_color)?;
        self.write_vec3_at(header_pos, mesh_offsets::AMBIENT_COLOR, &mesh.ambient_color)?;

        // Transparency.
        {
            let save = self.buffer.position();
            self.buffer
                .set_position(header_pos + mesh_offsets::TRANSPARENCY_HINT as u64);
            write_u32(&mut self.buffer, mesh.transparency_hint as u32)?;
            self.buffer.set_position(save);
        }

        // Texture names.
        self.write_string_at(
            header_pos,
            mesh_offsets::TEXTURE_0,
            &mesh.texture_0,
            mesh_offsets::TEXTURE_NAME_SIZE,
        )?;
        self.write_string_at(
            header_pos,
            mesh_offsets::TEXTURE_1,
            &mesh.texture_1,
            mesh_offsets::TEXTURE_NAME_SIZE,
        )?;

        // Shared index scalars.
        {
            let save = self.buffer.position();
            self.buffer
                .set_position(header_pos + mesh_offsets::SHARED_INDEX_OFFSET as u64);
            write_u32(&mut self.buffer, mesh.shared_index_offset as u32)?;
            write_u32(&mut self.buffer, mesh.shared_index_pool as u32)?;
            write_u32(&mut self.buffer, mesh.shared_index_size as u32)?;
            write_u32(&mut self.buffer, mesh.indices_per_face)?;
            self.buffer.set_position(save);
        }

        // UV animation.
        {
            let save = self.buffer.position();
            self.buffer
                .set_position(header_pos + mesh_offsets::ANIMATE_UV as u64);
            write_u32(&mut self.buffer, mesh.animate_uv as u32)?;
            self.buffer.set_position(save);
        }
        self.write_f32_at(
            header_pos,
            mesh_offsets::UV_DIRECTION_X,
            mesh.uv_direction_x,
        )?;
        self.write_f32_at(
            header_pos,
            mesh_offsets::UV_DIRECTION_Y,
            mesh.uv_direction_y,
        )?;
        self.write_f32_at(header_pos, mesh_offsets::UV_JITTER, mesh.uv_jitter)?;
        self.write_f32_at(
            header_pos,
            mesh_offsets::UV_JITTER_SPEED,
            mesh.uv_jitter_speed,
        )?;

        // Vertex count and channel count.
        {
            let save = self.buffer.position();
            self.buffer
                .set_position(header_pos + mesh_offsets::VERTEX_COUNT as u64);
            write_u16(&mut self.buffer, mesh.vertex_count)?;
            self.buffer
                .set_position(header_pos + mesh_offsets::TEXTURE_CHANNEL_COUNT as u64);
            write_u16(&mut self.buffer, mesh.texture_channel_count)?;
            self.buffer.set_position(save);
        }

        // Boolean flags.
        {
            let save = self.buffer.position();
            self.buffer
                .set_position(header_pos + mesh_offsets::LIGHT_MAPPED as u64);
            self.buffer.write_all(&[mesh.light_mapped as u8])?;
            self.buffer
                .set_position(header_pos + mesh_offsets::ROTATE_TEXTURE as u64);
            self.buffer.write_all(&[mesh.rotate_texture as u8])?;
            self.buffer
                .set_position(header_pos + mesh_offsets::IS_BACKGROUND_GEOMETRY as u64);
            self.buffer
                .write_all(&[mesh.is_background_geometry as u8])?;
            self.buffer
                .set_position(header_pos + mesh_offsets::SHADOW as u64);
            self.buffer.write_all(&[mesh.shadow as u8])?;
            self.buffer
                .set_position(header_pos + mesh_offsets::BEAMING as u64);
            self.buffer.write_all(&[mesh.beaming as u8])?;
            self.buffer
                .set_position(header_pos + mesh_offsets::RENDER as u64);
            self.buffer.write_all(&[mesh.render as u8])?;
            self.buffer.set_position(save);
        }

        // Total surface area.
        self.write_f32_at(
            header_pos,
            mesh_offsets::TOTAL_SURFACE_AREA,
            mesh.total_surface_area,
        )?;

        // MDX layout sentinel defaults for offset slots that are always -1
        // in vanilla. The active slots (+0xFC stride, +0x100 flags,
        // +0x104..+0x120 attribute offsets) are filled by write_mesh_mdx_data.
        // The 3 reserved slots at +0x124..+0x12C are never used by K1 but
        // the constructor initializes them to -1.
        {
            let save = self.buffer.position();
            // 8 active attribute offset slots (+0x104..+0x120) default to -1.
            // write_mesh_mdx_data overwrites the ones it uses.
            self.buffer
                .set_position(header_pos + mesh_offsets::MDX_POSITION_OFFSET as u64);
            for _ in 0..8 {
                write_u32(&mut self.buffer, 0xFFFF_FFFF)?;
            }
            // 3 reserved slots at +0x124..+0x12C: always -1.
            for _ in 0..3 {
                write_u32(&mut self.buffer, 0xFFFF_FFFF)?;
            }
            self.buffer.set_position(save);
        }

        Ok(header_pos)
    }

    /// Writes a raw CExoArrayList payload and backpatches the ptr/count/alloc
    /// triplet in the header at `header_pos + ptr_field`.
    ///
    /// For source-backed arrays (source_ptr > 0), the on-disk count/alloc are
    /// preserved exactly. For synthetic arrays (source_ptr == 0), count/alloc
    /// are inferred from payload length and `elem_size_hint`.
    ///
    /// Returns the written (ptr, count, alloc) triplet.
    fn write_raw_cexolist(
        &mut self,
        header_pos: u64,
        ptr_field: usize,
        array: &super::types::MdlRawArray,
        elem_size_hint: Option<usize>,
    ) -> Result<(u32, u32, u32), MdlError> {
        let source_ptr = array.source_ptr;
        let mut ptr = 0u32;
        let mut count = array.count;
        let mut alloc = array.allocated;

        if !array.data.is_empty() {
            ptr = self.buffer.position() as u32 - 12;
            self.buffer.write_all(&array.data)?;

            // For synthetic arrays (no source pointer), infer missing
            // count/alloc from payload length. For source-backed arrays,
            // preserve on-disk count/alloc exactly (including count==0).
            if source_ptr == 0 {
                if count == 0 {
                    if let Some(elem_size) = elem_size_hint {
                        if elem_size > 0 && array.data.len().is_multiple_of(elem_size) {
                            count = u32::try_from(array.data.len() / elem_size)
                                .map_err(|_| MdlError::ValueOverflow("mesh_array_count"))?;
                        } else {
                            count = 1;
                        }
                    } else {
                        count = 1;
                    }
                }
                if alloc == 0 {
                    alloc = count;
                }
            }
        } else if source_ptr > 0 {
            // Preserve non-null source pointers even when typed payload
            // is empty (common for zero-count internal arrays).
            ptr = self.buffer.position() as u32 - 12;

            // If source declared a positive count and we know element
            // size, emit zero placeholder bytes to keep pointer-span
            // stability for re-read comparisons.
            if count > 0 {
                if let Some(elem_size) = elem_size_hint {
                    let zero_len = usize::try_from(count)
                        .ok()
                        .and_then(|c| c.checked_mul(elem_size))
                        .unwrap_or(0);
                    if zero_len > 0 {
                        self.buffer.write_all(&vec![0u8; zero_len])?;
                    }
                }
            }
        } else {
            // Synthetic empty arrays remain null.
            count = 0;
            alloc = 0;
        }

        let save = self.buffer.position();
        self.buffer.set_position(header_pos + ptr_field as u64);
        write_u32(&mut self.buffer, ptr)?;
        write_u32(&mut self.buffer, count)?;
        write_u32(&mut self.buffer, alloc)?;
        self.buffer.set_position(save);

        Ok((ptr, count, alloc))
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
    ) -> Result<Option<u32>, MdlError> {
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

        // Preserve TriMesh internal pointer-backed arrays.
        let mut vertex_indices_count_array = mesh.vertex_indices_count_array.clone();
        let vertex_count = mesh.vertex_count as usize;
        let expected_pos_payload = vertex_count
            .checked_mul(12)
            .and_then(|n| n.checked_add(4))
            .unwrap_or(0);
        let can_embed_positions = vertex_indices_count_array.count == 1
            && !mesh.positions.is_empty()
            && mesh.positions.len() >= vertex_count
            && vertex_indices_count_array.data.len() >= expected_pos_payload;

        if can_embed_positions {
            for (i, pos) in mesh.positions.iter().take(vertex_count).enumerate() {
                let base = 4 + (i * 12);
                vertex_indices_count_array.data[base..base + 4]
                    .copy_from_slice(&pos[0].to_le_bytes());
                vertex_indices_count_array.data[base + 4..base + 8]
                    .copy_from_slice(&pos[1].to_le_bytes());
                vertex_indices_count_array.data[base + 8..base + 12]
                    .copy_from_slice(&pos[2].to_le_bytes());
            }
        }

        // Preserve source ordering of TriMesh internal arrays when available.
        // When raw source pointers are absent (synthetic models), fall back to
        // the canonical mdledit order: index-count(+0xB0) → index-location(+0xBC)
        // → inverted-counter(+0xC8) → vertex-index(+0x98) → left-over-faces(+0xA4).
        //
        // Note: canonical vanilla interleaves content positions between index-count
        // and index-location. That interleaving is handled by the source-pointer sort
        // for vanilla-backed files; for synthetic models, positions are written after
        // all internal arrays (minor ordering difference, does not affect correctness).
        let mut raw_arrays: Vec<(usize, super::types::MdlRawArray, Option<usize>)> = vec![
            (
                mesh_offsets::VERTEX_INDICES_COUNT_ARRAY_PTR,
                vertex_indices_count_array,
                None,
            ),
            (
                mesh_offsets::MDX_OFFSETS_ARRAY_PTR,
                mesh.mdx_offsets_array.clone(),
                Some(4),
            ),
            (
                mesh_offsets::INDEX_BUFFER_POOLS_ARRAY_PTR,
                mesh.index_buffer_pools_array.clone(),
                Some(4),
            ),
            (
                mesh_offsets::VERTEX_INDICES_ARRAY_PTR,
                mesh.vertex_indices_array.clone(),
                Some(2),
            ),
            (
                mesh_offsets::LEFT_OVER_FACES_ARRAY_PTR,
                mesh.left_over_faces_array.clone(),
                Some(2),
            ),
        ];

        if raw_arrays.iter().any(|(_, arr, _)| arr.source_ptr > 0) {
            raw_arrays.sort_by_key(|(_, arr, _)| {
                if arr.source_ptr > 0 {
                    arr.source_ptr
                } else {
                    u32::MAX
                }
            });
        }

        let mut vertex_indices_count_ptr = 0u32;
        for (ptr_field, array, elem_size_hint) in raw_arrays {
            let (ptr, _, _) =
                self.write_raw_cexolist(mesh_header_pos, ptr_field, &array, elem_size_hint)?;
            if ptr_field == mesh_offsets::VERTEX_INDICES_COUNT_ARRAY_PTR {
                vertex_indices_count_ptr = ptr;
            }
        }

        // Preserve scalar fields in the same block.
        let save_scalars = self.buffer.position();
        self.buffer
            .set_position(mesh_header_pos + mesh_offsets::SHARED_INDEX_OFFSET as u64);
        write_u32(&mut self.buffer, mesh.shared_index_offset as u32)?;
        write_u32(&mut self.buffer, mesh.shared_index_pool as u32)?;
        write_u32(&mut self.buffer, mesh.shared_index_size as u32)?;
        write_u32(&mut self.buffer, mesh.indices_per_face)?;
        self.buffer.set_position(save_scalars);

        if !mesh.internal_tail_raw.is_empty() {
            self.buffer.write_all(&mesh.internal_tail_raw)?;
        }

        let embedded_pos_ptr = if can_embed_positions && vertex_indices_count_ptr > 0 {
            Some(vertex_indices_count_ptr.saturating_add(4))
        } else {
            None
        };

        Ok(embedded_pos_ptr)
    }

    /// Writes position-only vertex data into the MDL content blob and backpatches
    /// the mesh header's `mdx_data_offset` field (+0x148) to point to it.
    ///
    /// The binary format stores position data (12 bytes/vertex = 3×f32) within
    /// the MDL content blob, referenced by `mdx_data_offset` which is an MDL
    /// content-relative offset (NOT an MDX file offset). The engine relocates
    /// this pointer against the MDL content base during Reset.
    ///
    /// See `docs/notes/evidence_log.md` §MDX Data Offset Semantics.
    fn write_mesh_content_positions(
        &mut self,
        mesh: &super::MdlMesh,
        mesh_header_pos: u64,
        embedded_pos_ptr: Option<u32>,
    ) -> Result<(), MdlError> {
        if let Some(pos_ptr) = embedded_pos_ptr {
            let save = self.buffer.position();
            self.buffer
                .set_position(mesh_header_pos + mesh_offsets::MDX_OFFSET as u64);
            write_u32(&mut self.buffer, pos_ptr)?;
            self.buffer.set_position(save);
            return Ok(());
        }

        if mesh.positions.is_empty() {
            return Ok(());
        }

        // Write position data into MDL content buffer.
        let pos_start = self.buffer.position() as u32 - 12; // content-relative

        for pos in &mesh.positions {
            write_f32(&mut self.buffer, pos[0])?;
            write_f32(&mut self.buffer, pos[1])?;
            write_f32(&mut self.buffer, pos[2])?;
        }

        // Backpatch mdx_data_offset at mesh header +0x148.
        let save = self.buffer.position();
        self.buffer
            .set_position(mesh_header_pos + mesh_offsets::MDX_OFFSET as u64);
        write_u32(&mut self.buffer, pos_start)?;
        self.buffer.set_position(save);

        Ok(())
    }

    /// Writes vertex attribute data into the MDX buffer and backpatches the mesh
    /// header's MDX-related fields (stride, flags, attribute offsets).
    ///
    /// Returns the computed stride (bytes per vertex). Returns 0 if no vertex
    /// data was written.
    ///
    /// The canonical layout order follows the engine's `InternalPostProcess`:
    /// position → normal → vertex_colors → UV1 → UV2 → UV3 → UV4 → tangent_space.
    fn write_mesh_mdx_data(
        &mut self,
        mesh: &super::MdlMesh,
        mesh_header_pos: u64,
    ) -> Result<u32, MdlError> {
        #[derive(Clone, Copy)]
        struct MdxLayout {
            stride: u32,
            flags: u32,
            pos_off: i32,
            norm_off: i32,
            color_off: i32,
            uv1_off: i32,
            uv2_off: i32,
            uv3_off: i32,
            uv4_off: i32,
            tangent_off: i32,
        }

        let vertex_count = mesh.vertex_count as usize;
        if vertex_count == 0 {
            return Ok(0);
        }

        // Determine the effective vertex count for MDX output.
        //
        // The mesh header declares `vertex_count` which may be larger than
        // the number of vertices we actually have data for. This happens in
        // vanilla K1 item models (e.g., i_adrnaline_001) where the MDX offset
        // points deep into a shared MDX buffer and the reader truncates when
        // data runs out. The writer must only emit the vertices we have.
        //
        // All populated attribute arrays must have the same length — if they
        // disagree, that's an actual data error.
        let mut effective_vertex_count = vertex_count;
        macro_rules! clamp_attr {
            ($arr:expr, $name:expr) => {
                if !$arr.is_empty() {
                    if effective_vertex_count == vertex_count {
                        // First populated attribute sets the bound
                        effective_vertex_count = $arr.len();
                    } else if $arr.len() != effective_vertex_count {
                        return Err(MdlError::InvalidData(format!(
                            "mesh {}: {} has {} elements but {} has {}",
                            $name,
                            stringify!($arr),
                            $arr.len(),
                            "other attribute",
                            effective_vertex_count
                        )));
                    }
                }
            };
        }
        clamp_attr!(mesh.positions, "positions");
        clamp_attr!(mesh.normals, "normals");
        clamp_attr!(mesh.vertex_colors, "vertex_colors");
        clamp_attr!(mesh.uv1, "uv1");
        clamp_attr!(mesh.uv2, "uv2");
        clamp_attr!(mesh.uv3, "uv3");
        clamp_attr!(mesh.uv4, "uv4");
        clamp_attr!(mesh.tangent_space, "tangent_space");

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

        let canonical_stride = current_byte;

        // Compute flags (vertex colors have no flag bit — presence is
        // determined by offset != -1, per InternalPostProcess evidence).
        let mut canonical_flags = 0u32;
        if has_pos {
            canonical_flags |= 0x01;
        }
        if has_norm {
            canonical_flags |= 0x20;
        }
        if has_uv1 {
            canonical_flags |= 0x02;
        }
        if has_uv2 {
            canonical_flags |= 0x04;
        }
        if has_uv3 {
            canonical_flags |= 0x08;
        }
        if has_uv4 {
            canonical_flags |= 0x10;
        }
        if has_tangent {
            canonical_flags |= 0x80;
        }

        let canonical_layout = MdxLayout {
            stride: canonical_stride,
            flags: canonical_flags,
            pos_off,
            norm_off,
            color_off,
            uv1_off,
            uv2_off,
            uv3_off,
            uv4_off,
            tangent_off,
        };

        // Raw-row layout: if we have per-vertex raw MDX rows from a source file,
        // use the source stride and canonical attribute offsets to overlay typed
        // data while preserving any opaque trailing bytes in the rows.
        let raw_layout = if mesh.mdx_source_stride > 0 {
            let stride = mesh.mdx_source_stride;
            let stride_usize = stride as usize;
            let rows_match = effective_vertex_count > 0
                && mesh.mdx_rows_raw.len() == effective_vertex_count
                && mesh
                    .mdx_rows_raw
                    .iter()
                    .all(|row| row.len() == stride_usize);

            // Use canonical offsets for the raw layout — all vanilla models use
            // canonical attribute ordering (evidence_log §MDX Vertex Layout).
            let layout = MdxLayout {
                stride,
                flags: canonical_layout.flags,
                pos_off: canonical_layout.pos_off,
                norm_off: canonical_layout.norm_off,
                color_off: canonical_layout.color_off,
                uv1_off: canonical_layout.uv1_off,
                uv2_off: canonical_layout.uv2_off,
                uv3_off: canonical_layout.uv3_off,
                uv4_off: canonical_layout.uv4_off,
                tangent_off: canonical_layout.tangent_off,
            };

            let fits = |present: bool, off: i32, size: usize| -> bool {
                if !present {
                    return true;
                }
                off >= 0 && ((off as usize).saturating_add(size) <= stride_usize)
            };

            if stride > 0
                && rows_match
                && fits(has_pos, layout.pos_off, 12)
                && fits(has_norm, layout.norm_off, 12)
                && fits(has_color, layout.color_off, 4)
                && fits(has_uv1, layout.uv1_off, 8)
                && fits(has_uv2, layout.uv2_off, 8)
                && fits(has_uv3, layout.uv3_off, 8)
                && fits(has_uv4, layout.uv4_off, 8)
                && fits(has_tangent, layout.tangent_off, 36)
            {
                Some(layout)
            } else {
                None
            }
        } else {
            None
        };

        let layout = raw_layout.unwrap_or(canonical_layout);

        if layout.stride == 0 {
            return Ok(0); // No attributes to write
        }

        if raw_layout.is_some() {
            let write_at = |row: &mut [u8], off: i32, bytes: &[u8]| -> Result<(), MdlError> {
                if off < 0 {
                    return Ok(());
                }
                let start = off as usize;
                let end = start + bytes.len();
                if end > row.len() {
                    return Err(MdlError::InvalidData(
                        "raw MDX row layout exceeds stride".to_string(),
                    ));
                }
                row[start..end].copy_from_slice(bytes);
                Ok(())
            };

            for i in 0..effective_vertex_count {
                let mut row = mesh.mdx_rows_raw[i].clone();

                if has_pos {
                    let p = &mesh.positions[i];
                    write_at(&mut row, layout.pos_off, &p[0].to_le_bytes())?;
                    write_at(&mut row, layout.pos_off + 4, &p[1].to_le_bytes())?;
                    write_at(&mut row, layout.pos_off + 8, &p[2].to_le_bytes())?;
                }
                if has_norm {
                    let n = &mesh.normals[i];
                    write_at(&mut row, layout.norm_off, &n[0].to_le_bytes())?;
                    write_at(&mut row, layout.norm_off + 4, &n[1].to_le_bytes())?;
                    write_at(&mut row, layout.norm_off + 8, &n[2].to_le_bytes())?;
                }
                if has_color {
                    let c = &mesh.vertex_colors[i];
                    write_at(&mut row, layout.color_off, c)?;
                }
                if has_uv1 {
                    let u = &mesh.uv1[i];
                    write_at(&mut row, layout.uv1_off, &u[0].to_le_bytes())?;
                    write_at(&mut row, layout.uv1_off + 4, &u[1].to_le_bytes())?;
                }
                if has_uv2 {
                    let u = &mesh.uv2[i];
                    write_at(&mut row, layout.uv2_off, &u[0].to_le_bytes())?;
                    write_at(&mut row, layout.uv2_off + 4, &u[1].to_le_bytes())?;
                }
                if has_uv3 {
                    let u = &mesh.uv3[i];
                    write_at(&mut row, layout.uv3_off, &u[0].to_le_bytes())?;
                    write_at(&mut row, layout.uv3_off + 4, &u[1].to_le_bytes())?;
                }
                if has_uv4 {
                    let u = &mesh.uv4[i];
                    write_at(&mut row, layout.uv4_off, &u[0].to_le_bytes())?;
                    write_at(&mut row, layout.uv4_off + 4, &u[1].to_le_bytes())?;
                }
                if has_tangent {
                    let t = &mesh.tangent_space[i];
                    let mut off = layout.tangent_off;
                    for basis in t {
                        write_at(&mut row, off, &basis[0].to_le_bytes())?;
                        write_at(&mut row, off + 4, &basis[1].to_le_bytes())?;
                        write_at(&mut row, off + 8, &basis[2].to_le_bytes())?;
                        off += 12;
                    }
                }

                self.mdx_buffer.write_all(&row)?;
            }
        } else {
            // Canonical interleaved write when no raw row templates are available.
            for i in 0..effective_vertex_count {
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
        }

        // Backpatch mesh header with MDX layout fields.
        let save = self.buffer.position();

        // Stride at +0xFC
        self.buffer
            .set_position(mesh_header_pos + mesh_offsets::VERTEX_STRUCT_SIZE as u64);
        write_u32(&mut self.buffer, layout.stride)?;

        // Flags at +0x100
        self.buffer
            .set_position(mesh_header_pos + mesh_offsets::MDX_VERTEX_FLAGS as u64);
        write_u32(&mut self.buffer, layout.flags)?;

        // Per-attribute byte offsets at +0x104..+0x120 (contiguous)
        self.buffer
            .set_position(mesh_header_pos + mesh_offsets::MDX_POSITION_OFFSET as u64);
        write_u32(&mut self.buffer, layout.pos_off as u32)?;
        write_u32(&mut self.buffer, layout.norm_off as u32)?;
        write_u32(&mut self.buffer, layout.color_off as u32)?;
        write_u32(&mut self.buffer, layout.uv1_off as u32)?;
        write_u32(&mut self.buffer, layout.uv2_off as u32)?;
        write_u32(&mut self.buffer, layout.uv3_off as u32)?;
        write_u32(&mut self.buffer, layout.uv4_off as u32)?;
        write_u32(&mut self.buffer, layout.tangent_off as u32)?;

        // NOTE: mdx_data_offset (+0x148) is NOT set here — it's an MDL
        // content-relative offset, not an MDX file offset. It's backpatched by
        // write_mesh_content_positions() which writes positions into MDL content.

        self.buffer.set_position(save);
        Ok(layout.stride)
    }

    /// Writes a per-mesh terminator row into the MDX buffer.
    ///
    /// BioWare's build tools emit one stride-sized row of sentinel floats after
    /// each mesh's vertex data, followed by zero-padding to the next 16-byte
    /// boundary. Non-skin meshes use 10,000,000.0 as the sentinel; skin meshes
    /// use 1,000,000.0.
    ///
    /// See `docs/notes/evidence_log.md` §MDX Per-Mesh Terminator Rows.
    fn write_mdx_terminator(&mut self, stride: u32, is_skin: bool) -> Result<(), MdlError> {
        if stride == 0 {
            return Ok(());
        }

        let stride = stride as usize;
        let sentinel: f32 = if is_skin { 1_000_000.0 } else { 10_000_000.0 };

        // Write 3× sentinel float (position-like xyz), then zero-fill remaining bytes.
        write_f32(&mut self.mdx_buffer, sentinel)?;
        write_f32(&mut self.mdx_buffer, sentinel)?;
        write_f32(&mut self.mdx_buffer, sentinel)?;

        // Fill the rest of the stride with zeros.
        let remaining = stride.saturating_sub(12);
        if remaining > 0 {
            let zeros = vec![0u8; remaining];
            self.mdx_buffer.write_all(&zeros)?;
        }

        // Save position before alignment — the final mesh's padding will be
        // trimmed by truncating to this position after all nodes are written.
        self.mdx_pre_align_pos = self.mdx_buffer.position();

        // Pad to 16-byte alignment (will be trimmed for the last mesh).
        let pos = self.mdx_buffer.position() as usize;
        let aligned = (pos + 15) & !15;
        let pad = aligned - pos;
        if pad > 0 {
            let zeros = vec![0u8; pad];
            self.mdx_buffer.write_all(&zeros)?;
        }

        Ok(())
    }

    /// Writes the 100-byte Skin extra header from typed fields.
    ///
    /// Emits 100 zero bytes then backpatches the inline scalar fields:
    /// MDX bone weight/index offsets (+0x0C/+0x10) and bone_node_numbers (+0x40).
    /// CExoArrayList pointers are backpatched later by [`write_skin_arrays`].
    fn write_skin_header(&mut self, skin: &super::MdlSkin) -> Result<u64, MdlError> {
        let header_pos = self.buffer.position();
        self.buffer.write_all(&[0u8; SKIN_EXTRA_SIZE])?;

        let save = self.buffer.position();

        // MDX bone weight/index offsets at +0x0C/+0x10.
        self.write_u32_at(
            header_pos,
            skin_offsets::MDX_BONE_WEIGHTS_OFFSET,
            skin.mdx_bone_weights_offset as u32,
        )?;
        self.write_u32_at(
            header_pos,
            skin_offsets::MDX_BONE_INDICES_OFFSET,
            skin.mdx_bone_indices_offset as u32,
        )?;

        // bone_node_numbers: 16 × u16 at +0x40.
        self.buffer
            .set_position(header_pos + skin_offsets::BONE_NODE_NUMBERS as u64);
        for &n in &skin.bone_node_numbers {
            write_u16(&mut self.buffer, n)?;
        }

        self.buffer.set_position(save);
        Ok(header_pos)
    }

    /// Writes the skin data arrays and backpatches the skin header pointers.
    fn write_skin_arrays(
        &mut self,
        skin: &super::MdlSkin,
        skin_header_pos: u64,
    ) -> Result<(), MdlError> {
        // Write weights CExoArrayList payload (+0x00 ptr/count/alloc).
        let mut weights_ptr = 0u32;
        let mut weights_count = skin.weights_array.count;
        let mut weights_alloc = skin.weights_array.allocated;
        let source_weights_ptr = skin.weights_array.source_ptr;
        if !skin.weights_array.data.is_empty() {
            weights_ptr = self.buffer.position() as u32 - 12;
            self.buffer.write_all(&skin.weights_array.data)?;
            if source_weights_ptr == 0 {
                if weights_count == 0 {
                    weights_count = 1;
                }
                if weights_alloc == 0 {
                    weights_alloc = weights_count;
                }
            }
        } else if source_weights_ptr > 0 {
            // Preserve non-null pointer semantics even for empty payload.
            weights_ptr = self.buffer.position() as u32 - 12;
        } else {
            weights_count = 0;
            weights_alloc = 0;
        }

        // Write bonemap data (+0x14 pointer, +0x18 count).
        let mut bonemap_count = skin.bonemap_count;
        let mut bonemap_ptr = 0u32;
        if !skin.bonemap_data.is_empty() {
            bonemap_ptr = self.buffer.position() as u32 - 12;
            self.buffer.write_all(&skin.bonemap_data)?;

            if bonemap_count == 0 {
                bonemap_count = u32::try_from(skin.bonemap_data.len() / 4)
                    .map_err(|_| MdlError::ValueOverflow("skin_bonemap_count"))?;
            }
        } else {
            bonemap_count = 0;
        }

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

        // weights at skin extra +0x00
        self.buffer
            .set_position(skin_header_pos + skin_offsets::WEIGHTS_PTR as u64);
        write_u32(&mut self.buffer, weights_ptr)?;
        write_u32(&mut self.buffer, weights_count)?;
        write_u32(&mut self.buffer, weights_alloc)?;

        // bonemap pointer/count at +0x14/+0x18
        self.buffer
            .set_position(skin_header_pos + skin_offsets::BONEMAP_PTR as u64);
        write_u32(&mut self.buffer, bonemap_ptr)?;
        write_u32(&mut self.buffer, bonemap_count)?;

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

    /// Writes the 56-byte AnimMesh extra header from typed fields.
    ///
    /// Returns the header position for deferred backpatching of the two
    /// CExoArrayList pointers by [`write_anim_mesh_arrays`].
    fn write_anim_mesh_header(&mut self, anim: &super::MdlAnimMesh) -> Result<u64, MdlError> {
        let header_pos = self.buffer.position();

        // Write 56 zero bytes as base, then backpatch typed fields.
        self.buffer.write_all(&[0u8; ANIM_MESH_EXTRA_SIZE])?;
        let save = self.buffer.position();

        // sample_period at +0x00
        self.write_f32_at(
            header_pos,
            anim_mesh_offsets::SAMPLE_PERIOD,
            anim.sample_period,
        )?;
        // CExoArrayList pointers at +0x04 and +0x10 are backpatched by write_anim_mesh_arrays.

        // Runtime-only fields at +0x1C..+0x37 (always zero in authored files,
        // preserved for roundtrip fidelity).
        self.write_u32_at(header_pos, anim_mesh_offsets::DATA_PTR_1, anim.data_ptr_1)?;
        self.write_u32_at(
            header_pos,
            anim_mesh_offsets::DATA_COUNT_1,
            anim.data_count_1,
        )?;
        self.write_u32_at(header_pos, anim_mesh_offsets::PADDING_24, anim.padding_24)?;
        self.write_u32_at(
            header_pos,
            anim_mesh_offsets::ANIM_VERTICES_PTR,
            anim.anim_vertices_ptr,
        )?;
        self.write_u32_at(
            header_pos,
            anim_mesh_offsets::ANIM_TEX_VERTICES_PTR,
            anim.anim_tex_vertices_ptr,
        )?;
        self.write_u32_at(
            header_pos,
            anim_mesh_offsets::ANIM_VERTICES_COUNT,
            anim.anim_vertices_count,
        )?;
        self.write_u32_at(
            header_pos,
            anim_mesh_offsets::ANIM_TEX_VERTICES_COUNT,
            anim.anim_tex_vertices_count,
        )?;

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

    /// Writes a Light node header (92 bytes) with placeholder CExoArray pointers.
    ///
    /// Returns the header start position for backpatching by `write_light_arrays`.
    /// The 5 CExoArrayList headers at +0x04..+0x3F are written as zeros here;
    /// the actual data pointers are backpatched after array payloads are emitted.
    fn write_light_header(&mut self, light: &super::MdlLight) -> Result<u64, MdlError> {
        let header_pos = self.buffer.position();

        // Write 92 bytes of zeros as base, then backpatch typed fields.
        self.buffer.write_all(&[0u8; LIGHT_EXTRA_SIZE])?;

        // flareradius: f32 at +0x00
        self.write_f32_at(header_pos, light_offsets::FLARE_RADIUS, light.flareradius)?;

        // texture_safe_ptrs: 12 bytes at +0x04 (runtime-only, preserved verbatim)
        let save = self.buffer.position();
        self.buffer
            .set_position(header_pos + light_offsets::TEXTURE_SAFE_PTRS_PTR as u64);
        self.buffer.write_all(&light.texture_safe_ptrs_raw)?;
        self.buffer.set_position(save);

        // CExoArrayList headers at +0x10..+0x3F left as zeros (backpatched in write_light_arrays)

        // Scalar fields at +0x40..+0x5C
        self.write_u32_at(header_pos, light_offsets::PRIORITY, light.priority as u32)?;
        self.write_u32_at(
            header_pos,
            light_offsets::NUM_DYNAMIC_TYPES,
            light.num_dynamic_types as u32,
        )?;
        self.write_u32_at(
            header_pos,
            light_offsets::AFFECTDYNAMIC,
            light.affectdynamic as u32,
        )?;
        self.write_u32_at(header_pos, light_offsets::SHADOW, light.shadow as u32)?;
        self.write_u32_at(
            header_pos,
            light_offsets::AMBIENTONLY,
            light.ambientonly as u32,
        )?;
        self.write_u32_at(
            header_pos,
            light_offsets::GENERATEFLARE,
            light.generateflare as u32,
        )?;
        self.write_u32_at(
            header_pos,
            light_offsets::FADING_LIGHT,
            light.fading_light as u32,
        )?;

        Ok(header_pos)
    }

    /// Writes Light flare data arrays and backpatches CExoArrayList pointers.
    ///
    /// Four CExoArrayList payloads are written:
    /// - flare_sizes: `Vec<f32>` (4 bytes each)
    /// - flare_positions: `Vec<f32>` (4 bytes each)
    /// - flare_color_shifts: `Vec<[f32; 3]>` (12 bytes each)
    /// - flare_texture_names: `Vec<String>` as pointer-to-pointer chain
    ///
    /// Each payload writes data, then backpatches the CExoArrayList header
    /// (ptr, count, alloc=count) in the light extra header.
    fn write_light_arrays(
        &mut self,
        light: &super::MdlLight,
        header_pos: u64,
    ) -> Result<(), MdlError> {
        // Helper: write a CExoArrayList header (ptr + count + alloc) into the light header.
        let write_cexo_header = |writer: &mut Self,
                                 ptr_offset: usize,
                                 data_ptr: u32,
                                 count: u32|
         -> Result<(), MdlError> {
            writer.write_u32_at(header_pos, ptr_offset, data_ptr)?;
            writer.write_u32_at(header_pos, ptr_offset + 4, count)?;
            // alloc = count (ptr_offset + 8)
            writer.write_u32_at(header_pos, ptr_offset + 8, count)?;
            Ok(())
        };

        // Flare sizes: CExoArrayList<float> at +0x10
        let count = light.flare_sizes.len() as u32;
        if count > 0 {
            let data_ptr = self.buffer.position() as u32 - 12; // content-relative
            for &size in &light.flare_sizes {
                write_f32(&mut self.buffer, size)?;
            }
            write_cexo_header(self, light_offsets::FLARE_SIZES_PTR, data_ptr, count)?;
        }

        // Flare positions: CExoArrayList<float> at +0x1C
        let count = light.flare_positions.len() as u32;
        if count > 0 {
            let data_ptr = self.buffer.position() as u32 - 12; // content-relative
            for &pos in &light.flare_positions {
                write_f32(&mut self.buffer, pos)?;
            }
            write_cexo_header(self, light_offsets::FLARE_POSITIONS_PTR, data_ptr, count)?;
        }

        // Flare color shifts: CExoArrayList<Vector> at +0x28
        let count = light.flare_color_shifts.len() as u32;
        if count > 0 {
            let data_ptr = self.buffer.position() as u32 - 12; // content-relative
            for shift in &light.flare_color_shifts {
                write_f32(&mut self.buffer, shift[0])?;
                write_f32(&mut self.buffer, shift[1])?;
                write_f32(&mut self.buffer, shift[2])?;
            }
            write_cexo_header(self, light_offsets::FLARE_COLOR_SHIFTS_PTR, data_ptr, count)?;
        }

        // Flare texture names: CExoArrayList<char*> at +0x34
        // Each entry is a u32 content-relative pointer to a null-terminated string.
        let count = light.flare_texture_names.len() as u32;
        if count > 0 {
            // Phase 1: Write the pointer array (u32 per name)
            let ptr_array_pos = self.buffer.position();
            let ptr_array_content_rel = ptr_array_pos as u32 - 12;
            // Write placeholder pointers
            for _ in 0..count {
                write_u32(&mut self.buffer, 0)?;
            }

            // Phase 2: Write each string and backpatch its pointer
            for (i, name) in light.flare_texture_names.iter().enumerate() {
                let str_ptr = self.buffer.position() as u32 - 12; // content-relative
                                                                  // Write null-terminated string
                self.buffer.write_all(name.as_bytes())?;
                self.buffer.write_all(&[0])?; // null terminator

                // Backpatch the pointer
                let save = self.buffer.position();
                self.buffer.set_position(ptr_array_pos + (i as u64 * 4));
                write_u32(&mut self.buffer, str_ptr)?;
                self.buffer.set_position(save);
            }

            write_cexo_header(
                self,
                light_offsets::FLARE_TEX_NAMES_PTR,
                ptr_array_content_rel,
                count,
            )?;
        }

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

        // Write 28 zero bytes as base, then fill typed fields.
        // CExoArrayList (ptr/count/alloc at +0x00) and data pointer (+0x18)
        // are backpatched by write_dangly_arrays and write_dangly_pre_mesh_payload.
        self.buffer.write_all(&[0u8; DANGLY_EXTRA_SIZE])?;

        let save = self.buffer.position();
        self.buffer
            .set_position(header_pos + dangly_offsets::DISPLACEMENT as u64);
        write_f32(&mut self.buffer, dangly.displacement)?;
        write_f32(&mut self.buffer, dangly.tightness)?;
        write_f32(&mut self.buffer, dangly.period)?;
        self.buffer.set_position(save);

        Ok(header_pos)
    }

    /// Writes the dangly per-vertex positions (+0x18 pointer) before TriMesh arrays.
    ///
    /// Emits `vertex_count` vec3 positions (12 bytes each), then backpatches the
    /// content-relative pointer at dangly extra +0x18.
    fn write_dangly_pre_mesh_payload(
        &mut self,
        dangly: &super::MdlDangly,
        dangly_header_pos: u64,
    ) -> Result<(), MdlError> {
        let ptr = if !dangly.dangly_vertices.is_empty() {
            let p = self.buffer.position() as u32 - 12;
            for v in &dangly.dangly_vertices {
                write_f32(&mut self.buffer, v[0])?;
                write_f32(&mut self.buffer, v[1])?;
                write_f32(&mut self.buffer, v[2])?;
            }
            p
        } else {
            0
        };

        let save = self.buffer.position();
        self.buffer
            .set_position(dangly_header_pos + dangly_offsets::DATA_PTR as u64);
        write_u32(&mut self.buffer, ptr)?;
        self.buffer.set_position(save);
        Ok(())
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

    /// Writes the 4-byte AABB extra header (placeholder for tree root pointer).
    ///
    /// The root pointer is backpatched by [`write_aabb_arrays`] after the tree
    /// payload has been emitted.
    fn write_aabb_header(&mut self) -> Result<u64, MdlError> {
        let header_pos = self.buffer.position();
        self.buffer.write_all(&[0u8; AABB_EXTRA_SIZE])?;
        Ok(header_pos)
    }

    /// Writes the AABB tree payload and backpatches the root pointer in the header.
    fn write_aabb_arrays(
        &mut self,
        aabb: &super::MdlAabb,
        aabb_header_pos: u64,
    ) -> Result<(), MdlError> {
        let ptr = if let Some(tree) = &aabb.aabb_tree {
            self.write_aabb_tree(tree)?
        } else {
            0
        };

        let save = self.buffer.position();
        self.buffer
            .set_position(aabb_header_pos + aabb_offsets::TREE_PTR as u64);
        write_u32(&mut self.buffer, ptr)?;
        self.buffer.set_position(save);
        Ok(())
    }

    /// Recursively writes an AABB tree node in DFS preorder (matching mdledit).
    ///
    /// Returns the content-relative offset of the written node. Child pointers
    /// are backpatched after each subtree is written.
    fn write_aabb_tree(&mut self, node: &super::AabbNode) -> Result<u32, MdlError> {
        let node_ptr = self.buffer.position() as u32 - 12; // content-relative

        // Bounding box (24 bytes)
        for &v in &node.box_min {
            write_f32(&mut self.buffer, v)?;
        }
        for &v in &node.box_max {
            write_f32(&mut self.buffer, v)?;
        }

        // Placeholder child pointers: right at +0x18, left at +0x1C
        let right_ph = self.buffer.position();
        write_u32(&mut self.buffer, 0)?;
        let left_ph = self.buffer.position();
        write_u32(&mut self.buffer, 0)?;

        // Face index and split direction flags
        write_u32(&mut self.buffer, node.face_index as u32)?;
        write_u32(&mut self.buffer, node.split_direction_flags)?;

        // Recurse left child, backpatch pointer
        if let Some(left) = &node.left {
            let left_ptr = self.write_aabb_tree(left)?;
            let save = self.buffer.position();
            self.buffer.set_position(left_ph);
            write_u32(&mut self.buffer, left_ptr)?;
            self.buffer.set_position(save);
        }

        // Recurse right child, backpatch pointer
        if let Some(right) = &node.right {
            let right_ptr = self.write_aabb_tree(right)?;
            let save = self.buffer.position();
            self.buffer.set_position(right_ph);
            write_u32(&mut self.buffer, right_ptr)?;
            self.buffer.set_position(save);
        }

        Ok(node_ptr)
    }

    /// Writes the 20-byte Saber extra header from typed fields.
    ///
    /// Data pointers are placeholders (backpatched by [`write_saber_arrays`]).
    /// GL pool IDs are preserved for roundtrip fidelity (runtime-only values).
    fn write_saber_header(&mut self, saber: &super::MdlSaber) -> Result<u64, MdlError> {
        let header_pos = self.buffer.position();

        // Write 20 zero bytes as base, then backpatch GL pool IDs.
        self.buffer.write_all(&[0u8; SABER_EXTRA_SIZE])?;
        let save = self.buffer.position();

        // Data pointers at +0x00, +0x04, +0x08 are backpatched by write_saber_arrays.
        self.write_u32_at(header_pos, saber_offsets::GL_POOL_VERT, saber.gl_pool_vert)?;
        self.write_u32_at(
            header_pos,
            saber_offsets::GL_POOL_INDEX,
            saber.gl_pool_index,
        )?;

        self.buffer.set_position(save);
        Ok(header_pos)
    }

    /// Writes the three saber vertex arrays and backpatches header pointers.
    fn write_saber_arrays(
        &mut self,
        saber: &super::MdlSaber,
        saber_header_pos: u64,
    ) -> Result<(), MdlError> {
        // Write saber_verts (vec3 × N)
        let verts_ptr = if !saber.saber_verts.is_empty() {
            let p = self.buffer.position() as u32 - 12;
            for v in &saber.saber_verts {
                write_f32(&mut self.buffer, v[0])?;
                write_f32(&mut self.buffer, v[1])?;
                write_f32(&mut self.buffer, v[2])?;
            }
            p
        } else {
            0
        };

        // Write saber_uvs (vec2 × N)
        let uvs_ptr = if !saber.saber_uvs.is_empty() {
            let p = self.buffer.position() as u32 - 12;
            for v in &saber.saber_uvs {
                write_f32(&mut self.buffer, v[0])?;
                write_f32(&mut self.buffer, v[1])?;
            }
            p
        } else {
            0
        };

        // Write saber_normals (vec3 × N)
        let normals_ptr = if !saber.saber_normals.is_empty() {
            let p = self.buffer.position() as u32 - 12;
            for v in &saber.saber_normals {
                write_f32(&mut self.buffer, v[0])?;
                write_f32(&mut self.buffer, v[1])?;
                write_f32(&mut self.buffer, v[2])?;
            }
            p
        } else {
            0
        };

        // Backpatch data pointers in the saber header.
        let save = self.buffer.position();
        self.write_u32_at(saber_header_pos, saber_offsets::VERTS_PTR, verts_ptr)?;
        self.write_u32_at(saber_header_pos, saber_offsets::UVS_PTR, uvs_ptr)?;
        self.write_u32_at(saber_header_pos, saber_offsets::NORMALS_PTR, normals_ptr)?;
        self.buffer.set_position(save);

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
