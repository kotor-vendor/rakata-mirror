//! `survey absent`: which unexamined absent-defaults actually fire.
//!
//! An entry marked `Unexamined` is a value nobody has checked, and one marked
//! `Unanswered` is one somebody checked and the page does not state. Neither
//! matters everywhere. It matters where the fallback runs: a label present in
//! every file the engine ships never reaches its default, so the entry is
//! latent and the audit can close over it. This walks both corpora and splits
//! the set, which is the close condition for the absent-default audit rather
//! than a progress report.
//!
//! # Four outcomes, and the last two are why this cannot be a single number
//!
//! **Fires.** The label is missing on real occasions, so the reader hands back
//! a value nobody established. This is the danger list.
//!
//! **Latent.** Every occasion the corpora reached carried the label, so the
//! fallback never ran. The entry is unexamined and it does not matter.
//!
//! **Never reached.** No file in either corpus held a struct the path could
//! sit on, so neither says anything either way. Reporting that as a zero
//! firing rate would read as evidence the fallback is safe, which is backwards.
//!
//! **Unobservable.** The view declares the label and holds no member for it,
//! which is what `modelled` records. The corpus may hit the path constantly
//! and nothing downstream can see what the engine substituted, because there
//! is no field for it to arrive in. This used to be inferred from a
//! hand-maintained table; the declaration states it now.
//!
//! # Every result carries the population it is over
//!
//! Beside each row, not in a header. The whole output is absence claims, and
//! a scope stated once at the top is a scope a reader skips: "never reached"
//! means nothing without the file count it is negative over, and "fires" means
//! nothing without knowing on how many occasions out of how many.
//!
//! # It refuses rather than printing nothing
//!
//! A sweep that covered nothing and a sweep that found nothing read
//! identically as a blank table, and the second is the reading a blank
//! invites. Every stage reports what it reached and the command exits
//! non-zero if a stage reached nothing.

use std::path::Path;

use rakata_core::{ResRef, ResourceType};
use rakata_formats::erf::ErfIndex;
use rakata_formats::gff::read_gff_from_bytes;
use rakata_formats::gff_compare::{AbsenceCensus, AbsenceRate, SchemaShape};
use rakata_formats::schema::{Absent, Field, HasSchema, Shape, Silence};
use rakata_formats::GffStruct;
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

use crate::common::{make_corpus, open_game};

/// What one corpus contributed for one resource type.
struct Sweep {
    census: AbsenceCensus,
    files: usize,
    unparsed: usize,
}

impl Sweep {
    fn empty() -> Self {
        Self {
            census: AbsenceCensus::new(),
            files: 0,
            unparsed: 0,
        }
    }
}

/// One schema path with the entry sitting at it.
struct Position {
    path: Vec<String>,
    field: &'static Field,
    /// Whether the path sits inside one arm of a split list.
    ///
    /// Only an arm is union-shaped. A label absent from every element there
    /// may mean the other arm's reader was running rather than that a
    /// fallback fired. The block both arms share is not: both readers look
    /// for it, so an absence there is an absence.
    in_arm: bool,
}

/// What the corpora say about one entry.
enum Outcome {
    /// The fallback ran, with the rate in each corpus that saw the path.
    Fires {
        install: Option<AbsenceRate>,
        saved: Option<AbsenceRate>,
    },
    /// Every occasion carried the label.
    Latent {
        install: Option<AbsenceRate>,
        saved: Option<AbsenceRate>,
    },
    /// Neither corpus held a struct the path could sit on.
    NeverReached,
    /// The view declares the label and models nothing behind it.
    Unobservable,
}

/// Walks both corpora and reports what each unsettled entry's fallback does.
///
/// Exits non-zero when a stage reached nothing, so a run that swept no files
/// is not mistaken for a run that found no problems. Exiting rather than
/// returning matches how the corpus walk already reports a failure here.
pub fn run(game_dir: &Path, saves_dir: Option<&Path>, threads: Option<usize>) {
    let game = open_game(game_dir);
    let corpus = make_corpus(&game, threads);

    let mut views: Vec<(&str, ResourceType, Vec<Position>)> = Vec::new();
    macro_rules! view {
        ($name:literal, $kind:expr, $ty:ty) => {
            views.push(($name, $kind, walk(<$ty>::schema())));
        };
    }
    view!("Are", ResourceType::Are, Are);
    view!("Dlg", ResourceType::Dlg, Dlg);
    view!("Fac", ResourceType::Fac, Fac);
    view!("Git", ResourceType::Git, Git);
    view!("Ifo", ResourceType::Ifo, Ifo);
    view!("Utc", ResourceType::Utc, Utc);
    view!("Utd", ResourceType::Utd, Utd);
    view!("Ute", ResourceType::Ute, Ute);
    view!("Uti", ResourceType::Uti, Uti);
    view!("Utm", ResourceType::Utm, Utm);
    view!("Utp", ResourceType::Utp, Utp);
    view!("Uts", ResourceType::Uts, Uts);
    view!("Utt", ResourceType::Utt, Utt);
    view!("Utw", ResourceType::Utw, Utw);

    let mut swept = 0usize;
    let mut unsettled = 0usize;
    let mut reported = 0usize;
    let mut buckets = [0usize; 4];

    for (name, kind, positions) in &views {
        let install = sweep_install(&corpus, *kind);
        let saved = saves_dir.map_or_else(Sweep::empty, |dir| sweep_saves(dir, *kind));
        swept += install.files + saved.files;

        let rows: Vec<(String, Outcome)> = positions
            .iter()
            .filter(|position| unsettled_silence(position.field).is_some())
            .map(|position| {
                let path: Vec<&str> = position.path.iter().map(String::as_str).collect();
                // Union only inside a split arm. Treating a single-form
                // schema as a union drops every label the corpus universally
                // omits, which is the set whose fallback runs every time.
                let shape = if position.in_arm {
                    SchemaShape::Union
                } else {
                    SchemaShape::SingleForm
                };
                (
                    position.path.join("."),
                    classify(position.field, &path, shape, &install, &saved),
                )
            })
            .collect();
        unsettled += rows.len();

        // The population for this view's rows, stated once per view because
        // it is the same for all of them, and repeated per row where the row
        // is about a path rather than the file set.
        println!(
            "\n== {name}: install {} files ({} unparsed), saves {} files ({} unparsed)",
            install.files, install.unparsed, saved.files, saved.unparsed
        );
        if rows.is_empty() {
            println!("  no entry here is unexamined or unanswered");
            continue;
        }
        for (path, outcome) in &rows {
            buckets[bucket(outcome)] += 1;
            reported += 1;
            println!("  {path}");
            println!(
                "      {}",
                describe(outcome, install.files, saved.files, kind)
            );
        }
    }

    println!("\n=== summary ===");
    println!("  files swept:            {swept}");
    println!("  unsettled entries:      {unsettled}");
    println!("  fires:                  {}", buckets[0]);
    println!("  latent:                 {}", buckets[1]);
    println!("  never reached:          {}", buckets[2]);
    println!("  unobservable:           {}", buckets[3]);

    // Arrival, three ways. A schema walk that reached nothing, a corpus walk
    // that read nothing, and a classification that emitted nothing are three
    // different failures and all of them print a clean-looking table.
    let mut refused = Vec::new();
    if views.iter().all(|(_, _, positions)| positions.is_empty()) {
        refused.push("the schema walk reached no position in any view");
    }
    if swept == 0 {
        refused.push("no file was read from either corpus");
    }
    if unsettled > 0 && reported == 0 {
        refused.push("entries were found and none was classified");
    }
    if refused.is_empty() {
        return;
    }
    for reason in refused {
        eprintln!("Refusing to report: {reason}.");
    }
    std::process::exit(1);
}

/// The silence an entry is unsettled by, or `None` for a settled one.
///
/// `NotAConstant` and `Undefined` are answers: the page says the value chains
/// off something, or that the memory is not zeroed. Only the two states that
/// name no value at all are open.
fn unsettled_silence(field: &Field) -> Option<Silence> {
    match field.absent {
        Absent::Silent(silence @ (Silence::Unexamined | Silence::Unanswered), _) => Some(silence),
        _ => None,
    }
}

fn classify(
    field: &Field,
    path: &[&str],
    shape: SchemaShape,
    install: &Sweep,
    saved: &Sweep,
) -> Outcome {
    if !field.modelled {
        return Outcome::Unobservable;
    }
    let from_install = install.census.firing_rate(path, shape);
    let from_saved = saved.census.firing_rate(path, shape);
    match (from_install, from_saved) {
        (None, None) => Outcome::NeverReached,
        (a, b) => {
            let fires = a.map_or(0, |r| r.absent()) + b.map_or(0, |r| r.absent());
            if fires > 0 {
                Outcome::Fires {
                    install: a,
                    saved: b,
                }
            } else {
                Outcome::Latent {
                    install: a,
                    saved: b,
                }
            }
        }
    }
}

fn bucket(outcome: &Outcome) -> usize {
    match outcome {
        Outcome::Fires { .. } => 0,
        Outcome::Latent { .. } => 1,
        Outcome::NeverReached => 2,
        Outcome::Unobservable => 3,
    }
}

/// One row's verdict with the population it is over.
fn describe(outcome: &Outcome, install: usize, saved: usize, kind: &ResourceType) -> String {
    let ext = kind.extension();
    match outcome {
        Outcome::Unobservable => format!(
            "UNOBSERVABLE  the view declares the label and holds no member, so nothing \
             downstream sees the substitute whatever the {install} install and {saved} saved \
             .{ext} files hold"
        ),
        Outcome::NeverReached => format!(
            "NEVER REACHED no struct the path could sit on appeared in {install} install or \
             {saved} saved .{ext} files, so neither corpus speaks to it"
        ),
        Outcome::Latent {
            install: a,
            saved: b,
        } => format!(
            "LATENT        present on every occasion: {} across {install} install and \
             {} across {saved} saved .{ext} files",
            occasions(*a),
            occasions(*b)
        ),
        Outcome::Fires {
            install: a,
            saved: b,
        } => format!(
            "FIRES         {} across {install} install and {} across {saved} saved .{ext} files",
            rate(*a),
            rate(*b)
        ),
    }
}

fn occasions(rate: Option<AbsenceRate>) -> String {
    rate.map_or_else(
        || "no occasion".to_owned(),
        |r| format!("{} occasions", r.occasions),
    )
}

fn rate(rate: Option<AbsenceRate>) -> String {
    rate.map_or_else(
        || "no occasion".to_owned(),
        |r| format!("{} absent of {}", r.absent(), r.occasions),
    )
}

/// Every path a view's schema declares, parents before children.
fn walk(schema: &'static [Field]) -> Vec<Position> {
    fn parts(
        parts: &'static [&'static [Field]],
        prefix: &[String],
        in_arm: bool,
        out: &mut Vec<Position>,
    ) {
        for part in parts {
            descend(part, prefix, in_arm, out);
        }
    }
    fn descend(schema: &'static [Field], prefix: &[String], in_arm: bool, out: &mut Vec<Position>) {
        for field in schema {
            let mut path = prefix.to_vec();
            path.push(field.label.as_str().to_owned());
            out.push(Position {
                path: path.clone(),
                field,
                in_arm,
            });
            match field.shape {
                Shape::Scalar(_) => {}
                Shape::Struct { fields } => parts(fields, &path, in_arm, out),
                Shape::List { element, split, .. } => {
                    parts(element, &path, in_arm, out);
                    if let Some(split) = split {
                        parts(split.when_set, &path, true, out);
                        parts(split.when_clear, &path, true, out);
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    descend(schema, &[], false, &mut out);
    out
}

fn sweep_install(corpus: &crate::common::Corpus<'_>, kind: ResourceType) -> Sweep {
    corpus
        .for_each(
            kind,
            Sweep::empty,
            |_resref: &ResRef, data: &[u8]| read_gff_from_bytes(data).ok().map(|gff| gff.root),
            |mut sweep: Sweep, parsed: Option<GffStruct>| {
                match parsed {
                    Some(root) => {
                        sweep.files += 1;
                        sweep.census.observe(&root);
                    }
                    None => sweep.unparsed += 1,
                }
                sweep
            },
        )
        .unwrap_or_else(|error| {
            eprintln!("Corpus walk failed: {error}");
            std::process::exit(1);
        })
}

/// Folds every `<saves_dir>/*/SAVEGAME.sav` resource of `kind` into one census.
///
/// A save that will not mount is counted and skipped rather than fatal: the
/// backup is a directory, not a curated fixture set, and one damaged archive
/// should not cost the rest.
fn sweep_saves(saves_dir: &Path, kind: ResourceType) -> Sweep {
    let mut sweep = Sweep::empty();
    let Ok(entries) = std::fs::read_dir(saves_dir) else {
        return sweep;
    };
    for entry in entries.flatten() {
        let archive = entry.path().join("SAVEGAME.sav");
        if !archive.is_file() {
            continue;
        }
        let Ok(outer) = ErfIndex::open(&archive) else {
            sweep.unparsed += 1;
            continue;
        };
        // A save holds one nested ERF per visited module, and the resources
        // are inside those rather than at the top level. Each is indexed
        // through a window over the outer archive, so neither the save nor a
        // module archive is ever held whole: the corpus runs to hundreds of
        // megabytes and this wants one resource at a time.
        //
        // Every top-level entry is tried, and the flat session resources are
        // the ones that fail to index. They carry their own magic rather than
        // an ERF signature, so nothing here has to know which is which.
        for position in 0..outer.len() {
            let Some(section) = outer.entry_section(position) else {
                continue;
            };
            let Ok(inner) = ErfIndex::new(section) else {
                continue;
            };
            for (at, resource) in inner.entries().iter().enumerate() {
                if resource.resource_type != kind.into() {
                    continue;
                }
                // A resource the archive claims and cannot hand over counts
                // as one this could not read, beside one that read and would
                // not parse. Dropping it would report a corpus this never
                // finished looking at.
                let Ok(bytes) = inner.read_entry(at) else {
                    sweep.unparsed += 1;
                    continue;
                };
                match read_gff_from_bytes(&bytes) {
                    Ok(gff) => {
                        sweep.files += 1;
                        sweep.census.observe(&gff.root);
                    }
                    Err(_) => sweep.unparsed += 1,
                }
            }
        }
    }
    sweep
}
