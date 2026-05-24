//! `mdl extract` -- extract a single MDL+MDX pair from game archives.

use std::fs;
use std::path::Path;

use rakata_core::ResRef;

use crate::common::open_game;

/// Extract an MDL+MDX pair from game archives and write to disk.
pub fn run(game_dir: &Path, resref: &str, output_dir: &Path) {
    let game = open_game(game_dir);

    let target = resref.to_lowercase();
    println!("Searching for MDL '{target}' in game tiers...");

    let resref_value = match ResRef::new(&target) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("'{target}' is not a valid resref: {e}");
            std::process::exit(1);
        }
    };

    match game.resolve_mdl_with_mdx(&resref_value) {
        Some(result) => {
            println!("Found via {:?}", result.mdl.provenance);
            let mdx_data = result.mdx.as_ref().map(|r| r.data.as_ref());
            write_extracted(output_dir, &target, &result.mdl.data, mdx_data);
        }
        None => {
            eprintln!("MDL '{target}' not found in any tier");
            std::process::exit(1);
        }
    }
}

fn write_extracted(output_dir: &Path, resref: &str, mdl_data: &[u8], mdx_data: Option<&[u8]>) {
    fs::create_dir_all(output_dir).expect("failed to create output directory");

    let mdl_path = output_dir.join(format!("{resref}.mdl"));
    fs::write(&mdl_path, mdl_data).expect("failed to write MDL");
    println!("  Wrote {} ({} bytes)", mdl_path.display(), mdl_data.len());

    if let Some(mdx) = mdx_data {
        let mdx_path = output_dir.join(format!("{resref}.mdx"));
        fs::write(&mdx_path, mdx).expect("failed to write MDX");
        println!("  Wrote {} ({} bytes)", mdx_path.display(), mdx.len());
    } else {
        println!("  No paired MDX found");
    }
}
