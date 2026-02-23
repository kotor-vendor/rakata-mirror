//! Vanilla game corpus inspection tool for KotOR format research.
//!
//! Subcommands:
//!   git-triggers <game-dir>   — dump trigger field labels from all GIT files
//!   mdl-survey <game-dir>     — survey MDL binary headers across all game archives
//!   mdl-extract <game-dir> <resref> [--output <path>] — extract MDL+MDX pair from game
//!   mdl-nodes <game-dir>      — inspect non-mesh node type data across all MDLs

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::PathBuf;

use rakata_core::{ResourceType, ResourceTypeCode};
use rakata_extract::Chitin;
use rakata_formats::gff::{read_gff_from_bytes, GffValue};
use rakata_formats::rim::read_rim_from_bytes;
use rakata_formats::{read_mdl_from_bytes, MdlNodeData};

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
        "mdl-nodes" => cmd_mdl_nodes(&game_dir),
        "mdl-roundtrip" => cmd_mdl_roundtrip(&game_dir),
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
    eprintln!("  {} mdl-nodes <game-dir>", prog);
    eprintln!("  {} mdl-roundtrip <game-dir>", prog);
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
// MDL node type inspection: read type-specific headers from raw binary nodes
// ---------------------------------------------------------------------------

/// Inspect non-mesh node types across all MDLs in the game corpus.
///
/// Walks every MDL's raw binary node tree and reads type-specific data for
/// Camera, Reference, Light, and Emitter nodes. Reports field values to
/// validate our Ghidra-derived binary layout against real game data.
fn cmd_mdl_nodes(game_dir: &PathBuf) {
    let mdl_type = ResourceType::Mdl.type_id();

    println!("=== MDL Non-Mesh Node Type Inspection ===\n");

    let mut total_mdls = 0u64;
    let mut camera_nodes: Vec<NodeReport> = Vec::new();
    let mut reference_nodes: Vec<NodeReport> = Vec::new();
    let mut light_nodes: Vec<NodeReport> = Vec::new();
    let mut emitter_nodes: Vec<NodeReport> = Vec::new();

    // Collect MDL data from RIM files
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

        println!("Scanning {} RIM files...", rim_paths.len());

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

            for mdl_res in rim
                .resources
                .iter()
                .filter(|r| r.resource_type.raw_id() == mdl_type)
            {
                total_mdls += 1;
                inspect_mdl_nodes(
                    &format!("{}/{}", rim_name, mdl_res.resref),
                    &mdl_res.data,
                    &mut camera_nodes,
                    &mut reference_nodes,
                    &mut light_nodes,
                    &mut emitter_nodes,
                );
            }
        }
    }

    // Collect MDL data from KEY/BIF
    if let Ok(chitin) = Chitin::read_from_root(game_dir) {
        let key = chitin.key();
        let mdl_key_resources: Vec<_> = key
            .resources
            .iter()
            .filter(|r| r.resource_type.raw_id() == mdl_type)
            .collect();

        println!(
            "Scanning chitin.key ({} MDL resources, seek-based)...",
            mdl_key_resources.len()
        );

        for res in &mdl_key_resources {
            total_mdls += 1;
            let bif_index = res.resource_id.bif_index();
            let mdl_data = match chitin
                .key_file()
                .read_resource_by_seek(bif_index, res.resource_id)
            {
                Ok(d) => d,
                Err(_) => continue,
            };

            inspect_mdl_nodes(
                &format!("KEY/{}", res.resref),
                &mdl_data,
                &mut camera_nodes,
                &mut reference_nodes,
                &mut light_nodes,
                &mut emitter_nodes,
            );
        }
    }

    // Report
    println!("\n============================================");
    println!("NON-MESH NODE TYPE REPORT");
    println!("============================================");
    println!("Total MDLs scanned: {}\n", total_mdls);

    // Camera
    println!(
        "--- Camera nodes (0x0009): {} found ---",
        camera_nodes.len()
    );
    for (i, r) in camera_nodes.iter().enumerate().take(10) {
        println!("  [{}] {} node_name=\"{}\"", i, r.source, r.node_name);
    }
    if camera_nodes.len() > 10 {
        println!("  ... and {} more", camera_nodes.len() - 10);
    }

    // Reference
    println!(
        "\n--- Reference nodes (0x0011): {} found ---",
        reference_nodes.len()
    );
    for (i, r) in reference_nodes.iter().enumerate().take(20) {
        println!(
            "  [{}] {} node_name=\"{}\" ref_model=\"{}\" reattachable={}",
            i,
            r.source,
            r.node_name,
            r.extra.get("ref_model").unwrap_or(&String::new()),
            r.extra.get("reattachable").unwrap_or(&String::new()),
        );
    }
    if reference_nodes.len() > 20 {
        println!("  ... and {} more", reference_nodes.len() - 20);
    }

    // Light
    println!(
        "\n--- Light nodes (0x0003): {} found ---",
        light_nodes.len()
    );
    for (i, r) in light_nodes.iter().enumerate().take(10) {
        println!(
            "  [{}] {} node_name=\"{}\" flareradius={} priority={} shadow={} generateflare={}",
            i,
            r.source,
            r.node_name,
            r.extra.get("flareradius").unwrap_or(&String::new()),
            r.extra.get("priority").unwrap_or(&String::new()),
            r.extra.get("shadow").unwrap_or(&String::new()),
            r.extra.get("generateflare").unwrap_or(&String::new()),
        );
    }
    if light_nodes.len() > 10 {
        println!("  ... and {} more", light_nodes.len() - 10);
    }

    // Emitter
    println!(
        "\n--- Emitter nodes (0x0005): {} found ---",
        emitter_nodes.len()
    );
    let mut update_values: BTreeMap<String, u64> = BTreeMap::new();
    let mut render_values: BTreeMap<String, u64> = BTreeMap::new();
    let mut blend_values: BTreeMap<String, u64> = BTreeMap::new();
    for r in &emitter_nodes {
        if let Some(v) = r.extra.get("update") {
            *update_values.entry(v.clone()).or_insert(0) += 1;
        }
        if let Some(v) = r.extra.get("render") {
            *render_values.entry(v.clone()).or_insert(0) += 1;
        }
        if let Some(v) = r.extra.get("blend") {
            *blend_values.entry(v.clone()).or_insert(0) += 1;
        }
    }
    for (i, r) in emitter_nodes.iter().enumerate().take(10) {
        println!(
            "  [{}] {} node_name=\"{}\" update=\"{}\" render=\"{}\" blend=\"{}\" texture=\"{}\"",
            i,
            r.source,
            r.node_name,
            r.extra.get("update").unwrap_or(&String::new()),
            r.extra.get("render").unwrap_or(&String::new()),
            r.extra.get("blend").unwrap_or(&String::new()),
            r.extra.get("texture").unwrap_or(&String::new()),
        );
    }
    if emitter_nodes.len() > 10 {
        println!("  ... and {} more", emitter_nodes.len() - 10);
    }
    println!("\n  Emitter 'update' (type) distribution:");
    for (val, count) in &update_values {
        println!("    \"{}\": {}x", val, count);
    }
    println!("  Emitter 'render' distribution:");
    for (val, count) in &render_values {
        println!("    \"{}\": {}x", val, count);
    }
    println!("  Emitter 'blend' distribution:");
    for (val, count) in &blend_values {
        println!("    \"{}\": {}x", val, count);
    }
}

struct NodeReport {
    source: String,
    node_name: String,
    extra: BTreeMap<String, String>,
}

/// Walk a single MDL's raw binary node tree and collect non-mesh node data.
#[allow(clippy::too_many_arguments)]
fn inspect_mdl_nodes(
    source: &str,
    mdl_data: &[u8],
    cameras: &mut Vec<NodeReport>,
    references: &mut Vec<NodeReport>,
    lights: &mut Vec<NodeReport>,
    emitters: &mut Vec<NodeReport>,
) {
    const WRAPPER: usize = 12;
    const MIN_HEADER: usize = WRAPPER + 0xC4;

    if mdl_data.len() < MIN_HEADER {
        return;
    }

    let h = &mdl_data[WRAPPER..];

    // Name table for resolving node names
    let name_offsets_ptr = u32::from_le_bytes(h[0xB8..0xBC].try_into().unwrap()) as usize;
    let name_count = u32::from_le_bytes(h[0xBC..0xC0].try_into().unwrap()) as usize;

    let names = read_name_table(h, name_offsets_ptr, name_count);

    let root_offset = u32::from_le_bytes(h[0x28..0x2C].try_into().unwrap()) as usize;
    let node_count = u32::from_le_bytes(h[0x2C..0x30].try_into().unwrap()) as usize;

    // Walk nodes with explicit stack
    let mut stack: Vec<usize> = vec![root_offset];
    let mut visited = 0usize;

    while let Some(offset) = stack.pop() {
        if visited >= node_count {
            break;
        }
        if offset + 0x50 > h.len() {
            continue;
        }
        visited += 1;

        let node_type = u16::from_le_bytes(h[offset..offset + 2].try_into().unwrap());
        let node_id = u16::from_le_bytes(h[offset + 4..offset + 6].try_into().unwrap()) as usize;
        let node_name = if node_id < names.len() {
            names[node_id].clone()
        } else {
            format!("Node_{}", node_id)
        };

        // Type-specific data starts at offset + 0x50 (after 80-byte base header)
        let extra_start = offset + 0x50;

        match node_type {
            0x0009 => {
                // Camera: 0 extra bytes
                cameras.push(NodeReport {
                    source: source.to_string(),
                    node_name,
                    extra: BTreeMap::new(),
                });
            }
            0x0011 => {
                // Reference: 36 extra bytes
                if extra_start + 36 <= h.len() {
                    let ref_model = read_raw_string(h, extra_start, 32);
                    let reattachable = i32::from_le_bytes(
                        h[extra_start + 0x20..extra_start + 0x24]
                            .try_into()
                            .unwrap(),
                    );
                    let mut extra = BTreeMap::new();
                    extra.insert("ref_model".to_string(), ref_model);
                    extra.insert("reattachable".to_string(), reattachable.to_string());
                    references.push(NodeReport {
                        source: source.to_string(),
                        node_name,
                        extra,
                    });
                }
            }
            0x0003 => {
                // Light: 92 extra bytes
                if extra_start + 92 <= h.len() {
                    let flareradius =
                        f32::from_le_bytes(h[extra_start..extra_start + 4].try_into().unwrap());
                    let priority = i32::from_le_bytes(
                        h[extra_start + 0x40..extra_start + 0x44]
                            .try_into()
                            .unwrap(),
                    );
                    let shadow = i32::from_le_bytes(
                        h[extra_start + 0x4C..extra_start + 0x50]
                            .try_into()
                            .unwrap(),
                    );
                    let generateflare = i32::from_le_bytes(
                        h[extra_start + 0x54..extra_start + 0x58]
                            .try_into()
                            .unwrap(),
                    );
                    let mut extra = BTreeMap::new();
                    extra.insert("flareradius".to_string(), format!("{}", flareradius));
                    extra.insert("priority".to_string(), priority.to_string());
                    extra.insert("shadow".to_string(), shadow.to_string());
                    extra.insert("generateflare".to_string(), generateflare.to_string());
                    lights.push(NodeReport {
                        source: source.to_string(),
                        node_name,
                        extra,
                    });
                }
            }
            0x0005 => {
                // Emitter: 224 extra bytes
                if extra_start + 224 <= h.len() {
                    let update = read_raw_string(h, extra_start + 0x20, 32);
                    let render = read_raw_string(h, extra_start + 0x40, 32);
                    let blend = read_raw_string(h, extra_start + 0x60, 32);
                    let texture = read_raw_string(h, extra_start + 0x80, 32);
                    let mut extra = BTreeMap::new();
                    extra.insert("update".to_string(), update);
                    extra.insert("render".to_string(), render);
                    extra.insert("blend".to_string(), blend);
                    extra.insert("texture".to_string(), texture);
                    emitters.push(NodeReport {
                        source: source.to_string(),
                        node_name,
                        extra,
                    });
                }
            }
            _ => {}
        }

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
    }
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

// ---------------------------------------------------------------------------
// MDL roundtrip: parse every MDL through read_mdl_from_bytes and report
// ---------------------------------------------------------------------------

fn cmd_mdl_roundtrip(game_dir: &PathBuf) {
    let mdl_type = ResourceType::Mdl.type_id();

    println!("=== MDL Full Parser Roundtrip Test ===\n");

    let modules_dir = game_dir.join("modules");

    let mut total = 0u32;
    let mut success = 0u32;
    let mut failures: Vec<(String, String)> = Vec::new();
    let mut node_type_counts: BTreeMap<String, u32> = BTreeMap::new();

    // Scan RIM files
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

        for res in rim
            .resources
            .iter()
            .filter(|r| r.resource_type.raw_id() == mdl_type)
        {
            total += 1;
            let source = format!("{}/{}", rim_name, res.resref);
            match read_mdl_from_bytes(&res.data, None) {
                Ok(mdl) => {
                    success += 1;
                    count_node_types(&mdl.root_node, &mut node_type_counts);
                }
                Err(e) => {
                    failures.push((source, format!("{}", e)));
                }
            }
        }
    }

    // Scan KEY/BIF
    let chitin = match Chitin::read_from_root(game_dir) {
        Ok(c) => Some(c),
        Err(e) => {
            eprintln!("  No chitin.key found or failed to load: {}", e);
            None
        }
    };

    if let Some(chitin) = &chitin {
        let key = chitin.key();
        let mdl_resources: Vec<_> = key
            .resources
            .iter()
            .filter(|r| r.resource_type.raw_id() == mdl_type)
            .collect();

        for res in &mdl_resources {
            total += 1;
            let source = format!("bif/{}", res.resref);
            let bif_index = res.resource_id.bif_index();
            match chitin
                .key_file()
                .read_resource_by_seek(bif_index, res.resource_id)
            {
                Ok(data) => match read_mdl_from_bytes(&data, None) {
                    Ok(mdl) => {
                        success += 1;
                        count_node_types(&mdl.root_node, &mut node_type_counts);
                    }
                    Err(e) => {
                        failures.push((source, format!("{}", e)));
                    }
                },
                Err(e) => {
                    failures.push((source, format!("extract error: {}", e)));
                }
            }
        }
    }

    println!("Results: {}/{} MDLs parsed successfully\n", success, total);

    println!("Node type distribution (across all successfully parsed models):");
    for (typ, count) in &node_type_counts {
        println!("  {:20} {}", typ, count);
    }

    if !failures.is_empty() {
        println!("\n--- Failures ({}) ---", failures.len());
        for (i, (source, err)) in failures.iter().enumerate().take(50) {
            println!("  [{}] {} — {}", i, source, err);
        }
        if failures.len() > 50 {
            println!("  ... and {} more", failures.len() - 50);
        }
    }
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
