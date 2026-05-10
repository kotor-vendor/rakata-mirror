//! `twoda cell`: print a single 2DA cell value by row index and column name.

use std::path::Path;

use crate::common::open_game;
use crate::twoda::load_2da;

/// Read the named 2DA from the game install, look up the cell at
/// `(row_index, column_name)`, and write just the cell value to
/// stdout. Status messages go to stderr.
///
/// Exits non-zero if the table is missing, fails to parse, or the
/// cell lookup returns nothing (out-of-bounds row or unknown column).
pub fn run(game_dir: &Path, table_name: &str, row_index: usize, column_name: &str) {
    let game = open_game(game_dir);
    let table = load_2da(&game, table_name);

    match table.cell(row_index, column_name) {
        Some(value) => println!("{value}"),
        None => {
            let normalized = table_name.to_lowercase();
            eprintln!(
                "No cell at row {row_index}, column `{column_name}` in `{normalized}.2da` ({} rows, {} columns)",
                table.row_count(),
                table.column_count()
            );
            std::process::exit(1);
        }
    }
}
