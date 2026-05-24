//! `utc detail <list>`: per-resource breakdown of a UTC list field.
//!
//! Inverse of the `*-stats` aggregate surveys. Walks every `.utc`
//! resource and prints one line per UTC that carries any entries in
//! the chosen list, with a per-id breakdown. Used to chase data
//! anomalies the aggregate surveys surface (e.g. one item with an
//! outsized occurrence count, or a stray id that does not resolve).
//!
//! Output shape per line:
//!
//! ```text
//! <resref>  total=<sum>  detail=[<id>:<value>, ...]
//! ```
//!
//! - For `classes`, `value` is the cumulative `class_level` for that
//!   id, and `total` is the sum (i.e. the character's effective
//!   level).
//! - For `feats` and `special-abilities`, `value` is the entry count
//!   for that id, and `total` is the list length.
//!
//! Rows are sorted by `total` descending, ties broken by resref.

use std::collections::BTreeMap;
use std::path::Path;

use clap::ValueEnum;
use rakata_core::ResourceType;
use rakata_formats::read_gff_from_bytes;
use rakata_generics::Utc;

use crate::common::{make_corpus, open_game};

/// Which UTC list field to detail.
#[derive(Copy, Clone, Debug, ValueEnum)]
pub enum ListKind {
    /// `ClassList` entries; per-row value is the cumulative `class_level`.
    Classes,
    /// `FeatList` entries; per-row value is the occurrence count.
    Feats,
    /// `SpecialAbilityList` entries; per-row value is the occurrence count.
    SpecialAbilities,
}

impl ListKind {
    fn label(self) -> &'static str {
        match self {
            Self::Classes => "classes",
            Self::Feats => "feats",
            Self::SpecialAbilities => "special_abilities",
        }
    }
}

pub fn run(game_dir: &Path, list: ListKind, threads: Option<usize>) {
    let game = open_game(game_dir);

    let survey = make_corpus(&game, threads)
        .for_each(
            ResourceType::Utc,
            DetailSurvey::default,
            |resref, data| process_one(resref.to_string(), data, list),
            combine,
        )
        .expect("failed to iterate UTC resources");

    eprintln!(
        "Listing UTCs with non-empty {} ({} entries, {} decode failures)",
        list.label(),
        survey.rows.len(),
        survey.decode_failures,
    );

    let mut rows = survey.rows;
    rows.sort_by(|a, b| b.total.cmp(&a.total).then_with(|| a.resref.cmp(&b.resref)));

    for row in &rows {
        let detail: Vec<String> = row
            .per_id
            .iter()
            .map(|(id, value)| format!("{id}:{value}"))
            .collect();
        println!(
            "{}  total={}  detail=[{}]",
            row.resref,
            row.total,
            detail.join(", ")
        );
    }
}

#[derive(Default)]
struct DetailSurvey {
    rows: Vec<DetailRow>,
    decode_failures: u32,
}

/// Per-resource outcome the worker produces.
enum DetailOutcome {
    DecodeFailed,
    Decoded(Option<DetailRow>),
}

struct DetailRow {
    resref: String,
    total: i64,
    per_id: Vec<(i64, i64)>,
}

fn process_one(id: String, data: &[u8], list: ListKind) -> DetailOutcome {
    let gff = match read_gff_from_bytes(data) {
        Ok(gff) => gff,
        Err(_) => return DetailOutcome::DecodeFailed,
    };
    let utc = match Utc::from_gff(&gff) {
        Ok(utc) => utc,
        Err(_) => return DetailOutcome::DecodeFailed,
    };
    DetailOutcome::Decoded(extract(&utc, list, id))
}

fn combine(mut s: DetailSurvey, outcome: DetailOutcome) -> DetailSurvey {
    match outcome {
        DetailOutcome::DecodeFailed => s.decode_failures += 1,
        DetailOutcome::Decoded(Some(row)) => s.rows.push(row),
        DetailOutcome::Decoded(None) => {}
    }
    s
}

fn extract(utc: &Utc, list: ListKind, resref: String) -> Option<DetailRow> {
    let per_id_map: BTreeMap<i64, i64> = match list {
        ListKind::Classes => {
            if utc.classes.is_empty() {
                return None;
            }
            let mut map: BTreeMap<i64, i64> = BTreeMap::new();
            for class in &utc.classes {
                *map.entry(i64::from(class.class_id)).or_insert(0) = map
                    .get(&i64::from(class.class_id))
                    .copied()
                    .unwrap_or(0)
                    .saturating_add(i64::from(class.class_level));
            }
            map
        }
        ListKind::Feats => {
            if utc.feats.is_empty() {
                return None;
            }
            let mut map: BTreeMap<i64, i64> = BTreeMap::new();
            for feat_id in &utc.feats {
                *map.entry(i64::from(*feat_id)).or_insert(0) += 1;
            }
            map
        }
        ListKind::SpecialAbilities => {
            if utc.special_abilities.is_empty() {
                return None;
            }
            let mut map: BTreeMap<i64, i64> = BTreeMap::new();
            for ability in &utc.special_abilities {
                *map.entry(i64::from(ability.spell_id)).or_insert(0) += 1;
            }
            map
        }
    };

    let total: i64 = per_id_map.values().copied().sum();
    Some(DetailRow {
        resref,
        total,
        per_id: per_id_map.into_iter().collect(),
    })
}
