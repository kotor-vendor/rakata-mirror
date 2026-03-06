//! `mdl inspect` -- roundtrip a single model and show byte-level diff.

use std::fs;
use std::path::Path;

use rakata_core::ResourceType;
use rakata_extract::GameResources;
use rakata_formats::{read_mdl_from_bytes, write_mdl_with_mdx_to_vec, MdlNode, MdlNodeData};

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

    let (mdl_data, mdx_data, source) =
        match game.find_pair(&target, ResourceType::Mdl, ResourceType::Mdx) {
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

    let mdl = read_mdl_from_bytes(&mdl_data, mdx_data.as_deref()).expect("parse failed");

    // Show parsed anim_root_node if different from root.
    if let Some(ref name) = mdl.anim_root_node {
        println!("anim_root_node: \"{}\" (head model)", name);
    }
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
        fs::write(&written_mdl_path, &write_result.mdl_bytes).expect("failed to write written mdl");
        fs::write(&written_mdx_path, &write_result.mdx_bytes).expect("failed to write written mdx");
        println!("Wrote roundtrip artifacts to {}", dir.display());
    }
}

// ---------------------------------------------------------------------------
// Mesh offset snapshot helpers (for diagnosing roundtrip diffs)
// ---------------------------------------------------------------------------

/// Per-mesh snapshot for roundtrip diff diagnostics.
struct MeshSnapshot {
    path: String,
    variant: &'static str,
    vertex_count: u16,
    pos_len: usize,
    face_len: usize,
    bonemap_len: usize,
    constraints_len: usize,
}

impl MeshSnapshot {
    /// Returns true if any field differs from `other`.
    fn differs_from(&self, other: &Self) -> bool {
        self.vertex_count != other.vertex_count
            || self.pos_len != other.pos_len
            || self.face_len != other.face_len
            || self.bonemap_len != other.bonemap_len
            || self.constraints_len != other.constraints_len
    }
}

fn collect_mesh_snapshots(node: &MdlNode, path: &str, out: &mut Vec<MeshSnapshot>) {
    if let Some(mesh) = node.node_data.mesh() {
        let (variant, bonemap_len, constraints_len) = match &node.node_data {
            MdlNodeData::Skin(skin) => ("Skin", skin.bonemap.len(), 0),
            MdlNodeData::Dangly(dangly) => ("Dangly", 0, dangly.constraints.len()),
            MdlNodeData::AnimMesh(_) => ("AnimMesh", 0, 0),
            MdlNodeData::Saber(_) => ("Saber", 0, 0),
            MdlNodeData::Aabb(_) => ("Aabb", 0, 0),
            _ => ("Mesh", 0, 0),
        };

        out.push(MeshSnapshot {
            path: path.to_string(),
            variant,
            vertex_count: mesh.vertex_count,
            pos_len: mesh.positions.len(),
            face_len: mesh.faces.len(),
            bonemap_len,
            constraints_len,
        });
    }

    for child in &node.children {
        let child_path = format!("{}/{}", path, child.name);
        collect_mesh_snapshots(child, &child_path, out);
    }
}

fn print_mesh_offset_deltas(a: &rakata_formats::Mdl, b: &rakata_formats::Mdl, max_rows: usize) {
    let mut left = Vec::new();
    let mut right = Vec::new();
    collect_mesh_snapshots(&a.root_node, "root", &mut left);
    collect_mesh_snapshots(&b.root_node, "root", &mut right);

    if left.len() != right.len() {
        println!(
            "Mesh offset deltas: mesh count differs {} vs {}",
            left.len(),
            right.len()
        );
        return;
    }

    let mut shown = 0usize;
    for (la, lb) in left.iter().zip(right.iter()) {
        if la.differs_from(lb) {
            let mut line = format!(
                "  mesh delta: {} [{}] vtx={}/{} pos={}/{} faces={}/{}",
                la.path,
                la.variant,
                la.vertex_count,
                lb.vertex_count,
                la.pos_len,
                lb.pos_len,
                la.face_len,
                lb.face_len,
            );
            if la.bonemap_len > 0 || lb.bonemap_len > 0 {
                line.push_str(&format!(" bonemap={}/{}", la.bonemap_len, lb.bonemap_len,));
            }
            if la.constraints_len > 0 || lb.constraints_len > 0 {
                line.push_str(&format!(
                    " constraints={}/{}",
                    la.constraints_len, lb.constraints_len,
                ));
            }
            println!("{line}");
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
