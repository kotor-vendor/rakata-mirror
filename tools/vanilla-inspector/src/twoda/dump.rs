//! `twoda dump`: print a vanilla 2DA table to stdout as a
//! column-aligned table.

use std::path::Path;

use rakata_formats::twoda::TwoDa;

use crate::common::open_game;
use crate::twoda::load_2da;

/// Read the named 2DA from the game install and write every row to
/// stdout, aligned into columns with a dashed divider under the
/// header row.
///
/// Reads through [`rakata_extract::GameResources::find`], so the
/// search order is RIM files then KEY/BIF. Override directory
/// precedence is not applied here. For override-aware lookups, run
/// against a full Resolver pipeline instead.
pub fn run(game_dir: &Path, table_name: &str) {
    let game = open_game(game_dir);
    let table = load_2da(&game, table_name);
    print_aligned(&table);
}

fn print_aligned(table: &TwoDa) {
    let mut header = Vec::with_capacity(table.headers.len() + 1);
    header.push("row_index".to_string());
    header.extend(table.headers.iter().cloned());

    let body: Vec<Vec<String>> = table
        .rows
        .iter()
        .enumerate()
        .map(|(idx, row)| {
            let mut cells = Vec::with_capacity(row.cells.len() + 1);
            cells.push(idx.to_string());
            cells.extend(row.cells.iter().cloned());
            cells
        })
        .collect();

    // Width per column = max char count across header + every body row.
    // Char count is correct for the ASCII content vanilla 2DAs carry;
    // a CJK cell would misalign (one char, two display columns) but
    // that case does not arise in practice.
    let mut widths: Vec<usize> = header.iter().map(|s| s.chars().count()).collect();
    for row in &body {
        for (i, cell) in row.iter().enumerate() {
            if let Some(width) = widths.get_mut(i) {
                *width = (*width).max(cell.chars().count());
            }
        }
    }

    print_row(&header, &widths);
    let divider: Vec<String> = widths.iter().map(|w| "-".repeat(*w)).collect();
    print_row(&divider, &widths);
    for row in &body {
        print_row(row, &widths);
    }
}

fn print_row(cells: &[String], widths: &[usize]) {
    let mut first = true;
    for (i, cell) in cells.iter().enumerate() {
        if !first {
            print!("  ");
        }
        first = false;
        let width = widths.get(i).copied().unwrap_or(0);
        let pad = width.saturating_sub(cell.chars().count());
        print!("{cell}{}", " ".repeat(pad));
    }
    println!();
}
