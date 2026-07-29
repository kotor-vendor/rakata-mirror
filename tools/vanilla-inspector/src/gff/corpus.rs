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
use rakata_extract::GameVfs;
use rakata_formats::gff_compare::{value_differences, InventedLabels, LabelCensus};
use rakata_formats::gff_schema::GffType;
use rakata_formats::{read_gff_from_bytes, Gff};
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

use crate::common::open_game;

/// What one view's pass over the corpus found.
struct ViewReport {
    view: &'static str,
    files: usize,
    unparsed: usize,
    changed: BTreeSet<String>,
    invented: InventedLabels,
    unmodelled: Vec<(String, BTreeSet<GffType>)>,
}

/// Walks every resource of one type, round-trips it through the view, and
/// gathers what differed.
fn check<T, R, W>(
    game: &GameVfs,
    view: &'static str,
    kind: ResourceType,
    read: R,
    write: W,
) -> ViewReport
where
    R: Fn(&Gff) -> Option<T>,
    W: Fn(&T) -> Gff,
{
    let mut census = LabelCensus::new();
    let mut changed = BTreeSet::new();
    let mut files = 0_usize;
    let mut unparsed = 0_usize;

    let walked = game.for_each_resource(kind, |_resref: &ResRef, data: &[u8], _origin| {
        let Ok(original) = read_gff_from_bytes(data) else {
            unparsed += 1;
            return;
        };
        let Some(parsed) = read(&original) else {
            unparsed += 1;
            return;
        };
        let rewritten = write(&parsed);

        for difference in value_differences(&original.root, &rewritten.root) {
            changed.insert(difference.label);
        }
        census.observe(&original.root, &rewritten.root);
        files += 1;
    });
    if walked.is_err() {
        eprintln!("{view}: enumeration failed, results are partial");
    }

    ViewReport {
        view,
        files,
        unparsed,
        changed,
        invented: census.invented(),
        unmodelled: census
            .unmodelled()
            .into_iter()
            .map(|(label, types)| (label.to_string(), types.clone()))
            .collect(),
    }
}

fn type_names(types: &BTreeSet<GffType>) -> String {
    types.iter().map(|t| t.name()).collect::<Vec<_>>().join("|")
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
            for (label, types) in &report.unmodelled {
                println!("    {:<24} {}", label, type_names(types));
            }
        }
    }
}

/// Runs every view against the install.
pub fn run(game_dir: &Path) {
    let game = open_game(game_dir);

    // Each view is named rather than derived, because the mapping from a
    // resource type to the view that reads it is knowledge this tool has and
    // the type system does not.
    macro_rules! view {
        ($name:literal, $kind:expr, $t:ty) => {
            check(
                &game,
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
