//! `save survey`: how often each GIT reader fallback fires, per corpus.
//!
//! A `Git` child schema is a union: `UseTemplates` picks between a static
//! placement and a saved object, both readers are handed the same struct, and
//! one table declares the labels of both. So a firing rate measured against
//! one corpus alone misreads the other form's labels as absent from
//! everything, which is the difference between "this fallback runs on every
//! save" and "this label belongs to the other form".
//!
//! Both corpora therefore run in one pass, and the report splits on which one
//! exercised a path rather than merging them into a single number. A path
//! neither corpus reached gets its own list instead of a 0% rate, because a
//! rate of zero reads as "the fallback never runs" when the truth is that
//! nothing was ever measured.
//!
//! The saves are read straight out of `SAVEGAME.sav`, so this needs no
//! install for its saved half. The install is what supplies the static half.

use std::path::Path;

use rakata_core::{ResRef, ResourceType};
use rakata_extract::SaveSource;
use rakata_formats::gff_compare::{AbsenceCensus, AbsenceRate, SchemaShape};
use rakata_formats::schema::{Absent, Field, HasSchema, Life, Shape, Silence};
use rakata_formats::{read_gff_from_bytes, GffStruct};
use rakata_generics::Git;

use crate::common::{make_corpus, open_game};

/// Lists whose element counts answer a question of their own: the committed
/// four-save fixture corpus holds none of either, which at that sample size
/// says nothing.
const SPARSE_LISTS: &[&str] = &["Encounter List", "AreaEffectList"];

/// What one corpus contributed.
struct CorpusSweep {
    census: AbsenceCensus,
    files: usize,
    unparsed: usize,
}

/// Mount every save under `saves_dir` and every static GIT in the install,
/// then rank each `Git` schema path by how often its reader fallback fires.
pub fn run(game_dir: &Path, saves_dir: &Path, threads: Option<usize>) {
    let (saved, saves, modules) = sweep_saves(saves_dir);
    let statics = sweep_install(game_dir, threads);

    println!("Corpora");
    println!(
        "  static: {} GIT files ({} unparsed)",
        statics.files, statics.unparsed
    );
    println!(
        "  saved:  {} GIT files from {saves} saves across {modules} module archives ({} unparsed)",
        saved.files, saved.unparsed
    );

    report_element_counts(&statics, &saved);
    report_ranked(&statics, &saved);
}

/// Walks `<saves_dir>/*/SAVEGAME.sav`, folding every saved module's GIT into
/// one census.
///
/// A save that will not mount is skipped rather than fatal: the corpus is a
/// backup directory, not a curated fixture set, and one damaged archive should
/// not cost the other hundred.
fn sweep_saves(saves_dir: &Path) -> (CorpusSweep, usize, usize) {
    let mut sweep = CorpusSweep {
        census: AbsenceCensus::new(),
        files: 0,
        unparsed: 0,
    };
    let mut saves = 0;
    let mut modules = 0;

    let Ok(entries) = std::fs::read_dir(saves_dir) else {
        eprintln!("Cannot read save directory: {}", saves_dir.display());
        std::process::exit(1);
    };
    // Sorted so a rerun against the same directory reports the same numbers
    // in the same order.
    let mut folders: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
    folders.sort();

    for folder in folders {
        let archive = folder.join("SAVEGAME.sav");
        if !archive.is_file() {
            continue;
        }
        let Ok(save) = SaveSource::open(&archive) else {
            eprintln!("  skipped (will not mount): {}", folder.display());
            continue;
        };
        saves += 1;

        let module_refs: Vec<ResRef> = save.modules().copied().collect();
        for module in module_refs {
            let Some(nested) = save.module(&module) else {
                continue;
            };
            modules += 1;
            // The GIT inside a saved module is named after the area, which is
            // not derivable from the module name, so it gets found by type.
            let git = nested
                .entries()
                .iter()
                .find(|entry| entry.resource_type == ResourceType::Git.into())
                .map(|entry| entry.resref);
            let Some(git) = git else {
                continue;
            };
            let Ok(Some(bytes)) = nested.resolve(&git, ResourceType::Git.into()) else {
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

    (sweep, saves, modules)
}

/// Folds every static GIT the install ships into one census.
fn sweep_install(game_dir: &Path, threads: Option<usize>) -> CorpusSweep {
    let game = open_game(game_dir);
    let corpus = make_corpus(&game, threads);

    let folded = corpus.for_each(
        ResourceType::Git,
        || CorpusSweep {
            census: AbsenceCensus::new(),
            files: 0,
            unparsed: 0,
        },
        |_resref: &ResRef, data: &[u8]| read_gff_from_bytes(data).ok().map(|gff| gff.root),
        |mut sweep: CorpusSweep, parsed: Option<GffStruct>| {
            match parsed {
                Some(root) => {
                    sweep.files += 1;
                    sweep.census.observe(&root);
                }
                None => sweep.unparsed += 1,
            }
            sweep
        },
    );

    match folded {
        Ok(sweep) => sweep,
        Err(error) => {
            eprintln!("Corpus walk failed: {error}");
            std::process::exit(1);
        }
    }
}

/// Element counts for the two lists the committed fixture corpus holds none
/// of.
///
/// A zero across a hundred saves is a finding; a zero across four is a sample
/// size. Any save carrying one is a fixture worth committing, since the
/// tripwire tests for both are already written and waiting on exactly that.
fn report_element_counts(statics: &CorpusSweep, saved: &CorpusSweep) {
    println!("\nElement counts");
    for list in SPARSE_LISTS {
        println!(
            "  {:<20} static {:>7}   saved {:>7}",
            list,
            statics.census.occurrences(&[list]),
            saved.census.occurrences(&[list])
        );
    }
}

/// Which corpora carry a label at all.
///
/// Presence, not whether the corpus reached the label's parent. Those differ
/// for exactly the labels this report exists to rank, and taking the parent is
/// wrong in a way that puts its results at the top of the table.
///
/// A saved GIT holds a placeable at `Placeable List`, so the parent is
/// reached, but a saved object is a full snapshot and carries no
/// `TemplateResRef`. Ranking on the parent scores that at 100% over twenty-odd
/// thousand occasions, which reads as the highest-firing fallback in the
/// schema. It is a static-form label in a union table, and the reader that
/// wants it is not the one the save corpus runs.
///
/// Presence is the only signal available for that split. The schema cannot
/// supply it: one table declares both forms because `UseTemplates` picks
/// between them at read time, and the liveness axis cannot say "live under
/// this condition".
fn form_marker(statics: Option<AbsenceRate>, saved: Option<AbsenceRate>) -> &'static str {
    // Presence is what `AbsenceCensus::firing_rate` filters a union on, and
    // this reads it for the same reason through the same predicate rather
    // than restating it.
    let in_saves = saved.is_some();
    let in_static = statics.is_some();
    match (in_saves, in_static) {
        (true, true) => "both",
        (true, false) => "saved",
        (false, true) => "static",
        (false, false) => "-",
    }
}

/// Prints the ranked table.
///
/// Both corpora get a column on every row rather than each row landing in one
/// corpus's table. Bucketing loses the case the split exists to expose:
/// `UseTemplates` is in every static GIT and no saved one, which files it as a
/// static-form label, and yet its fallback runs on all 940 saved reads and
/// decides which of the two readers the whole file gets. Filed under either
/// corpus alone, half of that disappears.
/// One field paired with the path it sits at, parents before children.
struct SchemaEntry {
    path: Vec<String>,
    field: &'static Field,
}

impl SchemaEntry {
    fn path_string(&self) -> String {
        self.path.join(".")
    }
}

fn walk(schema: &'static [Field]) -> Vec<SchemaEntry> {
    fn parts(parts: &'static [&'static [Field]], prefix: &[String], out: &mut Vec<SchemaEntry>) {
        for part in parts {
            descend(part, prefix, out);
        }
    }
    fn descend(schema: &'static [Field], prefix: &[String], out: &mut Vec<SchemaEntry>) {
        for field in schema {
            let mut path = prefix.to_vec();
            path.push(field.label.as_str().to_owned());
            out.push(SchemaEntry {
                path: path.clone(),
                field,
            });
            match field.shape {
                Shape::Scalar(_) => {}
                Shape::Struct { fields } => parts(fields, &path, out),
                Shape::List { element, split, .. } => {
                    parts(element, &path, out);
                    if let Some(split) = split {
                        parts(split.when_set, &path, out);
                        parts(split.when_clear, &path, out);
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    descend(schema, &[], &mut out);
    out
}

fn report_ranked(statics: &CorpusSweep, saved: &CorpusSweep) {
    let entries = walk(Git::schema());
    let mut rows = Vec::new();
    let mut uncarried = Vec::new();

    for entry in &entries {
        // A value nothing reads cannot matter however often its fallback
        // runs, so the dead entries are dropped rather than ranked. Without
        // this the head of the table carries permanent false alarms.
        if matches!(
            entry.field.life,
            Life::ReadOnlyDead(_) | Life::WriteOnlyDead(_)
        ) {
            continue;
        }
        let path: Vec<&str> = entry.path.iter().map(String::as_str).collect();
        let path = path.as_slice();
        // GIT is the union case by construction: one child table declares
        // both the static placement's labels and the saved snapshot's.
        let static_rate = statics.census.firing_rate(path, SchemaShape::Union);
        let saved_rate = saved.census.firing_rate(path, SchemaShape::Union);
        let form = form_marker(static_rate, saved_rate);
        if form == "-" {
            uncarried.push(entry);
        } else {
            rows.push((entry, static_rate, saved_rate, form));
        }
    }

    // A static-form label ranks on the static corpus, because its saved-corpus
    // absence count is an artefact: the save carries the object but not the
    // label, and the reader that wants the label is not the one running. Rank
    // those together on the saved column and six `TemplateResRef` rows take
    // the head of the table on numbers that mean nothing.
    rows.sort_by(|a, b| {
        let key = |row: &(&SchemaEntry, Option<AbsenceRate>, Option<AbsenceRate>, &str)| {
            let rate = if row.3 == "static" { row.1 } else { row.2 };
            (row.3 == "static", rate.map_or(0, |r| r.absent()))
        };
        let (a_static, a_absent) = key(a);
        let (b_static, b_absent) = key(b);
        a_static
            .cmp(&b_static)
            .then(b_absent.cmp(&a_absent))
            .then(a.0.path.cmp(&b.0.path))
    });

    // The audit column is what makes this a work order rather than a
    // statistic: a high firing rate on an audited path is settled, and the
    // same rate on an unverified one is a site producing a value nobody has
    // checked, often.
    println!(
        "\nRanked by how often the saved-corpus fallback fires: {}",
        rows.len()
    );
    println!(
        "  {:<6}  {:>20}  {:>20}  {:<11}  path",
        "form", "saved", "static", "audit"
    );
    for (entry, static_rate, saved_rate, form) in &rows {
        println!(
            "  {:<6}  {:>20}  {:>20}  {:<11}  {}",
            form,
            format_rate(*saved_rate),
            format_rate(*static_rate),
            audit_label(entry),
            entry.path_string()
        );
    }

    // Not a 0% firing rate and not a defect on its own. Either the label is
    // real and neither corpus happens to contain it, or it is declared under
    // a path no file uses.
    println!("\nCarried by neither corpus: {}", uncarried.len());
    for entry in &uncarried {
        println!("  {}", entry.path_string());
    }
}

/// `nn.n% absent/occasions`, or a dash where the corpus never reached the
/// path's parent and has nothing to say either way.
fn format_rate(rate: Option<AbsenceRate>) -> String {
    match rate {
        Some(rate) => format!(
            "{:>5.1}% {:>6}/{:<6}",
            rate.fraction() * 100.0,
            rate.absent(),
            rate.occasions
        ),
        None => "-".to_string(),
    }
}

/// Where this path sits on the absent-default axis.
fn audit_label(entry: &SchemaEntry) -> &'static str {
    match entry.field.absent {
        Absent::Resolves(rakata_formats::schema::Resolution::Stamped, ..) => "stamped",
        Absent::Resolves(rakata_formats::schema::Resolution::Constructed, ..) => "constructed",
        Absent::Silent(Silence::Unexamined, _) => "unexamined",
        Absent::Silent(Silence::Unanswered, _) => "unanswered",
        Absent::Silent(Silence::NotAConstant, _) => "not-a-const",
        Absent::Silent(Silence::Undefined, _) => "undefined",
    }
}
