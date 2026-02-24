//! MDL binary reader.

use std::io::{Cursor, Read, Seek, SeekFrom};

use crate::binary::{check_slice_in_bounds, read_f32, read_u16, read_u32, read_u8};

use super::controllers::{MdlController, MdlControllerType, MdlKey};
use super::types::{
    MdlAabb, MdlAnimMesh, MdlCamera, MdlDangly, MdlLight, MdlMesh, MdlNodeData, MdlReference,
    MdlSaber, MdlSkin,
};
use super::{
    anim_mesh_offsets, dangly_offsets, header_offsets, mesh_offsets, node_flags, node_offsets,
    skin_offsets, Mdl, MdlError, MdlNode, AABB_EXTRA_SIZE, ANIM_MESH_EXTRA_SIZE, DANGLY_EXTRA_SIZE,
    EMITTER_EXTRA_SIZE, LIGHT_EXTRA_SIZE, MAX_FACE_SIZE, MDL_WRAPPER_SIZE, MESH_EXTRA_SIZE,
    NODE_HEADER_SIZE, REFERENCE_EXTRA_SIZE, SABER_EXTRA_SIZE, SKIN_EXTRA_SIZE,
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

    // 4. Recursive Tree Traversal
    let root = read_node(bytes, root_node_offset, &names, mdx_bytes, None)?;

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
    parent_node_id: Option<u16>,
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
            let controller_type = MdlControllerType::from(type_code);

            // Preserve unknown bytes for roundtrip fidelity (reserved field rule).
            let mut key_unknown_04 = [0u8; 2];
            key_unknown_04.copy_from_slice(&bytes[key_offset + 4..key_offset + 6]);

            let row_count = read_u16(bytes, key_offset + 6)? as usize;
            let time_index = read_u16(bytes, key_offset + 8)? as usize;
            let data_index = read_u16(bytes, key_offset + 10)? as usize;
            let column_count = read_u8(bytes, key_offset + 12)? as usize;

            let mut key_unknown_0d = [0u8; 3];
            key_unknown_0d.copy_from_slice(&bytes[key_offset + 13..key_offset + 16]);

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
                key_unknown_04,
                key_unknown_0d,
            });
        }
    }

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
        let mesh = read_mesh_header(bytes, current_offset, mdx_bytes)?;

        if (flags & node_flags::SABER) != 0 {
            let saber = read_saber_extra(bytes, current_offset + MESH_EXTRA_SIZE, mesh)?;
            MdlNodeData::Saber(saber)
        } else if (flags & node_flags::AABB) != 0 {
            let aabb = read_aabb_extra(bytes, current_offset + MESH_EXTRA_SIZE, mesh)?;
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
        for i in 0..child_count {
            let ptr_loc = child_offset_ptr + (i * 4);
            let child_ptr =
                crate::binary::checked_to_usize(read_u32(bytes, ptr_loc)?, "child_ptr")?;
            let child_node = read_node(bytes, child_ptr, names, mdx_bytes, Some(node_id as u16))?;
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
        controllers,
        header_padding_02,
        header_padding_06,
    })
}

fn read_mesh_header(
    bytes: &[u8],
    offset: usize,
    mdx_bytes: Option<&[u8]>,
) -> Result<MdlMesh, MdlError> {
    use super::types::MdlFace;

    // Full mesh extra header is 332 bytes (MdlNodeTriMesh 0x50..0x19C).
    check_slice_in_bounds(bytes, offset, MESH_EXTRA_SIZE, "mesh_header")?;

    // Store raw mesh header for roundtrip fidelity (reserved field rule).
    // This preserves fields we don't actively use: bounding box, colors,
    // texture names, UV parameters, and internal array headers.
    let mesh_header_raw = bytes[offset..offset + MESH_EXTRA_SIZE].to_vec();

    let face_offset = crate::binary::checked_to_usize(
        read_u32(bytes, offset + mesh_offsets::FACE_ARRAY_OFFSET)?,
        "face_offset",
    )?;
    let face_count = read_u32(bytes, offset + mesh_offsets::FACE_COUNT)? as usize;

    // Vertex info from Ghidra-verified offsets.
    let vertex_count = read_u16(bytes, offset + mesh_offsets::VERTEX_COUNT)? as usize;
    let mdx_data_offset = read_u32(bytes, offset + mesh_offsets::MDX_OFFSET)? as usize;
    let vertex_stride = read_u32(bytes, offset + mesh_offsets::VERTEX_STRUCT_SIZE)?;

    // Render/shadow flags from Ghidra-verified offsets.
    let render = read_u8(bytes, offset + mesh_offsets::RENDER)? != 0;
    let shadow = read_u8(bytes, offset + mesh_offsets::SHADOW)? != 0;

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

    // Read per-attribute byte offsets from mesh header (+0x104..+0x120).
    // Each is an i32; value -1 (0xFFFFFFFF) means not present.
    let pos_attr_off = read_u32(bytes, offset + mesh_offsets::MDX_POSITION_OFFSET)? as i32;
    let norm_attr_off = read_u32(bytes, offset + mesh_offsets::MDX_NORMAL_OFFSET)? as i32;
    let color_attr_off = read_u32(bytes, offset + mesh_offsets::MDX_COLOR_OFFSET)? as i32;
    let uv1_attr_off = read_u32(bytes, offset + mesh_offsets::MDX_UV1_OFFSET)? as i32;
    let uv2_attr_off = read_u32(bytes, offset + mesh_offsets::MDX_UV2_OFFSET)? as i32;
    let uv3_attr_off = read_u32(bytes, offset + mesh_offsets::MDX_UV3_OFFSET)? as i32;
    let uv4_attr_off = read_u32(bytes, offset + mesh_offsets::MDX_UV4_OFFSET)? as i32;
    let tangent_attr_off = read_u32(bytes, offset + mesh_offsets::MDX_TANGENT_SPACE_OFFSET)? as i32;

    // Read vertex attributes from MDX if available.
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut vertex_colors = Vec::new();
    let mut uv1 = Vec::new();
    let mut uv2 = Vec::new();
    let mut uv3 = Vec::new();
    let mut uv4 = Vec::new();
    let mut tangent_space = Vec::new();

    if let Some(mdx) = mdx_bytes {
        if vertex_count > 0 && vertex_stride > 0 {
            let stride = vertex_stride as usize;

            for i in 0..vertex_count {
                let base = mdx_data_offset + (i * stride);
                if base + stride > mdx.len() {
                    crate::trace_warn!(
                        vertex_index = i,
                        base,
                        stride,
                        mdx_len = mdx.len(),
                        "MDX vertex data truncated"
                    );
                    break;
                }

                // Position (3×f32 = 12 bytes)
                if pos_attr_off >= 0 {
                    let o = base + pos_attr_off as usize;
                    positions.push([
                        read_f32(mdx, o)?,
                        read_f32(mdx, o + 4)?,
                        read_f32(mdx, o + 8)?,
                    ]);
                }

                // Normal (3×f32 = 12 bytes)
                if norm_attr_off >= 0 {
                    let o = base + norm_attr_off as usize;
                    normals.push([
                        read_f32(mdx, o)?,
                        read_f32(mdx, o + 4)?,
                        read_f32(mdx, o + 8)?,
                    ]);
                }

                // Vertex color (4×u8 = 4 bytes)
                if color_attr_off >= 0 {
                    let o = base + color_attr_off as usize;
                    vertex_colors.push([
                        read_u8(mdx, o)?,
                        read_u8(mdx, o + 1)?,
                        read_u8(mdx, o + 2)?,
                        read_u8(mdx, o + 3)?,
                    ]);
                }

                // UV1 (2×f32 = 8 bytes)
                if uv1_attr_off >= 0 {
                    let o = base + uv1_attr_off as usize;
                    uv1.push([read_f32(mdx, o)?, read_f32(mdx, o + 4)?]);
                }

                // UV2 (2×f32 = 8 bytes)
                if uv2_attr_off >= 0 {
                    let o = base + uv2_attr_off as usize;
                    uv2.push([read_f32(mdx, o)?, read_f32(mdx, o + 4)?]);
                }

                // UV3 (2×f32 = 8 bytes)
                if uv3_attr_off >= 0 {
                    let o = base + uv3_attr_off as usize;
                    uv3.push([read_f32(mdx, o)?, read_f32(mdx, o + 4)?]);
                }

                // UV4 (2×f32 = 8 bytes)
                if uv4_attr_off >= 0 {
                    let o = base + uv4_attr_off as usize;
                    uv4.push([read_f32(mdx, o)?, read_f32(mdx, o + 4)?]);
                }

                // Tangent space (3×3×f32 = 36 bytes)
                if tangent_attr_off >= 0 {
                    let o = base + tangent_attr_off as usize;
                    tangent_space.push([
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
        }
    }

    Ok(MdlMesh {
        mesh_header_raw,
        positions,
        normals,
        vertex_colors,
        uv1,
        uv2,
        uv3,
        uv4,
        tangent_space,
        faces,
        vertex_count: vertex_count as u16,
        render,
        shadow,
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

/// Reads a Light node header (92 extra bytes after the base node header).
///
/// Scalar fields are parsed into typed fields. Array headers (5 × 12 bytes)
/// are preserved as raw bytes since they contain file-relative pointers.
/// See `docs/notes/evidence_log.md` §Non-Mesh Node Type Structs.
fn read_light_header(bytes: &[u8], offset: usize) -> Result<MdlLight, MdlError> {
    check_slice_in_bounds(bytes, offset, LIGHT_EXTRA_SIZE, "light_header")?;

    let flareradius = read_f32(bytes, offset)?;

    // Copy raw array headers (60 bytes at +0x04..+0x40)
    let mut flare_arrays_raw = [0u8; 60];
    flare_arrays_raw.copy_from_slice(&bytes[offset + 4..offset + 64]);

    let priority = read_u32(bytes, offset + 0x40)? as i32;
    let num_dynamic_types = read_u32(bytes, offset + 0x44)? as i32;
    let affectdynamic = read_u32(bytes, offset + 0x48)? as i32;
    let shadow = read_u32(bytes, offset + 0x4C)? as i32;
    let ambientonly = read_u32(bytes, offset + 0x50)? as i32;
    let generateflare = read_u32(bytes, offset + 0x54)? as i32;
    let fading_light = read_u32(bytes, offset + 0x58)? as i32;

    Ok(MdlLight {
        flareradius,
        flare_arrays_raw,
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
/// Parses the constraint array (per-vertex floats) and three inline physics
/// parameters. The raw 28-byte header is preserved for roundtrip fidelity.
///
/// See `docs/notes/evidence_log.md` §Mesh Subtype Structs.
fn read_dangly_extra(bytes: &[u8], offset: usize, mesh: MdlMesh) -> Result<MdlDangly, MdlError> {
    check_slice_in_bounds(bytes, offset, DANGLY_EXTRA_SIZE, "dangly_extra")?;

    // Preserve raw header for roundtrip (contains CExoArrayList and data pointer).
    let dangly_header_raw = bytes[offset..offset + DANGLY_EXTRA_SIZE].to_vec();

    // CExoArrayList<float> at +0x00: ptr, count, alloc
    let constraints_ptr = crate::binary::checked_to_usize(
        read_u32(bytes, offset + dangly_offsets::CONSTRAINTS_PTR)?,
        "dangly_constraints_ptr",
    )?;
    let constraints_count = read_u32(bytes, offset + dangly_offsets::CONSTRAINTS_COUNT)? as usize;

    let displacement = read_f32(bytes, offset + dangly_offsets::DISPLACEMENT)?;
    let tightness = read_f32(bytes, offset + dangly_offsets::TIGHTNESS)?;
    let period = read_f32(bytes, offset + dangly_offsets::PERIOD)?;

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

    Ok(MdlDangly {
        mesh,
        constraints,
        displacement,
        tightness,
        period,
        dangly_header_raw,
    })
}

/// Reads Skin extension fields (100 extra bytes after the TriMesh header).
///
/// Parses three CExoArrayList arrays:
/// - `qbone_ref_inv`: inverse bind rotations (Quaternion = 4 × f32 each)
/// - `tbone_ref_inv`: inverse bind translations (Vector = 3 × f32 each)
/// - `bone_constant_indices`: bone index mapping (i32 each)
///
/// The raw 100-byte header is preserved for roundtrip fidelity (includes
/// the weights CExoArrayList, bone_weight_data pointer, and reserved regions
/// that we don't actively parse yet).
///
/// See `docs/notes/evidence_log.md` §Mesh Subtype Structs.
fn read_skin_extra(bytes: &[u8], offset: usize, mesh: MdlMesh) -> Result<MdlSkin, MdlError> {
    check_slice_in_bounds(bytes, offset, SKIN_EXTRA_SIZE, "skin_extra")?;

    // Preserve raw header for roundtrip (contains weights CExoArrayList,
    // bone_weight_data pointer, and reserved regions).
    let skin_header_raw = bytes[offset..offset + SKIN_EXTRA_SIZE].to_vec();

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

    Ok(MdlSkin {
        mesh,
        qbone_ref_inv,
        tbone_ref_inv,
        bone_constant_indices,
        skin_header_raw,
    })
}

/// Reads AnimMesh extension fields (56 extra bytes after the TriMesh header).
///
/// Parses one inline scalar (`sample_period`) and two CExoArrayList arrays:
/// - `anim_verts`: animated vertex positions (Vector = 3 × f32 each)
/// - `anim_t_verts`: animated texture coordinates (Vector = 3 × f32 each)
///
/// The raw 56-byte header is preserved for roundtrip fidelity (includes
/// three unnamed data pointers with size guards at +0x1C..+0x37).
///
/// See `docs/notes/evidence_log.md` §Mesh Subtype Structs.
fn read_anim_mesh_extra(
    bytes: &[u8],
    offset: usize,
    mesh: MdlMesh,
) -> Result<MdlAnimMesh, MdlError> {
    check_slice_in_bounds(bytes, offset, ANIM_MESH_EXTRA_SIZE, "anim_mesh_extra")?;

    // Preserve raw header for roundtrip (contains unnamed data pointers and padding).
    let anim_header_raw = bytes[offset..offset + ANIM_MESH_EXTRA_SIZE].to_vec();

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

    Ok(MdlAnimMesh {
        mesh,
        sample_period,
        anim_verts,
        anim_t_verts,
        anim_header_raw,
    })
}

/// Reads AABB extension fields (4 extra bytes after the TriMesh header).
///
/// The 4-byte extra header contains a single pointer to the AABB binary
/// search tree root. Tree parsing requires recursive pointer walking and
/// is deferred to a future implementation — the raw header is preserved
/// for roundtrip fidelity.
///
/// See `docs/notes/evidence_log.md` §Mesh Subtype Structs.
fn read_aabb_extra(bytes: &[u8], offset: usize, mesh: MdlMesh) -> Result<MdlAabb, MdlError> {
    check_slice_in_bounds(bytes, offset, AABB_EXTRA_SIZE, "aabb_extra")?;

    let aabb_header_raw = bytes[offset..offset + AABB_EXTRA_SIZE].to_vec();

    Ok(MdlAabb {
        mesh,
        aabb_header_raw,
    })
}

/// Reads Saber extension fields (20 extra bytes after the TriMesh header).
///
/// The 20-byte extra header contains 3 relocated data pointers and 2 runtime
/// GL pool IDs. All fields are preserved as raw bytes — the data pointers
/// contain file-relative offsets and the GL pool IDs are runtime-only values.
///
/// See `docs/notes/evidence_log.md` §Mesh Subtype Structs.
fn read_saber_extra(bytes: &[u8], offset: usize, mesh: MdlMesh) -> Result<MdlSaber, MdlError> {
    check_slice_in_bounds(bytes, offset, SABER_EXTRA_SIZE, "saber_extra")?;

    let saber_header_raw = bytes[offset..offset + SABER_EXTRA_SIZE].to_vec();

    Ok(MdlSaber {
        mesh,
        saber_header_raw,
    })
}
