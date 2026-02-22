//! Vanilla game corpus inspection tool for KotOR format research.
//!
//! Subcommands:
//!   git-triggers <game-dir>   — dump trigger field labels from all GIT files
//!   mdl-survey <game-dir>     — survey MDL binary headers across all game archives
//!   mdl-extract <game-dir> <resref> [--output <path>] — extract MDL+MDX pair from game

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::PathBuf;

use rakata_core::{ResourceType, ResourceTypeCode};
use rakata_extract::Chitin;
use rakata_formats::gff::{read_gff_from_bytes, GffValue};
use rakata_formats::rim::read_rim_from_bytes;

/// MDX resource type ID (not in ResourceType enum since we don't parse MDX standalone).
const MDX_TYPE_ID: u16 = 3008;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        print_usage(&args[0]);
        std::process::exit(1);
    }

    let subcommand = &args[1];
    let game_dir = PathBuf::from(&args[2]);

    match subcommand.as_str() {
        "git-triggers" => cmd_git_triggers(&game_dir),
        "mdl-survey" => cmd_mdl_survey(&game_dir),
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
    eprintln!("  {} git-triggers <game-dir>", prog);
    eprintln!("  {} mdl-survey <game-dir>", prog);
    eprintln!(
        "  {} mdl-extract <game-dir> <resref> [--output <dir>]",
        prog
    );
}

// ---------------------------------------------------------------------------
// MDL survey: parse every MDL in the game and report binary header fields
// ---------------------------------------------------------------------------

fn cmd_mdl_survey(game_dir: &PathBuf) {
    let mdl_type = ResourceType::Mdl.type_id();

    println!("=== MDL Binary Header Survey ===\n");

    let mut total_mdls = 0u64;
    let mut total_parsed = 0u64;
    let mut total_failed = 0u64;
    let mut all_node_types: BTreeMap<u16, u64> = BTreeMap::new();
    let mut supermodel_names: BTreeMap<String, u64> = BTreeMap::new();
    let mut classification_values: BTreeMap<u8, u64> = BTreeMap::new();
    let mut max_node_count = 0u32;
    let mut max_node_model = String::new();

    // Scan RIM files in modules/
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

        println!("Scanning {} RIM files in modules/...", rim_paths.len());

        for rim_path in &rim_paths {
            let rim_name = rim_path.file_name().unwrap_or_default().to_string_lossy();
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
                total_mdls += 1;

                survey_mdl_header(
                    &format!("{}/{}", rim_name, mdl_res.resref),
                    &mdl_res.data,
                    &mut total_parsed,
                    &mut total_failed,
                    &mut all_node_types,
                    &mut supermodel_names,
                    &mut classification_values,
                    &mut max_node_count,
                    &mut max_node_model,
                );
            }
        }
    }

    // Scan BIF files via chitin.key using seek-based I/O (avoids loading
    // entire multi-hundred-MB BIF files into memory).
    let chitin = match Chitin::read_from_root(game_dir) {
        Ok(c) => Some(c),
        Err(e) => {
            eprintln!("  No chitin.key found or failed to load: {}", e);
            None
        }
    };

    if let Some(chitin) = &chitin {
        let key = chitin.key();

        let mdl_key_resources: Vec<_> = key
            .resources
            .iter()
            .filter(|r| r.resource_type.raw_id() == mdl_type)
            .collect();

        println!(
            "Scanning chitin.key ({} MDL resources across {} BIFs, seek-based)...",
            mdl_key_resources.len(),
            key.bif_entries.len()
        );

        for (i, res) in mdl_key_resources.iter().enumerate() {
            total_mdls += 1;

            if (i + 1) % 200 == 0 {
                println!(
                    "  ... processed {}/{} KEY MDLs",
                    i + 1,
                    mdl_key_resources.len()
                );
            }

            let bif_index = res.resource_id.bif_index();

            // Seek-read just this MDL resource from the BIF (no MDX needed
            // for header-only survey)
            let mdl_data = match chitin
                .key_file()
                .read_resource_by_seek(bif_index, res.resource_id)
            {
                Ok(d) => d,
                Err(e) => {
                    total_failed += 1;
                    eprintln!("  FAIL KEY/{}: {}", res.resref, e);
                    continue;
                }
            };

            survey_mdl_header(
                &format!("KEY/{}", res.resref),
                &mdl_data,
                &mut total_parsed,
                &mut total_failed,
                &mut all_node_types,
                &mut supermodel_names,
                &mut classification_values,
                &mut max_node_count,
                &mut max_node_model,
            );
        }
    }

    // Summary
    println!("\n============================================");
    println!("MDL SURVEY SUMMARY");
    println!("============================================");
    println!("Total MDL resources found: {}", total_mdls);
    println!("Successfully parsed:       {}", total_parsed);
    println!("Failed to parse:           {}", total_failed);
    println!(
        "Largest model:             {} ({} nodes)",
        max_node_model, max_node_count
    );

    println!("\nSupermodel names ({} unique):", supermodel_names.len());
    let mut sm_sorted: Vec<_> = supermodel_names.iter().collect();
    sm_sorted.sort_by(|a, b| b.1.cmp(a.1));
    for (name, count) in sm_sorted.iter().take(20) {
        println!("  {:30} ({}x)", name, count);
    }
    if sm_sorted.len() > 20 {
        println!("  ... and {} more", sm_sorted.len() - 20);
    }

    println!("\nClassification values:");
    for (val, count) in &classification_values {
        let label = match val {
            0 => "Other",
            1 => "Effect",
            2 => "Tile",
            4 => "Character",
            8 => "Door",
            _ => "Unknown",
        };
        println!("  {:#04x} ({:10}) -- {}x", val, label, count);
    }

    println!("\nNode type flags seen ({} unique):", all_node_types.len());
    for (flags, count) in &all_node_types {
        let label = node_type_name(*flags);
        println!("  {:#06x} {:20} -- {}x", flags, label, count);
    }
}

/// Lightweight raw-header-only MDL survey. Reads supermodel name,
/// classification, and node count directly from the binary header without
/// running the full MDL parser (which allocates the entire node tree, mesh
/// data, and MDX vertex buffers — causing massive memory pressure across
/// thousands of models).
///
/// Node type flags are collected by walking the raw binary node tree using
/// only the base-node-size offsets (type u16 at +0x00, children count/offset
/// at +0x2C/+0x30). This avoids allocating the full Mdl structure.
#[allow(clippy::too_many_arguments)]
fn survey_mdl_header(
    source: &str,
    mdl_data: &[u8],
    total_parsed: &mut u64,
    total_failed: &mut u64,
    all_node_types: &mut BTreeMap<u16, u64>,
    supermodel_names: &mut BTreeMap<String, u64>,
    classification_values: &mut BTreeMap<u8, u64>,
    max_node_count: &mut u32,
    max_node_model: &mut String,
) {
    // Binary MDL: 12-byte wrapper [u32=0, u32=mdl_size, u32=mdx_size]
    // then model data at offset 12.
    const WRAPPER: usize = 12;
    const MIN_HEADER: usize = WRAPPER + 0xC4;

    if mdl_data.len() < MIN_HEADER {
        *total_failed += 1;
        eprintln!("  FAIL {}: too small ({} bytes)", source, mdl_data.len());
        return;
    }

    let h = &mdl_data[WRAPPER..];

    // Model name at +0x08, 32 bytes null-terminated
    // (not collected in stats, but available if needed)

    // Node count at +0x2C (u32 LE)
    let node_count = u32::from_le_bytes(h[0x2C..0x30].try_into().unwrap());

    // Classification at +0x4C (u8, bit 7 is binary flag)
    let classification = h[0x4C] & 0x7F;

    // Supermodel name at +0x88, 32 bytes null-terminated
    let sm_end = h[0x88..]
        .iter()
        .take(32)
        .position(|&b| b == 0)
        .unwrap_or(32);
    let sm_name = String::from_utf8_lossy(&h[0x88..0x88 + sm_end]).to_string();

    *total_parsed += 1;
    *supermodel_names.entry(sm_name).or_insert(0) += 1;
    *classification_values.entry(classification).or_insert(0) += 1;

    if node_count > *max_node_count {
        *max_node_count = node_count;
        *max_node_model = source.to_string();
    }

    // Walk raw binary node tree for type flags.
    // Root node offset at +0x28 (u32 LE, relative to model data start).
    let root_offset = u32::from_le_bytes(h[0x28..0x2C].try_into().unwrap()) as usize;
    collect_raw_node_types(h, root_offset, all_node_types, node_count as usize);
}

/// Walk the binary node tree collecting type flags without allocating Mdl structs.
///
/// Each base node has: type (u16) at +0x00, children count (u32) at +0x2C,
/// children offset array pointer (u32) at +0x30. The offset array contains
/// u32 offsets (relative to model data) for each child node.
fn collect_raw_node_types(
    model_data: &[u8],
    node_offset: usize,
    map: &mut BTreeMap<u16, u64>,
    max_nodes: usize,
) {
    // Use an explicit stack to avoid deep recursion on large trees.
    let mut stack: Vec<usize> = vec![node_offset];
    let mut visited = 0usize;

    while let Some(offset) = stack.pop() {
        if visited >= max_nodes {
            break;
        }
        // Bounds check: need at least 0x34 bytes for the base node header
        if offset + 0x34 > model_data.len() {
            continue;
        }
        visited += 1;

        let node_type = u16::from_le_bytes(model_data[offset..offset + 2].try_into().unwrap());
        *map.entry(node_type).or_insert(0) += 1;

        let children_array_offset =
            u32::from_le_bytes(model_data[offset + 0x2C..offset + 0x30].try_into().unwrap())
                as usize;
        let child_count =
            u32::from_le_bytes(model_data[offset + 0x30..offset + 0x34].try_into().unwrap())
                as usize;

        // Children array: child_count × u32 offsets
        for i in 0..child_count {
            let ptr = children_array_offset + i * 4;
            if ptr + 4 > model_data.len() {
                break;
            }
            let child_offset =
                u32::from_le_bytes(model_data[ptr..ptr + 4].try_into().unwrap()) as usize;
            stack.push(child_offset);
        }
    }
}

fn node_type_name(flags: u16) -> &'static str {
    match flags {
        0x0001 => "Dummy/Base",
        0x0003 => "Light",
        0x0005 => "Emitter",
        0x0009 => "Camera",
        0x0011 => "Reference",
        0x0021 => "TriMesh",
        0x0061 => "Skin",
        0x00A1 => "AnimMesh",
        0x0121 => "DanglyMesh",
        0x0221 => "AABB",
        0x0401 => "Unknown_0x401",
        0x0821 => "Saber",
        _ => "Other",
    }
}

// ---------------------------------------------------------------------------
// MDL extract: pull MDL+MDX pair from game archives
// ---------------------------------------------------------------------------

fn cmd_mdl_extract(game_dir: &PathBuf, target_resref: &str, output_dir: &PathBuf) {
    let mdl_type = ResourceType::Mdl.type_id();
    let mdx_type = MDX_TYPE_ID;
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
        let mdx_type_code = ResourceTypeCode::from_raw_id(MDX_TYPE_ID);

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

fn write_extracted(output_dir: &PathBuf, resref: &str, mdl_data: &[u8], mdx_data: Option<&[u8]>) {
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

// ---------------------------------------------------------------------------
// GIT trigger label analysis (original functionality)
// ---------------------------------------------------------------------------

fn cmd_git_triggers(game_dir: &PathBuf) {
    let modules_dir = game_dir.join("modules");

    if !modules_dir.is_dir() {
        eprintln!(
            "Error: modules directory not found at {}",
            modules_dir.display()
        );
        std::process::exit(1);
    }

    let mut rim_paths: Vec<PathBuf> = fs::read_dir(&modules_dir)
        .expect("failed to read modules directory")
        .filter_map(|entry| {
            let entry = entry.expect("failed to read directory entry");
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("rim") {
                Some(path)
            } else {
                None
            }
        })
        .collect();
    rim_paths.sort();

    println!(
        "Found {} .rim files in {}",
        rim_paths.len(),
        modules_dir.display()
    );
    println!();

    let git_type_id = 2023u16;
    let mut all_trigger_labels: BTreeSet<String> = BTreeSet::new();
    let mut total_triggers = 0u64;
    let mut total_gits = 0u64;
    let mut total_rims_with_gits = 0u64;

    for rim_path in &rim_paths {
        let rim_filename = rim_path.file_name().unwrap_or_default().to_string_lossy();

        let rim_bytes = match fs::read(rim_path) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("  SKIP {}: read error: {}", rim_filename, e);
                continue;
            }
        };

        let rim = match read_rim_from_bytes(&rim_bytes) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("  SKIP {}: RIM parse error: {}", rim_filename, e);
                continue;
            }
        };

        let git_resources: Vec<_> = rim
            .resources
            .iter()
            .filter(|r| r.resource_type.raw_id() == git_type_id)
            .collect();

        if git_resources.is_empty() {
            continue;
        }

        total_rims_with_gits += 1;

        for git_res in &git_resources {
            total_gits += 1;
            let gff = match read_gff_from_bytes(&git_res.data) {
                Ok(g) => g,
                Err(e) => {
                    eprintln!(
                        "  SKIP {}/{}.git: GFF parse error: {}",
                        rim_filename, git_res.resref, e
                    );
                    continue;
                }
            };

            let trigger_list = match gff.root.field("TriggerList") {
                Some(GffValue::List(items)) => items,
                Some(_) => continue,
                None => continue,
            };

            if trigger_list.is_empty() {
                continue;
            }

            println!(
                "--- {}/{}.git: {} trigger(s) ---",
                rim_filename,
                git_res.resref,
                trigger_list.len()
            );

            for (idx, trigger) in trigger_list.iter().enumerate() {
                total_triggers += 1;
                let labels: Vec<&str> = trigger.fields.iter().map(|f| f.label.as_str()).collect();

                let has_truncated = labels.contains(&"TransitionDestin");
                let has_full = labels.contains(&"TransitionDestination");

                println!("  trigger[{}] fields ({}):", idx, labels.len());
                for label in &labels {
                    let marker = if *label == "TransitionDestin" {
                        " <-- TRUNCATED (16 chars)"
                    } else if *label == "TransitionDestination" {
                        " <-- FULL NAME (21 chars -- impossible in GFF label table!)"
                    } else {
                        ""
                    };
                    println!("    {}{}", label, marker);
                }

                if has_truncated {
                    println!("    >>> FOUND: TransitionDestin (truncated)");
                }
                if has_full {
                    println!("    >>> FOUND: TransitionDestination (full -- unexpected!)");
                }

                for label in labels {
                    all_trigger_labels.insert(label.to_string());
                }
            }
            println!();
        }
    }

    println!("============================================");
    println!("SUMMARY");
    println!("============================================");
    println!("RIM files scanned:          {}", rim_paths.len());
    println!("RIM files with GIT entries: {}", total_rims_with_gits);
    println!("Total GIT resources parsed: {}", total_gits);
    println!("Total trigger structs seen: {}", total_triggers);
    println!();
    println!(
        "All unique trigger field labels ({}):",
        all_trigger_labels.len()
    );
    for label in &all_trigger_labels {
        let note = if label == "TransitionDestin" {
            "  <-- 16 chars (truncated)"
        } else if label == "TransitionDestination" {
            "  <-- 21 chars (would be impossible in binary GFF label table)"
        } else {
            ""
        };
        println!("  {:20} (len={}){}", label, label.len(), note);
    }
    println!();

    if all_trigger_labels.contains("TransitionDestin") {
        println!(
            "VERDICT: Engine writes \"TransitionDestin\" (16 chars, truncated to GFF label width)."
        );
    } else if all_trigger_labels.contains("TransitionDestination") {
        println!("VERDICT: Engine writes \"TransitionDestination\" -- this should be impossible in binary GFF.");
    } else {
        println!("VERDICT: Neither TransitionDestin nor TransitionDestination found in any trigger struct.");
        println!(
            "         (This may mean no triggers in vanilla modules have transition destinations set.)"
        );
    }
}
