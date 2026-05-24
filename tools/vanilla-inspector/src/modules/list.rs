//! `modules list`: enumerate module root names under
//! `<game_root>/modules/`.

use std::path::Path;

use crate::common::open_game;

/// Print every module root name from the install, sorted.
pub fn run(game_dir: &Path) {
    let game = open_game(game_dir);
    let names = match game.list_modules() {
        Ok(n) => n,
        Err(e) => {
            eprintln!("Failed to enumerate modules: {e}");
            std::process::exit(1);
        }
    };
    if names.is_empty() {
        eprintln!("(no modules under modules/)");
        return;
    }
    for name in names {
        println!("{name}");
    }
}
