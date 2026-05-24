//! Helpers shared across vanilla-inspector subcommands.

pub mod corpus;

use std::path::Path;

use rakata_extract::GameVfs;

pub use corpus::Corpus;

/// Open a game installation at the given path, or print an error to
/// stderr and exit with code 1.
///
/// Centralizes the open + error-handle pattern every subcommand
/// needs as its first step.
pub fn open_game(game_dir: &Path) -> GameVfs {
    match GameVfs::from_game_root(game_dir) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("Failed to open game directory: {e}");
            std::process::exit(1);
        }
    }
}
