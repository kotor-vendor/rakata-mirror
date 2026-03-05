//! `mdl inspect` -- roundtrip a single model and show byte-level diff.

use std::fs;
use std::path::Path;

use rakata_core::ResourceType;
use rakata_extract::GameResources;
use rakata_formats::{
    read_mdl_from_bytes, write_mdl_with_mdx_to_vec, MdlNode, MdlNodeData,
};

use crate::mdl::compare;

/// Roundtrip a single model and show byte-level diff.
pub fn run(game_dir: &Path, resref: &str, output_dir: Option<&Path>) {
    let game = match GameResources::open(game_dir) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("Failed to open game directory: {}", e);
            std::process::exit(1);
        }
    };

    let target = resref.to_lowercase();

    let (mdl_data, mdx_data, source) = match game
        .find_pair(&target, ResourceType::Mdl, ResourceType::Mdx)
    {
        Ok(Some(result)) => result,
        Ok(None) => {
            eprintln!("Model '{}' not found", resref);
            std::process::exit(1);
        }
        Err(e) => {
            eprintln!("Error searching archives: {}", e);
            std::process::exit(1);
        }
    };

    println!("Source: {}", source);
    println!(
        "Original sizes: mdl={} mdx={}",
        mdl_data.len(),
        mdx_data.as_deref().map_or(0, |d| d.len())
    );

    // Show parsed anim_root_node if different from root.
    {
        let peek = read_mdl_from_bytes(&mdl_data, mdx_data.as_deref()).expect("peek parse");
        if let Some(ref name) = peek.anim_root_node {
            println!("anim_root_node: \"{}\" (head model)", name);
        }
    }

    let mdl = read_mdl_from_bytes(&mdl_data, mdx_data.as_deref()).expect("parse failed");
    let write_result = write_mdl_with_mdx_to_vec(&mdl).expect("write failed");
    println!(
        "Written sizes:  mdl={} mdx={}",
        write_result.mdl_bytes.len(),
        write_result.mdx_bytes.len()
    );

    compare::print_byte_diff_summary("MDL", &mdl_data, &write_result.mdl_bytes, 24);
    if let Some(orig_mdx) = mdx_data.as_deref() {
        compare::print_byte_diff_summary("MDX", orig_mdx, &write_result.mdx_bytes, 24);
    } else {
        println!("MDX: no source MDX present");
    }

    match read_mdl_from_bytes(&write_result.mdl_bytes, Some(&write_result.mdx_bytes)) {
        Ok(re_read) => {
            let structured_diff = compare::describe_mdl_diff(&mdl, &re_read);
            if structured_diff == "identical" {
                println!("Roundtrip structure: identical");
            } else {
                println!("Roundtrip structure: {}", structured_diff);
                print_mesh_offset_deltas(&mdl, &re_read, 16);
            }
        }
        Err(err) => {
            println!("Roundtrip structure: re-read failed: {}", err);
        }
    }

    if let Some(dir) = output_dir {
        fs::create_dir_all(dir).expect("failed to create output dir");
        let base = resref.to_lowercase();
        let orig_mdl_path = dir.join(format!("{base}.orig.mdl"));
        let orig_mdx_path = dir.join(format!("{base}.orig.mdx"));
        let written_mdl_path = dir.join(format!("{base}.written.mdl"));
        let written_mdx_path = dir.join(format!("{base}.written.mdx"));
        fs::write(&orig_mdl_path, &mdl_data).expect("failed to write orig mdl");
        if let Some(orig_mdx) = mdx_data.as_deref() {
            fs::write(&orig_mdx_path, orig_mdx).expect("failed to write orig mdx");
        }
        fs::write(&written_mdl_path, &write_result.mdl_bytes)
            .expect("failed to write written mdl");
        fs::write(&written_mdx_path, &write_result.mdx_bytes)
            .expect("failed to write written mdx");
        println!("Wrote roundtrip artifacts to {}", dir.display());
    }
}

// ---------------------------------------------------------------------------
// Mesh offset snapshot helpers (for diagnosing roundtrip diffs)
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct MeshOffsetSnapshot {
    path: String,
    variant: &'static str,
    mdx_data_off: u32,
    v_idx_cnt_ptr: u32,
    typed_vtx: u16,
    pos_len: usize,
    face_len: usize,
    is_skin: bool,
    skin_weights_ptr: u32,
    skin_weights_count: u32,
    skin_weights_len: usize,
    skin_bonemap_count: u32,
    skin_bonemap_len: usize,
    dangly_constraints_len: usize,
}

fn collect_mesh_offset_snapshots(
    node: &MdlNode,
    path: &str,
    out: &mut Vec<MeshOffsetSnapshot>,
) {
    if let Some(mesh) = node.node_data.mesh() {
        let mdx_data_off = 0u32;
        let v_idx_cnt_ptr = 0u32;
        let (
            variant,
            is_skin,
            skin_weights_ptr,
            skin_weights_count,
            skin_weights_len,
            skin_bonemap_count,
            skin_bonemap_len,
            dangly_constraints_len,
        ) = if let MdlNodeData::Skin(skin) = &node.node_data {
            (
                "Skin",
                true,
                0u32,
                0u32,
                0usize,
                skin.bonemap.len() as u32,
                skin.bonemap.len() * 4,
                0,
            )
        } else if let MdlNodeData::Dangly(dangly) = &node.node_data {
            ("Dangly", false, 0, 0, 0, 0, 0, dangly.constraints.len())
        } else if let MdlNodeData::AnimMesh(_) = &node.node_data {
            ("AnimMesh", false, 0, 0, 0, 0, 0, 0)
        } else if let MdlNodeData::Saber(_) = &node.node_data {
            ("Saber", false, 0, 0, 0, 0, 0, 0)
        } else if let MdlNodeData::Aabb(_) = &node.node_data {
            ("Aabb", false, 0, 0, 0, 0, 0, 0)
        } else {
            ("Mesh", false, 0, 0, 0, 0, 0, 0)
        };

        out.push(MeshOffsetSnapshot {
            path: path.to_string(),
            variant,
            mdx_data_off,
            v_idx_cnt_ptr,
            typed_vtx: mesh.vertex_count,
            pos_len: mesh.positions.len(),
            face_len: mesh.faces.len(),
            is_skin,
            skin_weights_ptr,
            skin_weights_count,
            skin_weights_len,
            skin_bonemap_count,
            skin_bonemap_len,
            dangly_constraints_len,
        });
    }

    for child in &node.children {
        let child_path = format!("{}/{}", path, child.name);
        collect_mesh_offset_snapshots(child, &child_path, out);
    }
}

fn print_mesh_offset_deltas(
    a: &rakata_formats::Mdl,
    b: &rakata_formats::Mdl,
    max_rows: usize,
) {
    let mut left = Vec::new();
    let mut right = Vec::new();
    collect_mesh_offset_snapshots(&a.root_node, "root", &mut left);
    collect_mesh_offset_snapshots(&b.root_node, "root", &mut right);

    if left.len() != right.len() {
        println!(
            "Mesh offset deltas: mesh count differs {} vs {}",
            left.len(),
            right.len()
        );
        return;
    }

    let first_diff_idx = left.iter().zip(right.iter()).position(|(la, lb)| {
        la.mdx_data_off != lb.mdx_data_off || la.v_idx_cnt_ptr != lb.v_idx_cnt_ptr
    });

    if let Some(idx) = first_diff_idx {
        if idx > 0 {
            let prev_l = &left[idx - 1];
            let prev_r = &right[idx - 1];
            println!(
                "  first-diff context prev: {} mdx_data_off=0x{:08X}/0x{:08X} v_idx_cnt_ptr=0x{:08X}/0x{:08X}",
                prev_l.path,
                prev_l.mdx_data_off,
                prev_r.mdx_data_off,
                prev_l.v_idx_cnt_ptr,
                prev_r.v_idx_cnt_ptr
            );
        }
        let cur_l = &left[idx];
        let cur_r = &right[idx];
        println!(
            "  first-diff context curr: {} mdx_data_off=0x{:08X}/0x{:08X} v_idx_cnt_ptr=0x{:08X}/0x{:08X}",
            cur_l.path,
            cur_l.mdx_data_off,
            cur_r.mdx_data_off,
            cur_l.v_idx_cnt_ptr,
            cur_r.v_idx_cnt_ptr
        );
    }

    let mut shown = 0usize;
    for (la, lb) in left.iter().zip(right.iter()) {
        if la.mdx_data_off != lb.mdx_data_off || la.v_idx_cnt_ptr != lb.v_idx_cnt_ptr {
            let mdx_delta = (lb.mdx_data_off as i64) - (la.mdx_data_off as i64);
            let v_idx_delta = (lb.v_idx_cnt_ptr as i64) - (la.v_idx_cnt_ptr as i64);
            let mut line = format!(
                "  mesh delta: {} [{}] mdx_data_off=0x{:08X}->0x{:08X} ({:+}) v_idx_cnt_ptr=0x{:08X}->0x{:08X} ({:+}) typed_vtx={}/{} pos_len={}/{} face_len={}/{}",
                la.path,
                la.variant,
                la.mdx_data_off,
                lb.mdx_data_off,
                mdx_delta,
                la.v_idx_cnt_ptr,
                lb.v_idx_cnt_ptr,
                v_idx_delta,
                la.typed_vtx,
                lb.typed_vtx,
                la.pos_len,
                lb.pos_len,
                la.face_len,
                lb.face_len,
            );
            if la.is_skin || lb.is_skin {
                line.push_str(&format!(
                    " skin_weights ptr=0x{:08X}/0x{:08X} cnt={}/{} len={}/{} bonemap cnt={}/{} len={}/{}",
                    la.skin_weights_ptr,
                    lb.skin_weights_ptr,
                    la.skin_weights_count,
                    lb.skin_weights_count,
                    la.skin_weights_len,
                    lb.skin_weights_len,
                    la.skin_bonemap_count,
                    lb.skin_bonemap_count,
                    la.skin_bonemap_len,
                    lb.skin_bonemap_len,
                ));
            }
            if la.variant == "Dangly" || lb.variant == "Dangly" {
                line.push_str(&format!(
                    " dangly_constraints={}/{}",
                    la.dangly_constraints_len, lb.dangly_constraints_len
                ));
            }
            println!("{}", line);
            shown += 1;
            if shown >= max_rows {
                break;
            }
        }
    }
    if shown == 0 {
        println!("  mesh offset deltas: none");
    }
}
