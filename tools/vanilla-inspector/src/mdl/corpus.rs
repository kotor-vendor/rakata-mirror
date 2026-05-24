//! `mdl corpus` -- binary roundtrip validation across the entire model corpus.

use std::collections::BTreeMap;
use std::path::Path;

use rakata_core::ResourceType;
use rakata_formats::{read_mdl_from_bytes, write_mdl_with_mdx_to_vec};

use crate::common::{make_corpus, open_game};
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
    mdl_diff_samples: Vec<MdlDiffSample>,

    // Extra size/orphan metrics
    extra: stats::MdlExtraStats,
}

/// Detailed report for a model with 1-4 byte MDL diff.
struct MdlSmallDiffReport {
    source: String,
    /// Each entry: (offset, vanilla_byte, written_byte)
    diffs: Vec<(usize, u8, u8)>,
}

/// First-N byte-level diff sample for a mismatched model. Used to
/// surface concrete examples in the final report.
struct MdlDiffSample {
    source: String,
    delta: i64,
    diffs: Vec<(usize, u8, u8)>,
    size_note: Option<(usize, usize)>,
}

/// Per-model outcome produced by the parallel worker. Folded into
/// `CorpusStats` serially by `combine` after each module drains.
enum ModelOutcome {
    ParseFailed {
        id: String,
        has_mdx: bool,
        error: String,
    },
    // Boxed because the success path carries far more state (parsed
    // mesh stats, optional roundtrip outcome, etc.) than the failure
    // path. Keeps the enum compact at the cost of one alloc per
    // model on the success branch.
    Parsed(Box<ParsedModel>),
}

struct ParsedModel {
    id: String,
    has_mdx: bool,
    mesh_stats: Vec<stats::MeshVertexStats>,
    node_type_counts: BTreeMap<String, u32>,
    anim_count: u32,
    extra: stats::MdlExtraStats,
    has_aabb: bool,
    roundtrip: Option<RoundtripOutcome>,
}

enum RoundtripOutcome {
    WriteFailed(String),
    Written {
        mdl_delta: i64,
        mdl_match: MdlMatchOutcome,
        mdx_match: MdxMatchOutcome,
        reread: RereadOutcome,
    },
}

enum MdlMatchOutcome {
    Exact,
    Diff {
        diff_count: usize,
        diff_samples: Vec<(usize, u8, u8)>,
        size_note: Option<(usize, usize)>,
        small_diff: Option<Vec<(usize, u8, u8)>>,
    },
}

enum MdxMatchOutcome {
    /// Either both sides empty (no companion expected and none
    /// produced) or both sides match byte-exact.
    Exact,
    /// Bytes differ. `size_mismatch` is `Some` only when the byte
    /// counts also differ.
    Mismatch {
        size_mismatch: Option<(usize, usize)>,
    },
}

enum RereadOutcome {
    Ok,
    Differs(String),
    Failed(String),
}

/// Binary roundtrip validation across the entire model corpus.
pub fn run(game_dir: &Path, quick: bool, threads: Option<usize>) {
    let game = open_game(game_dir);

    if quick {
        println!("=== MDL+MDX Parse-Only Corpus Test ===\n");
    } else {
        println!("=== MDL+MDX Full Roundtrip Test ===\n");
    }

    let stats = make_corpus(&game, threads)
        .for_each_pair(
            ResourceType::Mdl,
            ResourceType::Mdx,
            CorpusStats::default,
            |resref, mdl_data, mdx_data| {
                process_model(resref.to_string(), mdl_data, mdx_data, quick)
            },
            combine,
        )
        .expect("corpus iteration failed");

    print_report(&stats, quick);
}

/// Parse one MDL+MDX pair and (unless `quick`) write it back, compare
/// bytes, and re-read the output. Pure: no shared state. The result
/// is folded into `CorpusStats` by `combine`.
fn process_model(
    id: String,
    mdl_data: &[u8],
    mdx_data: Option<&[u8]>,
    quick: bool,
) -> ModelOutcome {
    let has_mdx = mdx_data.is_some();

    let mdl = match read_mdl_from_bytes(mdl_data, mdx_data) {
        Ok(m) => m,
        Err(e) => {
            return ModelOutcome::ParseFailed {
                id,
                has_mdx,
                error: e.to_string(),
            };
        }
    };

    let mut node_type_counts: BTreeMap<String, u32> = BTreeMap::new();
    let mut mesh_stats: Vec<stats::MeshVertexStats> = Vec::new();
    stats::collect_mesh_stats(&mdl.root_node, &mut mesh_stats, &mut node_type_counts);

    let anim_count = u32::try_from(mdl.animations.len()).expect("animation count fits in u32");

    let mut extra = stats::MdlExtraStats::default();
    extra.collect_orphan_stats(&mdl);
    let has_aabb = stats::has_aabb_node(&mdl.root_node);

    let roundtrip = if quick {
        None
    } else {
        Some(run_roundtrip(&mdl, mdl_data, mdx_data, &mut extra))
    };

    ModelOutcome::Parsed(Box::new(ParsedModel {
        id,
        has_mdx,
        mesh_stats,
        node_type_counts,
        anim_count,
        extra,
        has_aabb,
        roundtrip,
    }))
}

fn run_roundtrip(
    mdl: &rakata_formats::Mdl,
    original_mdl: &[u8],
    original_mdx: Option<&[u8]>,
    extra: &mut stats::MdlExtraStats,
) -> RoundtripOutcome {
    let write_result = match write_mdl_with_mdx_to_vec(mdl) {
        Ok(r) => r,
        Err(e) => return RoundtripOutcome::WriteFailed(format!("write: {e}")),
    };

    let mdl_delta = i64::try_from(write_result.mdl_bytes.len())
        .expect("written MDL byte count fits in i64")
        - i64::try_from(original_mdl.len()).expect("original MDL byte count fits in i64");
    extra.record_size_delta(mdl_delta);

    let mdl_match = if write_result.mdl_bytes == original_mdl {
        MdlMatchOutcome::Exact
    } else {
        let min_len = write_result.mdl_bytes.len().min(original_mdl.len());
        let max_len = write_result.mdl_bytes.len().max(original_mdl.len());
        let size_extra = max_len - min_len;
        let mut diff_count = size_extra;
        let mut all_diffs: Vec<(usize, u8, u8)> = Vec::new();
        for (i, (&written, &vanilla)) in write_result
            .mdl_bytes
            .iter()
            .zip(original_mdl.iter())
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

        let size_note = if write_result.mdl_bytes.len() != original_mdl.len() {
            Some((original_mdl.len(), write_result.mdl_bytes.len()))
        } else {
            None
        };

        let small_diff = if (1..=4).contains(&diff_count)
            && write_result.mdl_bytes.len() == original_mdl.len()
        {
            Some(all_diffs.clone())
        } else {
            None
        };

        let diff_samples = if all_diffs.len() > 4 {
            all_diffs.into_iter().take(4).collect()
        } else {
            all_diffs
        };

        MdlMatchOutcome::Diff {
            diff_count,
            diff_samples,
            size_note,
            small_diff,
        }
    };

    let mdx_match = match original_mdx {
        Some(orig) => {
            if write_result.mdx_bytes == orig {
                MdxMatchOutcome::Exact
            } else {
                let size_mismatch = if write_result.mdx_bytes.len() != orig.len() {
                    Some((orig.len(), write_result.mdx_bytes.len()))
                } else {
                    None
                };
                MdxMatchOutcome::Mismatch { size_mismatch }
            }
        }
        None if write_result.mdx_bytes.is_empty() => MdxMatchOutcome::Exact,
        None => MdxMatchOutcome::Mismatch {
            size_mismatch: None,
        },
    };

    let mdx_for_reread = if write_result.mdx_bytes.is_empty() {
        None
    } else {
        Some(write_result.mdx_bytes.as_slice())
    };
    let reread = match read_mdl_from_bytes(&write_result.mdl_bytes, mdx_for_reread) {
        Ok(reread) => {
            let diff = compare::describe_mdl_diff(mdl, &reread);
            if diff == "identical" {
                RereadOutcome::Ok
            } else {
                RereadOutcome::Differs(diff)
            }
        }
        Err(e) => RereadOutcome::Failed(format!("re-read: {e}")),
    };

    RoundtripOutcome::Written {
        mdl_delta,
        mdl_match,
        mdx_match,
        reread,
    }
}

/// Fold one model's outcome into the running corpus stats. Runs
/// serially after each module-batch drains, so the accumulator never
/// needs to be `Sync`.
fn combine(mut s: CorpusStats, outcome: ModelOutcome) -> CorpusStats {
    s.total += 1;
    match outcome {
        ModelOutcome::ParseFailed { id, has_mdx, error } => {
            if has_mdx {
                s.with_mdx += 1;
            } else {
                s.without_mdx += 1;
            }
            s.parse_fail.push((id, error));
        }
        ModelOutcome::Parsed(parsed) => {
            let ParsedModel {
                id,
                has_mdx,
                mesh_stats,
                node_type_counts,
                anim_count,
                extra,
                has_aabb,
                roundtrip,
            } = *parsed;
            if has_mdx {
                s.with_mdx += 1;
            } else {
                s.without_mdx += 1;
            }
            s.parse_ok += 1;
            if anim_count > 0 {
                s.models_with_anims += 1;
                s.total_anims += anim_count;
            }
            for (key, count) in node_type_counts {
                *s.node_type_counts.entry(key).or_insert(0) += count;
            }
            for stat in mesh_stats {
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
            s.extra.merge(extra);

            if let Some(roundtrip) = roundtrip {
                fold_roundtrip(&mut s, &id, has_aabb, roundtrip);
            }
        }
    }
    s
}

fn fold_roundtrip(s: &mut CorpusStats, id: &str, has_aabb: bool, outcome: RoundtripOutcome) {
    match outcome {
        RoundtripOutcome::WriteFailed(err) => {
            s.roundtrip_fail.push((id.to_string(), err, has_aabb, 0));
        }
        RoundtripOutcome::Written {
            mdl_delta,
            mdl_match,
            mdx_match,
            reread,
        } => {
            match mdl_match {
                MdlMatchOutcome::Exact => s.roundtrip_mdl_byte_exact += 1,
                MdlMatchOutcome::Diff {
                    diff_count,
                    diff_samples,
                    size_note,
                    small_diff,
                } => {
                    s.mdl_diff_sizes.push(diff_count);
                    s.roundtrip_mdl_byte_mismatch.push(id.to_string());
                    if let Some(diffs) = small_diff {
                        s.mdl_small_diff_reports.push(MdlSmallDiffReport {
                            source: id.to_string(),
                            diffs,
                        });
                    }
                    if s.mdl_diff_samples.len() < 5 {
                        s.mdl_diff_samples.push(MdlDiffSample {
                            source: id.to_string(),
                            delta: mdl_delta,
                            diffs: diff_samples,
                            size_note,
                        });
                    }
                }
            }
            match mdx_match {
                MdxMatchOutcome::Exact => s.roundtrip_mdx_byte_exact += 1,
                MdxMatchOutcome::Mismatch { size_mismatch } => {
                    s.roundtrip_mdx_byte_mismatch.push(id.to_string());
                    if let Some((orig, written)) = size_mismatch {
                        s.roundtrip_mdx_size_mismatch
                            .push((id.to_string(), orig, written));
                    }
                }
            }
            match reread {
                RereadOutcome::Ok => s.roundtrip_ok += 1,
                RereadOutcome::Differs(msg) => {
                    s.roundtrip_fail
                        .push((id.to_string(), msg, has_aabb, mdl_delta));
                }
                RereadOutcome::Failed(msg) => {
                    s.roundtrip_fail
                        .push((id.to_string(), msg, has_aabb, mdl_delta));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Report
// ---------------------------------------------------------------------------

fn print_report(s: &CorpusStats, quick: bool) {
    println!("\n============================================");
    if quick {
        println!("MDL+MDX PARSE-ONLY SUMMARY");
    } else {
        println!("MDL+MDX ROUNDTRIP SUMMARY");
    }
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
        println!("  {typ:20} {count}");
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

    if quick {
        print_parse_failures(s);
        return;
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
            println!("  delta={delta:+}: {count} models");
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
            println!("  [{i}] {source}");
        }
        if s.roundtrip_mdl_byte_mismatch.len() > 20 {
            println!(
                "  ... and {} more",
                s.roundtrip_mdl_byte_mismatch.len() - 20
            );
        }
    }

    // MDL byte-diff samples (concrete first-N diffs for first 5 mismatched models)
    if !s.mdl_diff_samples.is_empty() {
        println!(
            "\nMDL byte-diff samples (first {}):",
            s.mdl_diff_samples.len()
        );
        for sample in &s.mdl_diff_samples {
            println!("  {} (delta={}):", sample.source, sample.delta);
            for (off, vanilla, written) in &sample.diffs {
                println!("    +0x{off:04X}: ours=0x{written:02X} vanilla=0x{vanilla:02X}");
            }
            if let Some((orig, written)) = sample.size_note {
                println!("    size: ours={written} vanilla={orig}");
            }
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
        println!("    1-4 bytes:    {bucket_1_4:5}");
        println!("    5-20 bytes:   {bucket_5_20:5}");
        println!("   21-100 bytes:  {bucket_21_100:5}");
        println!("  101-1000 bytes: {bucket_101_1000:5}");
        println!("  1001+ bytes:    {bucket_1001_plus:5}");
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
            println!("    exactly {n} byte(s) differ: {count} models");
        }

        let show_count = s.mdl_small_diff_reports.len().min(10);
        println!("\n  First {show_count} models with 1-4 byte diffs:");
        for (i, r) in s.mdl_small_diff_reports.iter().enumerate().take(show_count) {
            let diff_strs: Vec<String> = r
                .diffs
                .iter()
                .map(|(off, vanilla, written)| {
                    format!("+0x{off:04X}: 0x{vanilla:02X}->0x{written:02X}")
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
            println!("  [{i}] {source}");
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
            println!("  [{i}] {source} -- original {orig} bytes, written {written} bytes");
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
        println!("  WITH AABB nodes: {with_aabb}");
        println!("  WITHOUT AABB nodes: {without_aabb}");

        if without_aabb > 0 {
            println!("  Failures WITHOUT AABB (all {without_aabb}):");
            for (i, (source, err, _, delta)) in s
                .roundtrip_fail
                .iter()
                .filter(|(_, _, has, _)| !has)
                .enumerate()
            {
                println!("    [{i}] {source} (delta={delta}) -- {err}");
            }
        }
        println!();
        for (i, (source, err, has_aabb, delta)) in s.roundtrip_fail.iter().enumerate().take(30) {
            println!("  [{i}] {source} (aabb={has_aabb}, delta={delta}) -- {err}");
        }
        if s.roundtrip_fail.len() > 30 {
            println!("  ... and {} more", s.roundtrip_fail.len() - 30);
        }
    }

    print_parse_failures(s);
}

fn print_parse_failures(s: &CorpusStats) {
    if !s.parse_fail.is_empty() {
        println!("\n--- Parse Failures ({}) ---", s.parse_fail.len());
        for (i, (source, err)) in s.parse_fail.iter().enumerate().take(50) {
            println!("  [{i}] {source} -- {err}");
        }
        if s.parse_fail.len() > 50 {
            println!("  ... and {} more", s.parse_fail.len() - 50);
        }
    }
}
