//! `validate gff`: check every typed view against a real install.
//!
//! The committed fixtures can only take this so far. They hold `UTC`, `FAC`,
//! `ARE`, `IFO` and `GIT` and nothing else, all savegame-sourced, so nine
//! views have no engine bytes to check against and the five that do are
//! checked against the wrong form. A real install closes both gaps, and
//! finding a defect the fixtures could not see is what put this command on
//! the roadmap: `Ifo::module_id` required 32 bytes, vanilla writes 16, and
//! every vanilla module round-tripped to zeros.
//!
//! ## What it reports, and what it does not decide
//!
//! Three things per view, all observations rather than verdicts:
//!
//! - **Changed values.** A field rewritten with a different value than the
//!   engine wrote under that label. This one is a defect essentially always.
//! - **Invented labels.** Written by the view, present in no file. Sometimes
//!   a wrong label, sometimes a field the engine omits when it holds its
//!   default. Telling those apart needs the audited defaults, which is why
//!   this reports rather than rules.
//! - **Unmodelled labels.** Present in files, never written. Dropping fields
//!   is what a projection does, so this is a modelling agenda rather than a
//!   defect list. Each comes with the GFF types it was seen carrying.
//!
//! ## Known false positives, by construction
//!
//! Two of the three classes above have expected members that are not bugs.
//! Anyone reading the output should know them before triaging:
//!
//! - A view that reads tolerantly and writes canonically shows up in both
//!   directions at once. `Utp` and `Utm` accept `Repos_Posy` and write
//!   `Repos_PosY`, per the ratified rule, so the old spelling looks
//!   unmodelled and the new one looks invented. That is policy working.
//! - A view that writes a field unconditionally shows up as inventing it
//!   whenever vanilla omits the field at its default.

use std::collections::BTreeSet;
use std::path::Path;

use rakata_core::{ResRef, ResourceType};
use rakata_formats::gff_compare::{
    value_differences, InventedLabels, LabelCensus, LabelObservation,
};
use rakata_formats::{read_gff_from_bytes, Gff, GffStruct};
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

use crate::common::{make_corpus, open_game};

/// What one view's pass over the corpus found.
struct ViewReport {
    view: &'static str,
    files: usize,
    unparsed: usize,
    changed: BTreeSet<String>,
    invented: InventedLabels,
    unmodelled: Vec<(String, LabelObservation)>,
}

/// Walks every resource of one type, round-trips it through the view, and
/// gathers what differed.
///
/// Uses the shared [`Corpus`](crate::common::Corpus) walker rather than a
/// direct enumeration, so `--threads` applies here as it does to every other
/// corpus command. The per-file results are independent, so the merge is a
/// fold.
fn check<T, R, W>(
    corpus: &crate::common::Corpus<'_>,
    view: &'static str,
    kind: ResourceType,
    read: R,
    write: W,
) -> ViewReport
where
    R: Fn(&Gff) -> Option<T> + Send + Sync,
    W: Fn(&T) -> Gff + Send + Sync,
    T: Send,
{
    /// One file's contribution, kept small so it can cross a thread boundary.
    struct FileOutcome {
        parsed: Option<(GffStruct, GffStruct)>,
        changed: BTreeSet<String>,
    }

    let folded = corpus.for_each(
        kind,
        || (LabelCensus::new(), BTreeSet::new(), 0_usize, 0_usize),
        |_resref: &ResRef, data: &[u8]| {
            let Ok(original) = read_gff_from_bytes(data) else {
                return FileOutcome {
                    parsed: None,
                    changed: BTreeSet::new(),
                };
            };
            let Some(parsed) = read(&original) else {
                return FileOutcome {
                    parsed: None,
                    changed: BTreeSet::new(),
                };
            };
            let rewritten = write(&parsed);
            let changed = value_differences(&original.root, &rewritten.root)
                .into_iter()
                .map(|difference| difference.label)
                .collect();
            FileOutcome {
                parsed: Some((original.root, rewritten.root)),
                changed,
            }
        },
        |(mut census, mut changed, mut files, mut unparsed), outcome: FileOutcome| {
            match outcome.parsed {
                Some((original, rewritten)) => {
                    census.observe(&original, &rewritten);
                    changed.extend(outcome.changed);
                    files += 1;
                }
                None => unparsed += 1,
            }
            (census, changed, files, unparsed)
        },
    );

    let (census, changed, files, unparsed) = match folded {
        Ok(result) => result,
        Err(error) => {
            eprintln!("{view}: enumeration failed ({error}), reporting nothing for it");
            (LabelCensus::new(), BTreeSet::new(), 0, 0)
        }
    };

    ViewReport {
        view,
        files,
        unparsed,
        changed,
        invented: census.invented(),
        unmodelled: census
            .unmodelled()
            .into_iter()
            .map(|(label, observation)| (label.to_string(), observation.clone()))
            .collect(),
    }
}

fn type_names(observation: &LabelObservation) -> String {
    observation
        .types
        .iter()
        .map(|t| t.name())
        .collect::<Vec<_>>()
        .join("|")
}

fn report(reports: &[ViewReport]) {
    for report in reports {
        println!("\n=== {} ===", report.view);
        if report.files == 0 {
            println!("  no files of this type in the install");
            continue;
        }
        print!("  files={}", report.files);
        if report.unparsed > 0 {
            print!("  unparsed={}", report.unparsed);
        }
        println!();

        if report.changed.is_empty() {
            println!("  changed values: none");
        } else {
            println!("  changed values ({}):", report.changed.len());
            for label in &report.changed {
                println!("    {label}");
            }
        }

        match &report.invented {
            InventedLabels::Undecidable => {
                println!("  invented labels: undecidable, no files to compare against");
            }
            InventedLabels::Labels(labels) if labels.is_empty() => {
                println!("  invented labels: none");
            }
            InventedLabels::Labels(labels) => {
                println!("  written but in no file ({}):", labels.len());
                for label in labels {
                    println!("    {label}");
                }
            }
        }

        if report.unmodelled.is_empty() {
            println!("  unmodelled labels: none");
        } else {
            println!(
                "  in files but never written ({}):",
                report.unmodelled.len()
            );
            // Sorted by how many files carry the label, because that is
            // the difference between a field worth modelling and a stray.
            let mut by_prevalence: Vec<_> = report.unmodelled.iter().collect();
            by_prevalence.sort_by_key(|(label, o)| (std::cmp::Reverse(o.files), label.clone()));
            for (label, observation) in by_prevalence {
                println!(
                    "    {:<24} {:>6}/{:<6} {}",
                    label,
                    observation.files,
                    report.files,
                    type_names(observation)
                );
            }
        }
    }
}

/// Runs every view against the install.
pub fn run(game_dir: &Path, threads: Option<usize>) {
    let game = open_game(game_dir);
    let corpus = make_corpus(&game, threads);

    // Each view is named rather than derived, because the mapping from a
    // resource type to the view that reads it is knowledge this tool has and
    // the type system does not.
    macro_rules! view {
        ($name:literal, $kind:expr, $t:ty) => {
            check(
                &corpus,
                $name,
                $kind,
                |gff| <$t>::from_gff(gff).ok(),
                <$t>::to_gff,
            )
        };
    }

    let reports = vec![
        view!("Are", ResourceType::Are, Are),
        view!("Dlg", ResourceType::Dlg, Dlg),
        view!("Fac", ResourceType::Fac, Fac),
        view!("Git", ResourceType::Git, Git),
        view!("Ifo", ResourceType::Ifo, Ifo),
        view!("Utc", ResourceType::Utc, Utc),
        view!("Utd", ResourceType::Utd, Utd),
        view!("Ute", ResourceType::Ute, Ute),
        view!("Uti", ResourceType::Uti, Uti),
        view!("Utm", ResourceType::Utm, Utm),
        view!("Utp", ResourceType::Utp, Utp),
        view!("Uts", ResourceType::Uts, Uts),
        view!("Utt", ResourceType::Utt, Utt),
        view!("Utw", ResourceType::Utw, Utw),
    ];

    report(&reports);

    let changed: usize = reports.iter().map(|r| r.changed.len()).sum();
    let unmodelled: usize = reports.iter().map(|r| r.unmodelled.len()).sum();
    println!("\n=== summary ===");
    println!(
        "  views with changed values: {}",
        reports.iter().filter(|r| !r.changed.is_empty()).count()
    );
    println!("  changed labels in total:   {changed}");
    println!("  unmodelled labels in total:{unmodelled}");
}
