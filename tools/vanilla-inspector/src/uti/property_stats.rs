//! `uti property-stats`: corpus survey of `UtiProperty.property_name`
//! frequencies.
//!
//! Walks every `.uti` resource in a vanilla install, decodes the
//! `PropertiesList`, and tallies how many distinct items reference
//! each `PropertyName` row index plus the total property occurrences.
//! The output cross-references `itempropdef.2da` so each row is
//! labelled, and sorts by item-count descending so the most
//! load-bearing property kinds surface at the top.

use std::collections::BTreeMap;
use std::path::Path;

use rakata_core::{ResRef, ResourceType, ResourceTypeCode};
use rakata_extract::GameVfs;
use rakata_formats::read_gff_from_bytes;
use rakata_formats::twoda::{read_twoda_from_bytes, TwoDa};
use rakata_generics::Uti;

use crate::common::open_game;

/// Walk every UTI resource in the install and write a frequency
/// table of which `PropertyName` rows the corpus consumes.
///
/// Output columns:
/// - `row` -- `PropertyName` row index (the integer the engine
///   indexes into `itempropdef.2da` with).
/// - `label` -- the `label` cell from `itempropdef.2da` for that
///   row, or `<unmapped>` when the row index does not resolve.
/// - `items` -- distinct UTI resources referencing this property.
/// - `occurrences` -- total `UtiProperty` entries (an item may
///   carry the same property multiple times).
pub fn run(game_dir: &Path) {
    let game = open_game(game_dir);
    let propdef = load_itempropdef(&game);

    let mut stats: BTreeMap<u16, RowStats> = BTreeMap::new();
    let mut total_items: u32 = 0;
    let mut decoded_items: u32 = 0;
    let mut decode_failures: Vec<(String, String)> = Vec::new();

    game.for_each_resource(ResourceType::Uti, |resref, data, _origin| {
        total_items += 1;
        let gff = match read_gff_from_bytes(data) {
            Ok(gff) => gff,
            Err(e) => {
                decode_failures.push((resref.to_string(), format!("gff parse: {e}")));
                return;
            }
        };
        let uti = match Uti::from_gff(&gff) {
            Ok(uti) => uti,
            Err(e) => {
                decode_failures.push((resref.to_string(), format!("uti decode: {e}")));
                return;
            }
        };
        decoded_items += 1;

        let mut seen_in_this_item: std::collections::BTreeSet<u16> =
            std::collections::BTreeSet::new();
        for property in &uti.properties {
            let entry = stats.entry(property.property_name).or_default();
            entry.occurrences += 1;
            if seen_in_this_item.insert(property.property_name) {
                entry.items += 1;
            }
        }
    })
    .expect("failed to iterate UTI resources");

    eprintln!(
        "Scanned {total_items} UTI resources ({decoded_items} decoded, {} failed)",
        decode_failures.len()
    );

    print_table(&stats, propdef.as_ref());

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
struct RowStats {
    items: u32,
    occurrences: u32,
}

fn load_itempropdef(game: &GameVfs) -> Option<TwoDa> {
    let resref = ResRef::new("itempropdef").expect("itempropdef is a valid resref");
    let bytes = match game.resolve(&resref, ResourceTypeCode::from(ResourceType::TwoDa)) {
        Some(result) => {
            eprintln!(
                "Loaded itempropdef.2da via {:?} ({} bytes)",
                result.provenance,
                result.data.len()
            );
            result.data
        }
        None => {
            eprintln!("itempropdef.2da unavailable; rows will print without labels");
            return None;
        }
    };
    match read_twoda_from_bytes(&bytes) {
        Ok(table) => Some(table),
        Err(e) => {
            eprintln!("itempropdef.2da parse failed ({e}); rows will print without labels");
            None
        }
    }
}

fn print_table(stats: &BTreeMap<u16, RowStats>, propdef: Option<&TwoDa>) {
    // Sort by item-count descending so high-impact rows surface
    // first. Ties broken by row index ascending for stable output.
    let mut rows: Vec<(&u16, &RowStats)> = stats.iter().collect();
    rows.sort_by(|a, b| {
        b.1.items
            .cmp(&a.1.items)
            .then_with(|| b.1.occurrences.cmp(&a.1.occurrences))
            .then_with(|| a.0.cmp(b.0))
    });

    let formatted: Vec<[String; 4]> = rows
        .iter()
        .map(|(row, s)| {
            let label = label_for(propdef, **row);
            [
                row.to_string(),
                label,
                s.items.to_string(),
                s.occurrences.to_string(),
            ]
        })
        .collect();

    let header = [
        "row".to_string(),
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

fn label_for(propdef: Option<&TwoDa>, row: u16) -> String {
    propdef
        .and_then(|table| table.cell(usize::from(row), "label"))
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
