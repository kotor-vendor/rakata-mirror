//! `modules show <name>`: inspect a module without mounting it.

use std::path::Path;

use rakata_extract::CompositeModuleSource;

use crate::common::open_game;

/// Print the archive files and per-source resource counts for one
/// module. Opens the module transiently; the VFS's active module
/// is not touched.
pub fn run(game_dir: &Path, name: &str) {
    let game = open_game(game_dir);

    match game.has_module(name) {
        Ok(true) => {}
        Ok(false) => {
            eprintln!("Module `{name}` not found under modules/");
            std::process::exit(1);
        }
        Err(e) => {
            eprintln!("Failed to check module existence: {e}");
            std::process::exit(1);
        }
    }

    let files = match game.module_files(name) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("Failed to list module files: {e}");
            std::process::exit(1);
        }
    };
    println!("Files (engine precedence order):");
    for path in &files {
        println!("  {}", path.display());
    }

    let module = match game.open_module(name) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("Failed to open module: {e}");
            std::process::exit(1);
        }
    };

    println!("\nPresent sources:");
    for source in [
        CompositeModuleSource::DialogErf,
        CompositeModuleSource::SupplementalRim,
        CompositeModuleSource::AreaRim,
        CompositeModuleSource::AreaExtendedRim,
        CompositeModuleSource::MainRim,
        CompositeModuleSource::ModuleMod,
    ] {
        if module.has_source(source) {
            println!("  {source:?}");
        }
    }
}
