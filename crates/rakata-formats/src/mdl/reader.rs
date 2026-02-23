//! MDL binary reader.

use std::io::{Cursor, Read, Seek, SeekFrom};

use crate::binary::{check_slice_in_bounds, read_f32, read_u16, read_u32, read_u8};

use super::controllers::{MdlController, MdlControllerType, MdlKey};
use super::types::{
    MdlAabb, MdlAnimMesh, MdlCamera, MdlDangly, MdlEmitter, MdlLight, MdlMesh, MdlNodeData,
    MdlReference, MdlSaber, MdlSkin,
};
use super::{
    header_offsets, mesh_offsets, node_flags, node_offsets, Mdl, MdlError, MdlNode,
    MDL_WRAPPER_SIZE, NODE_HEADER_SIZE, REFERENCE_EXTRA_SIZE,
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

    // 2. Parse Header
    if bytes.len() < 196 {
        return Err(crate::binary::BinaryLayoutError::UnexpectedEof("header").into());
    }

    let root_node_offset = crate::binary::checked_to_usize(
        read_u32(bytes, header_offsets::ROOT_NODE_PTR)?,
        "root_offset",
    )?;
    let node_count = read_u32(bytes, header_offsets::NODE_COUNT)?;
    let classification = read_u8(bytes, header_offsets::CLASSIFICATION)?;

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
                names.push(String::from_utf8_lossy(&name_bytes).to_string());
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

    // 4. Recursive Tree Traversal
    let root = read_node(bytes, root_node_offset, &names, mdx_bytes)?;

    Ok(Mdl {
        root_node: root,
        supermodel_name,
        node_count,
        classification,
    })
}

fn read_node(
    bytes: &[u8],
    offset: usize,
    names: &[String],
    mdx_bytes: Option<&[u8]>,
) -> Result<MdlNode, MdlError> {
    // Basic Node Header check (0x44 = 68 bytes)
    check_slice_in_bounds(bytes, offset, NODE_HEADER_SIZE, "node_header")?;

    let flags = read_u16(bytes, offset + node_offsets::FLAGS)? as u32;
    let node_id = read_u16(bytes, offset + node_offsets::NODE_ID)? as usize;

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

    // Read Controller Data (Floats)
    let mut controller_data = Vec::with_capacity(controller_data_count);
    if controller_data_count > 0 && controller_data_ptr > 0 {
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
                crate::trace_warn!(
                    index = i,
                    key_offset,
                    bytes_len = bytes.len(),
                    "controller key header truncated"
                );
                break;
            }

            let type_code = read_u32(bytes, key_offset)?;
            let controller_type = MdlControllerType::try_from(type_code)
                .map_err(|_| MdlError::UnknownControllerType(type_code))?;

            let row_count = read_u16(bytes, key_offset + 6)? as usize;
            let time_index = read_u16(bytes, key_offset + 8)? as usize;
            let data_index = read_u16(bytes, key_offset + 10)? as usize;
            let column_count = read_u8(bytes, key_offset + 12)? as usize;

            // Reconstruct Keys
            let mut keys = Vec::with_capacity(row_count);

            if time_index + row_count <= controller_data.len() {
                for r in 0..row_count {
                    let time = controller_data[time_index + r];
                    let mut values = Vec::with_capacity(column_count);

                    let data_start = data_index + (r * column_count);
                    if data_start + column_count <= controller_data.len() {
                        for c in 0..column_count {
                            values.push(controller_data[data_start + c]);
                        }
                    } else {
                        crate::trace_warn!(
                            controller = ?controller_type,
                            row = r,
                            data_start,
                            column_count,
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
            });
        }
    }

    // Sequential Header Parsing
    // Standard packing order: Light -> Emitter -> Camera -> Reference -> Mesh -> Skin
    // WARNING: This assumes fixed sizes which is brittle. Real parser needs exact struct sizes.
    let mut current_offset = offset + NODE_HEADER_SIZE; // End of Node Header

    if (flags & node_flags::LIGHT) != 0 {
        current_offset += 96; // Approximate Light Header size
    }
    if (flags & node_flags::EMITTER) != 0 {
        // Emitter size is variable or large. Skipping is dangerous without full parsing.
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
        let mesh = read_mesh_header(bytes, current_offset, mdx_bytes)?;

        if (flags & node_flags::SABER) != 0 {
            MdlNodeData::Saber(MdlSaber { mesh })
        } else if (flags & node_flags::AABB) != 0 {
            MdlNodeData::Aabb(MdlAabb { mesh })
        } else if (flags & node_flags::DANGLY) != 0 {
            MdlNodeData::Dangly(MdlDangly { mesh })
        } else if (flags & node_flags::ANIM) != 0 {
            MdlNodeData::AnimMesh(MdlAnimMesh { mesh })
        } else if (flags & node_flags::SKIN) != 0 {
            MdlNodeData::Skin(MdlSkin { mesh })
        } else {
            MdlNodeData::Mesh(mesh)
        }
    } else if (flags & node_flags::LIGHT) != 0 {
        MdlNodeData::Light(MdlLight::stub())
    } else if (flags & node_flags::EMITTER) != 0 {
        MdlNodeData::Emitter(MdlEmitter::stub())
    } else if (flags & node_flags::CAMERA) != 0 {
        MdlNodeData::Camera(MdlCamera::new())
    } else if (flags & node_flags::REFERENCE) != 0 {
        MdlNodeData::Reference(read_reference_header(bytes, offset + NODE_HEADER_SIZE)?)
    } else {
        MdlNodeData::Base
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
        rotation: [rw, rx, ry, rz],
        node_data,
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

    let mdx_data_offset = read_u32(bytes, offset + mesh_offsets::MDX_OFFSET)? as usize;
    let vertex_stride = read_u32(bytes, offset + mesh_offsets::VERTEX_STRUCT_SIZE)?;

    // Read Faces
    let mut faces = Vec::with_capacity(face_count);
    if face_count > 0 && face_offset > 0 {
        // Face Structure: v1(u16), v2(u16), v3(u16), mat(u16), adj(u32) = 12 bytes
        let stride = 12;
        if face_offset + (face_count * stride) <= bytes.len() {
            for i in 0..face_count {
                let curr = face_offset + (i * stride);
                let v1 = read_u16(bytes, curr)?;
                let v2 = read_u16(bytes, curr + 2)?;
                let v3 = read_u16(bytes, curr + 4)?;
                // Skip material (2) and adjacency (4)
                faces.push([v1, v2, v3]);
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
                    crate::trace_warn!(
                        vertex_index = i,
                        v_offset,
                        mdx_len = mdx.len(),
                        "MDX vertex data truncated"
                    );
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
