//! BWM binary writer.

use std::io::{Cursor, Write};

use super::{
    binary::{write_f32, write_i32, write_u32},
    checked_add, checked_mul, usize_to_u32, Bwm, BwmBinaryError, BwmVec3, AABB_ENTRY_SIZE,
    ADJACENCY_ENTRY_SIZE, BWM_MAGIC, BWM_VERSION_V10, DISTANCE_ENTRY_SIZE, EDGE_ENTRY_SIZE,
    FACE_INDEX_ENTRY_SIZE, FILE_HEADER_SIZE, MATERIAL_ENTRY_SIZE, NORMAL_ENTRY_SIZE,
    VERTEX_ENTRY_SIZE,
};

/// Writes BWM data to a writer.
///
/// # Errors
///
/// [`BwmBinaryError::InvalidData`] when a face names a vertex index past the
/// end of the vertex list, checked for every face before anything is written,
/// and [`BwmBinaryError::ValueOverflow`] when a section count or the size it
/// implies will not fit the `u32` the header gives it. [`BwmBinaryError::Io`]
/// comes from the writer and can leave a partial file.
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
            let vertex_index = crate::binary::checked_to_usize(*vertex_index, "face_vertex_index")?;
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
        write_i32(writer, adjacency.edge_refs[0])?;
        write_i32(writer, adjacency.edge_refs[1])?;
        write_i32(writer, adjacency.edge_refs[2])?;
    }
    for edge in &bwm.edges {
        write_i32(writer, edge.edge_index)?;
        write_i32(writer, edge.transition)?;
    }
    for perimeter in &bwm.perimeters {
        write_u32(writer, *perimeter)?;
    }

    Ok(())
}

/// Serializes BWM data to a byte vector.
///
/// # Errors
///
/// [`BwmBinaryError::InvalidData`] and [`BwmBinaryError::ValueOverflow`] on
/// the terms [`write_bwm`] gives. The `Vec` target has no I/O to fail at.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(bwm)))]
pub fn write_bwm_to_vec(bwm: &Bwm) -> Result<Vec<u8>, BwmBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_bwm(&mut cursor, bwm)?;
    Ok(cursor.into_inner())
}

fn write_vec3<W: Write>(writer: &mut W, value: BwmVec3) -> Result<(), BwmBinaryError> {
    write_f32(writer, value.x)?;
    write_f32(writer, value.y)?;
    write_f32(writer, value.z)?;
    Ok(())
}
