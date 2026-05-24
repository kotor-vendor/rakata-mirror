//! `utc special-ability-stats`: corpus survey of
//! `UtcSpecialAbility.spell_id` frequencies.
//!
//! Walks every `.utc` resource in a vanilla install, decodes the
//! `SpecialAbilityList`, and tallies per `spell_id`:
//!
//! - `items`: distinct UTC resources that carry an entry with this
//!   spell id.
//! - `occurrences`: total `UtcSpecialAbility` entries with this id
//!   (a UTC may carry the same spell more than once with different
//!   flags or caster levels).
//!
//! Output cross-references `spells.2da` so each row is labelled and
//! sorts by item-count descending so the most load-bearing spells
//! surface first. Used to prioritize which spell ids need typed
//! `DecodedSpecialAbility` variants in the UTC decoded view.

use std::collections::BTreeMap;
use std::path::Path;

use rakata_core::{ResRef, ResourceType, ResourceTypeCode};
use rakata_extract::GameVfs;
use rakata_formats::read_gff_from_bytes;
use rakata_formats::twoda::{read_twoda_from_bytes, TwoDa};
use rakata_generics::Utc;

use crate::common::{make_corpus, open_game};

/// Walk every UTC resource in the install and write a frequency table
/// of which `spells.2da` rows the corpus's special-ability lists consume.
pub fn run(game_dir: &Path, threads: Option<usize>) {
    let game = open_game(game_dir);
    let spells_table = load_spells(&game);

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

    print_table(&survey.stats, spells_table.as_ref());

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
    stats: BTreeMap<u16, SpellStats>,
}

#[derive(Default)]
struct SpellStats {
    items: u32,
    occurrences: u32,
}

enum SurveyOutcome {
    DecodeFailed {
        id: String,
        error: String,
    },
    Decoded {
        /// One entry per distinct spell_id seen in this UTC, with
        /// its occurrence count in that UTC.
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
    let utc = match Utc::from_gff(&gff) {
        Ok(utc) => utc,
        Err(e) => {
            return SurveyOutcome::DecodeFailed {
                id,
                error: format!("utc decode: {e}"),
            };
        }
    };

    let mut per_spell: BTreeMap<u16, u32> = BTreeMap::new();
    for ability in &utc.special_abilities {
        *per_spell.entry(ability.spell_id).or_insert(0) += 1;
    }
    SurveyOutcome::Decoded {
        contributions: per_spell.into_iter().collect(),
    }
}

fn combine(mut s: SurveyStats, outcome: SurveyOutcome) -> SurveyStats {
    s.total_items += 1;
    match outcome {
        SurveyOutcome::DecodeFailed { id, error } => s.decode_failures.push((id, error)),
        SurveyOutcome::Decoded { contributions } => {
            s.decoded_items += 1;
            for (spell_id, occurrences) in contributions {
                let entry = s.stats.entry(spell_id).or_default();
                entry.items += 1;
                entry.occurrences += occurrences;
            }
        }
    }
    s
}

fn load_spells(game: &GameVfs) -> Option<TwoDa> {
    let resref = ResRef::new("spells").expect("spells is a valid resref");
    let bytes = match game.resolve(&resref, ResourceTypeCode::from(ResourceType::TwoDa)) {
        Some(result) => {
            eprintln!(
                "Loaded spells.2da from via {:?} ({} bytes)",
                result.provenance,
                result.data.len()
            );
            result.data
        }
        None => {
            eprintln!("spells.2da unavailable; rows will print without labels");
            return None;
        }
    };
    match read_twoda_from_bytes(&bytes) {
        Ok(table) => Some(table),
        Err(e) => {
            eprintln!("spells.2da parse failed ({e}); rows will print without labels");
            None
        }
    }
}

fn print_table(stats: &BTreeMap<u16, SpellStats>, spells_table: Option<&TwoDa>) {
    // Sort by item-count descending so high-impact rows surface first.
    // Ties broken by occurrences, then row index.
    let mut rows: Vec<(&u16, &SpellStats)> = stats.iter().collect();
    rows.sort_by(|a, b| {
        b.1.items
            .cmp(&a.1.items)
            .then_with(|| b.1.occurrences.cmp(&a.1.occurrences))
            .then_with(|| a.0.cmp(b.0))
    });

    let formatted: Vec<[String; 4]> = rows
        .iter()
        .map(|(spell_id, s)| {
            let label = label_for(spells_table, **spell_id);
            [
                spell_id.to_string(),
                label,
                s.items.to_string(),
                s.occurrences.to_string(),
            ]
        })
        .collect();

    let header = [
        "spell_id".to_string(),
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

fn label_for(spells_table: Option<&TwoDa>, spell_id: u16) -> String {
    spells_table
        .and_then(|table| table.cell(usize::from(spell_id), "label"))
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
