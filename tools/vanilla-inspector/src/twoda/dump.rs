//! `twoda dump`: print a vanilla 2DA table as tab-separated values.

use std::path::Path;

use rakata_core::ResourceType;
use rakata_extract::GameResources;
use rakata_formats::twoda::read_twoda_from_bytes;

/// Read the named 2DA from the game install and write every row to
/// stdout as tab-separated values, with the header row first.
///
/// Reads through [`GameResources::find`], so the search order is RIM
/// files then KEY/BIF. Override directory precedence is not applied
/// here. For override-aware lookups, run against a full Resolver
/// pipeline instead.
pub fn run(game_dir: &Path, table_name: &str) {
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

    print_tsv(&table);
}

fn print_tsv(table: &rakata_formats::twoda::TwoDa) {
    // Header row: `row_index` first column, then the table headers.
    print!("row_index");
    for header in &table.headers {
        print!("\t{header}");
    }
    println!();

    for (idx, row) in table.rows.iter().enumerate() {
        print!("{idx}");
        for cell in &row.cells {
            print!("\t{cell}");
        }
        println!();
    }
}
