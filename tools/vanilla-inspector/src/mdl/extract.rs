//! `mdl extract` -- extract a single MDL+MDX pair from game archives.

use std::fs;
use std::path::Path;

use rakata_core::ResourceType;
use rakata_extract::GameResources;

/// Extract an MDL+MDX pair from game archives and write to disk.
pub fn run(game_dir: &Path, resref: &str, output_dir: &Path) {
    let game = match GameResources::open(game_dir) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("Failed to open game directory: {}", e);
            std::process::exit(1);
        }
    };

    let target = resref.to_lowercase();
    println!("Searching for MDL '{}' in game archives...", target);

    match game.find_pair(&target, ResourceType::Mdl, ResourceType::Mdx) {
        Ok(Some((mdl_data, mdx_data, source))) => {
            println!("Found in {}", source);
            write_extracted(output_dir, &target, &mdl_data, mdx_data.as_deref());
        }
        Ok(None) => {
            eprintln!("MDL '{}' not found in any archive", target);
            std::process::exit(1);
        }
        Err(e) => {
            eprintln!("Error searching archives: {}", e);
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
