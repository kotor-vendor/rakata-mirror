//! MDL binary reader.
//!
//! The reader uses a two-pass architecture:
//!
//! **Pass 1 (node tree):** Recursive DFS traversal of the node hierarchy. Each
//! node's headers and type-specific extra data are parsed, and mesh nodes
//! collect an `MdxMeshInfo` descriptor with stride, vertex count, and
//! per-attribute byte offsets. Vertex attribute arrays are left empty at this
//! stage — only structural metadata is captured.
//!
//! **Pass 2 (MDX vertex population):** After the full tree is built, vertex
//! data is populated from the MDX buffer (or from MDL content-blob fallback
//! positions when no MDX is present). Meshes are visited in non-skin-first
//! order — all non-skin meshes in DFS order, then all skin meshes in DFS
//! order — matching the BioWare engine's canonical MDX layout. A cumulative
//! cursor advances through the MDX buffer, reading interleaved vertex
//! attributes and skipping terminator/alignment padding between meshes.
//!
//! This two-pass design decouples the node parse order (DFS) from the MDX
//! data order (non-skin-first), enabling correct vertex assignment for vanilla
//! game files where these orders differ.

use std::io::{Cursor, Read, Seek, SeekFrom};

use crate::binary::{check_slice_in_bounds, read_f32, read_u16, read_u32, read_u8};

use super::controllers::{MdlController, MdlControllerType, MdlKey};
use super::types::{
    AabbNode, MdlAabb, MdlAnimMesh, MdlCamera, MdlDangly, MdlLight, MdlMesh, MdlNodeData,
    MdlReference, MdlSaber, MdlSkin,
};
use super::{
    aabb_offsets, anim_header_offsets, anim_mesh_offsets, dangly_offsets, header_offsets,
    light_offsets, mesh_offsets, node_flags, node_offsets, saber_offsets, skin_offsets, Mdl,
    MdlAnimEvent, MdlAnimNode, MdlAnimation, MdlError, MdlNode, AABB_EXTRA_SIZE,
    ANIMATION_EVENT_SIZE, ANIMATION_HEADER_SIZE, ANIM_MESH_EXTRA_SIZE, DANGLY_EXTRA_SIZE,
    EMITTER_EXTRA_SIZE, LIGHT_EXTRA_SIZE, MAX_FACE_SIZE, MDL_WRAPPER_SIZE, MESH_EXTRA_SIZE,
    NODE_HEADER_SIZE, NUM_SABER_VERTS, REFERENCE_EXTRA_SIZE, SABER_EXTRA_SIZE, SKIN_EXTRA_SIZE,
};

/// Reads an MDL file from the given reader.
///
/// This buffers the entire stream to memory.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader, mdx_bytes))
)]
pub fn read_mdl<R: Read>(reader: &mut R, mdx_bytes: Option<&[u8]>) -> Result<Mdl, MdlError> {
    let mut buffer = Vec::new();
    reader.read_to_end(&mut buffer)?;
    crate::trace_debug!(bytes_len = buffer.len(), "read mdl bytes from reader");
    read_mdl_from_bytes(&buffer, mdx_bytes)
}

/// Reads an MDL file from the given byte slice.
///
/// Accepts an optional `mdx_bytes` slice for external geometry data.
/// This currently supports reading the node hierarchy, names, transforms,
/// and basic mesh headers (vertex counts).
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes, mdx_bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_mdl_from_bytes(bytes: &[u8], mdx_bytes: Option<&[u8]>) -> Result<Mdl, MdlError> {
    read_mdl_from_cursor(&mut Cursor::new(bytes), mdx_bytes)
}

// ---------------------------------------------------------------------------
// Two-pass MDX reading infrastructure
// ---------------------------------------------------------------------------

/// Metadata collected during Pass 1 (DFS tree parse) for deferred MDX reading.
///
/// During Pass 1, the tree is built with empty vertex arrays on every mesh.
/// Each mesh's MDX-relevant metadata is stored here so that Pass 2 can read
/// vertex data in the correct ordering (non-skin-first, matching the writer).
struct MdxMeshInfo {
    /// Per-vertex byte stride in the MDX data.
    stride: u32,
    /// Number of vertices declared in the mesh header.
    vertex_count: usize,
    /// Per-mesh offset into the MDX file (mesh header +0x144).
    /// Used by the engine and community tools to seek to the correct
    /// position in the MDX buffer for each mesh's interleaved vertex data.
    /// Not yet consumed by our cumulative-cursor MDX reader, but preserved
    /// for validation and future per-mesh seeking support.
    #[allow(dead_code)]
    mdx_data_offset: usize,
    /// Content-relative pointer to position-only vertex data (mesh header
    /// +0x148). Points to vertex_count * 12 bytes (3x f32) in the MDL
    /// content blob. Used as fallback when no MDX file is available.
    vert_array_offset: usize,
    /// Per-attribute byte offsets within the interleaved stride (-1 = absent).
    pos_off: i32,
    norm_off: i32,
    color_off: i32,
    uv1_off: i32,
    uv2_off: i32,
    uv3_off: i32,
    uv4_off: i32,
    tangent_off: i32,
    /// Whether this mesh belongs to a Skin node (affects MDX ordering).
    is_skin: bool,
    /// DFS traversal index among all mesh nodes (for mapping back to tree).
    #[allow(dead_code)] // kept for debugging context, not consumed by production code
    dfs_index: usize,
}

/// Vertex data read from MDX for a single mesh, ready to be applied to the tree.
#[derive(Default)]
struct MdxVertexData {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    vertex_colors: Vec<[u8; 4]>,
    uv1: Vec<[f32; 2]>,
    uv2: Vec<[f32; 2]>,
    uv3: Vec<[f32; 2]>,
    uv4: Vec<[f32; 2]>,
    tangent_space: Vec<[[f32; 3]; 3]>,
    mdx_rows_raw: Vec<Vec<u8>>,
    /// If the MDX data was truncated, the clamped vertex count.
    clamped_vertex_count: Option<u16>,
}

// ---------------------------------------------------------------------------
// Shared reader helpers
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Top-level reader
// ---------------------------------------------------------------------------

fn read_mdl_from_cursor<R: Read + Seek>(
    reader: &mut R,
    mdx_bytes: Option<&[u8]>,
) -> Result<Mdl, MdlError> {
    // 1. Skip 12-byte preamble/wrapper.
    let len = reader.seek(SeekFrom::End(0))?;
    if len < MDL_WRAPPER_SIZE {
        return Err(crate::binary::BinaryLayoutError::UnexpectedEof("preamble").into());
    }
    reader.seek(SeekFrom::Start(MDL_WRAPPER_SIZE))?;

    // Read remaining content (treating byte 12 as offset 0)
    let mut content = Vec::new();
    reader.read_to_end(&mut content)?;
    let bytes = &content;

    // 2. Parse Header (196 bytes: 80-byte geometry header + 116-byte model header)
    if bytes.len() < 196 {
        return Err(crate::binary::BinaryLayoutError::UnexpectedEof("header").into());
    }

    // --- Geometry header fields ---
    let geometry_fn_ptr1 = read_u32(bytes, header_offsets::FN_PTR1)?;
    let geometry_fn_ptr2 = read_u32(bytes, header_offsets::FN_PTR2)?;
    let root_node_offset = crate::binary::checked_to_usize(
        read_u32(bytes, header_offsets::ROOT_NODE_PTR)?,
        "root_offset",
    )?;
    let node_count = read_u32(bytes, header_offsets::NODE_COUNT)?;
    let model_type = read_u8(bytes, header_offsets::MODEL_TYPE)?;

    // --- Model header fields ---
    let classification = read_u8(bytes, header_offsets::CLASSIFICATION)?;
    let subclassification = read_u8(bytes, header_offsets::SUBCLASSIFICATION)?;
    let affected_by_fog = read_u8(bytes, header_offsets::AFFECTED_BY_FOG)?;

    // Bounding box: 6 floats (min_xyz, max_xyz)
    let mut bounding_box = [0.0f32; 6];
    for (i, val) in bounding_box.iter_mut().enumerate() {
        *val = read_f32(bytes, header_offsets::BOUNDING_BOX_MIN + i * 4)?;
    }
    let radius = read_f32(bytes, header_offsets::RADIUS)?;
    let animation_scale = read_f32(bytes, header_offsets::ANIMATION_SCALE)?;

    // Supermodel name: null-terminated string at +0x88, up to 32 bytes.
    let supermodel_name = {
        let start = header_offsets::SUPERMODEL_NAME;
        let end = (start + header_offsets::SUPERMODEL_NAME_SIZE).min(bytes.len());
        let slice = &bytes[start..end];
        let nul_pos = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
        String::from_utf8_lossy(&slice[..nul_pos]).into_owned()
    };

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
                crate::trace_warn!(
                    index = i,
                    ptr_offset,
                    bytes_len = bytes.len(),
                    "name offset array truncated"
                );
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
                names.push(String::from_utf8_lossy(&name_bytes).into_owned());
            } else {
                crate::trace_warn!(
                    index = i,
                    name_offset,
                    bytes_len = bytes.len(),
                    "name string offset out of bounds, using synthetic name"
                );
                names.push(format!("Node_{}", i));
            }
        }
    }

    // 4. Pass 1: Recursive tree traversal (no MDX reading).
    // Builds the complete node tree with empty vertex arrays on meshes.
    // MDX metadata is collected into `mdx_infos` for Pass 2.
    let mut mdx_infos: Vec<MdxMeshInfo> = Vec::new();
    let mut dfs_mesh_counter: usize = 0;
    let mut root = read_node(
        bytes,
        root_node_offset,
        &names,
        None,
        None,
        &mut mdx_infos,
        &mut dfs_mesh_counter,
    )?;

    // 5. Pass 2: Populate vertex data from MDX or MDL content.
    //
    // MDX vertex data is laid out in non-skin-first order (BioWare vanilla
    // convention): all non-skin meshes first in DFS order, then all skin
    // meshes in DFS order. The writer uses this same ordering.
    //
    // TODO: MDX ordering auto-detection for modded files.
    //
    // Currently assumes non-skin-first ordering (matches BioWare vanilla).
    // Files produced by mdlops (DFS order) or PyKotor (node-ID order) with
    // mixed skin/non-skin mesh nodes will get vertex data misassigned.
    //
    // Future: detect ordering via sentinel float scanning — check for 10M/1M
    // sentinel values at expected positions for each candidate ordering, pick
    // the one that matches. See vanilla-inspector's `diagnose_mdx_strategies()`
    // for the 10-strategy approach.
    if let Some(mdx) = mdx_bytes {
        populate_mdx_data(&mut root, mdx, &mdx_infos)?;
        // Fallback: mesh nodes that the MDX pass skipped (stride=0, e.g.,
        // saber nodes) still need their embedded content positions read from
        // vert_array_offset (+0x148). Without this, the writer would emit
        // vert_array_offset=0 and the engine loses the position fallback.
        populate_content_positions_fallback(&mut root, bytes, &mdx_infos)?;
    } else {
        populate_content_positions(&mut root, bytes, &mdx_infos)?;
    }

    // 6. Parse Animations
    let anim_arr_ptr = read_u32(bytes, header_offsets::ANIMATION_ARR_PTR)?;
    let anim_arr_count = read_u32(bytes, header_offsets::ANIMATION_ARR_COUNT)?;
    let animations = read_animations(bytes, anim_arr_ptr, anim_arr_count, &names)?;

    Ok(Mdl {
        root_node: root,
        geometry_fn_ptr1,
        geometry_fn_ptr2,
        model_type,
        classification,
        subclassification,
        affected_by_fog,
        supermodel_name,
        node_count,
        bounding_box,
        radius,
        animation_scale,
        animations,
    })
}

// ---------------------------------------------------------------------------
// Shared controller reader
// ---------------------------------------------------------------------------

/// Reads controller key headers and their associated keyframe data.
///
/// Used by both geometry nodes and animation nodes — the binary format
/// is identical. Each controller key header is 16 bytes.
/// Result of reading controller arrays from a node header.
///
/// Contains both parsed controllers (when key_count > 0) and any orphan data
/// floats (when key_count == 0 but data_count > 0).
struct ControllerReadResult {
    controllers: Vec<MdlController>,
    orphan_data: Vec<f32>,
}

fn read_controllers(
    bytes: &[u8],
    key_ptr: usize,
    key_count: usize,
    data_ptr: usize,
    data_count: usize,
) -> Result<ControllerReadResult, MdlError> {
    // Read controller data floats first.
    let mut controller_data = Vec::with_capacity(data_count);
    if data_count > 0 && data_ptr > 0 {
        check_slice_in_bounds(bytes, data_ptr, data_count * 4, "controller_data")?;
        for i in 0..data_count {
            let val = read_f32(bytes, data_ptr + (i * 4))?;
            controller_data.push(val);
        }
    }

    let mut controllers = Vec::with_capacity(key_count);
    if key_count > 0 && key_ptr > 0 {
        for i in 0..key_count {
            let key_offset = key_ptr + (i * 16);
            if key_offset + 16 > bytes.len() {
                crate::trace_warn!(
                    index = i,
                    key_offset,
                    bytes_len = bytes.len(),
                    "controller key header truncated"
                );
                break;
            }

            let type_code = read_u32(bytes, key_offset)?;
            let controller_type = MdlControllerType::from(type_code);

            // Preserve unknown bytes for roundtrip fidelity (reserved field rule).
            let mut key_unknown_04 = [0u8; 2];
            key_unknown_04.copy_from_slice(&bytes[key_offset + 4..key_offset + 6]);

            let row_count = read_u16(bytes, key_offset + 6)? as usize;
            let time_index = read_u16(bytes, key_offset + 8)? as usize;
            let data_index = read_u16(bytes, key_offset + 10)? as usize;
            let raw_column_count = read_u8(bytes, key_offset + 12)?;

            let mut key_unknown_0d = [0u8; 3];
            key_unknown_0d.copy_from_slice(&bytes[key_offset + 13..key_offset + 16]);

            // Decode column_count to determine actual values per keyframe row.
            //
            // The raw byte encodes:
            //   - Lower 4 bits: base column count
            //   - Bit 4 (0x10): Bezier flag (3x control point triplets)
            //   - Special case: ORIENTATION with raw == 2 means integral
            //     compressed quaternion (1 u32 per row, stored as f32 bits)
            //
            // See kotorblender reader.py load_controllers() for reference.
            let actual_columns =
                if controller_type == MdlControllerType::ORIENTATION && raw_column_count == 2 {
                    // Integral compressed quaternion: 1 packed u32 per row.
                    // We read it as f32 (bit pattern preserved for roundtrip).
                    1
                } else {
                    let base = (raw_column_count & 0x0F) as usize;
                    let has_bezier = (raw_column_count & super::controllers::CTRL_FLAG_BEZIER) != 0;
                    if has_bezier {
                        base * 3
                    } else {
                        base
                    }
                };

            // Reconstruct keyframe rows.
            let mut keys = Vec::with_capacity(row_count);

            if time_index + row_count <= controller_data.len() {
                for r in 0..row_count {
                    let time = controller_data[time_index + r];
                    let mut values = Vec::with_capacity(actual_columns);

                    let data_start = data_index + (r * actual_columns);
                    if data_start + actual_columns <= controller_data.len() {
                        for c in 0..actual_columns {
                            values.push(controller_data[data_start + c]);
                        }
                    } else {
                        crate::trace_warn!(
                            controller = ?controller_type,
                            row = r,
                            data_start,
                            actual_columns,
                            raw_column_count,
                            data_len = controller_data.len(),
                            "controller keyframe data out of bounds"
                        );
                    }
                    keys.push(MdlKey { time, values });
                }
            } else {
                crate::trace_warn!(
                    controller = ?controller_type,
                    time_index,
                    row_count,
                    data_len = controller_data.len(),
                    "controller time indices out of bounds"
                );
            }

            controllers.push(MdlController {
                controller_type,
                keys,
                raw_column_count,
                key_unknown_04,
                key_unknown_0d,
            });
        }
    }

    // When key_count == 0 but data was read, preserve as orphan data.
    let orphan_data = if controllers.is_empty() && !controller_data.is_empty() {
        controller_data
    } else {
        Vec::new()
    };

    Ok(ControllerReadResult {
        controllers,
        orphan_data,
    })
}

// ---------------------------------------------------------------------------
// Animation reader
// ---------------------------------------------------------------------------

/// Reads all animations from the animation offset array.
fn read_animations(
    bytes: &[u8],
    anim_arr_ptr: u32,
    anim_arr_count: u32,
    names: &[String],
) -> Result<Vec<MdlAnimation>, MdlError> {
    if anim_arr_count == 0 {
        return Ok(Vec::new());
    }

    let arr_offset = crate::binary::checked_to_usize(anim_arr_ptr, "anim_arr_ptr")?;
    if arr_offset + (anim_arr_count as usize * 4) > bytes.len() {
        return Err(MdlError::InvalidData(format!(
            "animation offset array at {arr_offset} with {anim_arr_count} entries exceeds content"
        )));
    }

    // Read the array of content-relative offsets to animation headers.
    let mut anim_offsets = Vec::with_capacity(anim_arr_count as usize);
    for i in 0..anim_arr_count as usize {
        let off = crate::binary::checked_to_usize(
            read_u32(bytes, arr_offset + i * 4)?,
            "anim_header_offset",
        )?;
        anim_offsets.push(off);
    }

    let mut animations = Vec::with_capacity(anim_offsets.len());
    for &offset in &anim_offsets {
        animations.push(read_animation(bytes, offset, names)?);
    }
    Ok(animations)
}

/// Reads a single animation from its header offset.
fn read_animation(bytes: &[u8], offset: usize, names: &[String]) -> Result<MdlAnimation, MdlError> {
    check_slice_in_bounds(bytes, offset, ANIMATION_HEADER_SIZE, "animation_header")?;

    let fn_ptr1 = read_u32(bytes, offset + anim_header_offsets::FN_PTR1)?;
    let fn_ptr2 = read_u32(bytes, offset + anim_header_offsets::FN_PTR2)?;

    // Animation name (32-byte null-terminated).
    let name = {
        let start = offset + anim_header_offsets::NAME;
        let end = (start + anim_header_offsets::NAME_SIZE).min(bytes.len());
        let slice = &bytes[start..end];
        let nul_pos = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
        String::from_utf8_lossy(&slice[..nul_pos]).into_owned()
    };

    let root_node_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + anim_header_offsets::ROOT_NODE_PTR)?,
        "anim_root_node_ptr",
    )?;

    // length and transition_time
    let length = read_f32(bytes, offset + anim_header_offsets::LENGTH)?;
    let transition_time = read_f32(bytes, offset + anim_header_offsets::TRANSITION)?;

    // Animation root name (32-byte null-terminated).
    let anim_root = {
        let start = offset + anim_header_offsets::ANIM_ROOT;
        let end = (start + anim_header_offsets::ANIM_ROOT_SIZE).min(bytes.len());
        let slice = &bytes[start..end];
        let nul_pos = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
        String::from_utf8_lossy(&slice[..nul_pos]).into_owned()
    };

    // Event array
    let event_arr_ptr = read_u32(bytes, offset + anim_header_offsets::EVENT_ARR_PTR)?;
    let event_arr_count = read_u32(bytes, offset + anim_header_offsets::EVENT_ARR_COUNT)?;

    let events = read_anim_events(bytes, event_arr_ptr, event_arr_count)?;

    // Parse animation node tree recursively.
    let root_node = read_anim_node(bytes, root_node_ptr, names)?;

    Ok(MdlAnimation {
        name,
        length,
        transition_time,
        anim_root,
        events,
        root_node,
        fn_ptr1,
        fn_ptr2,
    })
}

/// Reads animation events from the event array.
fn read_anim_events(
    bytes: &[u8],
    event_arr_ptr: u32,
    event_arr_count: u32,
) -> Result<Vec<MdlAnimEvent>, MdlError> {
    if event_arr_count == 0 {
        return Ok(Vec::new());
    }

    let arr_offset = crate::binary::checked_to_usize(event_arr_ptr, "event_arr_ptr")?;
    let total_size = event_arr_count as usize * ANIMATION_EVENT_SIZE;
    if arr_offset + total_size > bytes.len() {
        return Err(MdlError::InvalidData(format!(
            "event array at {arr_offset} with {event_arr_count} events exceeds content"
        )));
    }

    let mut events = Vec::with_capacity(event_arr_count as usize);
    for i in 0..event_arr_count as usize {
        let event_offset = arr_offset + i * ANIMATION_EVENT_SIZE;
        let time = read_f32(bytes, event_offset)?;
        let name = {
            let start = event_offset + 4;
            let end = (start + 32).min(bytes.len());
            let slice = &bytes[start..end];
            let nul_pos = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
            String::from_utf8_lossy(&slice[..nul_pos]).into_owned()
        };
        events.push(MdlAnimEvent { time, name });
    }
    Ok(events)
}

/// Reads a single animation node and its children recursively.
///
/// Animation nodes use the same 80-byte base header layout as geometry nodes
/// but carry no type-specific extra data. The `node_number` field maps back
/// to the corresponding geometry node.
fn read_anim_node(bytes: &[u8], offset: usize, names: &[String]) -> Result<MdlAnimNode, MdlError> {
    check_slice_in_bounds(bytes, offset, NODE_HEADER_SIZE, "anim_node_header")?;

    // +0x02: node_number — maps this animation node to its geometry counterpart.
    let node_number = read_u16(bytes, offset + 0x02)?;

    // +0x04: name_index — index into the model's name table.
    let name_index = read_u16(bytes, offset + node_offsets::NODE_ID)? as usize;
    let name = if name_index < names.len() {
        names[name_index].clone()
    } else {
        format!("AnimNode_{}", name_index)
    };

    // Children array.
    let child_offset_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + node_offsets::CHILD_ARRAY_PTR)?,
        "anim_child_offset_ptr",
    )?;
    let child_count = read_u32(bytes, offset + node_offsets::CHILD_COUNT)? as usize;

    // Controller arrays.
    let ctrl_key_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + node_offsets::CONTROLLER_KEY_PTR)?,
        "anim_ctrl_key_ptr",
    )?;
    let ctrl_key_count = read_u32(bytes, offset + node_offsets::CONTROLLER_KEY_COUNT)? as usize;
    let ctrl_data_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + node_offsets::CONTROLLER_DATA_PTR)?,
        "anim_ctrl_data_ptr",
    )?;
    let ctrl_data_count = read_u32(bytes, offset + node_offsets::CONTROLLER_DATA_COUNT)? as usize;

    // Parse controllers (reusing same infrastructure as geometry nodes).
    let ctrl_result = read_controllers(
        bytes,
        ctrl_key_ptr,
        ctrl_key_count,
        ctrl_data_ptr,
        ctrl_data_count,
    )?;

    // Parse children recursively.
    let mut children = Vec::with_capacity(child_count);
    if child_count > 0 && child_offset_ptr > 0 && child_offset_ptr + child_count * 4 <= bytes.len()
    {
        for i in 0..child_count {
            let child_ptr = crate::binary::checked_to_usize(
                read_u32(bytes, child_offset_ptr + i * 4)?,
                "anim_child_ptr",
            )?;
            children.push(read_anim_node(bytes, child_ptr, names)?);
        }
    }

    Ok(MdlAnimNode {
        name,
        node_number,
        controllers: ctrl_result.controllers,
        orphan_controller_data: ctrl_result.orphan_data,
        children,
    })
}

// ---------------------------------------------------------------------------
// Geometry node reader
// ---------------------------------------------------------------------------

fn read_node(
    bytes: &[u8],
    offset: usize,
    names: &[String],
    parent_node_id: Option<u16>,
    node_end_hint: Option<usize>,
    mdx_infos: &mut Vec<MdxMeshInfo>,
    dfs_mesh_counter: &mut usize,
) -> Result<MdlNode, MdlError> {
    // Basic Node Header check (0x44 = 68 bytes)
    check_slice_in_bounds(bytes, offset, NODE_HEADER_SIZE, "node_header")?;

    let flags = read_u16(bytes, offset + node_offsets::FLAGS)? as u32;

    // Preserve unknown bytes for roundtrip fidelity (reserved field rule).
    let mut header_padding_02 = [0u8; 2];
    header_padding_02.copy_from_slice(&bytes[offset + 0x02..offset + 0x04]);

    let node_id = read_u16(bytes, offset + node_offsets::NODE_ID)? as usize;

    let mut header_padding_06 = [0u8; 2];
    header_padding_06.copy_from_slice(&bytes[offset + 0x06..offset + 0x08]);

    let px = read_f32(bytes, offset + node_offsets::POS_X)?;
    let py = read_f32(bytes, offset + node_offsets::POS_X + 4)?;
    let pz = read_f32(bytes, offset + node_offsets::POS_X + 8)?;

    // Orientation quaternion (w, x, y, z) — Ghidra-verified field order
    let rw = read_f32(bytes, offset + node_offsets::ORIENTATION_W)?;
    let rx = read_f32(bytes, offset + node_offsets::ORIENTATION_W + 4)?;
    let ry = read_f32(bytes, offset + node_offsets::ORIENTATION_W + 8)?;
    let rz = read_f32(bytes, offset + node_offsets::ORIENTATION_W + 12)?;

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

    // Read controllers using shared helper.
    let ctrl_result = read_controllers(
        bytes,
        controller_key_ptr,
        controller_key_count,
        controller_data_ptr,
        controller_data_count,
    )?;

    // Sequential Header Parsing
    // Standard packing order: Light -> Emitter -> Camera -> Reference -> Mesh -> Skin
    // WARNING: This assumes fixed sizes which is brittle. Real parser needs exact struct sizes.
    let mut current_offset = offset + NODE_HEADER_SIZE; // End of Node Header

    if (flags & node_flags::LIGHT) != 0 {
        current_offset += LIGHT_EXTRA_SIZE;
    }
    if (flags & node_flags::EMITTER) != 0 {
        current_offset += EMITTER_EXTRA_SIZE;
    }
    // Camera: 0 extra bytes beyond the base node header (Ghidra-verified,
    // see evidence_log.md: Non-Mesh Node Type Structs).
    // No offset adjustment needed.
    if (flags & node_flags::REFERENCE) != 0 {
        current_offset += REFERENCE_EXTRA_SIZE;
    }

    // Determine node_data variant from flags.
    // Priority: check mesh subtypes first (most specific), then non-mesh types,
    // then plain mesh, then base.
    let node_data = if (flags & node_flags::MESH) != 0 {
        let is_skin = (flags & node_flags::SKIN) != 0;
        let mesh_idx = *dfs_mesh_counter;
        *dfs_mesh_counter += 1;

        let mut node_data_end_hint = node_end_hint.unwrap_or(bytes.len());
        for ptr in [child_offset_ptr, controller_key_ptr, controller_data_ptr] {
            if ptr > 0 {
                node_data_end_hint = node_data_end_hint.min(ptr);
            }
        }

        let (mesh, info) = read_mesh_header(bytes, current_offset, is_skin, mesh_idx)?;
        mdx_infos.push(info);

        if (flags & node_flags::SABER) != 0 {
            let saber = read_saber_extra(bytes, current_offset + MESH_EXTRA_SIZE, mesh)?;
            MdlNodeData::Saber(saber)
        } else if (flags & node_flags::AABB) != 0 {
            let aabb = read_aabb_extra(
                bytes,
                current_offset + MESH_EXTRA_SIZE,
                node_data_end_hint,
                mesh,
            )?;
            MdlNodeData::Aabb(aabb)
        } else if (flags & node_flags::DANGLY) != 0 {
            let dangly = read_dangly_extra(bytes, current_offset + MESH_EXTRA_SIZE, mesh)?;
            MdlNodeData::Dangly(dangly)
        } else if (flags & node_flags::ANIM) != 0 {
            let anim = read_anim_mesh_extra(bytes, current_offset + MESH_EXTRA_SIZE, mesh)?;
            MdlNodeData::AnimMesh(anim)
        } else if (flags & node_flags::SKIN) != 0 {
            let skin = read_skin_extra(bytes, current_offset + MESH_EXTRA_SIZE, mesh)?;
            MdlNodeData::Skin(skin)
        } else {
            MdlNodeData::Mesh(mesh)
        }
    } else if (flags & node_flags::LIGHT) != 0 {
        MdlNodeData::Light(read_light_header(bytes, offset + NODE_HEADER_SIZE)?)
    } else if (flags & node_flags::EMITTER) != 0 {
        MdlNodeData::Emitter(read_emitter_header(bytes, offset + NODE_HEADER_SIZE)?)
    } else if (flags & node_flags::CAMERA) != 0 {
        MdlNodeData::Camera(MdlCamera::new())
    } else if (flags & node_flags::REFERENCE) != 0 {
        MdlNodeData::Reference(read_reference_header(bytes, offset + NODE_HEADER_SIZE)?)
    } else {
        MdlNodeData::Base
    };

    let mut children = Vec::with_capacity(child_count);
    if child_count > 0 && child_offset_ptr > 0 {
        let mut child_ptrs = Vec::with_capacity(child_count);
        for i in 0..child_count {
            let ptr_loc = child_offset_ptr + (i * 4);
            let child_ptr =
                crate::binary::checked_to_usize(read_u32(bytes, ptr_loc)?, "child_ptr")?;
            child_ptrs.push(child_ptr);
        }

        for (i, child_ptr) in child_ptrs.iter().copied().enumerate() {
            let mut child_end_hint: Option<usize> = None;
            let mut consider_end = |candidate: Option<usize>| {
                if let Some(end) = candidate.filter(|end| *end > child_ptr) {
                    child_end_hint = Some(child_end_hint.map_or(end, |curr| curr.min(end)));
                }
            };
            consider_end(child_ptrs.get(i + 1).copied());
            consider_end((controller_key_ptr > 0).then_some(controller_key_ptr));
            consider_end((controller_data_ptr > 0).then_some(controller_data_ptr));
            consider_end(node_end_hint);

            let child_node = read_node(
                bytes,
                child_ptr,
                names,
                Some(node_id as u16),
                child_end_hint,
                mdx_infos,
                dfs_mesh_counter,
            )?;
            children.push(child_node);
        }
    }

    Ok(MdlNode {
        name,
        parent_index: parent_node_id,
        children,
        position: [px, py, pz],
        rotation: [rw, rx, ry, rz],
        node_data,
        controllers: ctrl_result.controllers,
        orphan_controller_data: ctrl_result.orphan_data,
        header_padding_02,
        header_padding_06,
    })
}

// ---------------------------------------------------------------------------
// Mesh header (Pass 1 — no MDX reading)
// ---------------------------------------------------------------------------

fn read_mesh_header(
    bytes: &[u8],
    offset: usize,
    is_skin: bool,
    dfs_index: usize,
) -> Result<(MdlMesh, MdxMeshInfo), MdlError> {
    use super::types::MdlFace;

    // Full mesh extra header is 332 bytes (MdlNodeTriMesh 0x50..0x19C).
    check_slice_in_bounds(bytes, offset, MESH_EXTRA_SIZE, "mesh_header")?;

    let face_offset = crate::binary::checked_to_usize(
        read_u32(bytes, offset + mesh_offsets::FACE_ARRAY_OFFSET)?,
        "face_offset",
    )?;
    let face_count = read_u32(bytes, offset + mesh_offsets::FACE_COUNT)? as usize;

    // +0x98: vertex_indices — dead field, skipped.
    // +0xA4: left_over_faces — always empty, skipped.

    let vertex_indices_count_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + mesh_offsets::VERTEX_INDICES_COUNT_ARRAY_PTR)?,
        "vertex_indices_count_ptr",
    )?;
    let vertex_indices_count_count = read_u32(
        bytes,
        offset + mesh_offsets::VERTEX_INDICES_COUNT_ARRAY_COUNT,
    )?;
    let _vertex_indices_count_alloc = read_u32(
        bytes,
        offset + mesh_offsets::VERTEX_INDICES_COUNT_ARRAY_ALLOC,
    )?;

    // +0xBC: mdx_offsets — data derived from faces, only count/ptr used for reading.
    let _mdx_offsets_count = read_u32(bytes, offset + mesh_offsets::MDX_OFFSETS_ARRAY_COUNT)?;
    let _mdx_offsets_alloc = read_u32(bytes, offset + mesh_offsets::MDX_OFFSETS_ARRAY_ALLOC)?;

    let index_buffer_pools_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + mesh_offsets::INDEX_BUFFER_POOLS_ARRAY_PTR)?,
        "index_buffer_pools_ptr",
    )?;
    let index_buffer_pools_count =
        read_u32(bytes, offset + mesh_offsets::INDEX_BUFFER_POOLS_ARRAY_COUNT)?;
    let _index_buffer_pools_alloc =
        read_u32(bytes, offset + mesh_offsets::INDEX_BUFFER_POOLS_ARRAY_ALLOC)?;

    let shared_index_offset = read_u32(bytes, offset + mesh_offsets::SHARED_INDEX_OFFSET)? as i32;
    let shared_index_pool = read_u32(bytes, offset + mesh_offsets::SHARED_INDEX_POOL)? as i32;
    let shared_index_size = read_u32(bytes, offset + mesh_offsets::SHARED_INDEX_SIZE)? as i32;
    let indices_per_face = read_u32(bytes, offset + mesh_offsets::INDICES_PER_FACE)?;

    // Vertex info from Ghidra-verified offsets.
    let vertex_count = read_u16(bytes, offset + mesh_offsets::VERTEX_COUNT)? as usize;
    let mdx_data_offset = read_u32(bytes, offset + mesh_offsets::MDX_DATA_OFFSET)? as usize;
    let vert_array_offset = read_u32(bytes, offset + mesh_offsets::VERT_ARRAY_OFFSET)? as usize;
    let vertex_stride = read_u32(bytes, offset + mesh_offsets::VERTEX_STRUCT_SIZE)?;

    // Render/shadow flags from Ghidra-verified offsets.
    let render = read_u8(bytes, offset + mesh_offsets::RENDER)? != 0;
    let shadow = read_u8(bytes, offset + mesh_offsets::SHADOW)? != 0;

    // Toolset function pointer stubs (extra +0x00, +0x04).
    let fn_ptr_gen_vertices = read_u32(bytes, offset + mesh_offsets::FN_PTR_GEN_VERTICES)?;
    let fn_ptr_remove_temp_array =
        read_u32(bytes, offset + mesh_offsets::FN_PTR_REMOVE_TEMP_ARRAY)?;

    // Bounding box and sphere.
    let bounding_min = [
        read_f32(bytes, offset + mesh_offsets::BOUNDING_MIN)?,
        read_f32(bytes, offset + mesh_offsets::BOUNDING_MIN + 4)?,
        read_f32(bytes, offset + mesh_offsets::BOUNDING_MIN + 8)?,
    ];
    let bounding_max = [
        read_f32(bytes, offset + mesh_offsets::BOUNDING_MAX)?,
        read_f32(bytes, offset + mesh_offsets::BOUNDING_MAX + 4)?,
        read_f32(bytes, offset + mesh_offsets::BOUNDING_MAX + 8)?,
    ];
    let bsphere_radius = read_f32(bytes, offset + mesh_offsets::BSPHERE_RADIUS)?;
    let bsphere_center = [
        read_f32(bytes, offset + mesh_offsets::BSPHERE_CENTER)?,
        read_f32(bytes, offset + mesh_offsets::BSPHERE_CENTER + 4)?,
        read_f32(bytes, offset + mesh_offsets::BSPHERE_CENTER + 8)?,
    ];

    // Colors.
    let diffuse_color = [
        read_f32(bytes, offset + mesh_offsets::DIFFUSE_COLOR)?,
        read_f32(bytes, offset + mesh_offsets::DIFFUSE_COLOR + 4)?,
        read_f32(bytes, offset + mesh_offsets::DIFFUSE_COLOR + 8)?,
    ];
    let ambient_color = [
        read_f32(bytes, offset + mesh_offsets::AMBIENT_COLOR)?,
        read_f32(bytes, offset + mesh_offsets::AMBIENT_COLOR + 4)?,
        read_f32(bytes, offset + mesh_offsets::AMBIENT_COLOR + 8)?,
    ];
    let transparency_hint = read_u32(bytes, offset + mesh_offsets::TRANSPARENCY_HINT)? as i32;

    // Texture names (null-terminated char[32]).
    let read_texture_name = |tex_offset: usize| -> String {
        let start = offset + tex_offset;
        let end = start + mesh_offsets::TEXTURE_NAME_SIZE;
        if end <= bytes.len() {
            let raw = &bytes[start..end];
            let nul = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
            String::from_utf8_lossy(&raw[..nul]).into_owned()
        } else {
            String::new()
        }
    };
    let texture_0 = read_texture_name(mesh_offsets::TEXTURE_0);
    let texture_1 = read_texture_name(mesh_offsets::TEXTURE_1);

    // UV animation.
    let animate_uv = read_u32(bytes, offset + mesh_offsets::ANIMATE_UV)? as i32;
    let uv_direction_x = read_f32(bytes, offset + mesh_offsets::UV_DIRECTION_X)?;
    let uv_direction_y = read_f32(bytes, offset + mesh_offsets::UV_DIRECTION_Y)?;
    let uv_jitter = read_f32(bytes, offset + mesh_offsets::UV_JITTER)?;
    let uv_jitter_speed = read_f32(bytes, offset + mesh_offsets::UV_JITTER_SPEED)?;

    // Remaining scalar/boolean fields.
    let texture_channel_count = read_u16(bytes, offset + mesh_offsets::TEXTURE_CHANNEL_COUNT)?;
    let light_mapped = read_u8(bytes, offset + mesh_offsets::LIGHT_MAPPED)? != 0;
    let rotate_texture = read_u8(bytes, offset + mesh_offsets::ROTATE_TEXTURE)? != 0;
    let is_background_geometry =
        read_u8(bytes, offset + mesh_offsets::IS_BACKGROUND_GEOMETRY)? != 0;
    let beaming = read_u8(bytes, offset + mesh_offsets::BEAMING)? != 0;
    let total_surface_area = read_f32(bytes, offset + mesh_offsets::TOTAL_SURFACE_AREA)?;

    // Read Faces — MaxFace is 32 bytes per entry.
    let mut faces = Vec::with_capacity(face_count);
    if face_count > 0 && face_offset > 0 {
        if face_offset + (face_count * MAX_FACE_SIZE) <= bytes.len() {
            for i in 0..face_count {
                let curr = face_offset + (i * MAX_FACE_SIZE);
                faces.push(MdlFace {
                    plane_normal: [
                        read_f32(bytes, curr)?,
                        read_f32(bytes, curr + 4)?,
                        read_f32(bytes, curr + 8)?,
                    ],
                    plane_distance: read_f32(bytes, curr + 12)?,
                    surface_id: read_u32(bytes, curr + 16)?,
                    adjacent: [
                        read_u16(bytes, curr + 20)?,
                        read_u16(bytes, curr + 22)?,
                        read_u16(bytes, curr + 24)?,
                    ],
                    vertex_indices: [
                        read_u16(bytes, curr + 26)?,
                        read_u16(bytes, curr + 28)?,
                        read_u16(bytes, curr + 30)?,
                    ],
                });
            }
        } else {
            crate::trace_warn!(
                face_offset,
                face_count,
                bytes_len = bytes.len(),
                "face array extends beyond buffer, skipping faces"
            );
        }
    }

    // --- TriMesh internal CExoArrayList typed extraction ---
    // These 5 fields are now stored as typed values rather than raw blobs.
    // See `docs/notes/mesh_derived_fields.md` for full documentation.

    // +0x98: Dead field (always zeros in KotOR). Skipped — writer emits zeros.

    // +0xC8: Inverted counter (single u32 data value).
    let inverted_counter = if index_buffer_pools_count > 0 && index_buffer_pools_ptr > 0 {
        if index_buffer_pools_ptr + 4 <= bytes.len() {
            read_u32(bytes, index_buffer_pools_ptr)?
        } else {
            0
        }
    } else {
        0
    };

    // +0xB0: Detect embedded-position variant (count==1 with positions at ptr+4).
    let has_embedded_positions = vertex_indices_count_count == 1
        && vertex_indices_count_ptr > 0
        && vert_array_offset == vertex_indices_count_ptr.saturating_add(4);

    // Read per-attribute byte offsets from mesh header (+0x104..+0x120).
    // Each is an i32; value -1 (0xFFFFFFFF) means not present.
    let pos_off = read_u32(bytes, offset + mesh_offsets::MDX_POSITION_OFFSET)? as i32;
    let norm_off = read_u32(bytes, offset + mesh_offsets::MDX_NORMAL_OFFSET)? as i32;
    let color_off = read_u32(bytes, offset + mesh_offsets::MDX_COLOR_OFFSET)? as i32;
    let uv1_off = read_u32(bytes, offset + mesh_offsets::MDX_UV1_OFFSET)? as i32;
    let uv2_off = read_u32(bytes, offset + mesh_offsets::MDX_UV2_OFFSET)? as i32;
    let uv3_off = read_u32(bytes, offset + mesh_offsets::MDX_UV3_OFFSET)? as i32;
    let uv4_off = read_u32(bytes, offset + mesh_offsets::MDX_UV4_OFFSET)? as i32;
    let tangent_off = read_u32(bytes, offset + mesh_offsets::MDX_TANGENT_SPACE_OFFSET)? as i32;

    let info = MdxMeshInfo {
        stride: vertex_stride,
        vertex_count,
        mdx_data_offset,
        vert_array_offset,
        pos_off,
        norm_off,
        color_off,
        uv1_off,
        uv2_off,
        uv3_off,
        uv4_off,
        tangent_off,
        is_skin,
        dfs_index,
    };

    let mesh = MdlMesh {
        fn_ptr_gen_vertices,
        fn_ptr_remove_temp_array,
        bounding_min,
        bounding_max,
        bsphere_radius,
        bsphere_center,
        diffuse_color,
        ambient_color,
        transparency_hint,
        texture_0,
        texture_1,
        animate_uv,
        uv_direction_x,
        uv_direction_y,
        uv_jitter,
        uv_jitter_speed,
        texture_channel_count,
        light_mapped,
        rotate_texture,
        is_background_geometry,
        beaming,
        total_surface_area,
        mdx_source_stride: vertex_stride,
        positions: Vec::new(),
        normals: Vec::new(),
        vertex_colors: Vec::new(),
        uv1: Vec::new(),
        uv2: Vec::new(),
        uv3: Vec::new(),
        uv4: Vec::new(),
        tangent_space: Vec::new(),
        mdx_rows_raw: Vec::new(),
        faces,
        inverted_counter,
        has_embedded_positions,
        shared_index_offset,
        shared_index_pool,
        shared_index_size,
        indices_per_face,
        vertex_count: vertex_count as u16,
        render,
        shadow,
    };

    Ok((mesh, info))
}

// ---------------------------------------------------------------------------
// Pass 2: MDX vertex data population (non-skin-first ordering)
// ---------------------------------------------------------------------------

/// Reads MDX vertex data in non-skin-first ordering and applies it to the
/// tree's mesh nodes.
///
/// Non-skin-first ordering: all non-skin meshes first in DFS order, then all
/// skin meshes in DFS order. This matches BioWare's vanilla K1 MDX layout.
/// The writer uses this same ordering via `write_deferred_mdx`.
fn populate_mdx_data(
    root: &mut MdlNode,
    mdx: &[u8],
    infos: &[MdxMeshInfo],
) -> Result<(), MdlError> {
    if infos.is_empty() {
        return Ok(());
    }

    // Build non-skin-first ordering: non-skin indices first, then skin,
    // both preserving DFS order within each partition.
    let mut non_skin: Vec<usize> = Vec::new();
    let mut skin: Vec<usize> = Vec::new();
    for (i, info) in infos.iter().enumerate() {
        if info.is_skin {
            &mut skin
        } else {
            &mut non_skin
        }
        .push(i);
    }
    let ordered: Vec<usize> = non_skin.into_iter().chain(skin).collect();

    // Read vertex data in non-skin-first order with cumulative cursor.
    let mut results: Vec<MdxVertexData> =
        (0..infos.len()).map(|_| MdxVertexData::default()).collect();
    let mut mdx_cursor: usize = 0;

    for &idx in &ordered {
        let info = &infos[idx];
        let data = read_mdx_vertices(mdx, info, &mut mdx_cursor)?;
        results[idx] = data;
    }

    // Apply vertex data to the tree in DFS order.
    let mut counter = 0;
    apply_vertex_data(root, &mut results, &mut counter);

    Ok(())
}

/// Reads all vertex attributes for a single mesh from the MDX buffer,
/// advancing the cumulative cursor past the data + terminator + alignment.
fn read_mdx_vertices(
    mdx: &[u8],
    info: &MdxMeshInfo,
    mdx_cursor: &mut usize,
) -> Result<MdxVertexData, MdlError> {
    let mut data = MdxVertexData::default();

    if info.vertex_count == 0 || info.stride == 0 {
        return Ok(data);
    }

    let stride = info.stride as usize;
    let mdx_base = *mdx_cursor;

    for i in 0..info.vertex_count {
        let base = mdx_base + (i * stride);
        if base + stride > mdx.len() {
            crate::trace_warn!(
                vertex_index = i,
                base,
                stride,
                mdx_len = mdx.len(),
                mdx_cursor = mdx_base,
                "MDX vertex data truncated"
            );
            break;
        }

        data.mdx_rows_raw.push(mdx[base..base + stride].to_vec());

        // Position (3×f32 = 12 bytes)
        if info.pos_off >= 0 {
            let o = base + info.pos_off as usize;
            data.positions.push([
                read_f32(mdx, o)?,
                read_f32(mdx, o + 4)?,
                read_f32(mdx, o + 8)?,
            ]);
        }

        // Normal (3×f32 = 12 bytes)
        if info.norm_off >= 0 {
            let o = base + info.norm_off as usize;
            data.normals.push([
                read_f32(mdx, o)?,
                read_f32(mdx, o + 4)?,
                read_f32(mdx, o + 8)?,
            ]);
        }

        // Vertex color (4×u8 = 4 bytes)
        if info.color_off >= 0 {
            let o = base + info.color_off as usize;
            data.vertex_colors.push([
                read_u8(mdx, o)?,
                read_u8(mdx, o + 1)?,
                read_u8(mdx, o + 2)?,
                read_u8(mdx, o + 3)?,
            ]);
        }

        // UV1 (2×f32 = 8 bytes)
        if info.uv1_off >= 0 {
            let o = base + info.uv1_off as usize;
            data.uv1.push([read_f32(mdx, o)?, read_f32(mdx, o + 4)?]);
        }

        // UV2 (2×f32 = 8 bytes)
        if info.uv2_off >= 0 {
            let o = base + info.uv2_off as usize;
            data.uv2.push([read_f32(mdx, o)?, read_f32(mdx, o + 4)?]);
        }

        // UV3 (2×f32 = 8 bytes)
        if info.uv3_off >= 0 {
            let o = base + info.uv3_off as usize;
            data.uv3.push([read_f32(mdx, o)?, read_f32(mdx, o + 4)?]);
        }

        // UV4 (2×f32 = 8 bytes)
        if info.uv4_off >= 0 {
            let o = base + info.uv4_off as usize;
            data.uv4.push([read_f32(mdx, o)?, read_f32(mdx, o + 4)?]);
        }

        // Tangent space (3×3×f32 = 36 bytes)
        if info.tangent_off >= 0 {
            let o = base + info.tangent_off as usize;
            data.tangent_space.push([
                [
                    read_f32(mdx, o)?,
                    read_f32(mdx, o + 4)?,
                    read_f32(mdx, o + 8)?,
                ],
                [
                    read_f32(mdx, o + 12)?,
                    read_f32(mdx, o + 16)?,
                    read_f32(mdx, o + 20)?,
                ],
                [
                    read_f32(mdx, o + 24)?,
                    read_f32(mdx, o + 28)?,
                    read_f32(mdx, o + 32)?,
                ],
            ]);
        }
    }

    // Advance MDX cursor past this mesh's vertex data and the
    // per-mesh terminator row. BioWare's build tools emit one
    // stride-sized terminator (sentinel floats + zeros) after each
    // mesh, with 16-byte alignment padding between meshes.
    // See evidence_log.md §MDX Per-Mesh Terminator Rows.
    let data_end = mdx_base + (info.vertex_count * stride);
    let after_terminator = data_end + stride;
    // Align to 16 bytes. If this is the last mesh, the overshoot
    // is harmless — no further reads occur.
    *mdx_cursor = (after_terminator + 15) & !15;

    // Clamp vertex_count to actual vertex data length. Vanilla item models
    // may declare more vertices than the MDX buffer contains (shared buffer
    // truncation). The typed vertex_count must match the actual data arrays
    // for roundtrip fidelity — the writer uses vertex_count to size the MDX
    // output region, and over-declaring causes cross-contamination between
    // meshes on re-read.
    let actual_vertex_count = data
        .positions
        .len()
        .max(data.normals.len())
        .max(data.vertex_colors.len())
        .max(data.uv1.len())
        .max(data.uv2.len())
        .max(data.uv3.len())
        .max(data.uv4.len())
        .max(data.tangent_space.len());

    if actual_vertex_count > 0 && actual_vertex_count < info.vertex_count {
        data.clamped_vertex_count = Some(actual_vertex_count as u16);
    }

    Ok(data)
}

/// Reads position-only vertex data from the MDL content blob (no-MDX fallback).
///
/// Each mesh's `vert_array_offset` (+0x148) is a content-relative offset into
/// the MDL blob pointing to position-only data (12 bytes per vertex = 3x f32).
/// This path is used when no MDX file is available. Ordering doesn't matter
/// here since each mesh reads from its own independent content offset.
fn populate_content_positions(
    root: &mut MdlNode,
    bytes: &[u8],
    infos: &[MdxMeshInfo],
) -> Result<(), MdlError> {
    if infos.is_empty() {
        return Ok(());
    }

    // Read position-only data for each mesh from its stored MDL content offset.
    let mut results: Vec<MdxVertexData> =
        (0..infos.len()).map(|_| MdxVertexData::default()).collect();

    for (idx, info) in infos.iter().enumerate() {
        if info.vertex_count == 0 || info.vert_array_offset == 0 {
            continue;
        }

        let pos_end = info.vert_array_offset + (info.vertex_count * 12);
        if pos_end <= bytes.len() {
            let mut positions = Vec::with_capacity(info.vertex_count);
            for i in 0..info.vertex_count {
                let o = info.vert_array_offset + (i * 12);
                positions.push([
                    read_f32(bytes, o)?,
                    read_f32(bytes, o + 4)?,
                    read_f32(bytes, o + 8)?,
                ]);
            }
            results[idx].positions = positions;
        } else {
            crate::trace_warn!(
                vert_array_offset = info.vert_array_offset,
                vertex_count = info.vertex_count,
                pos_end,
                bytes_len = bytes.len(),
                "MDL content position data extends beyond buffer"
            );
        }
    }

    // Apply to tree in DFS order.
    let mut counter = 0;
    apply_vertex_data(root, &mut results, &mut counter);

    Ok(())
}

/// Reads content positions for mesh nodes that the MDX pass skipped.
///
/// After `populate_mdx_data`, mesh nodes with stride=0 (e.g., saber nodes)
/// have empty position arrays because the MDX path returns no data for them.
/// However, these nodes may still have valid embedded positions at their
/// `vert_array_offset` (+0x148). This function fills in positions only for
/// nodes where the MDX pass left positions empty.
fn populate_content_positions_fallback(
    root: &mut MdlNode,
    bytes: &[u8],
    infos: &[MdxMeshInfo],
) -> Result<(), MdlError> {
    if infos.is_empty() {
        return Ok(());
    }

    let mut counter = 0;
    fill_missing_positions(root, bytes, infos, &mut counter)?;
    Ok(())
}

/// Recursive helper: walks DFS and reads content positions for mesh nodes
/// that still have empty positions but a valid vert_array_offset.
fn fill_missing_positions(
    node: &mut MdlNode,
    bytes: &[u8],
    infos: &[MdxMeshInfo],
    counter: &mut usize,
) -> Result<(), MdlError> {
    if node.node_data.mesh().is_some() {
        let idx = *counter;
        *counter += 1;

        if idx < infos.len() {
            let info = &infos[idx];
            let mesh = node.node_data.mesh_mut().unwrap();

            if mesh.positions.is_empty() && info.vertex_count > 0 && info.vert_array_offset > 0 {
                let pos_end = info.vert_array_offset + (info.vertex_count * 12);
                if pos_end <= bytes.len() {
                    let mut positions = Vec::with_capacity(info.vertex_count);
                    for i in 0..info.vertex_count {
                        let o = info.vert_array_offset + (i * 12);
                        positions.push([
                            read_f32(bytes, o)?,
                            read_f32(bytes, o + 4)?,
                            read_f32(bytes, o + 8)?,
                        ]);
                    }
                    mesh.positions = positions;
                } else {
                    crate::trace_warn!(
                        vert_array_offset = info.vert_array_offset,
                        vertex_count = info.vertex_count,
                        pos_end,
                        bytes_len = bytes.len(),
                        "fallback content position data extends beyond buffer"
                    );
                }
            }
        }
    }

    for child in &mut node.children {
        fill_missing_positions(child, bytes, infos, counter)?;
    }

    Ok(())
}

/// Walks the node tree in DFS order, applying vertex data from `results`
/// to each mesh node. The results are indexed by DFS mesh order (matching
/// the order meshes were encountered during Pass 1).
fn apply_vertex_data(node: &mut MdlNode, results: &mut Vec<MdxVertexData>, counter: &mut usize) {
    if let Some(mesh) = node.node_data.mesh_mut() {
        let idx = *counter;
        *counter += 1;

        if idx < results.len() {
            let data = std::mem::take(&mut results[idx]);
            mesh.positions = data.positions;
            mesh.normals = data.normals;
            mesh.vertex_colors = data.vertex_colors;
            mesh.uv1 = data.uv1;
            mesh.uv2 = data.uv2;
            mesh.uv3 = data.uv3;
            mesh.uv4 = data.uv4;
            mesh.tangent_space = data.tangent_space;
            mesh.mdx_rows_raw = data.mdx_rows_raw;
            if let Some(clamped) = data.clamped_vertex_count {
                mesh.vertex_count = clamped;
            }
        }
    }

    for child in &mut node.children {
        apply_vertex_data(child, results, counter);
    }
}

// ---------------------------------------------------------------------------
// Non-mesh node type readers (unchanged)
// ---------------------------------------------------------------------------

/// Reads a fixed-size null-terminated string from the byte buffer.
fn read_fixed_string(bytes: &[u8], offset: usize, max_len: usize) -> String {
    let end = (offset + max_len).min(bytes.len());
    let slice = &bytes[offset..end];
    let nul_pos = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..nul_pos]).into_owned()
}

/// Reads a Reference node header (36 extra bytes after the base node header).
///
/// Layout: `ref_model` (char[32]) + `reattachable` (i32).
/// See `docs/notes/evidence_log.md` §Non-Mesh Node Type Structs.
fn read_reference_header(bytes: &[u8], offset: usize) -> Result<MdlReference, MdlError> {
    check_slice_in_bounds(bytes, offset, REFERENCE_EXTRA_SIZE, "reference_header")?;

    let ref_model = read_fixed_string(bytes, offset, 32);
    let reattachable = read_u32(bytes, offset + 0x20)? as i32;

    Ok(MdlReference {
        ref_model,
        reattachable,
    })
}

/// Reads a Light node header (92 extra bytes after the base node header).
///
/// Scalar fields are parsed into typed fields. Array headers (5 × 12 bytes)
/// are preserved as raw bytes since they contain file-relative pointers.
/// See `docs/notes/evidence_log.md` §Non-Mesh Node Type Structs.
/// Reads Light extension fields (92 extra bytes after the base node header).
///
/// Parses scalar fields and follows CExoArrayList pointers for flare data:
/// sizes, positions, color shifts, and texture names.
///
/// See `docs/notes/evidence_log.md` §Non-Mesh Node Type Structs.
fn read_light_header(bytes: &[u8], offset: usize) -> Result<MdlLight, MdlError> {
    check_slice_in_bounds(bytes, offset, LIGHT_EXTRA_SIZE, "light_header")?;

    let flareradius = read_f32(bytes, offset + light_offsets::FLARE_RADIUS)?;

    // Texture SafePointers (runtime-only, 3×u32 at +0x04).
    let sp_base = offset + light_offsets::TEXTURE_SAFE_PTRS_PTR;
    let texture_safe_ptrs = [
        read_u32(bytes, sp_base)?,
        read_u32(bytes, sp_base + 4)?,
        read_u32(bytes, sp_base + 8)?,
    ];

    // Flare sizes: CExoArrayList<float> at +0x10
    let flare_sizes_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + light_offsets::FLARE_SIZES_PTR)?,
        "flare_sizes_ptr",
    )?;
    let flare_sizes_count = read_u32(bytes, offset + light_offsets::FLARE_SIZES_COUNT)? as usize;
    let mut flare_sizes = Vec::with_capacity(flare_sizes_count);
    if flare_sizes_count > 0 && flare_sizes_ptr > 0 {
        let byte_size = flare_sizes_count * 4;
        if flare_sizes_ptr + byte_size <= bytes.len() {
            for i in 0..flare_sizes_count {
                flare_sizes.push(read_f32(bytes, flare_sizes_ptr + i * 4)?);
            }
        } else {
            crate::trace_warn!(
                flare_sizes_ptr,
                flare_sizes_count,
                bytes_len = bytes.len(),
                "flare_sizes array extends beyond buffer"
            );
        }
    }

    // Flare positions: CExoArrayList<float> at +0x1C
    let flare_positions_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + light_offsets::FLARE_POSITIONS_PTR)?,
        "flare_positions_ptr",
    )?;
    let flare_positions_count =
        read_u32(bytes, offset + light_offsets::FLARE_POSITIONS_COUNT)? as usize;
    let mut flare_positions = Vec::with_capacity(flare_positions_count);
    if flare_positions_count > 0 && flare_positions_ptr > 0 {
        let byte_size = flare_positions_count * 4;
        if flare_positions_ptr + byte_size <= bytes.len() {
            for i in 0..flare_positions_count {
                flare_positions.push(read_f32(bytes, flare_positions_ptr + i * 4)?);
            }
        } else {
            crate::trace_warn!(
                flare_positions_ptr,
                flare_positions_count,
                bytes_len = bytes.len(),
                "flare_positions array extends beyond buffer"
            );
        }
    }

    // Flare color shifts: CExoArrayList<Vector> at +0x28
    let flare_color_shifts_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + light_offsets::FLARE_COLOR_SHIFTS_PTR)?,
        "flare_color_shifts_ptr",
    )?;
    let flare_color_shifts_count =
        read_u32(bytes, offset + light_offsets::FLARE_COLOR_SHIFTS_COUNT)? as usize;
    let mut flare_color_shifts = Vec::with_capacity(flare_color_shifts_count);
    if flare_color_shifts_count > 0 && flare_color_shifts_ptr > 0 {
        let byte_size = flare_color_shifts_count * 12;
        if flare_color_shifts_ptr + byte_size <= bytes.len() {
            for i in 0..flare_color_shifts_count {
                let base = flare_color_shifts_ptr + i * 12;
                flare_color_shifts.push([
                    read_f32(bytes, base)?,
                    read_f32(bytes, base + 4)?,
                    read_f32(bytes, base + 8)?,
                ]);
            }
        } else {
            crate::trace_warn!(
                flare_color_shifts_ptr,
                flare_color_shifts_count,
                bytes_len = bytes.len(),
                "flare_color_shifts array extends beyond buffer"
            );
        }
    }

    // Flare texture names: CExoArrayList<char*> at +0x34
    // Each entry is a u32 content-relative offset to a null-terminated string.
    let flare_tex_names_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + light_offsets::FLARE_TEX_NAMES_PTR)?,
        "flare_tex_names_ptr",
    )?;
    let flare_tex_names_count =
        read_u32(bytes, offset + light_offsets::FLARE_TEX_NAMES_COUNT)? as usize;
    let mut flare_texture_names = Vec::with_capacity(flare_tex_names_count);
    if flare_tex_names_count > 0 && flare_tex_names_ptr > 0 {
        let ptr_array_size = flare_tex_names_count * 4;
        if flare_tex_names_ptr + ptr_array_size <= bytes.len() {
            for i in 0..flare_tex_names_count {
                let str_offset = crate::binary::checked_to_usize(
                    read_u32(bytes, flare_tex_names_ptr + i * 4)?,
                    "flare_tex_name_str_ptr",
                )?;
                if str_offset > 0 && str_offset < bytes.len() {
                    // Read null-terminated string
                    let end = bytes[str_offset..]
                        .iter()
                        .position(|&b| b == 0)
                        .unwrap_or(bytes.len() - str_offset);
                    let name =
                        String::from_utf8_lossy(&bytes[str_offset..str_offset + end]).into_owned();
                    flare_texture_names.push(name);
                } else {
                    flare_texture_names.push(String::new());
                }
            }
        } else {
            crate::trace_warn!(
                flare_tex_names_ptr,
                flare_tex_names_count,
                bytes_len = bytes.len(),
                "flare_tex_names array extends beyond buffer"
            );
        }
    }

    let priority = read_u32(bytes, offset + light_offsets::PRIORITY)? as i32;
    let num_dynamic_types = read_u32(bytes, offset + light_offsets::NUM_DYNAMIC_TYPES)? as i32;
    let affectdynamic = read_u32(bytes, offset + light_offsets::AFFECTDYNAMIC)? as i32;
    let shadow = read_u32(bytes, offset + light_offsets::SHADOW)? as i32;
    let ambientonly = read_u32(bytes, offset + light_offsets::AMBIENTONLY)? as i32;
    let generateflare = read_u32(bytes, offset + light_offsets::GENERATEFLARE)? as i32;
    let fading_light = read_u32(bytes, offset + light_offsets::FADING_LIGHT)? as i32;

    Ok(MdlLight {
        flareradius,
        texture_safe_ptrs,
        flare_sizes,
        flare_positions,
        flare_color_shifts,
        flare_texture_names,
        priority,
        num_dynamic_types,
        affectdynamic,
        shadow,
        ambientonly,
        generateflare,
        fading_light,
    })
}

/// Reads an Emitter node header (224 extra bytes after the base node header).
///
/// All fields are inline fixed-size data — no pointer relocation needed.
/// See `docs/notes/evidence_log.md` §Non-Mesh Node Type Structs.
fn read_emitter_header(bytes: &[u8], offset: usize) -> Result<super::types::MdlEmitter, MdlError> {
    check_slice_in_bounds(bytes, offset, EMITTER_EXTRA_SIZE, "emitter_header")?;

    let deadspace = read_f32(bytes, offset)?;
    let blast_radius = read_f32(bytes, offset + 0x04)?;
    let blast_length = read_f32(bytes, offset + 0x08)?;
    let num_branches = read_u32(bytes, offset + 0x0C)? as i32;
    let control_pt_smoothing = read_u32(bytes, offset + 0x10)? as i32;
    let x_grid = read_u32(bytes, offset + 0x14)? as i32;
    let y_grid = read_u32(bytes, offset + 0x18)? as i32;
    let spawn_type = read_u32(bytes, offset + 0x1C)? as i32;

    let update = read_fixed_string(bytes, offset + 0x20, 32);
    let render = read_fixed_string(bytes, offset + 0x40, 32);
    let blend = read_fixed_string(bytes, offset + 0x60, 32);
    let texture = read_fixed_string(bytes, offset + 0x80, 32);
    let chunk_name = read_fixed_string(bytes, offset + 0xA0, 16);

    let two_sided_tex = read_u32(bytes, offset + 0xB0)? as i32;
    let loop_emitter = read_u32(bytes, offset + 0xB4)? as i32;
    let render_order = read_u16(bytes, offset + 0xB8)?;
    let frame_blending = read_u8(bytes, offset + 0xBA)? != 0;
    let depth_texture_name = read_fixed_string(bytes, offset + 0xBB, 16);

    // +0xCB..+0xE0: 21 bytes reserved/padding — read verbatim
    let mut reserved = [0u8; 21];
    reserved.copy_from_slice(&bytes[offset + 0xCB..offset + 0xE0]);

    Ok(super::types::MdlEmitter {
        deadspace,
        blast_radius,
        blast_length,
        num_branches,
        control_pt_smoothing,
        x_grid,
        y_grid,
        spawn_type,
        update,
        render,
        blend,
        texture,
        chunk_name,
        two_sided_tex,
        loop_emitter,
        render_order,
        frame_blending,
        depth_texture_name,
        reserved,
    })
}

/// Reads DanglyMesh extension fields (28 extra bytes after the TriMesh header).
///
/// Parses the constraint array (per-vertex floats), three inline physics
/// parameters, and the per-vertex dangly position array.
///
/// The data pointer at +0x18 references `vertex_count` vec3 positions in the
/// MDL content blob. At runtime, `PartDanglyMesh` (`0x00447980`) copies these
/// into a GL vertex pool for the dangly physics simulation.
///
/// See `docs/notes/evidence_log.md` §Mesh Subtype Structs.
fn read_dangly_extra(bytes: &[u8], offset: usize, mesh: MdlMesh) -> Result<MdlDangly, MdlError> {
    check_slice_in_bounds(bytes, offset, DANGLY_EXTRA_SIZE, "dangly_extra")?;

    // CExoArrayList<float> at +0x00: ptr, count, alloc
    let constraints_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + dangly_offsets::CONSTRAINTS_PTR)?,
        "dangly_constraints_ptr",
    )?;
    let constraints_count = read_u32(bytes, offset + dangly_offsets::CONSTRAINTS_COUNT)? as usize;

    let displacement = read_f32(bytes, offset + dangly_offsets::DISPLACEMENT)?;
    let tightness = read_f32(bytes, offset + dangly_offsets::TIGHTNESS)?;
    let period = read_f32(bytes, offset + dangly_offsets::PERIOD)?;

    // Conditional data pointer at +0x18: vertex_count × vec3 positions.
    // Relocated against MDL content base when vertex_count > 0 (ResetDangly).
    let dangly_verts_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + dangly_offsets::DATA_PTR)?,
        "dangly_verts_ptr",
    )?;

    // Read constraint float array from the content blob.
    let mut constraints = Vec::with_capacity(constraints_count);
    if constraints_count > 0 && constraints_ptr > 0 {
        if constraints_ptr + (constraints_count * 4) <= bytes.len() {
            for i in 0..constraints_count {
                constraints.push(read_f32(bytes, constraints_ptr + (i * 4))?);
            }
        } else {
            crate::trace_warn!(
                constraints_ptr,
                constraints_count,
                bytes_len = bytes.len(),
                "dangly constraints array extends beyond buffer"
            );
        }
    }

    // Read per-vertex dangly positions (vertex_count × vec3, 12 bytes each).
    let vert_count = mesh.vertex_count as usize;
    let mut dangly_vertices = Vec::with_capacity(vert_count);
    if vert_count > 0 && dangly_verts_ptr > 0 {
        let required = vert_count * 12;
        if dangly_verts_ptr + required <= bytes.len() {
            for i in 0..vert_count {
                let base = dangly_verts_ptr + (i * 12);
                dangly_vertices.push([
                    read_f32(bytes, base)?,
                    read_f32(bytes, base + 4)?,
                    read_f32(bytes, base + 8)?,
                ]);
            }
        } else {
            crate::trace_warn!(
                dangly_verts_ptr,
                vert_count,
                bytes_len = bytes.len(),
                "dangly vertices array extends beyond buffer"
            );
        }
    }

    Ok(MdlDangly {
        mesh,
        constraints,
        displacement,
        tightness,
        period,
        dangly_vertices,
    })
}

/// Reads Skin extension fields (100 extra bytes after the TriMesh header).
///
/// Parses the weights CExoArrayList, MDX bone weight/index offsets, bonemap,
/// three CExoArrayList arrays (qbone, tbone, bone_constant_indices), and the
/// fixed-size bone_node_numbers array.
///
/// All fields are fully typed — no raw blob is preserved.
///
/// See `docs/notes/evidence_log.md` §Mesh Subtype Structs.
fn read_skin_extra(bytes: &[u8], offset: usize, mesh: MdlMesh) -> Result<MdlSkin, MdlError> {
    check_slice_in_bounds(bytes, offset, SKIN_EXTRA_SIZE, "skin_extra")?;

    // Weights CExoArrayList header at +0x00: ptr, count, alloc (12 bytes).
    // Always zeros in vanilla binary files — engine uses MDX bone data instead.
    // SkinVertexWeight (52 bytes/element) is only populated by the ASCII parser.
    // Weights CExoArrayList at +0x00: always zeros in binary — writer emits zeros.

    // MDX per-vertex bone weight/index offsets at +0x0C/+0x10.
    let mdx_bone_weights_offset =
        read_u32(bytes, offset + skin_offsets::MDX_BONE_WEIGHTS_OFFSET)? as i32;
    let mdx_bone_indices_offset =
        read_u32(bytes, offset + skin_offsets::MDX_BONE_INDICES_OFFSET)? as i32;

    // Bonemap pointer + count at +0x14/+0x18.
    let bonemap_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + skin_offsets::BONEMAP_PTR)?,
        "skin_bonemap_ptr",
    )?;
    let bonemap_count = read_u32(bytes, offset + skin_offsets::BONEMAP_COUNT)?;

    let mut bonemap = Vec::new();
    if bonemap_count > 0 && bonemap_ptr > 0 {
        let entry_count = bonemap_count as usize;
        let byte_len = entry_count.checked_mul(4).unwrap_or(0);
        if byte_len > 0 && bonemap_ptr + byte_len <= bytes.len() {
            bonemap.reserve(entry_count);
            for i in 0..entry_count {
                bonemap.push(read_u32(bytes, bonemap_ptr + i * 4)?);
            }
        } else {
            crate::trace_warn!(
                bonemap_ptr,
                bonemap_count,
                bytes_len = bytes.len(),
                "skin bonemap extends beyond buffer"
            );
        }
    }

    // CExoArrayList<Quaternion> at +0x1C: inverse bind rotations
    let qbone_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + skin_offsets::QBONE_REF_INV_PTR)?,
        "skin_qbone_ref_inv_ptr",
    )?;
    let qbone_count = read_u32(bytes, offset + skin_offsets::QBONE_REF_INV_COUNT)? as usize;

    let mut qbone_ref_inv = Vec::with_capacity(qbone_count);
    if qbone_count > 0 && qbone_ptr > 0 {
        let qbone_byte_size = qbone_count * 16; // Quaternion = 4 × f32
        if qbone_ptr + qbone_byte_size <= bytes.len() {
            for i in 0..qbone_count {
                let base = qbone_ptr + (i * 16);
                qbone_ref_inv.push([
                    read_f32(bytes, base)?,
                    read_f32(bytes, base + 4)?,
                    read_f32(bytes, base + 8)?,
                    read_f32(bytes, base + 12)?,
                ]);
            }
        } else {
            crate::trace_warn!(
                qbone_ptr,
                qbone_count,
                bytes_len = bytes.len(),
                "skin qbone_ref_inv array extends beyond buffer"
            );
        }
    }

    // CExoArrayList<Vector> at +0x28: inverse bind translations
    let tbone_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + skin_offsets::TBONE_REF_INV_PTR)?,
        "skin_tbone_ref_inv_ptr",
    )?;
    let tbone_count = read_u32(bytes, offset + skin_offsets::TBONE_REF_INV_COUNT)? as usize;

    let mut tbone_ref_inv = Vec::with_capacity(tbone_count);
    if tbone_count > 0 && tbone_ptr > 0 {
        let tbone_byte_size = tbone_count * 12; // Vector = 3 × f32
        if tbone_ptr + tbone_byte_size <= bytes.len() {
            for i in 0..tbone_count {
                let base = tbone_ptr + (i * 12);
                tbone_ref_inv.push([
                    read_f32(bytes, base)?,
                    read_f32(bytes, base + 4)?,
                    read_f32(bytes, base + 8)?,
                ]);
            }
        } else {
            crate::trace_warn!(
                tbone_ptr,
                tbone_count,
                bytes_len = bytes.len(),
                "skin tbone_ref_inv array extends beyond buffer"
            );
        }
    }

    // CExoArrayList<int> at +0x34: bone constant indices
    let bone_idx_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + skin_offsets::BONE_CONSTANT_INDICES_PTR)?,
        "skin_bone_constant_indices_ptr",
    )?;
    let bone_idx_count =
        read_u32(bytes, offset + skin_offsets::BONE_CONSTANT_INDICES_COUNT)? as usize;

    let mut bone_constant_indices = Vec::with_capacity(bone_idx_count);
    if bone_idx_count > 0 && bone_idx_ptr > 0 {
        let bone_idx_byte_size = bone_idx_count * 4;
        if bone_idx_ptr + bone_idx_byte_size <= bytes.len() {
            for i in 0..bone_idx_count {
                bone_constant_indices.push(read_u32(bytes, bone_idx_ptr + (i * 4))? as i32);
            }
        } else {
            crate::trace_warn!(
                bone_idx_ptr,
                bone_idx_count,
                bytes_len = bytes.len(),
                "skin bone_constant_indices array extends beyond buffer"
            );
        }
    }

    // bone_node_numbers: 16 × u16 at +0x40.
    let mut bone_node_numbers = [0u16; 16];
    let bnn_offset = offset + skin_offsets::BONE_NODE_NUMBERS;
    for (i, slot) in bone_node_numbers.iter_mut().enumerate() {
        *slot = read_u16(bytes, bnn_offset + i * 2)?;
    }

    // +0x60..+0x63: Padding (leaked runtime pointers in ~74 vanilla models).
    // Writer emits zeros — this is garbage data the engine doesn't read.

    Ok(MdlSkin {
        mesh,
        mdx_bone_weights_offset,
        mdx_bone_indices_offset,
        bonemap,
        qbone_ref_inv,
        tbone_ref_inv,
        bone_constant_indices,
        bone_node_numbers,
    })
}

/// Reads AnimMesh extension fields (56 extra bytes after the TriMesh header).
///
/// Parses one inline scalar (`sample_period`), two CExoArrayList arrays,
/// and six runtime-only fields:
/// - `anim_verts`: animated vertex positions (Vector = 3 × f32 each)
/// - `anim_t_verts`: animated texture coordinates (Vector = 3 × f32 each)
/// - Runtime fields at +0x1C..+0x37: always zero in authored files, preserved
///   for roundtrip fidelity.
///
/// See `docs/notes/evidence_log.md` §Mesh Subtype Structs.
fn read_anim_mesh_extra(
    bytes: &[u8],
    offset: usize,
    mesh: MdlMesh,
) -> Result<MdlAnimMesh, MdlError> {
    check_slice_in_bounds(bytes, offset, ANIM_MESH_EXTRA_SIZE, "anim_mesh_extra")?;

    let sample_period = read_f32(bytes, offset + anim_mesh_offsets::SAMPLE_PERIOD)?;

    // CExoArrayList<Vector> at +0x04: animated vertex positions
    let anim_verts_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + anim_mesh_offsets::ANIM_VERTS_PTR)?,
        "anim_verts_ptr",
    )?;
    let anim_verts_count = read_u32(bytes, offset + anim_mesh_offsets::ANIM_VERTS_COUNT)? as usize;

    let mut anim_verts = Vec::with_capacity(anim_verts_count);
    if anim_verts_count > 0 && anim_verts_ptr > 0 {
        let byte_size = anim_verts_count * 12; // Vector = 3 × f32
        if anim_verts_ptr + byte_size <= bytes.len() {
            for i in 0..anim_verts_count {
                let base = anim_verts_ptr + (i * 12);
                anim_verts.push([
                    read_f32(bytes, base)?,
                    read_f32(bytes, base + 4)?,
                    read_f32(bytes, base + 8)?,
                ]);
            }
        } else {
            crate::trace_warn!(
                anim_verts_ptr,
                anim_verts_count,
                bytes_len = bytes.len(),
                "anim_verts array extends beyond buffer"
            );
        }
    }

    // CExoArrayList<Vector> at +0x10: animated texture coordinates
    let anim_t_verts_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + anim_mesh_offsets::ANIM_T_VERTS_PTR)?,
        "anim_t_verts_ptr",
    )?;
    let anim_t_verts_count =
        read_u32(bytes, offset + anim_mesh_offsets::ANIM_T_VERTS_COUNT)? as usize;

    let mut anim_t_verts = Vec::with_capacity(anim_t_verts_count);
    if anim_t_verts_count > 0 && anim_t_verts_ptr > 0 {
        let byte_size = anim_t_verts_count * 12;
        if anim_t_verts_ptr + byte_size <= bytes.len() {
            for i in 0..anim_t_verts_count {
                let base = anim_t_verts_ptr + (i * 12);
                anim_t_verts.push([
                    read_f32(bytes, base)?,
                    read_f32(bytes, base + 4)?,
                    read_f32(bytes, base + 8)?,
                ]);
            }
        } else {
            crate::trace_warn!(
                anim_t_verts_ptr,
                anim_t_verts_count,
                bytes_len = bytes.len(),
                "anim_t_verts array extends beyond buffer"
            );
        }
    }

    // Runtime-only fields at +0x1C..+0x37 (no ASCII parser names).
    // Always zero in authored files; preserved for roundtrip fidelity.
    let data_ptr_1 = read_u32(bytes, offset + anim_mesh_offsets::DATA_PTR_1)?;
    let data_count_1 = read_u32(bytes, offset + anim_mesh_offsets::DATA_COUNT_1)?;
    let padding_24 = read_u32(bytes, offset + anim_mesh_offsets::PADDING_24)?;
    let anim_vertices_ptr = read_u32(bytes, offset + anim_mesh_offsets::ANIM_VERTICES_PTR)?;
    let anim_tex_vertices_ptr = read_u32(bytes, offset + anim_mesh_offsets::ANIM_TEX_VERTICES_PTR)?;
    let anim_vertices_count_val = read_u32(bytes, offset + anim_mesh_offsets::ANIM_VERTICES_COUNT)?;
    let anim_tex_vertices_count =
        read_u32(bytes, offset + anim_mesh_offsets::ANIM_TEX_VERTICES_COUNT)?;

    Ok(MdlAnimMesh {
        mesh,
        sample_period,
        anim_verts,
        anim_t_verts,
        data_ptr_1,
        data_count_1,
        padding_24,
        anim_vertices_ptr,
        anim_tex_vertices_ptr,
        anim_vertices_count: anim_vertices_count_val,
        anim_tex_vertices_count,
    })
}

/// Reads AABB extension fields (4 extra bytes after the TriMesh header).
///
/// The 4-byte extra header contains a single pointer to the AABB binary
/// search tree root. The tree is parsed recursively by following child
/// pointers — each node is 40 bytes containing bounding box, child
/// pointers, face index, and split direction flags.
///
/// See `docs/notes/evidence_log.md` §AABB Tree Node Layout.
fn read_aabb_extra(
    bytes: &[u8],
    offset: usize,
    _node_data_end_hint: usize,
    mesh: MdlMesh,
) -> Result<MdlAabb, MdlError> {
    check_slice_in_bounds(bytes, offset, AABB_EXTRA_SIZE, "aabb_extra")?;

    let aabb_tree_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + aabb_offsets::TREE_PTR)?,
        "aabb_tree_ptr",
    )?;

    let aabb_tree = if aabb_tree_ptr > 0 {
        Some(Box::new(read_aabb_tree(bytes, aabb_tree_ptr)?))
    } else {
        None
    };

    Ok(MdlAabb { mesh, aabb_tree })
}

/// Recursively reads an AABB binary search tree node and its children.
///
/// Each node is 40 bytes on disk. Child pointers are content-blob-relative
/// offsets (0 = no child / leaf). The tree is followed depth-first.
///
/// See `docs/notes/evidence_log.md` §AABB Tree Node Layout.
fn read_aabb_tree(bytes: &[u8], ptr: usize) -> Result<AabbNode, MdlError> {
    const AABB_NODE_SIZE: usize = 40;

    check_slice_in_bounds(bytes, ptr, AABB_NODE_SIZE, "aabb_node")?;

    let box_min = [
        read_f32(bytes, ptr)?,
        read_f32(bytes, ptr + 4)?,
        read_f32(bytes, ptr + 8)?,
    ];
    let box_max = [
        read_f32(bytes, ptr + 12)?,
        read_f32(bytes, ptr + 16)?,
        read_f32(bytes, ptr + 20)?,
    ];
    // Note: right_child at +0x18, left_child at +0x1C (Ghidra struct order).
    let right_ptr =
        crate::binary::checked_to_usize(read_u32(bytes, ptr + 24)?, "aabb_right_child")?;
    let left_ptr = crate::binary::checked_to_usize(read_u32(bytes, ptr + 28)?, "aabb_left_child")?;
    let face_index = read_u32(bytes, ptr + 32)? as i32;
    let split_direction_flags = read_u32(bytes, ptr + 36)?;

    let left = if left_ptr > 0 {
        Some(Box::new(read_aabb_tree(bytes, left_ptr)?))
    } else {
        None
    };
    let right = if right_ptr > 0 {
        Some(Box::new(read_aabb_tree(bytes, right_ptr)?))
    } else {
        None
    };

    Ok(AabbNode {
        box_min,
        box_max,
        face_index,
        split_direction_flags,
        left,
        right,
    })
}

/// Reads Saber extension fields (20 extra bytes after the TriMesh header).
///
/// The 20-byte extra header contains 3 relocated data pointers and 2 runtime
/// GL pool IDs. All fields are preserved as raw bytes — the data pointers
/// contain file-relative offsets and the GL pool IDs are runtime-only values.
///
/// See `docs/notes/evidence_log.md` §Mesh Subtype Structs.
/// Reads Saber extension fields (20 extra bytes after the TriMesh header).
///
/// Structurally parses the three saber vertex arrays (positions, UVs, normals)
/// at known fixed sizes (176 vertices each), plus two runtime GL pool IDs.
///
/// Semantic names from kotorblender: `off_saber_verts`, `off_saber_uv`,
/// `off_saber_normals`.
///
/// See `docs/notes/evidence_log.md` §Mesh Subtype Structs.
fn read_saber_extra(bytes: &[u8], offset: usize, mesh: MdlMesh) -> Result<MdlSaber, MdlError> {
    check_slice_in_bounds(bytes, offset, SABER_EXTRA_SIZE, "saber_extra")?;

    let verts_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + saber_offsets::VERTS_PTR)?,
        "saber_verts_ptr",
    )?;
    let uvs_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + saber_offsets::UVS_PTR)?,
        "saber_uvs_ptr",
    )?;
    let normals_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + saber_offsets::NORMALS_PTR)?,
        "saber_normals_ptr",
    )?;
    let gl_pool_vert = read_u32(bytes, offset + saber_offsets::GL_POOL_VERT)?;
    let gl_pool_index = read_u32(bytes, offset + saber_offsets::GL_POOL_INDEX)?;

    // Positions: NUM_SABER_VERTS × vec3 (12 bytes each)
    let mut saber_verts = Vec::with_capacity(NUM_SABER_VERTS);
    if verts_ptr > 0 {
        let byte_size = NUM_SABER_VERTS * 12;
        if verts_ptr + byte_size <= bytes.len() {
            for i in 0..NUM_SABER_VERTS {
                let base = verts_ptr + i * 12;
                saber_verts.push([
                    read_f32(bytes, base)?,
                    read_f32(bytes, base + 4)?,
                    read_f32(bytes, base + 8)?,
                ]);
            }
        } else {
            crate::trace_warn!(
                verts_ptr,
                byte_size,
                bytes_len = bytes.len(),
                "saber_verts array extends beyond buffer"
            );
        }
    }

    // UVs: NUM_SABER_VERTS × vec2 (8 bytes each)
    let mut saber_uvs = Vec::with_capacity(NUM_SABER_VERTS);
    if uvs_ptr > 0 {
        let byte_size = NUM_SABER_VERTS * 8;
        if uvs_ptr + byte_size <= bytes.len() {
            for i in 0..NUM_SABER_VERTS {
                let base = uvs_ptr + i * 8;
                saber_uvs.push([read_f32(bytes, base)?, read_f32(bytes, base + 4)?]);
            }
        } else {
            crate::trace_warn!(
                uvs_ptr,
                byte_size,
                bytes_len = bytes.len(),
                "saber_uvs array extends beyond buffer"
            );
        }
    }

    // Normals: NUM_SABER_VERTS × vec3 (12 bytes each)
    let mut saber_normals = Vec::with_capacity(NUM_SABER_VERTS);
    if normals_ptr > 0 {
        let byte_size = NUM_SABER_VERTS * 12;
        if normals_ptr + byte_size <= bytes.len() {
            for i in 0..NUM_SABER_VERTS {
                let base = normals_ptr + i * 12;
                saber_normals.push([
                    read_f32(bytes, base)?,
                    read_f32(bytes, base + 4)?,
                    read_f32(bytes, base + 8)?,
                ]);
            }
        } else {
            crate::trace_warn!(
                normals_ptr,
                byte_size,
                bytes_len = bytes.len(),
                "saber_normals array extends beyond buffer"
            );
        }
    }

    Ok(MdlSaber {
        mesh,
        saber_verts,
        saber_uvs,
        saber_normals,
        gl_pool_vert,
        gl_pool_index,
    })
}
