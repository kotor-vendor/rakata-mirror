//! `mdl ascii-corpus` -- ASCII roundtrip validation across the entire model corpus.

use std::path::Path;

use rakata_core::ResourceType;
use rakata_formats::{read_mdl_ascii_from_str, read_mdl_from_bytes, write_mdl_ascii_to_string};

use crate::common::{make_corpus, open_game};
use crate::mdl::{compare, stats::NodeTypeCoverage};

/// Aggregated statistics for the ASCII roundtrip corpus test.
#[derive(Default)]
struct CorpusStats {
    total: u32,
    parse_ok: u32,
    write_ok: u32,
    read_back_ok: u32,
    compare_ok: u32,
    parse_fail: Vec<(String, String)>,
    write_fail: Vec<(String, String)>,
    read_back_fail: Vec<(String, String)>,
    compare_fail: Vec<(String, String)>,
    coverage: NodeTypeCoverage,
    has_animations: bool,
}

/// Per-model ASCII roundtrip outcome produced by the parallel
/// worker. Folded into `CorpusStats` serially by `combine`.
enum AsciiOutcome {
    ParseFailed {
        id: String,
        error: String,
    },
    Parsed {
        id: String,
        coverage: NodeTypeCoverage,
        has_animations: bool,
        result: AsciiResult,
    },
}

enum AsciiResult {
    WriteFailed(String),
    ReadBackFailed(String),
    CompareFailed(String),
    Ok,
}

/// ASCII roundtrip validation: binary -> ASCII -> read back -> compare.
pub fn run(game_dir: &Path, threads: Option<usize>) {
    let game = open_game(game_dir);

    println!("=== MDL ASCII Round-trip Corpus Test ===\n");

    let stats = make_corpus(&game, threads)
        .for_each_pair(
            ResourceType::Mdl,
            ResourceType::Mdx,
            CorpusStats::default,
            |resref, mdl_data, mdx_data| process_ascii(resref.to_string(), mdl_data, mdx_data),
            combine,
        )
        .expect("corpus iteration failed");

    print_report(&stats);
}

/// Parse one MDL+MDX pair, write to ASCII, read back, and compare.
/// Pure: no shared state. The result is folded into `CorpusStats`
/// by `combine`.
fn process_ascii(id: String, mdl_data: &[u8], mdx_data: Option<&[u8]>) -> AsciiOutcome {
    let mdl = match read_mdl_from_bytes(mdl_data, mdx_data) {
        Ok(m) => m,
        Err(e) => {
            return AsciiOutcome::ParseFailed {
                id,
                error: e.to_string(),
            };
        }
    };

    let mut coverage = NodeTypeCoverage::default();
    coverage.collect(&mdl.root_node);
    let has_animations = !mdl.animations.is_empty();

    let ascii = match write_mdl_ascii_to_string(&mdl) {
        Ok(s) => s,
        Err(e) => {
            return AsciiOutcome::Parsed {
                id,
                coverage,
                has_animations,
                result: AsciiResult::WriteFailed(e.to_string()),
            };
        }
    };

    let roundtripped = match read_mdl_ascii_from_str(&ascii) {
        Ok(m) => m,
        Err(e) => {
            return AsciiOutcome::Parsed {
                id,
                coverage,
                has_animations,
                result: AsciiResult::ReadBackFailed(e.to_string()),
            };
        }
    };

    let result = match compare::compare_roundtrip(&mdl, &roundtripped) {
        Ok(()) => AsciiResult::Ok,
        Err(msg) => AsciiResult::CompareFailed(msg),
    };

    AsciiOutcome::Parsed {
        id,
        coverage,
        has_animations,
        result,
    }
}

/// Fold one model's outcome into the running corpus stats. Runs
/// serially after each module-batch drains, so the accumulator never
/// needs to be `Sync`.
fn combine(mut s: CorpusStats, outcome: AsciiOutcome) -> CorpusStats {
    s.total += 1;
    match outcome {
        AsciiOutcome::ParseFailed { id, error } => {
            s.parse_fail.push((id, error));
        }
        AsciiOutcome::Parsed {
            id,
            coverage,
            has_animations,
            result,
        } => {
            s.parse_ok += 1;
            s.coverage.merge(coverage);
            s.has_animations |= has_animations;
            match result {
                AsciiResult::WriteFailed(e) => s.write_fail.push((id, e)),
                AsciiResult::ReadBackFailed(e) => {
                    s.write_ok += 1;
                    s.read_back_fail.push((id, e));
                }
                AsciiResult::CompareFailed(e) => {
                    s.write_ok += 1;
                    s.read_back_ok += 1;
                    s.compare_fail.push((id, e));
                }
                AsciiResult::Ok => {
                    s.write_ok += 1;
                    s.read_back_ok += 1;
                    s.compare_ok += 1;
                }
            }
        }
    }
    s
}

fn print_report(s: &CorpusStats) {
    println!("\n=== Results ===");
    println!("Total models:     {}", s.total);
    println!("Binary parse OK:  {}", s.parse_ok);
    println!("ASCII write OK:   {}", s.write_ok);
    println!("ASCII read OK:    {}", s.read_back_ok);
    println!("Compare OK:       {}", s.compare_ok);

    println!("\nNode type coverage:");
    println!("  trimesh:    {}", s.coverage.trimesh);
    println!("  skin:       {}", s.coverage.skin);
    println!("  danglymesh: {}", s.coverage.dangly);
    println!("  aabb:       {}", s.coverage.aabb);
    println!("  lightsaber: {}", s.coverage.saber);
    println!("  light:      {}", s.coverage.light);
    println!("  emitter:    {}", s.coverage.emitter);
    println!("  reference:  {}", s.coverage.reference);
    println!("  animmesh:   {}", s.coverage.animmesh);
    println!("  animations: {}", s.has_animations);

    if !s.parse_fail.is_empty() {
        println!("\nBinary parse failures ({}):", s.parse_fail.len());
        for (src, err) in s.parse_fail.iter().take(10) {
            println!("  {src}: {err}");
        }
    }

    if !s.write_fail.is_empty() {
        println!("\nASCII write failures ({}):", s.write_fail.len());
        for (src, err) in s.write_fail.iter().take(10) {
            println!("  {src}: {err}");
        }
    }

    if !s.read_back_fail.is_empty() {
        println!("\nASCII read-back failures ({}):", s.read_back_fail.len());
        for (src, err) in s.read_back_fail.iter().take(10) {
            println!("  {src}: {err}");
        }
    }

    if !s.compare_fail.is_empty() {
        println!("\nComparison failures ({}):", s.compare_fail.len());
        for (src, err) in s.compare_fail.iter().take(20) {
            println!("  {src}: {err}");
        }
    }

    if s.parse_fail.is_empty()
        && s.write_fail.is_empty()
        && s.read_back_fail.is_empty()
        && s.compare_fail.is_empty()
    {
        println!("\nAll {} models passed round-trip!", s.total);
    }
}
