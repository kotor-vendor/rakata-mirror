//! `utc class-stats`: corpus survey of `UtcClass.class_id` frequencies
//! and accumulated class levels.
//!
//! Walks every `.utc` resource in a vanilla install, decodes the
//! `ClassList`, and tallies per `class_id`:
//!
//! - `items`: distinct UTC resources that carry at least one entry
//!   with this class id.
//! - `occurrences`: total `UtcClass` entries with this class id
//!   (a multi-classed character can carry the same id more than once,
//!   though vanilla almost never does).
//! - `total_levels`: sum of `class_level` across all matching entries
//!   (the corpus-wide investment in this class).
//!
//! Output cross-references `classes.2da` so each row is labelled and
//! sorts by item-count descending so the most load-bearing classes
//! surface first.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rakata_core::{ResRef, ResourceType, ResourceTypeCode};
use rakata_extract::GameVfs;
use rakata_formats::read_gff_from_bytes;
use rakata_formats::twoda::{read_twoda_from_bytes, TwoDa};
use rakata_generics::Utc;

use crate::common::open_game;

/// Walk every UTC resource in the install and write a frequency table
/// of which `classes.2da` rows the corpus consumes.
pub fn run(game_dir: &Path) {
    let game = open_game(game_dir);
    let classes_table = load_classes(&game);

    let mut stats: BTreeMap<i32, ClassStats> = BTreeMap::new();
    let mut total_items: u32 = 0;
    let mut decoded_items: u32 = 0;
    let mut decode_failures: Vec<(String, String)> = Vec::new();

    game.for_each_resource(ResourceType::Utc, |resref, data, _origin| {
        total_items += 1;
        let gff = match read_gff_from_bytes(data) {
            Ok(gff) => gff,
            Err(e) => {
                decode_failures.push((resref.to_string(), format!("gff parse: {e}")));
                return;
            }
        };
        let utc = match Utc::from_gff(&gff) {
            Ok(utc) => utc,
            Err(e) => {
                decode_failures.push((resref.to_string(), format!("utc decode: {e}")));
                return;
            }
        };
        decoded_items += 1;

        let mut seen_in_this_item: BTreeSet<i32> = BTreeSet::new();
        for class in &utc.classes {
            let entry = stats.entry(class.class_id).or_default();
            entry.occurrences += 1;
            entry.total_levels = entry
                .total_levels
                .saturating_add(i64::from(class.class_level));
            if seen_in_this_item.insert(class.class_id) {
                entry.items += 1;
            }
        }
    })
    .expect("failed to iterate UTC resources");

    eprintln!(
        "Scanned {total_items} UTC resources ({decoded_items} decoded, {} failed)",
        decode_failures.len()
    );

    print_table(&stats, classes_table.as_ref());

    if !decode_failures.is_empty() {
        eprintln!("\nDecode failures:");
        for (resref, err) in decode_failures.iter().take(20) {
            eprintln!("  {resref}: {err}");
        }
        if decode_failures.len() > 20 {
            eprintln!(
                "  ... and {} more (showing first 20)",
                decode_failures.len() - 20
            );
        }
    }
}

#[derive(Default)]
struct ClassStats {
    items: u32,
    occurrences: u32,
    total_levels: i64,
}

fn load_classes(game: &GameVfs) -> Option<TwoDa> {
    let resref = ResRef::new("classes").expect("classes is a valid resref");
    let bytes = match game.resolve(&resref, ResourceTypeCode::from(ResourceType::TwoDa)) {
        Some(result) => {
            eprintln!(
                "Loaded classes.2da from via {:?} ({} bytes)",
                result.provenance,
                result.data.len()
            );
            result.data
        }
        None => {
            eprintln!("classes.2da unavailable; rows will print without labels");
            return None;
        }
    };
    match read_twoda_from_bytes(&bytes) {
        Ok(table) => Some(table),
        Err(e) => {
            eprintln!("classes.2da parse failed ({e}); rows will print without labels");
            None
        }
    }
}

fn print_table(stats: &BTreeMap<i32, ClassStats>, classes_table: Option<&TwoDa>) {
    // Sort by item-count descending so high-impact rows surface first.
    // Ties broken by occurrences, then total levels, then row index.
    let mut rows: Vec<(&i32, &ClassStats)> = stats.iter().collect();
    rows.sort_by(|a, b| {
        b.1.items
            .cmp(&a.1.items)
            .then_with(|| b.1.occurrences.cmp(&a.1.occurrences))
            .then_with(|| b.1.total_levels.cmp(&a.1.total_levels))
            .then_with(|| a.0.cmp(b.0))
    });

    let formatted: Vec<[String; 5]> = rows
        .iter()
        .map(|(class_id, s)| {
            let label = label_for(classes_table, **class_id);
            [
                class_id.to_string(),
                label,
                s.items.to_string(),
                s.occurrences.to_string(),
                s.total_levels.to_string(),
            ]
        })
        .collect();

    let header = [
        "class_id".to_string(),
        "label".to_string(),
        "items".to_string(),
        "occurrences".to_string(),
        "total_levels".to_string(),
    ];

    let mut widths = header.iter().map(|h| h.chars().count()).collect::<Vec<_>>();
    for row in &formatted {
        for (i, cell) in row.iter().enumerate() {
            widths[i] = widths[i].max(cell.chars().count());
        }
    }

    print_row(&header, &widths);
    let divider: Vec<String> = widths.iter().map(|w| "-".repeat(*w)).collect();
    print_row_strs(&divider, &widths);
    for row in &formatted {
        print_row(row, &widths);
    }
}

fn label_for(classes_table: Option<&TwoDa>, class_id: i32) -> String {
    let row = match usize::try_from(class_id) {
        Ok(r) => r,
        Err(_) => return "<negative>".to_string(),
    };
    classes_table
        .and_then(|table| table.cell(row, "label"))
        .map(str::to_string)
        .unwrap_or_else(|| "<unmapped>".to_string())
}

fn print_row(cells: &[String; 5], widths: &[usize]) {
    print_row_strs(cells.as_slice(), widths);
}

fn print_row_strs(cells: &[String], widths: &[usize]) {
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
