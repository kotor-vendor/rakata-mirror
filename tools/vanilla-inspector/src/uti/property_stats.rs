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

use crate::common::{make_corpus, open_game};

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
pub fn run(game_dir: &Path, threads: Option<usize>) {
    let game = open_game(game_dir);
    let propdef = load_itempropdef(&game);

    let survey = make_corpus(&game, threads)
        .for_each(
            ResourceType::Uti,
            SurveyStats::default,
            |resref, data| process_one(resref.to_string(), data),
            combine,
        )
        .expect("failed to iterate UTI resources");

    eprintln!(
        "Scanned {} UTI resources ({} decoded, {} failed)",
        survey.total_items,
        survey.decoded_items,
        survey.decode_failures.len()
    );

    print_table(&survey.stats, propdef.as_ref());

    if !survey.decode_failures.is_empty() {
        eprintln!("\nDecode failures:");
        for (resref, err) in survey.decode_failures.iter().take(20) {
            eprintln!("  {resref}: {err}");
        }
        if survey.decode_failures.len() > 20 {
            eprintln!(
                "  ... and {} more (showing first 20)",
                survey.decode_failures.len() - 20
            );
        }
    }
}

#[derive(Default)]
struct SurveyStats {
    total_items: u32,
    decoded_items: u32,
    decode_failures: Vec<(String, String)>,
    stats: BTreeMap<u16, RowStats>,
}

#[derive(Default)]
struct RowStats {
    items: u32,
    occurrences: u32,
}

enum SurveyOutcome {
    DecodeFailed {
        id: String,
        error: String,
    },
    Decoded {
        /// One entry per distinct property_name seen in this UTI,
        /// with its occurrence count in that UTI.
        contributions: Vec<(u16, u32)>,
    },
}

fn process_one(id: String, data: &[u8]) -> SurveyOutcome {
    let gff = match read_gff_from_bytes(data) {
        Ok(gff) => gff,
        Err(e) => {
            return SurveyOutcome::DecodeFailed {
                id,
                error: format!("gff parse: {e}"),
            };
        }
    };
    let uti = match Uti::from_gff(&gff) {
        Ok(uti) => uti,
        Err(e) => {
            return SurveyOutcome::DecodeFailed {
                id,
                error: format!("uti decode: {e}"),
            };
        }
    };

    let mut per_prop: BTreeMap<u16, u32> = BTreeMap::new();
    for property in &uti.properties {
        *per_prop.entry(property.property_name).or_insert(0) += 1;
    }
    SurveyOutcome::Decoded {
        contributions: per_prop.into_iter().collect(),
    }
}

fn combine(mut s: SurveyStats, outcome: SurveyOutcome) -> SurveyStats {
    s.total_items += 1;
    match outcome {
        SurveyOutcome::DecodeFailed { id, error } => s.decode_failures.push((id, error)),
        SurveyOutcome::Decoded { contributions } => {
            s.decoded_items += 1;
            for (property_name, occurrences) in contributions {
                let entry = s.stats.entry(property_name).or_default();
                entry.items += 1;
                entry.occurrences += occurrences;
            }
        }
    }
    s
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
