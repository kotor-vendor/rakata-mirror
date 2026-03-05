//! Vanilla game corpus inspection tool for KotOR format research.
//!
//! Subcommands:
//!   mdl-extract <game-dir> <resref> [--output <path>] — extract MDL+MDX pair from game
//!   mdl-roundtrip-mdx <game-dir> — parse every MDL+MDX pair and validate vertex data
//!   mdl-roundtrip-one <game-dir> <resref> [--output <dir>] — byte-diff one MDL+MDX pair after reserialize
//!   mdl-rewrite-all <game-dir> <output-dir> — extract all MDL+MDX, roundtrip through reader/writer, write to output dir
//!   mdl-cexo-stats <game-dir> — count CExoArrayList source pointer patterns across all mesh nodes

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use rakata_core::{ResourceType, ResourceTypeCode};
use rakata_extract::Chitin;
use rakata_formats::rim::read_rim_from_bytes;
use rakata_formats::{
    read_mdl_ascii_from_str, read_mdl_from_bytes, write_mdl_ascii_to_string,
    write_mdl_with_mdx_to_vec, Mdl, MdlAnimNode, MdlMesh, MdlNode, MdlNodeData,
};

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        print_usage(&args[0]);
        std::process::exit(1);
    }

    let subcommand = &args[1];
    let game_dir = PathBuf::from(&args[2]);

    match subcommand.as_str() {
        "mdl-roundtrip-mdx" => cmd_mdl_roundtrip_mdx(&game_dir),
        "mdl-roundtrip-one" => {
            if args.len() < 4 {
                eprintln!(
                    "Usage: {} mdl-roundtrip-one <game-dir> <resref> [--output <dir>]",
                    args[0]
                );
                std::process::exit(1);
            }
            let resref = &args[3];
            let output_dir = if args.len() >= 6 && args[4] == "--output" {
                Some(PathBuf::from(&args[5]))
            } else {
                None
            };
            cmd_mdl_roundtrip_one(&game_dir, resref, output_dir.as_deref());
        }
        "mdl-cexo-stats" => cmd_mdl_cexo_stats(&game_dir),
        "mdl-rewrite-all" => {
            if args.len() < 4 {
                eprintln!("Usage: {} mdl-rewrite-all <game-dir> <output-dir>", args[0]);
                std::process::exit(1);
            }
            let output_dir = PathBuf::from(&args[3]);
            cmd_mdl_rewrite_all(&game_dir, &output_dir);
        }
        "mdl-anim-root-survey" => cmd_mdl_anim_root_survey(&game_dir),
        "mdl-ascii-test" => cmd_mdl_ascii_test(&game_dir),
        "mdl-ascii-roundtrip" => cmd_mdl_ascii_roundtrip(&game_dir),
        "mdl-extract" => {
            if args.len() < 4 {
                eprintln!(
                    "Usage: {} mdl-extract <game-dir> <resref> [--output <dir>]",
                    args[0]
                );
                std::process::exit(1);
            }
            let resref = &args[3];
            let output_dir = if args.len() >= 6 && args[4] == "--output" {
                PathBuf::from(&args[5])
            } else {
                PathBuf::from(".")
            };
            cmd_mdl_extract(&game_dir, resref, &output_dir);
        }
        _ => {
            eprintln!("Unknown subcommand: {}", subcommand);
            print_usage(&args[0]);
            std::process::exit(1);
        }
    }
}

fn print_usage(prog: &str) {
    eprintln!("Usage:");
    eprintln!("  {} mdl-roundtrip-mdx <game-dir>", prog);
    eprintln!(
        "  {} mdl-roundtrip-one <game-dir> <resref> [--output <dir>]",
        prog
    );
    eprintln!(
        "  {} mdl-extract <game-dir> <resref> [--output <dir>]",
        prog
    );
    eprintln!("  {} mdl-rewrite-all <game-dir> <output-dir>", prog);
    eprintln!("  {} mdl-cexo-stats <game-dir>", prog);
    eprintln!("  {} mdl-ascii-test <game-dir>", prog);
    eprintln!("  {} mdl-ascii-roundtrip <game-dir>", prog);
}

/// Read the name table from raw model data.
fn read_name_table(model_data: &[u8], offsets_ptr: usize, count: usize) -> Vec<String> {
    let mut names = Vec::with_capacity(count);
    for i in 0..count {
        let ptr_offset = offsets_ptr + i * 4;
        if ptr_offset + 4 > model_data.len() {
            break;
        }
        let name_offset =
            u32::from_le_bytes(model_data[ptr_offset..ptr_offset + 4].try_into().unwrap()) as usize;
        names.push(read_raw_string(model_data, name_offset, 64));
    }
    names
}

/// Read a null-terminated string from raw bytes (max_len bounds).
fn read_raw_string(data: &[u8], offset: usize, max_len: usize) -> String {
    if offset >= data.len() {
        return String::new();
    }
    let end = (offset + max_len).min(data.len());
    let slice = &data[offset..end];
    let nul_pos = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..nul_pos]).into_owned()
}

// ---------------------------------------------------------------------------
// MDL extract: pull MDL+MDX pair from game archives
// ---------------------------------------------------------------------------

fn cmd_mdl_extract(game_dir: &Path, target_resref: &str, output_dir: &Path) {
    let mdl_type = ResourceType::Mdl.type_id();
    let mdx_type = ResourceType::Mdx.type_id();
    let target = target_resref.to_lowercase();

    println!("Searching for MDL '{}' in game archives...", target);

    // Check RIM files first
    let modules_dir = game_dir.join("modules");
    if modules_dir.is_dir() {
        let mut rim_paths: Vec<PathBuf> = fs::read_dir(&modules_dir)
            .expect("failed to read modules directory")
            .filter_map(|e| {
                let p = e.expect("dir entry").path();
                if p.extension().and_then(|e| e.to_str()) == Some("rim") {
                    Some(p)
                } else {
                    None
                }
            })
            .collect();
        rim_paths.sort();

        for rim_path in &rim_paths {
            let rim_bytes = match fs::read(rim_path) {
                Ok(b) => b,
                Err(_) => continue,
            };
            let rim = match read_rim_from_bytes(&rim_bytes) {
                Ok(r) => r,
                Err(_) => continue,
            };

            let mdl_res = rim.resources.iter().find(|r| {
                r.resref.to_lowercase() == target && r.resource_type.raw_id() == mdl_type
            });

            if let Some(mdl_res) = mdl_res {
                let rim_name = rim_path.file_name().unwrap_or_default().to_string_lossy();
                println!("Found in RIM: {}", rim_name);

                let mdx_res = rim.resources.iter().find(|r| {
                    r.resref.to_lowercase() == target && r.resource_type.raw_id() == mdx_type
                });

                write_extracted(
                    output_dir,
                    &target,
                    &mdl_res.data,
                    mdx_res.map(|r| r.data.as_slice()),
                );
                return;
            }
        }
    }

    // Check BIF files via chitin.key (seek-based, memory-efficient)
    if let Ok(chitin) = Chitin::read_from_root(game_dir) {
        let mdl_type_code = ResourceTypeCode::from(ResourceType::Mdl);
        let mdx_type_code = ResourceTypeCode::from(ResourceType::Mdx);

        let resref = match rakata_core::ResRef::new(&target) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("Invalid resref '{}': {}", target, e);
                std::process::exit(1);
            }
        };

        if let Some(mdl_data) = chitin
            .resource(&resref, mdl_type_code)
            .expect("KEY/BIF read error")
        {
            println!("Found in KEY/BIF");

            let mdx_data = chitin.resource(&resref, mdx_type_code).unwrap_or(None);

            write_extracted(output_dir, &target, &mdl_data, mdx_data.as_deref());
            return;
        }
    }

    eprintln!("MDL '{}' not found in any archive", target);
    std::process::exit(1);
}

fn write_extracted(output_dir: &Path, resref: &str, mdl_data: &[u8], mdx_data: Option<&[u8]>) {
    fs::create_dir_all(output_dir).expect("failed to create output directory");

    let mdl_path = output_dir.join(format!("{}.mdl", resref));
    fs::write(&mdl_path, mdl_data).expect("failed to write MDL");
    println!("  Wrote {} ({} bytes)", mdl_path.display(), mdl_data.len());

    if let Some(mdx) = mdx_data {
        let mdx_path = output_dir.join(format!("{}.mdx", resref));
        fs::write(&mdx_path, mdx).expect("failed to write MDX");
        println!("  Wrote {} ({} bytes)", mdx_path.display(), mdx.len());
    } else {
        println!("  No paired MDX found");
    }
}

fn cmd_mdl_roundtrip_one(game_dir: &Path, target_resref: &str, output_dir: Option<&Path>) {
    let mdl_type = ResourceType::Mdl.type_id();
    let mdx_type = ResourceType::Mdx.type_id();
    let target = target_resref.to_lowercase();

    let mut found: Option<(String, Vec<u8>, Option<Vec<u8>>)> = None;

    let modules_dir = game_dir.join("modules");
    if modules_dir.is_dir() {
        let mut rim_paths: Vec<PathBuf> = fs::read_dir(&modules_dir)
            .expect("failed to read modules directory")
            .filter_map(|e| {
                let p = e.expect("dir entry").path();
                if p.extension().and_then(|e| e.to_str()) == Some("rim") {
                    Some(p)
                } else {
                    None
                }
            })
            .collect();
        rim_paths.sort();

        for rim_path in &rim_paths {
            let rim_bytes = match fs::read(rim_path) {
                Ok(b) => b,
                Err(_) => continue,
            };
            let rim = match read_rim_from_bytes(&rim_bytes) {
                Ok(r) => r,
                Err(_) => continue,
            };

            let mdl_res = rim.resources.iter().find(|r| {
                r.resref.to_lowercase() == target && r.resource_type.raw_id() == mdl_type
            });

            if let Some(mdl_res) = mdl_res {
                let rim_name = rim_path.file_name().unwrap_or_default().to_string_lossy();
                let mdx_res = rim.resources.iter().find(|r| {
                    r.resref.to_lowercase() == target && r.resource_type.raw_id() == mdx_type
                });
                found = Some((
                    format!("rim/{}", rim_name),
                    mdl_res.data.clone(),
                    mdx_res.map(|r| r.data.clone()),
                ));
                break;
            }
        }
    }

    if found.is_none() {
        let chitin = Chitin::read_from_root(game_dir).expect("failed to load chitin");
        let mdl_type_code = ResourceTypeCode::from(ResourceType::Mdl);
        let mdx_type_code = ResourceTypeCode::from(ResourceType::Mdx);
        let resref = rakata_core::ResRef::new(&target).expect("invalid resref");
        if let Some(mdl_data) = chitin
            .resource(&resref, mdl_type_code)
            .expect("KEY/BIF read error")
        {
            let mdx_data = chitin
                .resource(&resref, mdx_type_code)
                .expect("KEY/BIF read error");
            found = Some((format!("bif/{}", target), mdl_data, mdx_data));
        }
    }

    let Some((source, mdl_data, mdx_data)) = found else {
        eprintln!("Model '{}' not found", target_resref);
        std::process::exit(1);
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

    print_byte_diff_summary("MDL", &mdl_data, &write_result.mdl_bytes, 24);
    if let Some(orig_mdx) = mdx_data.as_deref() {
        print_byte_diff_summary("MDX", orig_mdx, &write_result.mdx_bytes, 24);
    } else {
        println!("MDX: no source MDX present");
    }

    match read_mdl_from_bytes(&write_result.mdl_bytes, Some(&write_result.mdx_bytes)) {
        Ok(re_read) => {
            let structured_diff = describe_mdl_diff(&mdl, &re_read);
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
        let base = target_resref.to_lowercase();
        let orig_mdl_path = dir.join(format!("{}.orig.mdl", base));
        let orig_mdx_path = dir.join(format!("{}.orig.mdx", base));
        let written_mdl_path = dir.join(format!("{}.written.mdl", base));
        let written_mdx_path = dir.join(format!("{}.written.mdx", base));
        fs::write(&orig_mdl_path, &mdl_data).expect("failed to write orig mdl");
        if let Some(orig_mdx) = mdx_data.as_deref() {
            fs::write(&orig_mdx_path, orig_mdx).expect("failed to write orig mdx");
        }
        fs::write(&written_mdl_path, &write_result.mdl_bytes).expect("failed to write written mdl");
        fs::write(&written_mdx_path, &write_result.mdx_bytes).expect("failed to write written mdx");
        println!("Wrote roundtrip artifacts to {}", dir.display());
    }
}

// --- mdl-rewrite-all: extract all MDL+MDX, roundtrip, write to output dir ---

fn cmd_mdl_rewrite_all(game_dir: &Path, output_dir: &Path) {
    let mdl_type = ResourceType::Mdl.type_id();
    let mdx_type = ResourceType::Mdx.type_id();

    fs::create_dir_all(output_dir).expect("failed to create output directory");

    println!("=== MDL Rewrite All ===");
    println!("Game:   {}", game_dir.display());
    println!("Output: {}\n", output_dir.display());

    let mut total = 0u32;
    let mut written = 0u32;
    let mut parse_fail = 0u32;
    let mut write_fail = 0u32;
    let mut reread_fail = 0u32;

    // Collect all MDL+MDX pairs: (resref, mdl_bytes, Option<mdx_bytes>)
    // We deduplicate by resref (lowercase) — BIF version wins if no RIM override.
    // The game's actual priority is Override > RIM > BIF, but since we're writing
    // to Override we want every unique resref exactly once.
    let mut seen: BTreeSet<String> = BTreeSet::new();

    // Helper closure to process one model
    let mut process = |resref: &str, mdl_data: &[u8], mdx_data: Option<&[u8]>| {
        let key = resref.to_lowercase();
        if !seen.insert(key.clone()) {
            return; // already written from a higher-priority source
        }
        total += 1;

        // Parse
        let mdl = match read_mdl_from_bytes(mdl_data, mdx_data) {
            Ok(m) => m,
            Err(e) => {
                parse_fail += 1;
                eprintln!("  PARSE FAIL {}: {}", resref, e);
                return;
            }
        };

        // Write
        let result = match write_mdl_with_mdx_to_vec(&mdl) {
            Ok(r) => r,
            Err(e) => {
                write_fail += 1;
                eprintln!("  WRITE FAIL {}: {}", resref, e);
                return;
            }
        };

        // Verify re-read (sanity check)
        if let Err(e) = read_mdl_from_bytes(&result.mdl_bytes, Some(&result.mdx_bytes)) {
            reread_fail += 1;
            eprintln!("  REREAD FAIL {}: {}", resref, e);
            return;
        }

        // Write to output directory
        let mdl_path = output_dir.join(format!("{}.mdl", key));
        let mdx_path = output_dir.join(format!("{}.mdx", key));
        fs::write(&mdl_path, &result.mdl_bytes).expect("failed to write MDL");
        fs::write(&mdx_path, &result.mdx_bytes).expect("failed to write MDX");
        written += 1;
    };

    // --- Scan KEY/BIF first (lowest priority, but we process first and let
    // RIM entries overwrite via the seen set... actually since we insert into
    // seen, we need BIF LAST so RIM wins). Process RIM first, then BIF.

    // --- Scan RIM files ---
    let modules_dir = game_dir.join("modules");
    if modules_dir.is_dir() {
        let mut rim_paths: Vec<PathBuf> = fs::read_dir(&modules_dir)
            .expect("failed to read modules dir")
            .filter_map(|e| {
                let p = e.ok()?.path();
                if p.extension().and_then(|e| e.to_str()) == Some("rim") {
                    Some(p)
                } else {
                    None
                }
            })
            .collect();
        rim_paths.sort();

        println!("Scanning {} RIM files...", rim_paths.len());

        for rim_path in &rim_paths {
            let rim_bytes = match fs::read(rim_path) {
                Ok(b) => b,
                Err(_) => continue,
            };
            let rim = match read_rim_from_bytes(&rim_bytes) {
                Ok(r) => r,
                Err(_) => continue,
            };

            let mdl_resources: Vec<_> = rim
                .resources
                .iter()
                .filter(|r| r.resource_type.raw_id() == mdl_type)
                .collect();

            for mdl_res in &mdl_resources {
                let mdx_data: Option<&[u8]> = rim
                    .resources
                    .iter()
                    .find(|r| {
                        r.resource_type.raw_id() == mdx_type
                            && r.resref.eq_ignore_ascii_case(&mdl_res.resref)
                    })
                    .map(|r| r.data.as_slice());

                process(&mdl_res.resref, &mdl_res.data, mdx_data);
            }
        }
    }

    // --- Scan KEY/BIF ---
    if let Ok(chitin) = Chitin::read_from_root(game_dir) {
        let key = chitin.key();

        let mdl_resources: Vec<_> = key
            .resources
            .iter()
            .filter(|r| r.resource_type.raw_id() == mdl_type)
            .collect();

        println!("Scanning {} KEY/BIF MDL entries...", mdl_resources.len());

        for (i, res) in mdl_resources.iter().enumerate() {
            if (i + 1) % 200 == 0 {
                println!("  ... processed {}/{} KEY MDLs", i + 1, mdl_resources.len());
            }

            // Skip if already seen from RIM
            if seen.contains(&res.resref.to_lowercase()) {
                continue;
            }

            let mdl_data = match chitin
                .key_file()
                .read_resource_by_seek(res.resource_id.bif_index(), res.resource_id)
            {
                Ok(d) => d,
                Err(_) => continue,
            };

            let mdx_data = {
                let mdx_res = key.resources.iter().find(|r| {
                    r.resource_type.raw_id() == mdx_type
                        && r.resref.eq_ignore_ascii_case(&res.resref)
                });
                match mdx_res {
                    Some(mdx_entry) => chitin
                        .key_file()
                        .read_resource_by_seek(
                            mdx_entry.resource_id.bif_index(),
                            mdx_entry.resource_id,
                        )
                        .ok(),
                    None => None,
                }
            };

            // Need to inline the logic here since chitin borrows conflict with closure
            let resref_lower = res.resref.to_lowercase();
            seen.insert(resref_lower.clone());
            total += 1;

            let mdl = match read_mdl_from_bytes(&mdl_data, mdx_data.as_deref()) {
                Ok(m) => m,
                Err(e) => {
                    parse_fail += 1;
                    eprintln!("  PARSE FAIL {}: {}", res.resref, e);
                    continue;
                }
            };

            let result = match write_mdl_with_mdx_to_vec(&mdl) {
                Ok(r) => r,
                Err(e) => {
                    write_fail += 1;
                    eprintln!("  WRITE FAIL {}: {}", res.resref, e);
                    continue;
                }
            };

            if let Err(e) = read_mdl_from_bytes(&result.mdl_bytes, Some(&result.mdx_bytes)) {
                reread_fail += 1;
                eprintln!("  REREAD FAIL {}: {}", res.resref, e);
                continue;
            }

            let mdl_path = output_dir.join(format!("{}.mdl", resref_lower));
            let mdx_path = output_dir.join(format!("{}.mdx", resref_lower));
            fs::write(&mdl_path, &result.mdl_bytes).expect("failed to write MDL");
            fs::write(&mdx_path, &result.mdx_bytes).expect("failed to write MDX");
            written += 1;
        }
    }

    println!("\n=== Results ===");
    println!("Total unique models: {}", total);
    println!("Written:             {}", written);
    if parse_fail > 0 {
        println!("Parse failures:      {}", parse_fail);
    }
    if write_fail > 0 {
        println!("Write failures:      {}", write_fail);
    }
    if reread_fail > 0 {
        println!("Re-read failures:    {}", reread_fail);
    }
    println!(
        "\nOutput directory: {} ({} .mdl + {} .mdx files)",
        output_dir.display(),
        written,
        written
    );
}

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
    node: &rakata_formats::MdlNode,
    path: &str,
    out: &mut Vec<MeshOffsetSnapshot>,
) {
    if let Some(mesh) = node.node_data.mesh() {
        // mdx_data_off and v_idx_cnt_ptr are content-relative pointers computed
        // during serialization — not available from the typed MdlMesh fields.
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
            // Weights CExoArrayList is always zeros in binary files (no ptr/count to report).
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

fn print_mesh_offset_deltas(a: &rakata_formats::Mdl, b: &rakata_formats::Mdl, max_rows: usize) {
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

fn print_byte_diff_summary(label: &str, original: &[u8], written: &[u8], max_rows: usize) {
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
            written.len() as isize - original.len() as isize
        );
    }
}

// ---------------------------------------------------------------------------
// MDL+MDX roundtrip: parse every MDL with its paired MDX and validate vertex
// data, then write-roundtrip to verify MDX output fidelity.
// ---------------------------------------------------------------------------

/// Vertex attribute statistics for a single mesh node.
struct MeshVertexStats {
    vertex_count: u16,
    has_positions: bool,
    has_normals: bool,
    has_vertex_colors: bool,
    has_uv1: bool,
    has_uv2: bool,
    has_uv3: bool,
    has_uv4: bool,
    has_tangent_space: bool,
}

impl MeshVertexStats {
    fn from_mesh(mesh: &MdlMesh) -> Self {
        MeshVertexStats {
            vertex_count: mesh.vertex_count,
            has_positions: !mesh.positions.is_empty(),
            has_normals: !mesh.normals.is_empty(),
            has_vertex_colors: !mesh.vertex_colors.is_empty(),
            has_uv1: !mesh.uv1.is_empty(),
            has_uv2: !mesh.uv2.is_empty(),
            has_uv3: !mesh.uv3.is_empty(),
            has_uv4: !mesh.uv4.is_empty(),
            has_tangent_space: !mesh.tangent_space.is_empty(),
        }
    }

    /// Compute a vertex flags value from the populated attribute arrays.
    fn effective_flags(&self) -> u32 {
        let mut flags = 0u32;
        if self.has_positions {
            flags |= 0x01;
        }
        if self.has_uv1 {
            flags |= 0x02;
        }
        if self.has_uv2 {
            flags |= 0x04;
        }
        if self.has_uv3 {
            flags |= 0x08;
        }
        if self.has_uv4 {
            flags |= 0x10;
        }
        if self.has_normals {
            flags |= 0x20;
        }
        if self.has_tangent_space {
            flags |= 0x80;
        }
        flags
    }
}

fn collect_mesh_stats(
    node: &rakata_formats::MdlNode,
    stats: &mut Vec<MeshVertexStats>,
    node_type_counts: &mut BTreeMap<String, u32>,
) {
    count_node_types(node, node_type_counts);
    if let Some(mesh) = node.node_data.mesh() {
        stats.push(MeshVertexStats::from_mesh(mesh));
    }
    for child in &node.children {
        collect_mesh_stats(child, stats, node_type_counts);
    }
}

fn cmd_mdl_roundtrip_mdx(game_dir: &Path) {
    let mdl_type = ResourceType::Mdl.type_id();
    let mdx_type = ResourceType::Mdx.type_id();

    println!("=== MDL+MDX Full Roundtrip Test ===\n");

    let modules_dir = game_dir.join("modules");

    let mut total = 0u32;
    let mut parse_ok = 0u32;
    let mut parse_fail: Vec<(String, String)> = Vec::new();
    let mut with_mdx = 0u32;
    let mut without_mdx = 0u32;
    let mut models_with_anims = 0u32;
    let mut total_anims = 0u32;
    let mut node_type_counts: BTreeMap<String, u32> = BTreeMap::new();

    // Vertex attribute aggregates
    let mut total_mesh_nodes = 0u32;
    let mut total_verts = 0u64;
    let mut meshes_with_positions = 0u32;
    let mut meshes_with_normals = 0u32;
    let mut meshes_with_colors = 0u32;
    let mut meshes_with_uv1 = 0u32;
    let mut meshes_with_uv2 = 0u32;
    let mut meshes_with_uv3 = 0u32;
    let mut meshes_with_uv4 = 0u32;
    let mut meshes_with_tangent = 0u32;
    let mut vertex_flag_dist: BTreeMap<u32, u32> = BTreeMap::new();

    // Write-roundtrip stats
    let mut roundtrip_ok = 0u32;
    let mut roundtrip_fail: Vec<(String, String, bool, i64)> = Vec::new(); // (source, diff, has_aabb, mdl_delta)
    let mut roundtrip_mdx_size_mismatch: Vec<(String, usize, usize)> = Vec::new();
    let mut roundtrip_mdl_byte_exact = 0u32;
    let mut roundtrip_mdx_byte_exact = 0u32;
    let mut roundtrip_mdl_byte_mismatch: Vec<String> = Vec::new();
    let mut roundtrip_mdx_byte_mismatch: Vec<String> = Vec::new();
    let mut mdl_diff_sizes: Vec<usize> = Vec::new();
    let mut mdl_small_diff_reports: Vec<MdlSmallDiffReport> = Vec::new();

    // Vertex count mismatch investigation
    let mut vertex_mismatch_reports: Vec<VertexMismatchReport> = Vec::new();
    // MDX trailing bytes: models where MDX is larger than consumed vertex data
    let mut mdx_trailing_bytes_reports: Vec<(String, usize, usize)> = Vec::new();
    // Sentinel pattern counts across all mesh nodes in trailing-byte models
    let mut mdx_sentinel_counts: BTreeMap<String, u32> = BTreeMap::new();
    // Per-strategy match counts: strategy_name -> exact_match_count
    let mut mdx_strategy_matches: BTreeMap<String, u32> = BTreeMap::new();
    // Models where NO strategy matches
    let mut mdx_no_strategy_match: Vec<(String, usize)> = Vec::new();
    // Legacy tracking for compatibility
    let mut mdx_terminator_exact_match = 0u32;
    let mut mdx_terminator_mismatch: Vec<(String, usize, usize)> = Vec::new();
    // Detailed layout comparison budget (only dump first N failures)
    let mut roundtrip_detail_budget = 5u32;
    // Extra size/orphan metrics
    let mut extra_stats = MdlExtraStats::default();

    // --- Scan RIM files ---
    if modules_dir.is_dir() {
        let mut rim_paths: Vec<_> = fs::read_dir(&modules_dir)
            .expect("Failed to read modules dir")
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path()
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("rim"))
            })
            .map(|e| e.path())
            .collect();
        rim_paths.sort();

        println!("Scanning {} RIM files...", rim_paths.len());

        for rim_path in &rim_paths {
            let rim_name = rim_path.file_name().unwrap().to_string_lossy().to_string();
            let rim_bytes = match fs::read(rim_path) {
                Ok(b) => b,
                Err(_) => continue,
            };
            let rim = match read_rim_from_bytes(&rim_bytes) {
                Ok(r) => r,
                Err(_) => continue,
            };

            // Collect MDL resources and look up paired MDX by resref
            let mdl_resources: Vec<_> = rim
                .resources
                .iter()
                .filter(|r| r.resource_type.raw_id() == mdl_type)
                .collect();

            for mdl_res in &mdl_resources {
                total += 1;
                let source = format!("{}/{}", rim_name, mdl_res.resref);

                // Look up paired MDX in the same RIM
                let mdx_data: Option<&[u8]> = rim
                    .resources
                    .iter()
                    .find(|r| {
                        r.resource_type.raw_id() == mdx_type
                            && r.resref.eq_ignore_ascii_case(&mdl_res.resref)
                    })
                    .map(|r| r.data.as_slice());

                if mdx_data.is_some() {
                    with_mdx += 1;
                } else {
                    without_mdx += 1;
                }

                process_mdl_mdx(
                    &source,
                    &mdl_res.data,
                    mdx_data,
                    &mut parse_ok,
                    &mut parse_fail,
                    &mut node_type_counts,
                    &mut total_mesh_nodes,
                    &mut total_verts,
                    &mut meshes_with_positions,
                    &mut meshes_with_normals,
                    &mut meshes_with_colors,
                    &mut meshes_with_uv1,
                    &mut meshes_with_uv2,
                    &mut meshes_with_uv3,
                    &mut meshes_with_uv4,
                    &mut meshes_with_tangent,
                    &mut vertex_flag_dist,
                    &mut roundtrip_ok,
                    &mut roundtrip_fail,
                    &mut roundtrip_mdx_size_mismatch,
                    &mut roundtrip_mdl_byte_exact,
                    &mut roundtrip_mdx_byte_exact,
                    &mut roundtrip_mdl_byte_mismatch,
                    &mut roundtrip_mdx_byte_mismatch,
                    &mut mdl_diff_sizes,
                    &mut mdl_small_diff_reports,
                    &mut vertex_mismatch_reports,
                    &mut mdx_trailing_bytes_reports,
                    &mut mdx_sentinel_counts,
                    &mut mdx_strategy_matches,
                    &mut mdx_no_strategy_match,
                    &mut mdx_terminator_exact_match,
                    &mut mdx_terminator_mismatch,
                    &mut roundtrip_detail_budget,
                    &mut models_with_anims,
                    &mut total_anims,
                    &mut extra_stats,
                );
            }
        }
    }

    // --- Scan KEY/BIF ---
    let chitin = match Chitin::read_from_root(game_dir) {
        Ok(c) => Some(c),
        Err(e) => {
            eprintln!("  No chitin.key found or failed to load: {}", e);
            None
        }
    };

    if let Some(chitin) = &chitin {
        let key = chitin.key();

        // Build a set of resrefs that have MDX resources, for quick lookup
        let mdx_resrefs: BTreeSet<String> = key
            .resources
            .iter()
            .filter(|r| r.resource_type.raw_id() == mdx_type)
            .map(|r| r.resref.to_lowercase())
            .collect();

        let mdl_resources: Vec<_> = key
            .resources
            .iter()
            .filter(|r| r.resource_type.raw_id() == mdl_type)
            .collect();

        println!(
            "Scanning chitin.key ({} MDL resources, {} MDX resources, seek-based)...",
            mdl_resources.len(),
            mdx_resrefs.len()
        );

        for (i, res) in mdl_resources.iter().enumerate() {
            total += 1;
            let source = format!("bif/{}", res.resref);

            if (i + 1) % 200 == 0 {
                println!("  ... processed {}/{} KEY MDLs", i + 1, mdl_resources.len());
            }

            let bif_index = res.resource_id.bif_index();
            let mdl_data = match chitin
                .key_file()
                .read_resource_by_seek(bif_index, res.resource_id)
            {
                Ok(d) => d,
                Err(e) => {
                    parse_fail.push((source, format!("extract error: {}", e)));
                    continue;
                }
            };

            // Look up paired MDX from KEY/BIF
            let mdx_data = if mdx_resrefs.contains(&res.resref.to_lowercase()) {
                // Find the MDX key resource entry and read it
                let mdx_res = key.resources.iter().find(|r| {
                    r.resource_type.raw_id() == mdx_type
                        && r.resref.eq_ignore_ascii_case(&res.resref)
                });
                match mdx_res {
                    Some(mdx_entry) => {
                        let mdx_bif = mdx_entry.resource_id.bif_index();
                        chitin
                            .key_file()
                            .read_resource_by_seek(mdx_bif, mdx_entry.resource_id)
                            .ok()
                    }
                    None => None,
                }
            } else {
                None
            };

            if mdx_data.is_some() {
                with_mdx += 1;
            } else {
                without_mdx += 1;
            }

            process_mdl_mdx(
                &source,
                &mdl_data,
                mdx_data.as_deref(),
                &mut parse_ok,
                &mut parse_fail,
                &mut node_type_counts,
                &mut total_mesh_nodes,
                &mut total_verts,
                &mut meshes_with_positions,
                &mut meshes_with_normals,
                &mut meshes_with_colors,
                &mut meshes_with_uv1,
                &mut meshes_with_uv2,
                &mut meshes_with_uv3,
                &mut meshes_with_uv4,
                &mut meshes_with_tangent,
                &mut vertex_flag_dist,
                &mut roundtrip_ok,
                &mut roundtrip_fail,
                &mut roundtrip_mdx_size_mismatch,
                &mut roundtrip_mdl_byte_exact,
                &mut roundtrip_mdx_byte_exact,
                &mut roundtrip_mdl_byte_mismatch,
                &mut roundtrip_mdx_byte_mismatch,
                &mut mdl_diff_sizes,
                &mut mdl_small_diff_reports,
                &mut vertex_mismatch_reports,
                &mut mdx_trailing_bytes_reports,
                &mut mdx_sentinel_counts,
                &mut mdx_strategy_matches,
                &mut mdx_no_strategy_match,
                &mut mdx_terminator_exact_match,
                &mut mdx_terminator_mismatch,
                &mut roundtrip_detail_budget,
                &mut models_with_anims,
                &mut total_anims,
                &mut extra_stats,
            );
        }
    }

    // --- Report ---
    println!("\n============================================");
    println!("MDL+MDX ROUNDTRIP SUMMARY");
    println!("============================================");
    println!("Total MDL resources:     {}", total);
    println!("  with paired MDX:       {}", with_mdx);
    println!("  without MDX:           {}", without_mdx);
    println!("Parse success:           {}/{}", parse_ok, total);
    println!(
        "Models with animations:  {} ({} total animations)",
        models_with_anims, total_anims
    );
    println!();

    println!("Node type distribution:");
    for (typ, count) in &node_type_counts {
        println!("  {:20} {}", typ, count);
    }

    println!("\n--- Vertex Attribute Statistics ---");
    println!("Total mesh nodes:           {}", total_mesh_nodes);
    println!("Total vertices:             {}", total_verts);
    println!("Meshes with positions:      {}", meshes_with_positions);
    println!("Meshes with normals:        {}", meshes_with_normals);
    println!("Meshes with vertex colors:  {}", meshes_with_colors);
    println!("Meshes with UV1:            {}", meshes_with_uv1);
    println!("Meshes with UV2:            {}", meshes_with_uv2);
    println!("Meshes with UV3:            {}", meshes_with_uv3);
    println!("Meshes with UV4:            {}", meshes_with_uv4);
    println!("Meshes with tangent space:  {}", meshes_with_tangent);

    println!(
        "\nVertex flag patterns ({} unique):",
        vertex_flag_dist.len()
    );
    let mut flag_sorted: Vec<_> = vertex_flag_dist.iter().collect();
    flag_sorted.sort_by(|a, b| b.1.cmp(a.1));
    for (flags, count) in &flag_sorted {
        let mut attrs = Vec::new();
        if *flags & 0x01 != 0 {
            attrs.push("pos");
        }
        if *flags & 0x02 != 0 {
            attrs.push("uv1");
        }
        if *flags & 0x04 != 0 {
            attrs.push("uv2");
        }
        if *flags & 0x08 != 0 {
            attrs.push("uv3");
        }
        if *flags & 0x10 != 0 {
            attrs.push("uv4");
        }
        if *flags & 0x20 != 0 {
            attrs.push("norm");
        }
        if *flags & 0x80 != 0 {
            attrs.push("tan");
        }
        println!("  {:#06x} ({:30}) -- {}x", flags, attrs.join("+"), count);
    }

    // --- Vertex Count Mismatch Report ---
    if !vertex_mismatch_reports.is_empty() {
        // Group by classification
        let mut by_class: BTreeMap<u8, Vec<&VertexMismatchReport>> = BTreeMap::new();
        for r in &vertex_mismatch_reports {
            by_class.entry(r.classification).or_default().push(r);
        }

        // Group by model name prefix (first part before '_')
        let mut by_prefix: BTreeMap<String, u32> = BTreeMap::new();
        for r in &vertex_mismatch_reports {
            // Extract the model resref from source (e.g., "bif/i_adrnaline_001" → "i_adrnaline_001")
            let resref = r.source.rsplit('/').next().unwrap_or(&r.source);
            // Get prefix (e.g., "i" for items, "c" for creatures)
            let prefix = resref.split('_').next().unwrap_or(resref);
            *by_prefix.entry(prefix.to_string()).or_insert(0) += 1;
        }

        println!("\n--- Vertex Count Mismatch Report ---");
        println!(
            "Models with MDX vertex truncation: {} mesh nodes across corpus",
            vertex_mismatch_reports.len()
        );

        println!("\n  By classification:");
        for (class, reports) in &by_class {
            let label = match class {
                0 => "Other",
                1 => "Effect",
                2 => "Tile",
                4 => "Character",
                8 => "Door",
                _ => "Unknown",
            };
            println!("    {} ({}): {} mesh nodes", label, class, reports.len());
        }

        println!("\n  By model name prefix:");
        let mut prefix_sorted: Vec<_> = by_prefix.iter().collect();
        prefix_sorted.sort_by(|a, b| b.1.cmp(a.1));
        for (prefix, count) in &prefix_sorted {
            println!("    \"{}\": {} mesh nodes", prefix, count);
        }

        println!("\n  Sample mismatches (first 20):");
        for (i, r) in vertex_mismatch_reports.iter().enumerate().take(20) {
            println!(
                "    [{}] {} node=\"{}\" declared={} readable={} mdx_cursor={} stride={} mdx_size={}",
                i,
                r.source,
                r.node_name,
                r.declared_vertex_count,
                r.max_readable_vertices,
                r.mdx_cumulative_offset,
                r.stride,
                r.mdx_size,
            );
        }
        if vertex_mismatch_reports.len() > 20 {
            println!("    ... and {} more", vertex_mismatch_reports.len() - 20);
        }
    } else {
        println!("\n--- Vertex Count Mismatch Report ---");
        println!("No vertex count mismatches found (all meshes fit within MDX buffers).");
    }

    println!("\n--- Write Roundtrip ---");
    println!(
        "Data parity (read->write->re-read): {}/{}",
        roundtrip_ok, parse_ok
    );
    println!(
        "  MDL byte-exact:           {}/{}",
        roundtrip_mdl_byte_exact, parse_ok
    );
    println!(
        "  MDL size-exact:           {}/{}",
        extra_stats.mdl_size_exact, parse_ok
    );
    println!(
        "    shorter: {}  longer: {}",
        extra_stats.mdl_size_shorter, extra_stats.mdl_size_longer
    );
    println!(
        "  MDX byte-exact:           {}/{}",
        roundtrip_mdx_byte_exact, with_mdx
    );

    // Orphan controller data stats
    println!("\n--- Orphan Controller Data ---");
    println!(
        "Models with orphan data:    {}/{}",
        extra_stats.orphan_data_models, parse_ok
    );
    println!(
        "  total orphan floats:      {}",
        extra_stats.orphan_data_total_floats
    );
    println!(
        "  anim-only models:         {}",
        extra_stats.orphan_data_anim_models
    );
    println!(
        "  anim-only orphan floats:  {}",
        extra_stats.orphan_data_anim_floats
    );

    // MDL size delta distribution (top 15)
    if !extra_stats.mdl_size_delta_dist.is_empty() {
        println!(
            "\nMDL size delta distribution ({} unique deltas):",
            extra_stats.mdl_size_delta_dist.len()
        );
        let mut by_count: Vec<_> = extra_stats.mdl_size_delta_dist.iter().collect();
        by_count.sort_by(|a, b| b.1.cmp(a.1));
        for (delta, count) in by_count.iter().take(15) {
            println!("  delta={:+}: {} models", delta, count);
        }
        if by_count.len() > 15 {
            println!("  ... and {} more delta values", by_count.len() - 15);
        }
    }

    if !roundtrip_mdl_byte_mismatch.is_empty() {
        println!(
            "\nMDL byte mismatches ({}):",
            roundtrip_mdl_byte_mismatch.len()
        );
        for (i, source) in roundtrip_mdl_byte_mismatch.iter().enumerate().take(20) {
            println!("  [{}] {}", i, source);
        }
        if roundtrip_mdl_byte_mismatch.len() > 20 {
            println!("  ... and {} more", roundtrip_mdl_byte_mismatch.len() - 20);
        }
    }

    if !mdl_diff_sizes.is_empty() {
        let bucket_1_4 = mdl_diff_sizes.iter().filter(|&&n| n >= 1 && n <= 4).count();
        let bucket_5_20 = mdl_diff_sizes
            .iter()
            .filter(|&&n| n >= 5 && n <= 20)
            .count();
        let bucket_21_100 = mdl_diff_sizes
            .iter()
            .filter(|&&n| n >= 21 && n <= 100)
            .count();
        let bucket_101_1000 = mdl_diff_sizes
            .iter()
            .filter(|&&n| n >= 101 && n <= 1000)
            .count();
        let bucket_1001_plus = mdl_diff_sizes.iter().filter(|&&n| n >= 1001).count();
        let exactly_2 = mdl_diff_sizes.iter().filter(|&&n| n == 2).count();

        println!(
            "\nMDL diff-byte histogram ({} mismatched models):",
            mdl_diff_sizes.len()
        );
        println!("    1-4 bytes:    {:5}", bucket_1_4);
        println!("    5-20 bytes:   {:5}", bucket_5_20);
        println!("   21-100 bytes:  {:5}", bucket_21_100);
        println!("  101-1000 bytes: {:5}", bucket_101_1000);
        println!("  1001+ bytes:    {:5}", bucket_1001_plus);
        println!("  exactly 2 bytes (node-swap pattern): {}", exactly_2);
    }

    // --- Detailed 1-4 byte diff analysis ---
    if !mdl_small_diff_reports.is_empty() {
        println!(
            "\n--- MDL Small Diff Analysis (1-4 bytes, same-size files: {} models) ---",
            mdl_small_diff_reports.len()
        );

        // Sub-bucket: how many have exactly 1, 2, 3, 4 diffs
        let mut by_count: BTreeMap<usize, usize> = BTreeMap::new();
        for r in &mdl_small_diff_reports {
            *by_count.entry(r.diffs.len()).or_insert(0) += 1;
        }
        println!("  By diff count:");
        for (n, count) in &by_count {
            println!("    exactly {} byte(s) differ: {} models", n, count);
        }

        // Check for "swap" pattern: for each model, see if all differing bytes
        // form pairs where vanilla[a]=written[b] and vanilla[b]=written[a].
        // This detects byte-swaps (e.g., two adjacent bytes transposed).
        let mut swap_count = 0usize;
        let mut value_flip_count = 0usize; // diffs where values differ by a single bit
        for r in &mdl_small_diff_reports {
            // Check swap: gather vanilla and written byte sets
            let vanilla_vals: Vec<u8> = r.diffs.iter().map(|(_, v, _)| *v).collect();
            let written_vals: Vec<u8> = r.diffs.iter().map(|(_, _, w)| *w).collect();
            // A "swap" means the multiset of vanilla values equals the multiset of written values
            let mut v_sorted = vanilla_vals.clone();
            let mut w_sorted = written_vals.clone();
            v_sorted.sort();
            w_sorted.sort();
            if v_sorted == w_sorted {
                swap_count += 1;
            }
            // Check if all diffs are single-bit flips
            let all_single_bit = r.diffs.iter().all(|(_, v, w)| {
                let xor = v ^ w;
                xor.count_ones() == 1
            });
            if all_single_bit {
                value_flip_count += 1;
            }
        }
        println!(
            "  Swap pattern (vanilla byte multiset == written byte multiset): {} / {}",
            swap_count,
            mdl_small_diff_reports.len()
        );
        println!(
            "  Single-bit flip (all diffs differ by exactly 1 bit): {} / {}",
            value_flip_count,
            mdl_small_diff_reports.len()
        );

        // Check for adjacency: all diffs are at consecutive offsets
        let mut adjacent_count = 0usize;
        for r in &mdl_small_diff_reports {
            if r.diffs.len() >= 2 {
                let offsets: Vec<usize> = r.diffs.iter().map(|(o, _, _)| *o).collect();
                let all_adjacent = offsets.windows(2).all(|w| w[1] == w[0] + 1);
                if all_adjacent {
                    adjacent_count += 1;
                }
            }
        }
        println!(
            "  Adjacent offsets (all diffs consecutive): {} / {} (of those with 2+ diffs)",
            adjacent_count,
            mdl_small_diff_reports
                .iter()
                .filter(|r| r.diffs.len() >= 2)
                .count()
        );

        // Check alignment of first diff offset
        let mut align4_count = 0usize;
        let mut align2_count = 0usize;
        for r in &mdl_small_diff_reports {
            let first_off = r.diffs[0].0;
            if first_off % 4 == 0 {
                align4_count += 1;
            }
            if first_off % 2 == 0 {
                align2_count += 1;
            }
        }
        println!(
            "  First diff offset 4-byte aligned: {} / {}",
            align4_count,
            mdl_small_diff_reports.len()
        );
        println!(
            "  First diff offset 2-byte aligned: {} / {}",
            align2_count,
            mdl_small_diff_reports.len()
        );

        // Print first 10 models with full details
        let show_count = mdl_small_diff_reports.len().min(10);
        println!("\n  First {} models with 1-4 byte diffs:", show_count);
        for (i, r) in mdl_small_diff_reports.iter().enumerate().take(show_count) {
            let diff_strs: Vec<String> = r
                .diffs
                .iter()
                .map(|(off, vanilla, written)| {
                    format!("+0x{:04X}: 0x{:02X}->0x{:02X}", off, vanilla, written)
                })
                .collect();
            println!(
                "    [{}] {} ({} diffs): {}",
                i,
                r.source,
                r.diffs.len(),
                diff_strs.join(", ")
            );
        }
        if mdl_small_diff_reports.len() > show_count {
            println!(
                "    ... and {} more",
                mdl_small_diff_reports.len() - show_count
            );
        }

        // Offset frequency: which offsets appear most often?
        let mut offset_freq: BTreeMap<usize, usize> = BTreeMap::new();
        for r in &mdl_small_diff_reports {
            for (off, _, _) in &r.diffs {
                *offset_freq.entry(*off).or_insert(0) += 1;
            }
        }
        let mut offset_sorted: Vec<_> = offset_freq.iter().collect();
        offset_sorted.sort_by(|a, b| b.1.cmp(a.1));
        println!(
            "\n  Most frequent diff offsets ({} unique):",
            offset_freq.len()
        );
        for (off, count) in offset_sorted.iter().take(20) {
            println!("    +0x{:04X}: {} models", off, count);
        }
        if offset_sorted.len() > 20 {
            println!("    ... and {} more offsets", offset_sorted.len() - 20);
        }
    }

    if !roundtrip_mdx_byte_mismatch.is_empty() {
        println!(
            "\nMDX byte mismatches ({}):",
            roundtrip_mdx_byte_mismatch.len()
        );
        for (i, source) in roundtrip_mdx_byte_mismatch.iter().enumerate().take(20) {
            println!("  [{}] {}", i, source);
        }
        if roundtrip_mdx_byte_mismatch.len() > 20 {
            println!("  ... and {} more", roundtrip_mdx_byte_mismatch.len() - 20);
        }
    }

    if !roundtrip_mdx_size_mismatch.is_empty() {
        println!(
            "\nMDX size mismatches ({}):",
            roundtrip_mdx_size_mismatch.len()
        );
        for (i, (source, orig, written)) in roundtrip_mdx_size_mismatch.iter().enumerate().take(20)
        {
            println!(
                "  [{}] {} — original {} bytes, written {} bytes",
                i, source, orig, written
            );
        }
        if roundtrip_mdx_size_mismatch.len() > 20 {
            println!("  ... and {} more", roundtrip_mdx_size_mismatch.len() - 20);
        }
    }

    if !mdx_trailing_bytes_reports.is_empty() {
        let total_trailing: usize = mdx_trailing_bytes_reports
            .iter()
            .map(|(_, mdx_size, consumed)| mdx_size - consumed)
            .sum();
        println!(
            "\nMDX trailing bytes ({} models, {} total extra bytes):",
            mdx_trailing_bytes_reports.len(),
            total_trailing
        );
        // Show distribution of trailing byte sizes
        let mut trailing_sizes: BTreeMap<usize, u32> = BTreeMap::new();
        for (_, mdx_size, consumed) in &mdx_trailing_bytes_reports {
            *trailing_sizes.entry(mdx_size - consumed).or_insert(0) += 1;
        }
        println!("  Size distribution:");
        let mut size_sorted: Vec<_> = trailing_sizes.iter().collect();
        size_sorted.sort_by(|a, b| b.1.cmp(a.1));
        for (size, count) in size_sorted.iter().take(20) {
            println!("    {} bytes: {} models", size, count);
        }
        if size_sorted.len() > 20 {
            println!("    ... and {} more sizes", size_sorted.len() - 20);
        }
        println!("  Sample models (first 20):");
        for (i, (source, mdx_size, consumed)) in
            mdx_trailing_bytes_reports.iter().enumerate().take(20)
        {
            println!(
                "    [{}] {} — mdx={} consumed={} trailing={}",
                i,
                source,
                mdx_size,
                consumed,
                mdx_size - consumed
            );
        }
        if mdx_trailing_bytes_reports.len() > 20 {
            println!("    ... and {} more", mdx_trailing_bytes_reports.len() - 20);
        }

        if !mdx_sentinel_counts.is_empty() {
            println!(
                "\n  Post-vertex sentinel patterns (first 3 floats after each mesh's vertex data):"
            );
            for (pattern, count) in &mdx_sentinel_counts {
                println!("    {}: {} mesh nodes", pattern, count);
            }
        }

        println!("\n  MDX terminator strategy results:");
        let total_models = mdx_trailing_bytes_reports.len();
        // Sort strategies by match count descending
        let mut strat_sorted: Vec<_> = mdx_strategy_matches.iter().collect();
        strat_sorted.sort_by(|a, b| b.1.cmp(a.1));
        for (name, count) in &strat_sorted {
            println!(
                "    {}: {}/{} exact ({:.1}%)",
                name,
                count,
                total_models,
                **count as f64 / total_models as f64 * 100.0
            );
        }
        println!(
            "    No strategy matches: {}/{}",
            mdx_no_strategy_match.len(),
            total_models
        );
        if !mdx_no_strategy_match.is_empty() {
            println!("    First 10 unmatched models:");
            for (i, (name, size)) in mdx_no_strategy_match.iter().enumerate().take(10) {
                println!("      [{}] {} (mdx_size={})", i, name, size);
            }
        }

        // Legacy diff distribution for best-match strategy
        if !mdx_terminator_mismatch.is_empty() {
            println!(
                "\n  Best-strategy diff distribution ({} mismatches):",
                mdx_terminator_mismatch.len()
            );
            let mut diff_dist: BTreeMap<isize, u32> = BTreeMap::new();
            for (_, mdx_size, adjusted) in &mdx_terminator_mismatch {
                let diff = *mdx_size as isize - *adjusted as isize;
                *diff_dist.entry(diff).or_insert(0) += 1;
            }
            let mut diff_sorted: Vec<_> = diff_dist.iter().collect();
            diff_sorted.sort_by(|a, b| b.1.cmp(a.1));
            for (diff, count) in diff_sorted.iter().take(15) {
                println!("      diff={}: {} models", diff, count);
            }
            if diff_sorted.len() > 15 {
                println!("      ... and {} more diff values", diff_sorted.len() - 15);
            }
        }
    }

    if !roundtrip_fail.is_empty() {
        let with_aabb = roundtrip_fail.iter().filter(|(_, _, has, _)| *has).count();
        let without_aabb = roundtrip_fail.len() - with_aabb;
        let delta_div_36: Vec<_> = roundtrip_fail
            .iter()
            .filter(|(_, _, _, d)| *d != 0 && *d % 36 == 0)
            .collect();
        println!("\nWrite roundtrip failures ({}):", roundtrip_fail.len());
        println!("  WITH AABB nodes: {}", with_aabb);
        println!("  WITHOUT AABB nodes: {}", without_aabb);
        println!(
            "  MDL delta divisible by 36 (AABB node size): {}/{}",
            delta_div_36.len(),
            roundtrip_fail.iter().filter(|(_, _, _, d)| *d != 0).count()
        );
        // Show delta distribution
        let mut delta_dist: BTreeMap<i64, u32> = BTreeMap::new();
        for (_, _, _, d) in &roundtrip_fail {
            *delta_dist.entry(*d).or_insert(0) += 1;
        }
        println!("  MDL size delta distribution:");
        for (delta, count) in delta_dist.iter().take(20) {
            println!(
                "    delta={}: {} models (= {} AABB nodes)",
                delta,
                count,
                delta / 36
            );
        }
        if delta_dist.len() > 20 {
            println!("    ... and {} more delta values", delta_dist.len() - 20);
        }
        // Show all without AABB
        if without_aabb > 0 {
            println!("  Failures WITHOUT AABB (all {}):", without_aabb);
            for (i, (source, err, _, delta)) in roundtrip_fail
                .iter()
                .filter(|(_, _, has, _)| !has)
                .enumerate()
            {
                println!("    [{}] {} (delta={}) — {}", i, source, delta, err);
            }
        }
        println!();
        for (i, (source, err, has_aabb, delta)) in roundtrip_fail.iter().enumerate().take(30) {
            println!(
                "  [{}] {} (aabb={}, delta={}) — {}",
                i, source, has_aabb, delta, err
            );
        }
        if roundtrip_fail.len() > 30 {
            println!("  ... and {} more", roundtrip_fail.len() - 30);
        }
    }

    if !parse_fail.is_empty() {
        println!("\n--- Parse Failures ({}) ---", parse_fail.len());
        for (i, (source, err)) in parse_fail.iter().enumerate().take(50) {
            println!("  [{}] {} — {}", i, source, err);
        }
        if parse_fail.len() > 50 {
            println!("  ... and {} more", parse_fail.len() - 50);
        }
    }
}

/// Parse a single MDL+MDX pair, collect stats, and attempt write roundtrip.
#[allow(clippy::too_many_arguments)]
fn process_mdl_mdx(
    source: &str,
    mdl_data: &[u8],
    mdx_data: Option<&[u8]>,
    parse_ok: &mut u32,
    parse_fail: &mut Vec<(String, String)>,
    node_type_counts: &mut BTreeMap<String, u32>,
    total_mesh_nodes: &mut u32,
    total_verts: &mut u64,
    meshes_with_positions: &mut u32,
    meshes_with_normals: &mut u32,
    meshes_with_colors: &mut u32,
    meshes_with_uv1: &mut u32,
    meshes_with_uv2: &mut u32,
    meshes_with_uv3: &mut u32,
    meshes_with_uv4: &mut u32,
    meshes_with_tangent: &mut u32,
    vertex_flag_dist: &mut BTreeMap<u32, u32>,
    roundtrip_ok: &mut u32,
    roundtrip_fail: &mut Vec<(String, String, bool, i64)>,
    roundtrip_mdx_size_mismatch: &mut Vec<(String, usize, usize)>,
    roundtrip_mdl_byte_exact: &mut u32,
    roundtrip_mdx_byte_exact: &mut u32,
    roundtrip_mdl_byte_mismatch: &mut Vec<String>,
    roundtrip_mdx_byte_mismatch: &mut Vec<String>,
    mdl_diff_sizes: &mut Vec<usize>,
    mdl_small_diff_reports: &mut Vec<MdlSmallDiffReport>,
    vertex_mismatch_reports: &mut Vec<VertexMismatchReport>,
    mdx_trailing_bytes_reports: &mut Vec<(String, usize, usize)>,
    mdx_sentinel_counts: &mut BTreeMap<String, u32>,
    mdx_strategy_matches: &mut BTreeMap<String, u32>,
    mdx_no_strategy_match: &mut Vec<(String, usize)>,
    mdx_terminator_exact_match: &mut u32,
    mdx_terminator_mismatch: &mut Vec<(String, usize, usize)>,
    roundtrip_detail_budget: &mut u32,
    models_with_anims: &mut u32,
    total_anims: &mut u32,
    extra_stats: &mut MdlExtraStats,
) {
    // Step 1: Parse
    let mdl = match read_mdl_from_bytes(mdl_data, mdx_data) {
        Ok(m) => m,
        Err(e) => {
            parse_fail.push((source.to_string(), format!("{}", e)));
            return;
        }
    };
    *parse_ok += 1;

    if !mdl.animations.is_empty() {
        *models_with_anims += 1;
        *total_anims += mdl.animations.len() as u32;
    }

    // Collect orphan controller data metrics.
    extra_stats.collect_orphan_stats(&mdl);

    // Step 1b: Check for vertex count mismatches and MDX trailing data by
    // reading the raw MDL binary. Uses cumulative MDX cursor matching our
    // reader's pre-order traversal.
    if let Some(mdx) = mdx_data {
        let consumed = check_vertex_count_mismatch(source, mdl_data, mdx, vertex_mismatch_reports);
        if consumed < mdx.len() {
            mdx_trailing_bytes_reports.push((source.to_string(), mdx.len(), consumed));

            // Run per-mesh MDX layout diagnostic with multi-strategy analysis.
            let (diags, best_cursor) = diagnose_mdx_layout(source, mdl_data, mdx);

            // Also compute all strategies via diagnose_mdx_strategies
            let target = mdx.len();
            let strategies = diagnose_mdx_strategies(mdl_data, mdx);

            let mut any_match = false;
            for (name, cursor) in &strategies {
                if *cursor == target {
                    *mdx_strategy_matches.entry(name.to_string()).or_insert(0) += 1;
                    any_match = true;
                }
            }
            if !any_match {
                mdx_no_strategy_match.push((source.to_string(), target));
            }

            // Legacy tracking (strategy A)
            let adjusted_cursor = best_cursor;
            if adjusted_cursor == mdx.len() {
                *mdx_terminator_exact_match += 1;
            } else {
                mdx_terminator_mismatch.push((source.to_string(), mdx.len(), adjusted_cursor));
            }

            // Track sentinel patterns across all models (using tree-order cursor positions)
            for d in &diags {
                if d.stride > 0 && d.vertex_count > 0 && d.cursor_after + 12 <= mdx.len() {
                    let f = d.post_vertex_floats;
                    let sentinel_key =
                        if f[0] == 10_000_000.0 && f[1] == 10_000_000.0 && f[2] == 10_000_000.0 {
                            "10M_sentinel"
                        } else if f[0] == 1_000_000.0 && f[1] == 1_000_000.0 && f[2] == 1_000_000.0
                        {
                            "1M_sentinel"
                        } else if f[0] == 0.0 && f[1] == 0.0 && f[2] == 0.0 {
                            "zeros"
                        } else {
                            "other"
                        };
                    *mdx_sentinel_counts
                        .entry(sentinel_key.to_string())
                        .or_insert(0) += 1u32;
                }
            }
        }
    }

    // Step 2: Collect stats
    let mut mesh_stats = Vec::new();
    collect_mesh_stats(&mdl.root_node, &mut mesh_stats, node_type_counts);

    for stat in &mesh_stats {
        *total_mesh_nodes += 1;
        *total_verts += stat.vertex_count as u64;
        if stat.has_positions {
            *meshes_with_positions += 1;
        }
        if stat.has_normals {
            *meshes_with_normals += 1;
        }
        if stat.has_vertex_colors {
            *meshes_with_colors += 1;
        }
        if stat.has_uv1 {
            *meshes_with_uv1 += 1;
        }
        if stat.has_uv2 {
            *meshes_with_uv2 += 1;
        }
        if stat.has_uv3 {
            *meshes_with_uv3 += 1;
        }
        if stat.has_uv4 {
            *meshes_with_uv4 += 1;
        }
        if stat.has_tangent_space {
            *meshes_with_tangent += 1;
        }
        let flags = stat.effective_flags();
        if flags != 0 {
            *vertex_flag_dist.entry(flags).or_insert(0) += 1;
        }
    }

    // Step 3: Write roundtrip — write MDL+MDX, re-read, verify
    let model_has_aabb = has_aabb_node(&mdl.root_node);
    let write_result = match write_mdl_with_mdx_to_vec(&mdl) {
        Ok(r) => r,
        Err(e) => {
            roundtrip_fail.push((
                source.to_string(),
                format!("write: {}", e),
                model_has_aabb,
                0,
            ));
            return;
        }
    };

    let mdl_delta = write_result.mdl_bytes.len() as i64 - mdl_data.len() as i64;
    extra_stats.record_size_delta(mdl_delta);

    if write_result.mdl_bytes == mdl_data {
        *roundtrip_mdl_byte_exact += 1;
    } else {
        // For the first 5 mismatches, report the first 10 byte differences.
        if roundtrip_mdl_byte_mismatch.len() < 5 {
            let min_len = write_result.mdl_bytes.len().min(mdl_data.len());
            let mut diffs = Vec::new();
            for (i, (&ours, &vanilla)) in write_result
                .mdl_bytes
                .iter()
                .zip(mdl_data.iter())
                .enumerate()
                .take(min_len)
            {
                if ours != vanilla && diffs.len() < 10 {
                    diffs.push(format!(
                        "  +0x{:04X}: ours=0x{:02X} vanilla=0x{:02X}",
                        i, ours, vanilla
                    ));
                }
            }
            if write_result.mdl_bytes.len() != mdl_data.len() {
                diffs.push(format!(
                    "  size: ours={} vanilla={}",
                    write_result.mdl_bytes.len(),
                    mdl_data.len()
                ));
            }
            println!("[MDL DIFF] {} (delta={}):", source, mdl_delta);
            for d in &diffs {
                println!("{}", d);
            }
        }
        // Count total differing bytes for histogram
        let min_len = write_result.mdl_bytes.len().min(mdl_data.len());
        let max_len = write_result.mdl_bytes.len().max(mdl_data.len());
        let mut diff_count = max_len - min_len; // bytes only in longer version
        let mut all_diffs: Vec<(usize, u8, u8)> = Vec::new();
        for i in 0..min_len {
            if write_result.mdl_bytes[i] != mdl_data[i] {
                diff_count += 1;
                // Collect all individual byte diffs (cap at 8 for safety)
                if all_diffs.len() < 8 {
                    all_diffs.push((i, mdl_data[i], write_result.mdl_bytes[i]));
                }
            }
        }
        mdl_diff_sizes.push(diff_count);
        if diff_count >= 1 && diff_count <= 4 && write_result.mdl_bytes.len() == mdl_data.len() {
            mdl_small_diff_reports.push(MdlSmallDiffReport {
                source: source.to_string(),
                diffs: all_diffs,
            });
        }
        roundtrip_mdl_byte_mismatch.push(source.to_string());
    }

    // Check MDX size parity (if we had original MDX data)
    if let Some(orig_mdx) = mdx_data {
        if write_result.mdx_bytes == orig_mdx {
            *roundtrip_mdx_byte_exact += 1;
        } else {
            roundtrip_mdx_byte_mismatch.push(source.to_string());
        }
        if write_result.mdx_bytes.len() != orig_mdx.len() {
            roundtrip_mdx_size_mismatch.push((
                source.to_string(),
                orig_mdx.len(),
                write_result.mdx_bytes.len(),
            ));
        }
    } else if write_result.mdx_bytes.is_empty() {
        *roundtrip_mdx_byte_exact += 1;
    } else {
        roundtrip_mdx_byte_mismatch.push(source.to_string());
    }

    // Re-read the written data
    let mdx_for_reread = if write_result.mdx_bytes.is_empty() {
        None
    } else {
        Some(write_result.mdx_bytes.as_slice())
    };

    match read_mdl_from_bytes(&write_result.mdl_bytes, mdx_for_reread) {
        Ok(reread) => {
            // Verify structural equality using bitwise f32 comparison (NaN == NaN)
            let diff = describe_mdl_diff(&mdl, &reread);
            if diff != "identical" {
                // For the first few failures, dump detailed MDX layout comparison
                if *roundtrip_detail_budget > 0 {
                    *roundtrip_detail_budget -= 1;
                    dump_mdx_layout_comparison(
                        source,
                        mdl_data,
                        mdx_data,
                        &write_result.mdl_bytes,
                        &write_result.mdx_bytes,
                    );
                }
                roundtrip_fail.push((source.to_string(), diff, model_has_aabb, mdl_delta));
            } else {
                *roundtrip_ok += 1;
            }
        }
        Err(e) => {
            roundtrip_fail.push((
                source.to_string(),
                format!("re-read: {}", e),
                model_has_aabb,
                mdl_delta,
            ));
        }
    }
}

/// Collected MDL size and structural metrics beyond byte-exact comparison.
#[derive(Default)]
struct MdlExtraStats {
    /// Models where roundtrip MDL has the same size as original.
    mdl_size_exact: u32,
    /// Models where roundtrip MDL is shorter than original.
    mdl_size_shorter: u32,
    /// Models where roundtrip MDL is longer than original.
    mdl_size_longer: u32,
    /// Models where at least one node (geometry or animation) has orphan controller data.
    orphan_data_models: u32,
    /// Total orphan controller data floats across all models.
    orphan_data_total_floats: u64,
    /// Models where at least one animation node has orphan controller data.
    orphan_data_anim_models: u32,
    /// Total orphan controller data floats in animation nodes only.
    orphan_data_anim_floats: u64,
    /// Distribution of MDL size deltas (roundtrip - original) for non-zero deltas.
    mdl_size_delta_dist: BTreeMap<i64, u32>,
}

impl MdlExtraStats {
    /// Collect orphan controller data metrics from a parsed model.
    fn collect_orphan_stats(&mut self, mdl: &Mdl) {
        let (geo_floats, anim_floats) = count_orphan_floats(mdl);
        if geo_floats + anim_floats > 0 {
            self.orphan_data_models += 1;
            self.orphan_data_total_floats += (geo_floats + anim_floats) as u64;
        }
        if anim_floats > 0 {
            self.orphan_data_anim_models += 1;
            self.orphan_data_anim_floats += anim_floats as u64;
        }
    }

    /// Record MDL size delta from a roundtrip write.
    fn record_size_delta(&mut self, delta: i64) {
        if delta == 0 {
            self.mdl_size_exact += 1;
        } else if delta < 0 {
            self.mdl_size_shorter += 1;
            *self.mdl_size_delta_dist.entry(delta).or_insert(0) += 1;
        } else {
            self.mdl_size_longer += 1;
            *self.mdl_size_delta_dist.entry(delta).or_insert(0) += 1;
        }
    }
}

/// Count total orphan controller data floats in geometry + animation trees.
fn count_orphan_floats(mdl: &Mdl) -> (usize, usize) {
    let geo = count_orphan_in_node(&mdl.root_node);
    let mut anim = 0usize;
    for animation in &mdl.animations {
        anim += count_orphan_in_anim_node(&animation.root_node);
    }
    (geo, anim)
}

fn count_orphan_in_node(node: &MdlNode) -> usize {
    let mut total = node.orphan_controller_data.len();
    for child in &node.children {
        total += count_orphan_in_node(child);
    }
    total
}

fn count_orphan_in_anim_node(node: &MdlAnimNode) -> usize {
    let mut total = node.orphan_controller_data.len();
    for child in &node.children {
        total += count_orphan_in_anim_node(child);
    }
    total
}

/// Detailed report for a model with 1-4 byte MDL diff.
struct MdlSmallDiffReport {
    source: String,
    /// Each entry: (offset, vanilla_byte, written_byte)
    diffs: Vec<(usize, u8, u8)>,
}

/// Report for a single mesh node with vertex count mismatch.
struct VertexMismatchReport {
    source: String,
    node_name: String,
    declared_vertex_count: u16,
    max_readable_vertices: usize,
    /// Cumulative MDX file offset for this mesh (sum of preceding meshes' data).
    mdx_cumulative_offset: usize,
    stride: u32,
    mdx_size: usize,
    classification: u8,
}

/// Walk raw MDL binary to find mesh nodes where declared vertex_count exceeds
/// what the MDX buffer can provide. Uses recursive pre-order traversal with a
/// cumulative MDX cursor, matching the reader's traversal order.
///
/// Returns the final MDX cursor position (total bytes consumed by all meshes).
/// Compare with `mdx_data.len()` to find trailing/padding bytes.
///
/// `mdx_data_offset` in the mesh header is an MDL content-relative offset
/// (NOT an MDX file offset). The MDX file is a flat concatenation of per-mesh
/// interleaved vertex data in tree traversal order.
fn check_vertex_count_mismatch(
    source: &str,
    mdl_data: &[u8],
    mdx_data: &[u8],
    reports: &mut Vec<VertexMismatchReport>,
) -> usize {
    const WRAPPER: usize = 12;
    if mdl_data.len() < WRAPPER + 0xC4 {
        return 0;
    }
    let h = &mdl_data[WRAPPER..]; // content blob

    let classification = h[0x50] & 0x7F;
    let root_offset = u32::from_le_bytes(h[0x28..0x2C].try_into().unwrap()) as usize;
    let name_offsets_ptr = u32::from_le_bytes(h[0xB8..0xBC].try_into().unwrap()) as usize;
    let name_count = u32::from_le_bytes(h[0xBC..0xC0].try_into().unwrap()) as usize;
    let names = read_name_table(h, name_offsets_ptr, name_count);

    let mut mdx_cursor: usize = 0;
    check_vertex_count_node(
        source,
        h,
        mdx_data,
        root_offset,
        &names,
        classification,
        &mut mdx_cursor,
        reports,
    );
    mdx_cursor
}

/// Recursive pre-order walk of node tree for vertex count mismatch checking.
/// Matches the reader's traversal order so the cumulative MDX cursor is correct.
#[allow(clippy::too_many_arguments)]
fn check_vertex_count_node(
    source: &str,
    h: &[u8],
    mdx_data: &[u8],
    offset: usize,
    names: &[String],
    classification: u8,
    mdx_cursor: &mut usize,
    reports: &mut Vec<VertexMismatchReport>,
) {
    if offset + 0x50 > h.len() {
        return;
    }

    let node_type = u16::from_le_bytes(h[offset..offset + 2].try_into().unwrap());
    let node_id = u16::from_le_bytes(h[offset + 4..offset + 6].try_into().unwrap()) as usize;
    let node_name = if node_id < names.len() {
        names[node_id].clone()
    } else {
        format!("Node_{}", node_id)
    };

    // Check mesh nodes (flag bit 0x20) — this runs BEFORE children, matching reader order.
    if (node_type & 0x0020) != 0 {
        // Calculate mesh extra header offset (after base + type-specific headers)
        let mut mesh_extra_offset = offset + 0x50;
        if (node_type & 0x0002) != 0 {
            mesh_extra_offset += 0x5C; // Light
        }
        if (node_type & 0x0004) != 0 {
            mesh_extra_offset += 0xE0; // Emitter
        }
        // Camera: 0 extra bytes
        if (node_type & 0x0010) != 0 {
            mesh_extra_offset += 0x24; // Reference
        }

        if mesh_extra_offset + 0x14C <= h.len() {
            let stride = u32::from_le_bytes(
                h[mesh_extra_offset + 0xFC..mesh_extra_offset + 0x100]
                    .try_into()
                    .unwrap(),
            );
            let vertex_count = u16::from_le_bytes(
                h[mesh_extra_offset + 0x130..mesh_extra_offset + 0x132]
                    .try_into()
                    .unwrap(),
            );

            if stride > 0 && vertex_count > 0 {
                let mdx_base = *mdx_cursor;
                let needed_bytes = mdx_base + (vertex_count as usize * stride as usize);
                let max_readable = if mdx_data.len() > mdx_base {
                    (mdx_data.len() - mdx_base) / stride as usize
                } else {
                    0
                };

                if needed_bytes > mdx_data.len() {
                    reports.push(VertexMismatchReport {
                        source: source.to_string(),
                        node_name,
                        declared_vertex_count: vertex_count,
                        max_readable_vertices: max_readable,
                        mdx_cumulative_offset: mdx_base,
                        stride,
                        mdx_size: mdx_data.len(),
                        classification,
                    });
                }

                // Advance cursor (matches reader behavior: always advance by
                // declared vertex_count * stride, even if truncated).
                *mdx_cursor = mdx_base + (vertex_count as usize * stride as usize);
            }
        }
    }

    // Recurse into children in order (matching reader's pre-order traversal).
    let children_array_offset =
        u32::from_le_bytes(h[offset + 0x2C..offset + 0x30].try_into().unwrap()) as usize;
    let child_count =
        u32::from_le_bytes(h[offset + 0x30..offset + 0x34].try_into().unwrap()) as usize;
    for i in 0..child_count {
        let ptr = children_array_offset + i * 4;
        if ptr + 4 > h.len() {
            break;
        }
        let child_offset = u32::from_le_bytes(h[ptr..ptr + 4].try_into().unwrap()) as usize;
        check_vertex_count_node(
            source,
            h,
            mdx_data,
            child_offset,
            names,
            classification,
            mdx_cursor,
            reports,
        );
    }
}

/// Per-mesh MDX diagnostic: compares stored mdx_data_offset against cumulative
/// cursor and checks for sentinel/terminator values between mesh data regions.
///
/// This investigates the hypothesis (from PyKotor/MDLOps) that each mesh's MDX
/// data is followed by a terminator row + alignment padding.
#[derive(Clone)]
struct MdxMeshDiag {
    node_type: u16,
    vertex_count: u16,
    stride: u32,
    stored_mdx_offset: u32,
    cumulative_cursor: usize,
    cursor_after: usize,
    /// First 12 bytes (3 floats) right after vertex data in MDX
    post_vertex_floats: [f32; 3],
}

/// Collect mesh info from the MDL binary, returning diagnostics per mesh.
/// Does NOT compute MDX cursors — the caller determines layout order.
fn collect_mesh_diags(mdl_data: &[u8], mdx_data: &[u8]) -> Vec<MdxMeshDiag> {
    const WRAPPER: usize = 12;
    if mdl_data.len() < WRAPPER + 0xC4 {
        return Vec::new();
    }
    let h = &mdl_data[WRAPPER..];
    let root_offset = u32::from_le_bytes(h[0x28..0x2C].try_into().unwrap()) as usize;
    let mut diags = Vec::new();
    collect_mesh_diags_node(h, mdx_data, root_offset, &mut diags);
    diags
}

fn collect_mesh_diags_node(
    h: &[u8],
    _mdx_data: &[u8],
    offset: usize,
    diags: &mut Vec<MdxMeshDiag>,
) {
    if offset + 0x50 > h.len() {
        return;
    }

    let node_type = u16::from_le_bytes(h[offset..offset + 2].try_into().unwrap());

    if (node_type & 0x0020) != 0 {
        let mut mesh_extra_offset = offset + 0x50;
        if (node_type & 0x0002) != 0 {
            mesh_extra_offset += 0x5C;
        }
        if (node_type & 0x0004) != 0 {
            mesh_extra_offset += 0xE0;
        }
        if (node_type & 0x0010) != 0 {
            mesh_extra_offset += 0x24;
        }

        if mesh_extra_offset + 0x14C <= h.len() {
            let stride = u32::from_le_bytes(
                h[mesh_extra_offset + 0xFC..mesh_extra_offset + 0x100]
                    .try_into()
                    .unwrap(),
            );
            let vertex_count = u16::from_le_bytes(
                h[mesh_extra_offset + 0x130..mesh_extra_offset + 0x132]
                    .try_into()
                    .unwrap(),
            );
            let stored_mdx_offset = u32::from_le_bytes(
                h[mesh_extra_offset + 0x148..mesh_extra_offset + 0x14C]
                    .try_into()
                    .unwrap(),
            );

            diags.push(MdxMeshDiag {
                node_type,
                vertex_count,
                stride,
                stored_mdx_offset,
                cumulative_cursor: 0,         // filled in by caller
                cursor_after: 0,              // filled in by caller
                post_vertex_floats: [0.0; 3], // filled in by caller
            });
        }
    }

    // Recurse children in order
    let children_array_offset =
        u32::from_le_bytes(h[offset + 0x2C..offset + 0x30].try_into().unwrap()) as usize;
    let child_count =
        u32::from_le_bytes(h[offset + 0x30..offset + 0x34].try_into().unwrap()) as usize;
    for i in 0..child_count {
        let ptr = children_array_offset + i * 4;
        if ptr + 4 > h.len() {
            break;
        }
        let child_offset = u32::from_le_bytes(h[ptr..ptr + 4].try_into().unwrap()) as usize;
        collect_mesh_diags_node(h, _mdx_data, child_offset, diags);
    }
}

/// Compute all strategy cursors for a given MDL/MDX pair.
fn diagnose_mdx_strategies(mdl_data: &[u8], mdx_data: &[u8]) -> Vec<(&'static str, usize)> {
    let diags = collect_mesh_diags(mdl_data, mdx_data);
    if diags.is_empty() {
        return Vec::new();
    }
    compute_all_strategies(&diags, mdx_data)
}

/// Scan the MDX file for sentinel float patterns (10M and 1M) and count them.
/// Returns the number of sentinels found and their offsets.
fn scan_mdx_sentinels(mdx_data: &[u8]) -> Vec<(usize, f32)> {
    let mut sentinels = Vec::new();
    if mdx_data.len() < 12 {
        return sentinels;
    }
    // Scan every 4-byte-aligned position for 3 consecutive identical sentinel floats
    let sentinel_10m = 10_000_000.0f32.to_bits();
    let sentinel_1m = 1_000_000.0f32.to_bits();
    let mut i = 0;
    while i + 12 <= mdx_data.len() {
        let f0 = u32::from_le_bytes(mdx_data[i..i + 4].try_into().unwrap());
        let f1 = u32::from_le_bytes(mdx_data[i + 4..i + 8].try_into().unwrap());
        let f2 = u32::from_le_bytes(mdx_data[i + 8..i + 12].try_into().unwrap());
        if f0 == sentinel_10m && f1 == sentinel_10m && f2 == sentinel_10m {
            sentinels.push((i, 10_000_000.0));
            i += 12; // skip past this sentinel
        } else if f0 == sentinel_1m && f1 == sentinel_1m && f2 == sentinel_1m {
            sentinels.push((i, 1_000_000.0));
            i += 12;
        } else {
            i += 4; // scan at 4-byte alignment
        }
    }
    sentinels
}

fn compute_all_strategies(diags: &[MdxMeshDiag], mdx_data: &[u8]) -> Vec<(&'static str, usize)> {
    let cursor_a = compute_mdx_cursor(diags, mdx_data, |_i, _c, s| std::cmp::max(s as usize, 32));
    let cursor_b = compute_mdx_cursor(diags, mdx_data, |i, c, s| {
        if i == c - 1 {
            s as usize
        } else {
            std::cmp::max(s as usize, 32)
        }
    });
    let cursor_c =
        compute_mdx_cursor_split(diags, mdx_data, |_i, _c, s| std::cmp::max(s as usize, 32));
    let cursor_d = compute_mdx_cursor_split(diags, mdx_data, |i, c, s| {
        if i == c - 1 {
            s as usize
        } else {
            std::cmp::max(s as usize, 32)
        }
    });
    let cursor_e = compute_mdx_cursor_split_last_only(diags, mdx_data);
    let cursor_f = compute_mdx_cursor(diags, mdx_data, |_i, _c, s| s as usize);

    // G: sorted by stored_mdx_offset, last = stride
    let cursor_g = {
        let mut sorted = diags.to_vec();
        sorted.sort_by_key(|d| d.stored_mdx_offset);
        let count = sorted.len();
        let mut c = 0usize;
        for (idx, d) in sorted.iter().enumerate() {
            if d.stride > 0 {
                let term = if idx == count - 1 {
                    d.stride as usize
                } else {
                    std::cmp::max(d.stride as usize, 32)
                };
                c += d.vertex_count as usize * d.stride as usize + term;
            }
        }
        c
    };

    // H: split, include terminator for zero-vertex meshes too
    let cursor_h = {
        let non_skin: Vec<_> = diags
            .iter()
            .filter(|d| (d.node_type & 0x0040) == 0 && d.stride > 0)
            .collect();
        let skin: Vec<_> = diags
            .iter()
            .filter(|d| (d.node_type & 0x0040) != 0 && d.stride > 0)
            .collect();
        let mut ordered: Vec<&MdxMeshDiag> = Vec::new();
        ordered.extend(&non_skin);
        ordered.extend(&skin);
        let total = ordered.len();
        let mut c = 0usize;
        for (idx, d) in ordered.iter().enumerate() {
            let term = if idx == total - 1 {
                d.stride as usize
            } else {
                std::cmp::max(d.stride as usize, 32)
            };
            c += d.vertex_count as usize * d.stride as usize + term;
        }
        c
    };

    // I: sorted by stored_mdx_offset within each group, split non-skin/skin, last = stride
    let cursor_i = {
        let mut non_skin: Vec<_> = diags
            .iter()
            .filter(|d| (d.node_type & 0x0040) == 0 && d.stride > 0)
            .cloned()
            .collect::<Vec<_>>();
        let mut skin: Vec<_> = diags
            .iter()
            .filter(|d| (d.node_type & 0x0040) != 0 && d.stride > 0)
            .cloned()
            .collect::<Vec<_>>();
        non_skin.sort_by_key(|d| d.stored_mdx_offset);
        skin.sort_by_key(|d| d.stored_mdx_offset);
        let mut ordered: Vec<&MdxMeshDiag> = Vec::new();
        for d in &non_skin {
            ordered.push(d);
        }
        for d in &skin {
            ordered.push(d);
        }
        let total = ordered.len();
        let mut c = 0usize;
        for (idx, d) in ordered.iter().enumerate() {
            let term = if idx == total - 1 {
                d.stride as usize
            } else {
                std::cmp::max(d.stride as usize, 32)
            };
            c += d.vertex_count as usize * d.stride as usize + term;
        }
        c
    };

    // Strategy J: use sentinel scan to determine actual terminator positions
    // For each mesh, find the sentinel right after vertex data ends.
    // The terminator ends at the next mesh's data start or MDX file end.
    let cursor_j = {
        let sentinels = scan_mdx_sentinels(mdx_data);
        let mut cursor = 0usize;
        let count = diags.len();
        for (idx, d) in diags.iter().enumerate() {
            if d.stride == 0 {
                continue;
            }
            let data_end = cursor + d.vertex_count as usize * d.stride as usize;
            // Find sentinel at or near data_end
            if let Some(&(sent_offset, _)) = sentinels.iter().find(|(off, _)| *off == data_end) {
                // Found sentinel exactly at data_end. Terminator row follows.
                // Find how big the terminator is by looking at the zero-padding after the 12 sentinel bytes
                let mut term_end = sent_offset + 12;
                while term_end < mdx_data.len() && term_end < sent_offset + 128 {
                    if mdx_data[term_end] != 0 {
                        break;
                    }
                    term_end += 1;
                }
                // Align term_end to 4 bytes
                term_end = (term_end + 3) & !3;
                cursor = term_end;
            } else {
                // No sentinel found at expected position — use max(stride, 32)
                let term = if idx == count - 1 {
                    d.stride as usize
                } else {
                    std::cmp::max(d.stride as usize, 32)
                };
                cursor = data_end + term;
            }
        }
        cursor
    };

    vec![
        ("A:all_max32", cursor_a),
        ("B:last_stride", cursor_b),
        ("C:split_max32", cursor_c),
        ("D:split_grp_last", cursor_d),
        ("E:split_last_only", cursor_e),
        ("F:all_stride", cursor_f),
        ("G:sorted_last_stride", cursor_g),
        ("H:split_zero_vert", cursor_h),
        ("I:sorted_split_last", cursor_i),
        ("J:sentinel_scan", cursor_j),
    ]
}

/// Try multiple terminator layout strategies, return the one that matches MDX size.
/// Returns (diagnostics_with_tree_order_cursors, best_cursor).
fn diagnose_mdx_layout(
    _source: &str,
    mdl_data: &[u8],
    mdx_data: &[u8],
) -> (Vec<MdxMeshDiag>, usize) {
    let diags = collect_mesh_diags(mdl_data, mdx_data);
    if diags.is_empty() {
        return (Vec::new(), 0);
    }

    let strategies = compute_all_strategies(&diags, mdx_data);
    let target = mdx_data.len();

    // Find exact match or closest
    let best = strategies
        .iter()
        .find(|(_, c)| *c == target)
        .unwrap_or_else(|| {
            strategies
                .iter()
                .min_by_key(|(_, c)| (*c as isize - target as isize).unsigned_abs())
                .unwrap()
        });

    // Build diags with cursors using best strategy for display purposes
    // (use strategy A's simple approach for the diag output)
    let mut cursor = 0usize;
    let mut out_diags = diags;
    for d in &mut out_diags {
        d.cumulative_cursor = cursor;
        let data_end = cursor + d.vertex_count as usize * d.stride as usize;
        d.cursor_after = data_end;
        // Read sentinel floats
        if data_end + 12 <= mdx_data.len() {
            for (i, f) in d.post_vertex_floats.iter_mut().enumerate() {
                let o = data_end + i * 4;
                *f = f32::from_le_bytes(mdx_data[o..o + 4].try_into().unwrap());
            }
        }
        if d.stride > 0 {
            let term = std::cmp::max(d.stride as usize, 32);
            cursor = data_end + term;
        }
    }

    (out_diags, best.1)
}

/// Compute MDX cursor for meshes in tree order (interleaved).
fn compute_mdx_cursor(
    diags: &[MdxMeshDiag],
    _mdx_data: &[u8],
    term_fn: impl Fn(usize, usize, u32) -> usize,
) -> usize {
    let count = diags.len();
    let mut cursor = 0usize;
    for (idx, d) in diags.iter().enumerate() {
        if d.stride > 0 {
            cursor += d.vertex_count as usize * d.stride as usize + term_fn(idx, count, d.stride);
        }
    }
    cursor
}

/// Compute MDX cursor with non-skin first, then skin.
fn compute_mdx_cursor_split(
    diags: &[MdxMeshDiag],
    _mdx_data: &[u8],
    term_fn: impl Fn(usize, usize, u32) -> usize,
) -> usize {
    let non_skin: Vec<_> = diags
        .iter()
        .filter(|d| (d.node_type & 0x0040) == 0)
        .collect();
    let skin: Vec<_> = diags
        .iter()
        .filter(|d| (d.node_type & 0x0040) != 0)
        .collect();

    let mut cursor = 0usize;
    let ns_count = non_skin.len();
    for (idx, d) in non_skin.iter().enumerate() {
        if d.stride > 0 {
            cursor +=
                d.vertex_count as usize * d.stride as usize + term_fn(idx, ns_count, d.stride);
        }
    }
    let s_count = skin.len();
    for (idx, d) in skin.iter().enumerate() {
        if d.stride > 0 {
            cursor += d.vertex_count as usize * d.stride as usize + term_fn(idx, s_count, d.stride);
        }
    }
    cursor
}

/// Non-skin first, then skin. Only the very last mesh overall uses stride instead of max(stride,32).
fn compute_mdx_cursor_split_last_only(diags: &[MdxMeshDiag], _mdx_data: &[u8]) -> usize {
    let non_skin: Vec<_> = diags
        .iter()
        .filter(|d| (d.node_type & 0x0040) == 0)
        .collect();
    let skin: Vec<_> = diags
        .iter()
        .filter(|d| (d.node_type & 0x0040) != 0)
        .collect();

    // Build combined order: non-skin then skin
    let mut ordered: Vec<&MdxMeshDiag> = Vec::new();
    ordered.extend(&non_skin);
    ordered.extend(&skin);

    let total = ordered.len();
    let mut cursor = 0usize;
    for (idx, d) in ordered.iter().enumerate() {
        if d.stride > 0 {
            let term = if idx == total - 1 {
                d.stride as usize
            } else {
                std::cmp::max(d.stride as usize, 32)
            };
            cursor += d.vertex_count as usize * d.stride as usize + term;
        }
    }
    cursor
}

/// Dump detailed MDX layout comparison between original and written files.
/// This helps diagnose why vertex data differs after roundtrip.
fn dump_mdx_layout_comparison(
    source: &str,
    orig_mdl: &[u8],
    orig_mdx: Option<&[u8]>,
    written_mdl: &[u8],
    written_mdx: &[u8],
) {
    println!("\n  === ROUNDTRIP LAYOUT DETAIL: {} ===", source);
    println!(
        "  Orig MDL: {} bytes, Orig MDX: {} bytes",
        orig_mdl.len(),
        orig_mdx.map_or(0, |m| m.len())
    );
    println!(
        "  Written MDL: {} bytes, Written MDX: {} bytes",
        written_mdl.len(),
        written_mdx.len()
    );

    // Walk the first mesh node in each file and compare MDX layout fields
    dump_mesh_layouts("  ORIG", orig_mdl, orig_mdx);
    dump_mesh_layouts("  WRITTEN", written_mdl, Some(written_mdx));
}

/// Walk raw MDL binary and dump MDX layout fields for each mesh node.
fn dump_mesh_layouts(label: &str, mdl_data: &[u8], mdx_data: Option<&[u8]>) {
    const WRAPPER: usize = 12;
    if mdl_data.len() < WRAPPER + 0xC4 {
        println!("{}: MDL too small", label);
        return;
    }
    let h = &mdl_data[WRAPPER..];
    let root_offset = u32::from_le_bytes(h[0x28..0x2C].try_into().unwrap()) as usize;
    let node_count = u32::from_le_bytes(h[0x2C..0x30].try_into().unwrap()) as usize;
    let name_offsets_ptr = u32::from_le_bytes(h[0xB8..0xBC].try_into().unwrap()) as usize;
    let name_count = u32::from_le_bytes(h[0xBC..0xC0].try_into().unwrap()) as usize;
    let names = read_name_table(h, name_offsets_ptr, name_count);

    let mut stack: Vec<usize> = vec![root_offset];
    let mut visited = 0usize;
    let mut mesh_idx = 0;

    while let Some(offset) = stack.pop() {
        if visited >= node_count || mesh_idx >= 3 {
            break;
        }
        if offset + 0x50 > h.len() {
            continue;
        }
        visited += 1;

        let node_type = u16::from_le_bytes(h[offset..offset + 2].try_into().unwrap());
        let node_id = u16::from_le_bytes(h[offset + 4..offset + 6].try_into().unwrap()) as usize;
        let node_name = if node_id < names.len() {
            &names[node_id]
        } else {
            "<unknown>"
        };

        // Push children
        let children_array_offset =
            u32::from_le_bytes(h[offset + 0x2C..offset + 0x30].try_into().unwrap()) as usize;
        let child_count =
            u32::from_le_bytes(h[offset + 0x30..offset + 0x34].try_into().unwrap()) as usize;
        for i in 0..child_count {
            let ptr = children_array_offset + i * 4;
            if ptr + 4 > h.len() {
                break;
            }
            let child_offset = u32::from_le_bytes(h[ptr..ptr + 4].try_into().unwrap()) as usize;
            stack.push(child_offset);
        }

        if (node_type & 0x0020) == 0 {
            continue;
        }

        // Calculate mesh extra offset
        let mut meo = offset + 0x50;
        if (node_type & 0x0002) != 0 {
            meo += 0x5C;
        }
        if (node_type & 0x0004) != 0 {
            meo += 0xE0;
        }
        if (node_type & 0x0010) != 0 {
            meo += 0x24;
        }

        if meo + 0x14C > h.len() {
            continue;
        }

        let stride = u32::from_le_bytes(h[meo + 0xFC..meo + 0x100].try_into().unwrap());
        let flags = u32::from_le_bytes(h[meo + 0x100..meo + 0x104].try_into().unwrap());
        let pos_off = i32::from_le_bytes(h[meo + 0x104..meo + 0x108].try_into().unwrap());
        let norm_off = i32::from_le_bytes(h[meo + 0x108..meo + 0x10C].try_into().unwrap());
        let color_off = i32::from_le_bytes(h[meo + 0x10C..meo + 0x110].try_into().unwrap());
        let uv1_off = i32::from_le_bytes(h[meo + 0x110..meo + 0x114].try_into().unwrap());
        let vertex_count = u16::from_le_bytes(h[meo + 0x130..meo + 0x132].try_into().unwrap());
        let mdx_offset = u32::from_le_bytes(h[meo + 0x148..meo + 0x14C].try_into().unwrap());

        println!(
            "{} mesh[{}] \"{}\" (type={:#06x}): stride={} flags={:#06x} verts={} mdx_off={}",
            label, mesh_idx, node_name, node_type, stride, flags, vertex_count, mdx_offset
        );
        println!(
            "{}   attr offsets: pos={} norm={} color={} uv1={}",
            label, pos_off, norm_off, color_off, uv1_off
        );

        // Dump first 3 positions from MDX if available
        if let Some(mdx) = mdx_data {
            if stride > 0 && pos_off >= 0 && vertex_count > 0 {
                let count = (vertex_count as usize).min(3);
                for i in 0..count {
                    let base = mdx_offset as usize + i * stride as usize + pos_off as usize;
                    if base + 12 <= mdx.len() {
                        let x = f32::from_le_bytes(mdx[base..base + 4].try_into().unwrap());
                        let y = f32::from_le_bytes(mdx[base + 4..base + 8].try_into().unwrap());
                        let z = f32::from_le_bytes(mdx[base + 8..base + 12].try_into().unwrap());
                        println!("{}   pos[{}] = [{:.6}, {:.6}, {:.6}]", label, i, x, y, z);
                    }
                }
            }
        }
        mesh_idx += 1;
    }
}

// --- Bitwise f32 comparison helpers (NaN == NaN when bits match) ---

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

fn controller_bitwise_eq(
    a: &rakata_formats::MdlController,
    b: &rakata_formats::MdlController,
) -> bool {
    a.controller_type == b.controller_type
        && a.key_unknown_04 == b.key_unknown_04
        && a.key_unknown_0d == b.key_unknown_0d
        && a.keys.len() == b.keys.len()
        && a.keys.iter().zip(b.keys.iter()).all(|(ka, kb)| {
            f32_bitwise_eq(ka.time, kb.time) && f32_vec_bitwise_eq(&ka.values, &kb.values)
        })
}

/// Walks two Mdl trees and returns a string describing the first difference found.
fn describe_mdl_diff(a: &rakata_formats::Mdl, b: &rakata_formats::Mdl) -> String {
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

fn describe_node_diff(
    a: &rakata_formats::MdlNode,
    b: &rakata_formats::MdlNode,
    path: &str,
) -> String {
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
            // Find first differing position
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
        // Compare typed mesh header fields.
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

fn count_node_types(node: &rakata_formats::MdlNode, counts: &mut BTreeMap<String, u32>) {
    let type_name = match &node.node_data {
        MdlNodeData::Base => "Base",
        MdlNodeData::Light(_) => "Light",
        MdlNodeData::Emitter(_) => "Emitter",
        MdlNodeData::Camera(_) => "Camera",
        MdlNodeData::Reference(_) => "Reference",
        MdlNodeData::Mesh(_) => "Mesh",
        MdlNodeData::Skin(_) => "Skin",
        MdlNodeData::AnimMesh(_) => "AnimMesh",
        MdlNodeData::Dangly(_) => "Dangly",
        MdlNodeData::Aabb(_) => "Aabb",
        MdlNodeData::Saber(_) => "Saber",
    };
    *counts.entry(type_name.to_string()).or_insert(0) += 1;
    for child in &node.children {
        count_node_types(child, counts);
    }
}

fn has_aabb_node(node: &rakata_formats::MdlNode) -> bool {
    if matches!(&node.node_data, MdlNodeData::Aabb(_)) {
        return true;
    }
    node.children.iter().any(has_aabb_node)
}

// ---------------------------------------------------------------------------
// mdl-cexo-stats: Count CExoArrayList source pointer patterns across all meshes
// ---------------------------------------------------------------------------

fn collect_all_meshes<'a>(node: &'a rakata_formats::MdlNode, meshes: &mut Vec<&'a MdlMesh>) {
    if let Some(mesh) = node.node_data.mesh() {
        meshes.push(mesh);
    }
    for child in &node.children {
        collect_all_meshes(child, meshes);
    }
}

fn cmd_mdl_anim_root_survey(game_dir: &Path) {
    let mdl_type = ResourceType::Mdl.type_id();
    let chitin = Chitin::read_from_root(game_dir).expect("failed to load chitin");
    let key = chitin.key();

    let mdl_resources: Vec<_> = key
        .resources
        .iter()
        .filter(|r| r.resource_type.raw_id() == mdl_type)
        .collect();

    let mut total = 0u32;
    let mut mismatch = 0u32;
    let mut mismatch_names: Vec<(String, String)> = Vec::new();
    let mdl_type_code = ResourceTypeCode::from(ResourceType::Mdl);

    for res in &mdl_resources {
        let resref_str = res.resref.to_lowercase();
        let rr = match rakata_core::ResRef::new(&resref_str) {
            Ok(r) => r,
            Err(_) => continue,
        };
        let mdl_data: Vec<u8> = match chitin.resource(&rr, mdl_type_code) {
            Ok(Some(d)) => d,
            _ => continue,
        };
        if mdl_data.len() < 12 + 0xC4 {
            continue;
        }
        total += 1;
        let content = &mdl_data[12..];
        let root_ptr = u32::from_le_bytes(content[0x28..0x2C].try_into().unwrap());
        let anim_root = u32::from_le_bytes(content[0xA8..0xAC].try_into().unwrap());
        if root_ptr != anim_root {
            mismatch += 1;
            let ar = anim_root as usize;
            let name = if ar + 6 <= content.len() {
                let name_idx =
                    u16::from_le_bytes(content[ar + 4..ar + 6].try_into().unwrap()) as usize;
                let name_ptr_off =
                    u32::from_le_bytes(content[0xB8..0xBC].try_into().unwrap()) as usize;
                let name_count =
                    u32::from_le_bytes(content[0xBC..0xC0].try_into().unwrap()) as usize;
                if name_idx < name_count && name_ptr_off + name_idx * 4 + 4 <= content.len() {
                    let str_ptr = u32::from_le_bytes(
                        content[name_ptr_off + name_idx * 4..name_ptr_off + name_idx * 4 + 4]
                            .try_into()
                            .unwrap(),
                    ) as usize;
                    if str_ptr < content.len() {
                        let end = content[str_ptr..]
                            .iter()
                            .position(|&b| b == 0)
                            .unwrap_or(32);
                        String::from_utf8_lossy(&content[str_ptr..str_ptr + end]).into_owned()
                    } else {
                        "?".to_string()
                    }
                } else {
                    "?".to_string()
                }
            } else {
                "?".to_string()
            };
            mismatch_names.push((resref_str, name));
        }
    }

    println!(
        "off_anim_root survey: {}/{} models have anim_root != root_node_ptr",
        mismatch, total
    );
    mismatch_names.sort();
    for (resref, name) in &mismatch_names {
        println!("  {} -> {}", resref, name);
    }
}

fn cmd_mdl_cexo_stats(game_dir: &Path) {
    let mdl_type = ResourceType::Mdl.type_id();
    let mdx_type = ResourceType::Mdx.type_id();

    println!("=== MDL CExoArrayList Source Pointer Statistics ===\n");

    let modules_dir = game_dir.join("modules");

    let mut total_models = 0u32;
    let mut parse_ok = 0u32;
    let mut parse_fail = 0u32;
    let mut total_meshes_with_faces = 0u32;

    // Per-field zero counts (among meshes with faces)
    let mut vertex_indices_zero = 0u32;
    let mut left_over_faces_zero = 0u32;
    let mut vertex_indices_count_zero = 0u32;
    let mut mdx_offsets_zero = 0u32;
    let mut index_buffer_pools_zero = 0u32;

    // Pattern distribution: "VLCMI" string -> count
    let mut pattern_dist: BTreeMap<String, u32> = BTreeMap::new();

    // --- Scan RIM files ---
    if modules_dir.is_dir() {
        let mut rim_paths: Vec<_> = fs::read_dir(&modules_dir)
            .expect("Failed to read modules dir")
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path()
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("rim"))
            })
            .map(|e| e.path())
            .collect();
        rim_paths.sort();

        println!("Scanning {} RIM files...", rim_paths.len());

        for rim_path in &rim_paths {
            let rim_bytes = match fs::read(rim_path) {
                Ok(b) => b,
                Err(_) => continue,
            };
            let rim = match read_rim_from_bytes(&rim_bytes) {
                Ok(r) => r,
                Err(_) => continue,
            };

            let mdl_resources: Vec<_> = rim
                .resources
                .iter()
                .filter(|r| r.resource_type.raw_id() == mdl_type)
                .collect();

            for mdl_res in &mdl_resources {
                total_models += 1;

                let mdx_data: Option<&[u8]> = rim
                    .resources
                    .iter()
                    .find(|r| {
                        r.resource_type.raw_id() == mdx_type
                            && r.resref.eq_ignore_ascii_case(&mdl_res.resref)
                    })
                    .map(|r| r.data.as_slice());

                match read_mdl_from_bytes(&mdl_res.data, mdx_data) {
                    Ok(mdl) => {
                        parse_ok += 1;
                        let mut meshes = Vec::new();
                        collect_all_meshes(&mdl.root_node, &mut meshes);
                        tally_meshes(
                            &meshes,
                            &mut total_meshes_with_faces,
                            &mut vertex_indices_zero,
                            &mut left_over_faces_zero,
                            &mut vertex_indices_count_zero,
                            &mut mdx_offsets_zero,
                            &mut index_buffer_pools_zero,
                            &mut pattern_dist,
                        );
                    }
                    Err(_) => {
                        parse_fail += 1;
                    }
                }
            }
        }
    }

    // --- Scan BIF files via chitin.key ---
    if let Ok(chitin) = Chitin::read_from_root(game_dir) {
        let key = chitin.key();

        let mdx_resrefs: BTreeSet<String> = key
            .resources
            .iter()
            .filter(|r| r.resource_type.raw_id() == mdx_type)
            .map(|r| r.resref.to_lowercase())
            .collect();

        let mdl_resources: Vec<_> = key
            .resources
            .iter()
            .filter(|r| r.resource_type.raw_id() == mdl_type)
            .collect();

        println!("Scanning {} KEY/BIF MDL entries...", mdl_resources.len());

        for (i, res) in mdl_resources.iter().enumerate() {
            total_models += 1;

            if (i + 1) % 200 == 0 {
                println!("  ... processed {}/{} KEY MDLs", i + 1, mdl_resources.len());
            }

            let bif_index = res.resource_id.bif_index();
            let mdl_data = match chitin
                .key_file()
                .read_resource_by_seek(bif_index, res.resource_id)
            {
                Ok(d) => d,
                Err(_) => {
                    parse_fail += 1;
                    continue;
                }
            };

            let mdx_data = if mdx_resrefs.contains(&res.resref.to_lowercase()) {
                let mdx_res = key.resources.iter().find(|r| {
                    r.resource_type.raw_id() == mdx_type
                        && r.resref.eq_ignore_ascii_case(&res.resref)
                });
                match mdx_res {
                    Some(mdx_entry) => {
                        let mdx_bif = mdx_entry.resource_id.bif_index();
                        chitin
                            .key_file()
                            .read_resource_by_seek(mdx_bif, mdx_entry.resource_id)
                            .ok()
                    }
                    None => None,
                }
            } else {
                None
            };

            match read_mdl_from_bytes(&mdl_data, mdx_data.as_deref()) {
                Ok(mdl) => {
                    parse_ok += 1;
                    let mut meshes = Vec::new();
                    collect_all_meshes(&mdl.root_node, &mut meshes);
                    tally_meshes(
                        &meshes,
                        &mut total_meshes_with_faces,
                        &mut vertex_indices_zero,
                        &mut left_over_faces_zero,
                        &mut vertex_indices_count_zero,
                        &mut mdx_offsets_zero,
                        &mut index_buffer_pools_zero,
                        &mut pattern_dist,
                    );
                }
                Err(_) => {
                    parse_fail += 1;
                }
            }
        }
    }

    // --- Print results ---
    println!("\n=== Results ===\n");
    println!(
        "Models scanned: {} (parsed: {}, failed: {})",
        total_models, parse_ok, parse_fail
    );
    println!();
    println!("Mesh CExoArrayList source pointer patterns:");
    println!("  Total meshes with faces: {}", total_meshes_with_faces);
    println!(
        "  vertex_indices ptr=0 (with faces): {}",
        vertex_indices_zero
    );
    println!(
        "  left_over_faces ptr=0 (with faces): {}",
        left_over_faces_zero
    );
    println!(
        "  vertex_indices_count ptr=0 (with faces): {}",
        vertex_indices_count_zero
    );
    println!("  mdx_offsets ptr=0 (with faces): {}", mdx_offsets_zero);
    println!(
        "  index_buffer_pools ptr=0 (with faces): {}",
        index_buffer_pools_zero
    );
    println!();
    println!("  Pattern distribution (V=vertex_indices, L=left_over_faces, C=count, M=mdx_offsets, I=index_buf):");

    // Sort by count descending
    let mut patterns: Vec<_> = pattern_dist.into_iter().collect();
    patterns.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    for (pattern, count) in &patterns {
        println!("    VLCMI={}: {} meshes", pattern, count);
    }

    println!("\nDone.");
}

fn tally_meshes(
    meshes: &[&MdlMesh],
    total_meshes_with_faces: &mut u32,
    vertex_indices_zero: &mut u32,
    left_over_faces_zero: &mut u32,
    vertex_indices_count_zero: &mut u32,
    mdx_offsets_zero: &mut u32,
    index_buffer_pools_zero: &mut u32,
    pattern_dist: &mut BTreeMap<String, u32>,
) {
    for mesh in meshes {
        if mesh.faces.is_empty() {
            continue;
        }

        *total_meshes_with_faces += 1;

        // Source pointers were removed — all CExoArrayList data is now derived
        // by the writer. Report all as zero (the reader no longer captures them).
        let v_zero = true;
        let l_zero = true;
        let c_zero = true;
        let m_zero = true;
        let i_zero = true;

        if v_zero {
            *vertex_indices_zero += 1;
        }
        if l_zero {
            *left_over_faces_zero += 1;
        }
        if c_zero {
            *vertex_indices_count_zero += 1;
        }
        if m_zero {
            *mdx_offsets_zero += 1;
        }
        if i_zero {
            *index_buffer_pools_zero += 1;
        }

        let pattern = format!(
            "{}{}{}{}{}",
            if v_zero { "0" } else { "n" },
            if l_zero { "0" } else { "n" },
            if c_zero { "0" } else { "n" },
            if m_zero { "0" } else { "n" },
            if i_zero { "0" } else { "n" },
        );

        *pattern_dist.entry(pattern).or_insert(0) += 1;
    }
}

// ---------------------------------------------------------------------------
// MDL ASCII write test: write every vanilla model to ASCII, report errors
// ---------------------------------------------------------------------------

fn cmd_mdl_ascii_test(game_dir: &Path) {
    let mdl_type = ResourceType::Mdl.type_id();
    let mdx_type = ResourceType::Mdx.type_id();

    println!("=== MDL ASCII Write Corpus Test ===\n");

    let modules_dir = game_dir.join("modules");

    let mut total = 0u32;
    let mut parse_ok = 0u32;
    let mut ascii_ok = 0u32;
    let mut parse_fail: Vec<(String, String)> = Vec::new();
    let mut ascii_fail: Vec<(String, String)> = Vec::new();
    let mut total_ascii_bytes = 0u64;

    // Node type coverage
    let mut has_trimesh = false;
    let mut has_skin = false;
    let mut has_dangly = false;
    let mut has_aabb = false;
    let mut has_saber = false;
    let mut has_light = false;
    let mut has_emitter = false;
    let mut has_reference = false;
    let mut has_animmesh = false;
    let mut has_animations = false;

    // Scan RIM files
    if modules_dir.is_dir() {
        let mut rim_paths: Vec<_> = fs::read_dir(&modules_dir)
            .expect("Failed to read modules dir")
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path()
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("rim"))
            })
            .map(|e| e.path())
            .collect();
        rim_paths.sort();

        println!("Scanning {} RIM files...", rim_paths.len());

        for rim_path in &rim_paths {
            let rim_name = rim_path.file_name().unwrap().to_string_lossy().to_string();
            let rim_bytes = match fs::read(rim_path) {
                Ok(b) => b,
                Err(_) => continue,
            };
            let rim = match read_rim_from_bytes(&rim_bytes) {
                Ok(r) => r,
                Err(_) => continue,
            };

            let mdl_resources: Vec<_> = rim
                .resources
                .iter()
                .filter(|r| r.resource_type.raw_id() == mdl_type)
                .collect();

            for mdl_res in &mdl_resources {
                total += 1;
                let source = format!("{}/{}", rim_name, mdl_res.resref);

                let mdx_data: Option<&[u8]> = rim
                    .resources
                    .iter()
                    .find(|r| {
                        r.resource_type.raw_id() == mdx_type
                            && r.resref.eq_ignore_ascii_case(&mdl_res.resref)
                    })
                    .map(|r| r.data.as_slice());

                let mdl = match read_mdl_from_bytes(&mdl_res.data, mdx_data) {
                    Ok(m) => {
                        parse_ok += 1;
                        m
                    }
                    Err(e) => {
                        parse_fail.push((source, format!("{e}")));
                        continue;
                    }
                };

                // Track node type coverage
                check_node_types(
                    &mdl.root_node,
                    &mut has_trimesh,
                    &mut has_skin,
                    &mut has_dangly,
                    &mut has_aabb,
                    &mut has_saber,
                    &mut has_light,
                    &mut has_emitter,
                    &mut has_reference,
                    &mut has_animmesh,
                );
                if !mdl.animations.is_empty() {
                    has_animations = true;
                }

                match write_mdl_ascii_to_string(&mdl) {
                    Ok(ascii) => {
                        ascii_ok += 1;
                        total_ascii_bytes += ascii.len() as u64;
                    }
                    Err(e) => {
                        ascii_fail.push((source, format!("{e}")));
                    }
                }
            }
        }
    }

    // Scan Override directory
    let override_dir = game_dir.join("Override");
    if override_dir.is_dir() {
        let mut mdl_paths: Vec<_> = fs::read_dir(&override_dir)
            .expect("Failed to read Override dir")
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path()
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("mdl"))
            })
            .map(|e| e.path())
            .collect();
        mdl_paths.sort();

        println!("Scanning {} Override MDL files...", mdl_paths.len());

        for mdl_path in &mdl_paths {
            total += 1;
            let name = mdl_path.file_stem().unwrap().to_string_lossy().to_string();
            let source = format!("Override/{name}");

            let mdl_data = match fs::read(mdl_path) {
                Ok(d) => d,
                Err(_) => continue,
            };

            // Look for paired MDX
            let mdx_path = mdl_path.with_extension("mdx");
            let mdx_data = fs::read(&mdx_path).ok();

            let mdl = match read_mdl_from_bytes(&mdl_data, mdx_data.as_deref()) {
                Ok(m) => {
                    parse_ok += 1;
                    m
                }
                Err(e) => {
                    parse_fail.push((source, format!("{e}")));
                    continue;
                }
            };

            check_node_types(
                &mdl.root_node,
                &mut has_trimesh,
                &mut has_skin,
                &mut has_dangly,
                &mut has_aabb,
                &mut has_saber,
                &mut has_light,
                &mut has_emitter,
                &mut has_reference,
                &mut has_animmesh,
            );
            if !mdl.animations.is_empty() {
                has_animations = true;
            }

            match write_mdl_ascii_to_string(&mdl) {
                Ok(ascii) => {
                    ascii_ok += 1;
                    total_ascii_bytes += ascii.len() as u64;
                }
                Err(e) => {
                    ascii_fail.push((source, format!("{e}")));
                }
            }
        }
    }

    // Report
    println!("\n=== Results ===");
    println!("Total models:    {total}");
    println!("Parse OK:        {parse_ok}");
    println!("ASCII write OK:  {ascii_ok}");
    println!("Total ASCII:     {} MB", total_ascii_bytes / (1024 * 1024));

    if !parse_fail.is_empty() {
        println!("\nParse failures ({}):", parse_fail.len());
        for (src, err) in &parse_fail {
            println!("  {src}: {err}");
        }
    }

    if !ascii_fail.is_empty() {
        println!("\nASCII write failures ({}):", ascii_fail.len());
        for (src, err) in &ascii_fail {
            println!("  {src}: {err}");
        }
    }

    println!("\nNode type coverage:");
    println!("  trimesh:   {has_trimesh}");
    println!("  skin:      {has_skin}");
    println!("  danglymesh:{has_dangly}");
    println!("  aabb:      {has_aabb}");
    println!("  lightsaber:{has_saber}");
    println!("  light:     {has_light}");
    println!("  emitter:   {has_emitter}");
    println!("  reference: {has_reference}");
    println!("  animmesh:  {has_animmesh}");
    println!("  animations:{has_animations}");

    if ascii_fail.is_empty() && parse_fail.is_empty() {
        println!("\nAll {total} models passed!");
    }
}

/// Binary -> ASCII -> read_mdl_ascii -> compare for entire K1 corpus.
fn cmd_mdl_ascii_roundtrip(game_dir: &Path) {
    let mdl_type = ResourceType::Mdl.type_id();
    let mdx_type = ResourceType::Mdx.type_id();

    println!("=== MDL ASCII Round-trip Corpus Test ===\n");

    let modules_dir = game_dir.join("modules");

    let mut total = 0u32;
    let mut parse_ok = 0u32;
    let mut write_ok = 0u32;
    let mut read_back_ok = 0u32;
    let mut compare_ok = 0u32;
    let mut parse_fail: Vec<(String, String)> = Vec::new();
    let mut write_fail: Vec<(String, String)> = Vec::new();
    let mut read_back_fail: Vec<(String, String)> = Vec::new();
    let mut compare_fail: Vec<(String, String)> = Vec::new();

    // Helper: process one model
    let mut process_model = |source: &str, mdl: &Mdl| {
        eprintln!("  {source}");
        // Write to ASCII.
        let ascii = match write_mdl_ascii_to_string(mdl) {
            Ok(a) => {
                write_ok += 1;
                a
            }
            Err(e) => {
                write_fail.push((source.to_string(), format!("{e}")));
                return;
            }
        };

        // Read back from ASCII.
        let roundtripped = match read_mdl_ascii_from_str(&ascii) {
            Ok(m) => {
                read_back_ok += 1;
                m
            }
            Err(e) => {
                read_back_fail.push((source.to_string(), format!("{e}")));
                return;
            }
        };

        // Compare key fields.
        if let Err(msg) = compare_roundtrip(mdl, &roundtripped) {
            compare_fail.push((source.to_string(), msg));
        } else {
            compare_ok += 1;
        }
    };

    // Scan RIM files.
    if modules_dir.is_dir() {
        let mut rim_paths: Vec<_> = fs::read_dir(&modules_dir)
            .expect("Failed to read modules dir")
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path()
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("rim"))
            })
            .map(|e| e.path())
            .collect();
        rim_paths.sort();

        println!("Scanning {} RIM files...", rim_paths.len());

        for rim_path in &rim_paths {
            let rim_name = rim_path.file_name().unwrap().to_string_lossy().to_string();
            let rim_bytes = match fs::read(rim_path) {
                Ok(b) => b,
                Err(_) => continue,
            };
            let rim = match read_rim_from_bytes(&rim_bytes) {
                Ok(r) => r,
                Err(_) => continue,
            };

            let mdl_resources: Vec<_> = rim
                .resources
                .iter()
                .filter(|r| r.resource_type.raw_id() == mdl_type)
                .collect();

            for mdl_res in &mdl_resources {
                total += 1;
                let source = format!("{}/{}", rim_name, mdl_res.resref);

                let mdx_data: Option<&[u8]> = rim
                    .resources
                    .iter()
                    .find(|r| {
                        r.resource_type.raw_id() == mdx_type
                            && r.resref.eq_ignore_ascii_case(&mdl_res.resref)
                    })
                    .map(|r| r.data.as_slice());

                let mdl = match read_mdl_from_bytes(&mdl_res.data, mdx_data) {
                    Ok(m) => {
                        parse_ok += 1;
                        m
                    }
                    Err(e) => {
                        parse_fail.push((source, format!("{e}")));
                        continue;
                    }
                };

                process_model(&source, &mdl);
            }
        }
    }

    // Scan Override directory.
    let override_dir = game_dir.join("Override");
    if override_dir.is_dir() {
        let mut mdl_paths: Vec<_> = fs::read_dir(&override_dir)
            .expect("Failed to read Override dir")
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path()
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("mdl"))
            })
            .map(|e| e.path())
            .collect();
        mdl_paths.sort();

        println!("Scanning {} Override MDL files...", mdl_paths.len());

        for mdl_path in &mdl_paths {
            total += 1;
            let name = mdl_path.file_stem().unwrap().to_string_lossy().to_string();
            let source = format!("Override/{name}");

            let mdl_data = match fs::read(mdl_path) {
                Ok(d) => d,
                Err(_) => continue,
            };

            let mdx_path = mdl_path.with_extension("mdx");
            let mdx_data = fs::read(&mdx_path).ok();

            let mdl = match read_mdl_from_bytes(&mdl_data, mdx_data.as_deref()) {
                Ok(m) => {
                    parse_ok += 1;
                    m
                }
                Err(e) => {
                    parse_fail.push((source, format!("{e}")));
                    continue;
                }
            };

            process_model(&source, &mdl);
        }
    }

    // Report.
    println!("\n=== Results ===");
    println!("Total models:     {total}");
    println!("Binary parse OK:  {parse_ok}");
    println!("ASCII write OK:   {write_ok}");
    println!("ASCII read OK:    {read_back_ok}");
    println!("Compare OK:       {compare_ok}");

    if !parse_fail.is_empty() {
        println!("\nBinary parse failures ({}):", parse_fail.len());
        for (src, err) in &parse_fail[..parse_fail.len().min(10)] {
            println!("  {src}: {err}");
        }
    }

    if !write_fail.is_empty() {
        println!("\nASCII write failures ({}):", write_fail.len());
        for (src, err) in &write_fail[..write_fail.len().min(10)] {
            println!("  {src}: {err}");
        }
    }

    if !read_back_fail.is_empty() {
        println!("\nASCII read-back failures ({}):", read_back_fail.len());
        for (src, err) in &read_back_fail[..read_back_fail.len().min(10)] {
            println!("  {src}: {err}");
        }
    }

    if !compare_fail.is_empty() {
        println!("\nComparison failures ({}):", compare_fail.len());
        for (src, err) in &compare_fail[..compare_fail.len().min(20)] {
            println!("  {src}: {err}");
        }
    }

    if parse_fail.is_empty()
        && write_fail.is_empty()
        && read_back_fail.is_empty()
        && compare_fail.is_empty()
    {
        println!("\nAll {total} models passed round-trip!");
    }
}

/// Compare binary-parsed model against ASCII-roundtripped model.
fn compare_roundtrip(original: &Mdl, roundtripped: &Mdl) -> Result<(), String> {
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

fn check_node_types(
    node: &MdlNode,
    trimesh: &mut bool,
    skin: &mut bool,
    dangly: &mut bool,
    aabb: &mut bool,
    saber: &mut bool,
    light: &mut bool,
    emitter: &mut bool,
    reference: &mut bool,
    animmesh: &mut bool,
) {
    match &node.node_data {
        MdlNodeData::Mesh(_) => *trimesh = true,
        MdlNodeData::Skin(_) => *skin = true,
        MdlNodeData::Dangly(_) => *dangly = true,
        MdlNodeData::Aabb(_) => *aabb = true,
        MdlNodeData::Saber(_) => *saber = true,
        MdlNodeData::Light(_) => *light = true,
        MdlNodeData::Emitter(_) => *emitter = true,
        MdlNodeData::Reference(_) => *reference = true,
        MdlNodeData::AnimMesh(_) => *animmesh = true,
        MdlNodeData::Base | MdlNodeData::Camera(_) => {}
    }
    for child in &node.children {
        check_node_types(
            child, trimesh, skin, dangly, aabb, saber, light, emitter, reference, animmesh,
        );
    }
}
