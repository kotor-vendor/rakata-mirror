//! `twoda dump`: print a vanilla 2DA table as tab-separated values.

use std::path::Path;

use crate::common::open_game;
use crate::twoda::load_2da;

/// Read the named 2DA from the game install and write every row to
/// stdout as tab-separated values, with the header row first.
///
/// Reads through [`rakata_extract::GameResources::find`], so the
/// search order is RIM files then KEY/BIF. Override directory
/// precedence is not applied here. For override-aware lookups, run
/// against a full Resolver pipeline instead.
pub fn run(game_dir: &Path, table_name: &str) {
    let game = open_game(game_dir);
    let table = load_2da(&game, table_name);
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
