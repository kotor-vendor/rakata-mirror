//! `mdl rewrite-all` -- Read all MDL+MDX from game archives, rewrite through pipeline, output to directory.

use std::fs;
use std::path::Path;

use rakata_core::ResourceType;
use rakata_extract::GameResources;
use rakata_formats::{read_mdl_from_bytes, write_mdl_with_mdx_to_vec};

/// Rewrite all MDL+MDX files through the reader/writer pipeline.
pub fn run(game_dir: &Path, output_dir: &Path) {
    let game = match GameResources::open(game_dir) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("Failed to open game directory: {e}");
            std::process::exit(1);
        }
    };

    if !output_dir.exists() {
        fs::create_dir_all(output_dir).expect("failed to create output directory");
    }

    let mut total = 0u32;
    let mut ok = 0u32;
    let mut fail = 0u32;

    game.for_each_pair(
        ResourceType::Mdl,
        ResourceType::Mdx,
        |resref, mdl_data, mdx_data, _source| {
            total += 1;
            let mdl = match read_mdl_from_bytes(&mdl_data, mdx_data.as_deref()) {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("  FAIL parse {resref}: {e}");
                    fail += 1;
                    return;
                }
            };
            let result = match write_mdl_with_mdx_to_vec(&mdl) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("  FAIL write {resref}: {e}");
                    fail += 1;
                    return;
                }
            };
            let mdl_path = output_dir.join(format!("{resref}.mdl"));
            let mdx_path = output_dir.join(format!("{resref}.mdx"));
            fs::write(&mdl_path, &result.mdl_bytes).expect("failed to write MDL");
            fs::write(&mdx_path, &result.mdx_bytes).expect("failed to write MDX");
            ok += 1;
            if ok.is_multiple_of(100) {
                eprintln!("  {ok}/{total} written...");
            }
        },
    )
    .expect("corpus iteration failed");

    println!("Done: {ok}/{total} rewritten ({fail} failures)");
}
