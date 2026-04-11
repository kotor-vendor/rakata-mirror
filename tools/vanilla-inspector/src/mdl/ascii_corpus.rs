//! `mdl ascii-corpus` -- ASCII roundtrip validation across the entire model corpus.

use std::fs;
use std::path::Path;

use rakata_core::ResourceType;
use rakata_extract::GameResources;
use rakata_formats::{
    read_mdl_ascii_from_str, read_mdl_from_bytes, write_mdl_ascii_to_string, Mdl,
};

use crate::mdl::{compare, stats};

/// ASCII roundtrip validation: binary -> ASCII -> read back -> compare.
pub fn run(game_dir: &Path) {
    let game = match GameResources::open(game_dir) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("Failed to open game directory: {}", e);
            std::process::exit(1);
        }
    };

    println!("=== MDL ASCII Round-trip Corpus Test ===\n");

    let mut total = 0u32;
    let mut parse_ok = 0u32;
    let mut write_ok = 0u32;
    let mut read_back_ok = 0u32;
    let mut compare_ok = 0u32;
    let mut parse_fail: Vec<(String, String)> = Vec::new();
    let mut write_fail: Vec<(String, String)> = Vec::new();
    let mut read_back_fail: Vec<(String, String)> = Vec::new();
    let mut compare_fail: Vec<(String, String)> = Vec::new();

    // Node type coverage tracking
    let mut coverage = stats::NodeTypeCoverage::default();
    let mut has_animations = false;

    // Process a single model through the ASCII roundtrip pipeline.
    let mut process_model = |source: &str, mdl: &Mdl| {
        eprintln!("  {source}");

        // Track node type coverage
        coverage.collect(&mdl.root_node);
        if !mdl.animations.is_empty() {
            has_animations = true;
        }

        // Write to ASCII.
        let ascii = match write_mdl_ascii_to_string(mdl) {
            Ok(a) => {
                write_ok += 1;
                a
            }
            Err(e) => {
                write_fail.push((source.to_string(), e.to_string()));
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
                read_back_fail.push((source.to_string(), e.to_string()));
                return;
            }
        };

        // Compare key fields.
        if let Err(msg) = compare::compare_roundtrip(mdl, &roundtripped) {
            compare_fail.push((source.to_string(), msg));
        } else {
            compare_ok += 1;
        }
    };

    // Scan game archives via GameResources.
    game.for_each_pair(
        ResourceType::Mdl,
        ResourceType::Mdx,
        |_resref, mdl_data, mdx_data, source| {
            total += 1;
            let mdl = match read_mdl_from_bytes(&mdl_data, mdx_data.as_deref()) {
                Ok(m) => {
                    parse_ok += 1;
                    m
                }
                Err(e) => {
                    parse_fail.push((source.to_string(), e.to_string()));
                    return;
                }
            };
            process_model(source, &mdl);
        },
    )
    .expect("corpus iteration failed");

    // Scan Override directory (loose files, not in archives).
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
            let name = mdl_path
                .file_stem()
                .expect("mdl paths from glob always have a file stem")
                .to_string_lossy()
                .to_string();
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
                    parse_fail.push((source, e.to_string()));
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

    println!("\nNode type coverage:");
    println!("  trimesh:    {}", coverage.trimesh);
    println!("  skin:       {}", coverage.skin);
    println!("  danglymesh: {}", coverage.dangly);
    println!("  aabb:       {}", coverage.aabb);
    println!("  lightsaber: {}", coverage.saber);
    println!("  light:      {}", coverage.light);
    println!("  emitter:    {}", coverage.emitter);
    println!("  reference:  {}", coverage.reference);
    println!("  animmesh:   {}", coverage.animmesh);
    println!("  animations: {has_animations}");

    if !parse_fail.is_empty() {
        println!("\nBinary parse failures ({}):", parse_fail.len());
        for (src, err) in parse_fail.iter().take(10) {
            println!("  {src}: {err}");
        }
    }

    if !write_fail.is_empty() {
        println!("\nASCII write failures ({}):", write_fail.len());
        for (src, err) in write_fail.iter().take(10) {
            println!("  {src}: {err}");
        }
    }

    if !read_back_fail.is_empty() {
        println!("\nASCII read-back failures ({}):", read_back_fail.len());
        for (src, err) in read_back_fail.iter().take(10) {
            println!("  {src}: {err}");
        }
    }

    if !compare_fail.is_empty() {
        println!("\nComparison failures ({}):", compare_fail.len());
        for (src, err) in compare_fail.iter().take(20) {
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
