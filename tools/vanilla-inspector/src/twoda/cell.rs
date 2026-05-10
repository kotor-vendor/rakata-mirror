//! `twoda cell`: print a single 2DA cell value by row index and column name.

use std::path::Path;

use rakata_core::ResourceType;
use rakata_extract::GameResources;
use rakata_formats::twoda::read_twoda_from_bytes;

/// Read the named 2DA from the game install, look up the cell at
/// `(row_index, column_name)`, and write just the cell value to
/// stdout. Status messages go to stderr.
///
/// Exits non-zero if the table is missing, fails to parse, or the
/// cell lookup returns nothing (out-of-bounds row or unknown column).
pub fn run(game_dir: &Path, table_name: &str, row_index: usize, column_name: &str) {
    let game = match GameResources::open(game_dir) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("Failed to open game directory: {e}");
            std::process::exit(1);
        }
    };

    let normalized = table_name.to_lowercase();
    let bytes = match game.find(&normalized, ResourceType::TwoDa) {
        Ok(Some((data, source))) => {
            eprintln!(
                "Found `{normalized}.2da` in {source} ({} bytes)",
                data.len()
            );
            data
        }
        Ok(None) => {
            eprintln!("2DA `{normalized}` not found in any archive");
            std::process::exit(1);
        }
        Err(e) => {
            eprintln!("Error searching archives: {e}");
            std::process::exit(1);
        }
    };

    let table = match read_twoda_from_bytes(&bytes) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("Failed to parse 2DA bytes: {e}");
            std::process::exit(1);
        }
    };

    match table.cell(row_index, column_name) {
        Some(value) => println!("{value}"),
        None => {
            eprintln!(
                "No cell at row {row_index}, column `{column_name}` in `{normalized}.2da` ({} rows, {} columns)",
                table.row_count(),
                table.column_count()
            );
            std::process::exit(1);
        }
    }
}
