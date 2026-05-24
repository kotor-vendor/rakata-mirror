//! `utc feat-stats`: corpus survey of `Utc.feats` frequencies.
//!
//! Walks every `.utc` resource in a vanilla install, decodes the
//! `FeatList`, and tallies per feat id:
//!
//! - `items`: distinct UTC resources that carry this feat id.
//! - `occurrences`: total feat-list entries with this id (a UTC may
//!   list the same feat more than once, though vanilla almost never
//!   does).
//!
//! Output cross-references `feat.2da` so each row is labelled and
//! sorts by item-count descending so the most load-bearing feats
//! surface first. Used to prioritize which feat ids need typed
//! `DecodedFeat` variants in the UTC decoded view.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rakata_core::{ResRef, ResourceType, ResourceTypeCode};
use rakata_extract::GameVfs;
use rakata_formats::read_gff_from_bytes;
use rakata_formats::twoda::{read_twoda_from_bytes, TwoDa};
use rakata_generics::Utc;

use crate::common::open_game;

/// Walk every UTC resource in the install and write a frequency table
/// of which `feat.2da` rows the corpus consumes.
pub fn run(game_dir: &Path) {
    let game = open_game(game_dir);
    let feat_table = load_feat(&game);

    let mut stats: BTreeMap<u16, FeatStats> = BTreeMap::new();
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

        let mut seen_in_this_item: BTreeSet<u16> = BTreeSet::new();
        for feat_id in &utc.feats {
            let entry = stats.entry(*feat_id).or_default();
            entry.occurrences += 1;
            if seen_in_this_item.insert(*feat_id) {
                entry.items += 1;
            }
        }
    })
    .expect("failed to iterate UTC resources");

    eprintln!(
        "Scanned {total_items} UTC resources ({decoded_items} decoded, {} failed)",
        decode_failures.len()
    );

    print_table(&stats, feat_table.as_ref());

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
struct FeatStats {
    items: u32,
    occurrences: u32,
}

fn load_feat(game: &GameVfs) -> Option<TwoDa> {
    let resref = ResRef::new("feat").expect("feat is a valid resref");
    let bytes = match game.resolve(&resref, ResourceTypeCode::from(ResourceType::TwoDa)) {
        Some(result) => {
            eprintln!(
                "Loaded feat.2da via {:?} ({} bytes)",
                result.provenance,
                result.data.len()
            );
            result.data
        }
        None => {
            eprintln!("feat.2da unavailable; rows will print without labels");
            return None;
        }
    };
    match read_twoda_from_bytes(&bytes) {
        Ok(table) => Some(table),
        Err(e) => {
            eprintln!("feat.2da parse failed ({e}); rows will print without labels");
            None
        }
    }
}

fn print_table(stats: &BTreeMap<u16, FeatStats>, feat_table: Option<&TwoDa>) {
    // Sort by item-count descending so high-impact rows surface first.
    // Ties broken by occurrences, then row index.
    let mut rows: Vec<(&u16, &FeatStats)> = stats.iter().collect();
    rows.sort_by(|a, b| {
        b.1.items
            .cmp(&a.1.items)
            .then_with(|| b.1.occurrences.cmp(&a.1.occurrences))
            .then_with(|| a.0.cmp(b.0))
    });

    let formatted: Vec<[String; 4]> = rows
        .iter()
        .map(|(feat_id, s)| {
            let label = label_for(feat_table, **feat_id);
            [
                feat_id.to_string(),
                label,
                s.items.to_string(),
                s.occurrences.to_string(),
            ]
        })
        .collect();

    let header = [
        "feat_id".to_string(),
        "label".to_string(),
        "items".to_string(),
        "occurrences".to_string(),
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

fn label_for(feat_table: Option<&TwoDa>, feat_id: u16) -> String {
    feat_table
        .and_then(|table| table.cell(usize::from(feat_id), "label"))
        .map(str::to_string)
        .unwrap_or_else(|| "<unmapped>".to_string())
}

fn print_row(cells: &[String; 4], widths: &[usize]) {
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
