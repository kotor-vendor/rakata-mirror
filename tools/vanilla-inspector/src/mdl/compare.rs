//! MDL comparison and diff utilities for roundtrip validation.

use rakata_formats::{Mdl, MdlController, MdlNode, MdlNodeData};

// ---------------------------------------------------------------------------
// Bitwise float equality helpers
// ---------------------------------------------------------------------------

fn f32_bitwise_eq(a: f32, b: f32) -> bool {
    a.to_bits() == b.to_bits()
}

fn f32_arr3_bitwise_eq(a: &[f32; 3], b: &[f32; 3]) -> bool {
    a[0].to_bits() == b[0].to_bits()
        && a[1].to_bits() == b[1].to_bits()
        && a[2].to_bits() == b[2].to_bits()
}

fn f32_arr4_bitwise_eq(a: &[f32; 4], b: &[f32; 4]) -> bool {
    a.iter()
        .zip(b.iter())
        .all(|(x, y)| x.to_bits() == y.to_bits())
}

fn f32_vec_bitwise_eq(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(x, y)| x.to_bits() == y.to_bits())
}

fn f32_arr3_slice_bitwise_eq(a: &[[f32; 3]], b: &[[f32; 3]]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(x, y)| f32_arr3_bitwise_eq(x, y))
}

fn f32_arr2_slice_bitwise_eq(a: &[[f32; 2]], b: &[[f32; 2]]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(x, y)| x[0].to_bits() == y[0].to_bits() && x[1].to_bits() == y[1].to_bits())
}

fn tangent_space_bitwise_eq(a: &[[[f32; 3]; 3]], b: &[[[f32; 3]; 3]]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b.iter()).all(|(x, y)| {
            f32_arr3_bitwise_eq(&x[0], &y[0])
                && f32_arr3_bitwise_eq(&x[1], &y[1])
                && f32_arr3_bitwise_eq(&x[2], &y[2])
        })
}

fn controller_bitwise_eq(a: &MdlController, b: &MdlController) -> bool {
    a.controller_type == b.controller_type
        && a.key_unknown_04 == b.key_unknown_04
        && a.key_unknown_0d == b.key_unknown_0d
        && a.keys.len() == b.keys.len()
        && a.keys.iter().zip(b.keys.iter()).all(|(ka, kb)| {
            f32_bitwise_eq(ka.time, kb.time) && f32_vec_bitwise_eq(&ka.values, &kb.values)
        })
}

// ---------------------------------------------------------------------------
// Byte-level diff summary
// ---------------------------------------------------------------------------

/// Print a summary of byte-level differences between two byte slices.
pub fn print_byte_diff_summary(label: &str, original: &[u8], written: &[u8], max_rows: usize) {
    if original == written {
        println!("{}: byte-exact", label);
        return;
    }

    let min_len = original.len().min(written.len());
    let mut diffs = Vec::new();
    for i in 0..min_len {
        if original[i] != written[i] {
            diffs.push((i, original[i], written[i]));
            if diffs.len() >= max_rows {
                break;
            }
        }
    }
    let first_mismatch = original
        .iter()
        .zip(written.iter())
        .position(|(a, b)| a != b)
        .unwrap_or(min_len);
    let total_mismatch = original
        .iter()
        .zip(written.iter())
        .filter(|(a, b)| a != b)
        .count()
        + original.len().abs_diff(written.len());

    println!(
        "{}: mismatch (orig={}, written={}, total differing bytes including size delta={})",
        label,
        original.len(),
        written.len(),
        total_mismatch
    );
    println!("{}: first mismatch at offset 0x{:X}", label, first_mismatch);
    for (idx, (off, a, b)) in diffs.iter().enumerate() {
        println!(
            "  [{}] +0x{:X}: orig=0x{:02X} written=0x{:02X}",
            idx, off, a, b
        );
    }
    if original.len() != written.len() {
        println!(
            "{}: length delta = {} bytes",
            label,
            isize::try_from(written.len()).expect("len fits in isize")
                - isize::try_from(original.len()).expect("len fits in isize")
        );
    }
}

// ---------------------------------------------------------------------------
// Structural MDL diff (returns description of first difference)
// ---------------------------------------------------------------------------

/// Walk two Mdl trees and return a string describing the first difference found.
pub fn describe_mdl_diff(a: &Mdl, b: &Mdl) -> String {
    if a.supermodel_name != b.supermodel_name {
        return format!(
            "supermodel_name: {:?} vs {:?}",
            a.supermodel_name, b.supermodel_name
        );
    }
    if a.node_count != b.node_count {
        return format!("node_count: {} vs {}", a.node_count, b.node_count);
    }
    if a.classification != b.classification {
        return format!(
            "classification: {} vs {}",
            a.classification, b.classification
        );
    }
    if a.anim_root_node != b.anim_root_node {
        return format!(
            "anim_root_node: {:?} vs {:?}",
            a.anim_root_node, b.anim_root_node
        );
    }
    describe_node_diff(&a.root_node, &b.root_node, "root")
}

fn describe_node_diff(a: &MdlNode, b: &MdlNode, path: &str) -> String {
    if a.name != b.name {
        return format!("{}: name {:?} vs {:?}", path, a.name, b.name);
    }
    // Skip parent_index comparison: it's a derived property of flat node
    // serialization order. The original binary may store nodes in a different
    // order (breadth-first, etc.) than our depth-first writer. The tree
    // structure is the canonical representation and is verified by the
    // recursive child comparison below.
    if !f32_arr3_bitwise_eq(&a.position, &b.position) {
        return format!("{}: position {:?} vs {:?}", path, a.position, b.position);
    }
    if !f32_arr4_bitwise_eq(&a.rotation, &b.rotation) {
        return format!("{}: rotation {:?} vs {:?}", path, a.rotation, b.rotation);
    }
    if a.header_padding_02 != b.header_padding_02 {
        return format!(
            "{}: header_padding_02 {:?} vs {:?}",
            path, a.header_padding_02, b.header_padding_02
        );
    }
    if a.header_padding_06 != b.header_padding_06 {
        return format!(
            "{}: header_padding_06 {:?} vs {:?}",
            path, a.header_padding_06, b.header_padding_06
        );
    }
    if a.controllers.len() != b.controllers.len() {
        return format!(
            "{}: controllers count {} vs {}",
            path,
            a.controllers.len(),
            b.controllers.len()
        );
    }
    for (i, (ca, cb)) in a.controllers.iter().zip(b.controllers.iter()).enumerate() {
        if !controller_bitwise_eq(ca, cb) {
            return format!("{}: controller[{}] differs", path, i);
        }
    }
    if std::mem::discriminant(&a.node_data) != std::mem::discriminant(&b.node_data) {
        return format!("{}: node_data variant differs", path);
    }
    // Compare mesh data if present
    if let (Some(ma), Some(mb)) = (a.node_data.mesh(), b.node_data.mesh()) {
        if ma.vertex_count != mb.vertex_count {
            return format!(
                "{}: vertex_count {} vs {}",
                path, ma.vertex_count, mb.vertex_count
            );
        }
        if ma.render != mb.render {
            return format!("{}: render {:?} vs {:?}", path, ma.render, mb.render);
        }
        if ma.shadow != mb.shadow {
            return format!("{}: shadow {:?} vs {:?}", path, ma.shadow, mb.shadow);
        }
        if ma.faces.len() != mb.faces.len() {
            return format!(
                "{}: faces count {} vs {}",
                path,
                ma.faces.len(),
                mb.faces.len()
            );
        }
        for (i, (fa, fb)) in ma.faces.iter().zip(mb.faces.iter()).enumerate() {
            if !f32_arr3_bitwise_eq(&fa.plane_normal, &fb.plane_normal)
                || !f32_bitwise_eq(fa.plane_distance, fb.plane_distance)
                || fa.surface_id != fb.surface_id
                || fa.adjacent != fb.adjacent
                || fa.vertex_indices != fb.vertex_indices
            {
                return format!(
                    "{}: face[{}] differs: normal {:?}/{:?} dist {:?}/{:?} surf {}/{} adj {:?}/{:?} verts {:?}/{:?}",
                    path, i,
                    fa.plane_normal, fb.plane_normal,
                    fa.plane_distance, fb.plane_distance,
                    fa.surface_id, fb.surface_id,
                    fa.adjacent, fb.adjacent,
                    fa.vertex_indices, fb.vertex_indices,
                );
            }
        }
        if ma.positions.len() != mb.positions.len() {
            return format!(
                "{}: positions count {} vs {}",
                path,
                ma.positions.len(),
                mb.positions.len()
            );
        }
        if !f32_arr3_slice_bitwise_eq(&ma.positions, &mb.positions) {
            for (i, (pa, pb)) in ma.positions.iter().zip(mb.positions.iter()).enumerate() {
                if !f32_arr3_bitwise_eq(pa, pb) {
                    return format!(
                        "{}: positions[{}] {:?} vs {:?} (of {}/{})",
                        path,
                        i,
                        pa,
                        pb,
                        ma.positions.len(),
                        mb.positions.len()
                    );
                }
            }
            return format!("{}: positions content differs (length mismatch?)", path);
        }
        if ma.normals.len() != mb.normals.len() {
            return format!(
                "{}: normals count {} vs {}",
                path,
                ma.normals.len(),
                mb.normals.len()
            );
        }
        if !f32_arr3_slice_bitwise_eq(&ma.normals, &mb.normals) {
            for (i, (na, nb)) in ma.normals.iter().zip(mb.normals.iter()).enumerate() {
                if !f32_arr3_bitwise_eq(na, nb) {
                    return format!(
                        "{}: normals[{}] {:?} vs {:?} (of {}/{})",
                        path,
                        i,
                        na,
                        nb,
                        ma.normals.len(),
                        mb.normals.len()
                    );
                }
            }
            return format!("{}: normals content differs (length mismatch?)", path);
        }
        if !f32_arr2_slice_bitwise_eq(&ma.uv1, &mb.uv1) {
            return format!("{}: uv1 differ", path);
        }
        if !f32_arr2_slice_bitwise_eq(&ma.uv2, &mb.uv2) {
            return format!("{}: uv2 differ", path);
        }
        if ma.vertex_colors != mb.vertex_colors {
            return format!("{}: vertex_colors differ", path);
        }
        if !tangent_space_bitwise_eq(&ma.tangent_space, &mb.tangent_space) {
            return format!("{}: tangent_space differ", path);
        }
        if !f32_arr3_bitwise_eq(&ma.bounding_min, &mb.bounding_min) {
            return format!("{}: bounding_min differs", path);
        }
        if !f32_arr3_bitwise_eq(&ma.bounding_max, &mb.bounding_max) {
            return format!("{}: bounding_max differs", path);
        }
        if !f32_bitwise_eq(ma.bsphere_radius, mb.bsphere_radius) {
            return format!("{}: bsphere_radius differs", path);
        }
        if !f32_arr3_bitwise_eq(&ma.bsphere_center, &mb.bsphere_center) {
            return format!("{}: bsphere_center differs", path);
        }
        if !f32_arr3_bitwise_eq(&ma.diffuse_color, &mb.diffuse_color) {
            return format!("{}: diffuse_color differs", path);
        }
        if !f32_arr3_bitwise_eq(&ma.ambient_color, &mb.ambient_color) {
            return format!("{}: ambient_color differs", path);
        }
        if ma.transparency_hint != mb.transparency_hint {
            return format!(
                "{}: transparency_hint {} vs {}",
                path, ma.transparency_hint, mb.transparency_hint
            );
        }
        if ma.texture_0 != mb.texture_0 {
            return format!(
                "{}: texture_0 {:?} vs {:?}",
                path, ma.texture_0, mb.texture_0
            );
        }
        if ma.texture_1 != mb.texture_1 {
            return format!(
                "{}: texture_1 {:?} vs {:?}",
                path, ma.texture_1, mb.texture_1
            );
        }
        if ma.animate_uv != mb.animate_uv {
            return format!(
                "{}: animate_uv {} vs {}",
                path, ma.animate_uv, mb.animate_uv
            );
        }
        if !f32_bitwise_eq(ma.uv_direction_x, mb.uv_direction_x) {
            return format!("{}: uv_direction_x differs", path);
        }
        if !f32_bitwise_eq(ma.uv_direction_y, mb.uv_direction_y) {
            return format!("{}: uv_direction_y differs", path);
        }
        if !f32_bitwise_eq(ma.uv_jitter, mb.uv_jitter) {
            return format!("{}: uv_jitter differs", path);
        }
        if !f32_bitwise_eq(ma.uv_jitter_speed, mb.uv_jitter_speed) {
            return format!("{}: uv_jitter_speed differs", path);
        }
        if ma.texture_channel_count != mb.texture_channel_count {
            return format!(
                "{}: texture_channel_count {} vs {}",
                path, ma.texture_channel_count, mb.texture_channel_count
            );
        }
        if ma.light_mapped != mb.light_mapped {
            return format!(
                "{}: light_mapped {} vs {}",
                path, ma.light_mapped, mb.light_mapped
            );
        }
        if ma.rotate_texture != mb.rotate_texture {
            return format!(
                "{}: rotate_texture {} vs {}",
                path, ma.rotate_texture, mb.rotate_texture
            );
        }
        if ma.is_background_geometry != mb.is_background_geometry {
            return format!(
                "{}: is_background_geometry {} vs {}",
                path, ma.is_background_geometry, mb.is_background_geometry
            );
        }
        if ma.beaming != mb.beaming {
            return format!("{}: beaming {} vs {}", path, ma.beaming, mb.beaming);
        }
        if !f32_bitwise_eq(ma.total_surface_area, mb.total_surface_area) {
            return format!("{}: total_surface_area differs", path);
        }
    }
    // Compare subtype-specific raw headers
    if let (MdlNodeData::Skin(sa), MdlNodeData::Skin(sb)) = (&a.node_data, &b.node_data) {
        if sa.mdx_bone_weights_offset != sb.mdx_bone_weights_offset {
            return format!("{}: mdx_bone_weights_offset differs", path);
        }
        if sa.mdx_bone_indices_offset != sb.mdx_bone_indices_offset {
            return format!("{}: mdx_bone_indices_offset differs", path);
        }
        if sa.bonemap != sb.bonemap {
            return format!("{}: bonemap differs", path);
        }
        if sa.qbone_ref_inv.len() != sb.qbone_ref_inv.len()
            || !sa
                .qbone_ref_inv
                .iter()
                .zip(sb.qbone_ref_inv.iter())
                .all(|(a, b)| f32_arr4_bitwise_eq(a, b))
        {
            return format!("{}: qbone_ref_inv differs", path);
        }
        if !f32_arr3_slice_bitwise_eq(&sa.tbone_ref_inv, &sb.tbone_ref_inv) {
            return format!("{}: tbone_ref_inv differs", path);
        }
        if sa.bone_constant_indices != sb.bone_constant_indices {
            return format!("{}: bone_constant_indices differs", path);
        }
        if sa.bone_node_numbers != sb.bone_node_numbers {
            return format!("{}: bone_node_numbers differs", path);
        }
    }
    if let (MdlNodeData::Dangly(da), MdlNodeData::Dangly(db)) = (&a.node_data, &b.node_data) {
        if !f32_bitwise_eq(da.displacement, db.displacement) {
            return format!("{}: dangly displacement differs", path);
        }
        if !f32_bitwise_eq(da.tightness, db.tightness) {
            return format!("{}: dangly tightness differs", path);
        }
        if !f32_bitwise_eq(da.period, db.period) {
            return format!("{}: dangly period differs", path);
        }
        if !f32_arr3_slice_bitwise_eq(&da.dangly_vertices, &db.dangly_vertices) {
            return format!("{}: dangly_vertices differ", path);
        }
        if !f32_vec_bitwise_eq(&da.constraints, &db.constraints) {
            return format!("{}: constraints differ", path);
        }
    }
    if let (MdlNodeData::AnimMesh(aa), MdlNodeData::AnimMesh(ab)) = (&a.node_data, &b.node_data) {
        if aa.data_ptr_1 != ab.data_ptr_1
            || aa.data_count_1 != ab.data_count_1
            || aa.padding_24 != ab.padding_24
            || aa.anim_vertices_ptr != ab.anim_vertices_ptr
            || aa.anim_tex_vertices_ptr != ab.anim_tex_vertices_ptr
            || aa.anim_vertices_count != ab.anim_vertices_count
            || aa.anim_tex_vertices_count != ab.anim_tex_vertices_count
        {
            return format!("{}: anim runtime fields differ", path);
        }
    }
    if let (MdlNodeData::Aabb(aa), MdlNodeData::Aabb(ab)) = (&a.node_data, &b.node_data) {
        if aa.aabb_tree != ab.aabb_tree {
            return format!("{}: aabb_tree differs", path);
        }
    }
    if let (MdlNodeData::Saber(sa), MdlNodeData::Saber(sb)) = (&a.node_data, &b.node_data) {
        if sa.saber_verts != sb.saber_verts
            || sa.saber_uvs != sb.saber_uvs
            || sa.saber_normals != sb.saber_normals
            || sa.gl_pool_vert != sb.gl_pool_vert
            || sa.gl_pool_index != sb.gl_pool_index
        {
            return format!("{}: saber fields differ", path);
        }
    }
    // Recurse children
    if a.children.len() != b.children.len() {
        return format!(
            "{}: children count {} vs {}",
            path,
            a.children.len(),
            b.children.len()
        );
    }
    for (ca, cb) in a.children.iter().zip(b.children.iter()) {
        let child_path = format!("{}/{}", path, ca.name);
        let diff = describe_node_diff(ca, cb, &child_path);
        if diff != "identical" {
            return diff;
        }
    }
    "identical".to_string()
}

// ---------------------------------------------------------------------------
// ASCII roundtrip structural comparison
// ---------------------------------------------------------------------------

/// Compare two Mdl trees structurally for ASCII roundtrip validation.
pub fn compare_roundtrip(original: &Mdl, roundtripped: &Mdl) -> Result<(), String> {
    if original.root_node.name != roundtripped.root_node.name {
        return Err(format!(
            "root name: {} vs {}",
            original.root_node.name, roundtripped.root_node.name
        ));
    }
    if original.supermodel_name != roundtripped.supermodel_name {
        return Err(format!(
            "supermodel: {} vs {}",
            original.supermodel_name, roundtripped.supermodel_name
        ));
    }
    if original.classification != roundtripped.classification {
        return Err(format!(
            "classification: {} vs {}",
            original.classification, roundtripped.classification
        ));
    }
    if original.animations.len() != roundtripped.animations.len() {
        return Err(format!(
            "anim count: {} vs {}",
            original.animations.len(),
            roundtripped.animations.len()
        ));
    }

    compare_node_tree(&original.root_node, &roundtripped.root_node, "root")
}

fn compare_node_tree(a: &MdlNode, b: &MdlNode, path: &str) -> Result<(), String> {
    if a.name != b.name {
        return Err(format!("{path}: name {} vs {}", a.name, b.name));
    }
    if std::mem::discriminant(&a.node_data) != std::mem::discriminant(&b.node_data) {
        return Err(format!("{path}: node type mismatch"));
    }
    if let (Some(ma), Some(mb)) = (a.node_data.mesh(), b.node_data.mesh()) {
        if ma.positions.len() != mb.positions.len() {
            return Err(format!(
                "{path}: verts {} vs {}",
                ma.positions.len(),
                mb.positions.len()
            ));
        }
        if ma.faces.len() != mb.faces.len() {
            return Err(format!(
                "{path}: faces {} vs {}",
                ma.faces.len(),
                mb.faces.len()
            ));
        }
    }
    if a.children.len() != b.children.len() {
        return Err(format!(
            "{path}: children {} vs {}",
            a.children.len(),
            b.children.len()
        ));
    }
    for (ca, cb) in a.children.iter().zip(b.children.iter()) {
        compare_node_tree(ca, cb, &format!("{path}/{}", ca.name))?;
    }
    Ok(())
}
