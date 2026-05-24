//! `mdl corpus` -- binary roundtrip validation across the entire model corpus.

use std::collections::BTreeMap;
use std::path::Path;

use rakata_core::ResourceType;
use rakata_extract::ResourceOrigin;
use rakata_formats::{read_mdl_from_bytes, write_mdl_with_mdx_to_vec};

use crate::common::open_game;
use crate::mdl::{compare, stats};

/// Aggregated statistics for the binary roundtrip corpus test.
#[derive(Default)]
struct CorpusStats {
    total: u32,
    with_mdx: u32,
    without_mdx: u32,
    parse_ok: u32,
    parse_fail: Vec<(String, String)>,
    models_with_anims: u32,
    total_anims: u32,
    node_type_counts: BTreeMap<String, u32>,

    // Vertex attribute aggregates
    total_mesh_nodes: u32,
    total_verts: u64,
    meshes_with_positions: u32,
    meshes_with_normals: u32,
    meshes_with_colors: u32,
    meshes_with_uv1: u32,
    meshes_with_uv2: u32,
    meshes_with_uv3: u32,
    meshes_with_uv4: u32,
    meshes_with_tangent: u32,
    vertex_flag_dist: BTreeMap<u32, u32>,

    // Write-roundtrip stats
    roundtrip_ok: u32,
    roundtrip_fail: Vec<(String, String, bool, i64)>,
    roundtrip_mdx_size_mismatch: Vec<(String, usize, usize)>,
    roundtrip_mdl_byte_exact: u32,
    roundtrip_mdx_byte_exact: u32,
    roundtrip_mdl_byte_mismatch: Vec<String>,
    roundtrip_mdx_byte_mismatch: Vec<String>,
    mdl_diff_sizes: Vec<usize>,
    mdl_small_diff_reports: Vec<MdlSmallDiffReport>,

    // Extra size/orphan metrics
    extra: stats::MdlExtraStats,
}

/// Detailed report for a model with 1-4 byte MDL diff.
struct MdlSmallDiffReport {
    source: String,
    /// Each entry: (offset, vanilla_byte, written_byte)
    diffs: Vec<(usize, u8, u8)>,
}

/// Binary roundtrip validation across the entire model corpus.
pub fn run(game_dir: &Path) {
    let game = open_game(game_dir);

    println!("=== MDL+MDX Full Roundtrip Test ===\n");

    let mut s = CorpusStats::default();
    // Per-module progress. Each module's archives parse + roundtrip
    // sequentially, so without a heartbeat the user can't tell the
    // walk is making progress vs. wedged on a model.
    let module_total = game.list_modules().map(|m| m.len()).unwrap_or(0);
    let mut current_tier: Option<String> = None;
    let mut module_index: usize = 0;

    game.for_each_resource_pair(
        ResourceType::Mdl,
        ResourceType::Mdx,
        |resref, mdl_data, mdx_data, origin| {
            let tier_label = match &origin {
                ResourceOrigin::Module { name, .. } => name.as_str(),
                ResourceOrigin::Chitin { .. } => "<chitin>",
                ResourceOrigin::OverrideDir { .. } => "<override>",
                ResourceOrigin::ExtraOverride { .. } => "<extra-override>",
            };
            if current_tier.as_deref() != Some(tier_label) {
                if matches!(origin, ResourceOrigin::Module { .. }) {
                    module_index += 1;
                    eprintln!("[{module_index}/{module_total}] module {tier_label}");
                } else {
                    eprintln!("[{tier_label}]");
                }
                current_tier = Some(tier_label.to_string());
            }

            s.total += 1;
            if mdx_data.is_some() {
                s.with_mdx += 1;
            } else {
                s.without_mdx += 1;
            }
            let id = resref.to_string();
            process_model(&mut s, &id, mdl_data, mdx_data);
        },
    )
    .expect("corpus iteration failed");

    print_report(&s);
}

/// Parse a single MDL+MDX pair, collect stats, and attempt write roundtrip.
fn process_model(s: &mut CorpusStats, source: &str, mdl_data: &[u8], mdx_data: Option<&[u8]>) {
    // Step 1: Parse
    let mdl = match read_mdl_from_bytes(mdl_data, mdx_data) {
        Ok(m) => m,
        Err(e) => {
            s.parse_fail.push((source.to_string(), e.to_string()));
            return;
        }
    };
    s.parse_ok += 1;

    if !mdl.animations.is_empty() {
        s.models_with_anims += 1;
        s.total_anims += u32::try_from(mdl.animations.len()).expect("animation count fits in u32");
    }

    // Collect orphan controller data metrics.
    s.extra.collect_orphan_stats(&mdl);

    // Step 2: Collect mesh stats
    let mut mesh_stats = Vec::new();
    stats::collect_mesh_stats(&mdl.root_node, &mut mesh_stats, &mut s.node_type_counts);

    for stat in &mesh_stats {
        s.total_mesh_nodes += 1;
        s.total_verts += u64::from(stat.vertex_count);
        if stat.has_positions {
            s.meshes_with_positions += 1;
        }
        if stat.has_normals {
            s.meshes_with_normals += 1;
        }
        if stat.has_vertex_colors {
            s.meshes_with_colors += 1;
        }
        if stat.has_uv1 {
            s.meshes_with_uv1 += 1;
        }
        if stat.has_uv2 {
            s.meshes_with_uv2 += 1;
        }
        if stat.has_uv3 {
            s.meshes_with_uv3 += 1;
        }
        if stat.has_uv4 {
            s.meshes_with_uv4 += 1;
        }
        if stat.has_tangent_space {
            s.meshes_with_tangent += 1;
        }
        let flags = stat.effective_flags();
        if flags != 0 {
            *s.vertex_flag_dist.entry(flags).or_insert(0) += 1;
        }
    }

    // Step 3: Write roundtrip
    let model_has_aabb = stats::has_aabb_node(&mdl.root_node);
    let write_result = match write_mdl_with_mdx_to_vec(&mdl) {
        Ok(r) => r,
        Err(e) => {
            s.roundtrip_fail.push((
                source.to_string(),
                format!("write: {}", e),
                model_has_aabb,
                0,
            ));
            return;
        }
    };

    let mdl_delta = i64::try_from(write_result.mdl_bytes.len())
        .expect("written MDL byte count fits in i64")
        - i64::try_from(mdl_data.len()).expect("original MDL byte count fits in i64");
    s.extra.record_size_delta(mdl_delta);

    // MDL byte comparison
    if write_result.mdl_bytes == mdl_data {
        s.roundtrip_mdl_byte_exact += 1;
    } else {
        // For the first 5 mismatches, report byte differences.
        if s.roundtrip_mdl_byte_mismatch.len() < 5 {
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
        let mut diff_count = max_len - min_len;
        let mut all_diffs: Vec<(usize, u8, u8)> = Vec::new();
        for (i, (&written, &vanilla)) in write_result
            .mdl_bytes
            .iter()
            .zip(mdl_data.iter())
            .enumerate()
            .take(min_len)
        {
            if written != vanilla {
                diff_count += 1;
                if all_diffs.len() < 8 {
                    all_diffs.push((i, vanilla, written));
                }
            }
        }
        s.mdl_diff_sizes.push(diff_count);
        if (1..=4).contains(&diff_count) && write_result.mdl_bytes.len() == mdl_data.len() {
            s.mdl_small_diff_reports.push(MdlSmallDiffReport {
                source: source.to_string(),
                diffs: all_diffs,
            });
        }
        s.roundtrip_mdl_byte_mismatch.push(source.to_string());
    }

    // MDX byte comparison
    if let Some(orig_mdx) = mdx_data {
        if write_result.mdx_bytes == orig_mdx {
            s.roundtrip_mdx_byte_exact += 1;
        } else {
            s.roundtrip_mdx_byte_mismatch.push(source.to_string());
        }
        if write_result.mdx_bytes.len() != orig_mdx.len() {
            s.roundtrip_mdx_size_mismatch.push((
                source.to_string(),
                orig_mdx.len(),
                write_result.mdx_bytes.len(),
            ));
        }
    } else if write_result.mdx_bytes.is_empty() {
        s.roundtrip_mdx_byte_exact += 1;
    } else {
        s.roundtrip_mdx_byte_mismatch.push(source.to_string());
    }

    // Re-read the written data and verify structural equality
    let mdx_for_reread = if write_result.mdx_bytes.is_empty() {
        None
    } else {
        Some(write_result.mdx_bytes.as_slice())
    };

    match read_mdl_from_bytes(&write_result.mdl_bytes, mdx_for_reread) {
        Ok(reread) => {
            let diff = compare::describe_mdl_diff(&mdl, &reread);
            if diff != "identical" {
                s.roundtrip_fail
                    .push((source.to_string(), diff, model_has_aabb, mdl_delta));
            } else {
                s.roundtrip_ok += 1;
            }
        }
        Err(e) => {
            s.roundtrip_fail.push((
                source.to_string(),
                format!("re-read: {}", e),
                model_has_aabb,
                mdl_delta,
            ));
        }
    }
}

// ---------------------------------------------------------------------------
// Report
// ---------------------------------------------------------------------------

fn print_report(s: &CorpusStats) {
    println!("\n============================================");
    println!("MDL+MDX ROUNDTRIP SUMMARY");
    println!("============================================");
    println!("Total MDL resources:     {}", s.total);
    println!("  with paired MDX:       {}", s.with_mdx);
    println!("  without MDX:           {}", s.without_mdx);
    println!("Parse success:           {}/{}", s.parse_ok, s.total);
    println!(
        "Models with animations:  {} ({} total animations)",
        s.models_with_anims, s.total_anims
    );
    println!();

    println!("Node type distribution:");
    for (typ, count) in &s.node_type_counts {
        println!("  {:20} {}", typ, count);
    }

    // Vertex attribute statistics
    println!("\n--- Vertex Attribute Statistics ---");
    println!("Total mesh nodes:           {}", s.total_mesh_nodes);
    println!("Total vertices:             {}", s.total_verts);
    println!("Meshes with positions:      {}", s.meshes_with_positions);
    println!("Meshes with normals:        {}", s.meshes_with_normals);
    println!("Meshes with vertex colors:  {}", s.meshes_with_colors);
    println!("Meshes with UV1:            {}", s.meshes_with_uv1);
    println!("Meshes with UV2:            {}", s.meshes_with_uv2);
    println!("Meshes with UV3:            {}", s.meshes_with_uv3);
    println!("Meshes with UV4:            {}", s.meshes_with_uv4);
    println!("Meshes with tangent space:  {}", s.meshes_with_tangent);

    println!(
        "\nVertex flag patterns ({} unique):",
        s.vertex_flag_dist.len()
    );
    let mut flag_sorted: Vec<_> = s.vertex_flag_dist.iter().collect();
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

    // Write roundtrip
    println!("\n--- Write Roundtrip ---");
    println!(
        "Data parity (read->write->re-read): {}/{}",
        s.roundtrip_ok, s.parse_ok
    );
    println!(
        "  MDL byte-exact:           {}/{}",
        s.roundtrip_mdl_byte_exact, s.parse_ok
    );
    println!(
        "  MDL size-exact:           {}/{}",
        s.extra.mdl_size_exact, s.parse_ok
    );
    println!(
        "    shorter: {}  longer: {}",
        s.extra.mdl_size_shorter, s.extra.mdl_size_longer
    );
    println!(
        "  MDX byte-exact:           {}/{}",
        s.roundtrip_mdx_byte_exact, s.with_mdx
    );

    // Orphan controller data
    println!("\n--- Orphan Controller Data ---");
    println!(
        "Models with orphan data:    {}/{}",
        s.extra.orphan_data_models, s.parse_ok
    );
    println!(
        "  total orphan floats:      {}",
        s.extra.orphan_data_total_floats
    );
    println!(
        "  anim-only models:         {}",
        s.extra.orphan_data_anim_models
    );
    println!(
        "  anim-only orphan floats:  {}",
        s.extra.orphan_data_anim_floats
    );

    // MDL size delta distribution
    if !s.extra.mdl_size_delta_dist.is_empty() {
        println!(
            "\nMDL size delta distribution ({} unique deltas):",
            s.extra.mdl_size_delta_dist.len()
        );
        let mut by_count: Vec<_> = s.extra.mdl_size_delta_dist.iter().collect();
        by_count.sort_by(|a, b| b.1.cmp(a.1));
        for (delta, count) in by_count.iter().take(15) {
            println!("  delta={:+}: {} models", delta, count);
        }
        if by_count.len() > 15 {
            println!("  ... and {} more delta values", by_count.len() - 15);
        }
    }

    // MDL byte mismatch list
    if !s.roundtrip_mdl_byte_mismatch.is_empty() {
        println!(
            "\nMDL byte mismatches ({}):",
            s.roundtrip_mdl_byte_mismatch.len()
        );
        for (i, source) in s.roundtrip_mdl_byte_mismatch.iter().enumerate().take(20) {
            println!("  [{}] {}", i, source);
        }
        if s.roundtrip_mdl_byte_mismatch.len() > 20 {
            println!(
                "  ... and {} more",
                s.roundtrip_mdl_byte_mismatch.len() - 20
            );
        }
    }

    // MDL diff-byte histogram
    if !s.mdl_diff_sizes.is_empty() {
        let bucket_1_4 = s
            .mdl_diff_sizes
            .iter()
            .filter(|&&n| (1..=4).contains(&n))
            .count();
        let bucket_5_20 = s
            .mdl_diff_sizes
            .iter()
            .filter(|&&n| (5..=20).contains(&n))
            .count();
        let bucket_21_100 = s
            .mdl_diff_sizes
            .iter()
            .filter(|&&n| (21..=100).contains(&n))
            .count();
        let bucket_101_1000 = s
            .mdl_diff_sizes
            .iter()
            .filter(|&&n| (101..=1000).contains(&n))
            .count();
        let bucket_1001_plus = s.mdl_diff_sizes.iter().filter(|&&n| n >= 1001).count();

        println!(
            "\nMDL diff-byte histogram ({} mismatched models):",
            s.mdl_diff_sizes.len()
        );
        println!("    1-4 bytes:    {:5}", bucket_1_4);
        println!("    5-20 bytes:   {:5}", bucket_5_20);
        println!("   21-100 bytes:  {:5}", bucket_21_100);
        println!("  101-1000 bytes: {:5}", bucket_101_1000);
        println!("  1001+ bytes:    {:5}", bucket_1001_plus);
    }

    // MDL small diff analysis
    if !s.mdl_small_diff_reports.is_empty() {
        println!(
            "\n--- MDL Small Diff Analysis (1-4 bytes, same-size files: {} models) ---",
            s.mdl_small_diff_reports.len()
        );

        let mut by_count: BTreeMap<usize, usize> = BTreeMap::new();
        for r in &s.mdl_small_diff_reports {
            *by_count.entry(r.diffs.len()).or_insert(0) += 1;
        }
        println!("  By diff count:");
        for (n, count) in &by_count {
            println!("    exactly {} byte(s) differ: {} models", n, count);
        }

        let show_count = s.mdl_small_diff_reports.len().min(10);
        println!("\n  First {} models with 1-4 byte diffs:", show_count);
        for (i, r) in s.mdl_small_diff_reports.iter().enumerate().take(show_count) {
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
        if s.mdl_small_diff_reports.len() > show_count {
            println!(
                "    ... and {} more",
                s.mdl_small_diff_reports.len() - show_count
            );
        }
    }

    // MDX byte mismatches
    if !s.roundtrip_mdx_byte_mismatch.is_empty() {
        println!(
            "\nMDX byte mismatches ({}):",
            s.roundtrip_mdx_byte_mismatch.len()
        );
        for (i, source) in s.roundtrip_mdx_byte_mismatch.iter().enumerate().take(20) {
            println!("  [{}] {}", i, source);
        }
        if s.roundtrip_mdx_byte_mismatch.len() > 20 {
            println!(
                "  ... and {} more",
                s.roundtrip_mdx_byte_mismatch.len() - 20
            );
        }
    }

    // MDX size mismatches
    if !s.roundtrip_mdx_size_mismatch.is_empty() {
        println!(
            "\nMDX size mismatches ({}):",
            s.roundtrip_mdx_size_mismatch.len()
        );
        for (i, (source, orig, written)) in
            s.roundtrip_mdx_size_mismatch.iter().enumerate().take(20)
        {
            println!(
                "  [{}] {} -- original {} bytes, written {} bytes",
                i, source, orig, written
            );
        }
        if s.roundtrip_mdx_size_mismatch.len() > 20 {
            println!(
                "  ... and {} more",
                s.roundtrip_mdx_size_mismatch.len() - 20
            );
        }
    }

    // Roundtrip failures
    if !s.roundtrip_fail.is_empty() {
        let with_aabb = s
            .roundtrip_fail
            .iter()
            .filter(|(_, _, has, _)| *has)
            .count();
        let without_aabb = s.roundtrip_fail.len() - with_aabb;
        println!("\nWrite roundtrip failures ({}):", s.roundtrip_fail.len());
        println!("  WITH AABB nodes: {}", with_aabb);
        println!("  WITHOUT AABB nodes: {}", without_aabb);

        if without_aabb > 0 {
            println!("  Failures WITHOUT AABB (all {}):", without_aabb);
            for (i, (source, err, _, delta)) in s
                .roundtrip_fail
                .iter()
                .filter(|(_, _, has, _)| !has)
                .enumerate()
            {
                println!("    [{}] {} (delta={}) -- {}", i, source, delta, err);
            }
        }
        println!();
        for (i, (source, err, has_aabb, delta)) in s.roundtrip_fail.iter().enumerate().take(30) {
            println!(
                "  [{}] {} (aabb={}, delta={}) -- {}",
                i, source, has_aabb, delta, err
            );
        }
        if s.roundtrip_fail.len() > 30 {
            println!("  ... and {} more", s.roundtrip_fail.len() - 30);
        }
    }

    // Parse failures
    if !s.parse_fail.is_empty() {
        println!("\n--- Parse Failures ({}) ---", s.parse_fail.len());
        for (i, (source, err)) in s.parse_fail.iter().enumerate().take(50) {
            println!("  [{}] {} -- {}", i, source, err);
        }
        if s.parse_fail.len() > 50 {
            println!("  ... and {} more", s.parse_fail.len() - 50);
        }
    }
}
