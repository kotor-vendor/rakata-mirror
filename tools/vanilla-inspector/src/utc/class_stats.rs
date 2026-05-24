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

use std::collections::BTreeMap;
use std::path::Path;

use rakata_core::{ResRef, ResourceType, ResourceTypeCode};
use rakata_extract::GameVfs;
use rakata_formats::read_gff_from_bytes;
use rakata_formats::twoda::{read_twoda_from_bytes, TwoDa};
use rakata_generics::Utc;

use crate::common::{make_corpus, open_game};

/// Walk every UTC resource in the install and write a frequency table
/// of which `classes.2da` rows the corpus consumes.
pub fn run(game_dir: &Path, threads: Option<usize>) {
    let game = open_game(game_dir);
    let classes_table = load_classes(&game);

    let survey = make_corpus(&game, threads)
        .for_each(
            ResourceType::Utc,
            SurveyStats::default,
            |resref, data| process_one(resref.to_string(), data),
            combine,
        )
        .expect("failed to iterate UTC resources");

    eprintln!(
        "Scanned {} UTC resources ({} decoded, {} failed)",
        survey.total_items,
        survey.decoded_items,
        survey.decode_failures.len()
    );

    print_table(&survey.stats, classes_table.as_ref());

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
    stats: BTreeMap<i32, ClassStats>,
}

#[derive(Default)]
struct ClassStats {
    items: u32,
    occurrences: u32,
    total_levels: i64,
}

/// Per-resource outcome the worker produces. Folded into
/// `SurveyStats` by `combine`.
enum SurveyOutcome {
    DecodeFailed {
        id: String,
        error: String,
    },
    Decoded {
        /// One entry per class_id seen in this UTC, pre-aggregated
        /// from that UTC's class list.
        contributions: Vec<(i32, ClassContribution)>,
    },
}

struct ClassContribution {
    occurrences: u32,
    total_levels: i64,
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
    let utc = match Utc::from_gff(&gff) {
        Ok(utc) => utc,
        Err(e) => {
            return SurveyOutcome::DecodeFailed {
                id,
                error: format!("utc decode: {e}"),
            };
        }
    };

    let mut per_class: BTreeMap<i32, ClassContribution> = BTreeMap::new();
    for class in &utc.classes {
        let entry = per_class
            .entry(class.class_id)
            .or_insert(ClassContribution {
                occurrences: 0,
                total_levels: 0,
            });
        entry.occurrences += 1;
        entry.total_levels = entry
            .total_levels
            .saturating_add(i64::from(class.class_level));
    }
    SurveyOutcome::Decoded {
        contributions: per_class.into_iter().collect(),
    }
}

fn combine(mut s: SurveyStats, outcome: SurveyOutcome) -> SurveyStats {
    s.total_items += 1;
    match outcome {
        SurveyOutcome::DecodeFailed { id, error } => s.decode_failures.push((id, error)),
        SurveyOutcome::Decoded { contributions } => {
            s.decoded_items += 1;
            for (class_id, contrib) in contributions {
                let entry = s.stats.entry(class_id).or_default();
                entry.items += 1;
                entry.occurrences += contrib.occurrences;
                entry.total_levels = entry.total_levels.saturating_add(contrib.total_levels);
            }
        }
    }
    s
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
