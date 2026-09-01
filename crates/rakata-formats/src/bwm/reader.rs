//! BWM binary reader.

use std::io::Read;

use super::{
    binary, checked_mul, Bwm, BwmAabbNode, BwmAdjacency, BwmBinaryError, BwmEdge, BwmFace,
    BwmTypeCode, BwmVec3, AABB_ENTRY_SIZE, ADJACENCY_ENTRY_SIZE, BWM_MAGIC, BWM_VERSION_V10,
    DISTANCE_ENTRY_SIZE, EDGE_ENTRY_SIZE, FACE_INDEX_ENTRY_SIZE, FILE_HEADER_SIZE,
    MATERIAL_ENTRY_SIZE, NORMAL_ENTRY_SIZE, PERIMETER_ENTRY_SIZE, VERTEX_ENTRY_SIZE,
};

/// Reads BWM data from a reader.
///
/// # Errors
///
/// [`BwmBinaryError::Io`] when the stream will not read to end, and whatever
/// [`read_bwm_from_bytes`] reports for the bytes it collected.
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
///
/// # Errors
///
/// [`BwmBinaryError::InvalidMagic`] and [`BwmBinaryError::InvalidVersion`] for
/// a header that is not a BWM of a supported version,
/// [`BwmBinaryError::InvalidHeader`] when a section's offset and count run
/// past the end of `bytes`, and [`BwmBinaryError::InvalidData`] when the
/// sections read and do not describe a walkmesh.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_bwm_from_bytes(bytes: &[u8]) -> Result<Bwm, BwmBinaryError> {
    if bytes.len() < FILE_HEADER_SIZE {
        return Err(BwmBinaryError::InvalidHeader(
            "file smaller than BWM header".into(),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bwm::{write_bwm_to_vec, BwmType};

    const TEST_WOK: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.wok"
    ));
    const TOOLSET_WOK: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/zio006j.wok"
    ));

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
    fn parses_wok_fixture() {
        let bwm = read_bwm_from_bytes(TEST_WOK).expect("fixture should parse");
        assert_eq!(bwm.walkmesh_type.known(), Some(BwmType::AreaModel));
        assert_eq!(bwm.vertices.len(), 6);
        assert_eq!(bwm.faces.len(), 4);
        assert!(!bwm.aabb_nodes.is_empty());
    }

    #[test]
    fn parses_toolset_wok_fixture() {
        let bwm = read_bwm_from_bytes(TOOLSET_WOK).expect("fixture should parse");
        assert_eq!(bwm.walkmesh_type.known(), Some(BwmType::AreaModel));
        assert_eq!(bwm.vertices.len(), 4);
        assert_eq!(bwm.faces.len(), 2);
    }

    #[test]
    fn read_write_roundtrip_preserves_fixture_semantics() {
        let parsed = read_bwm_from_bytes(TEST_WOK).expect("fixture should parse");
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
        use crate::binary::{DecodeBinary, EncodeBinary};
        let bwm = synthetic_bwm();
        let bytes = bwm.encode_binary().expect("encode");
        let decoded = Bwm::decode_binary(&bytes).expect("decode");
        assert_eq!(decoded, bwm);
    }
}
