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
//! - **Fields read at the wrong level.** A leaf the corpus holds at one path
//!   and the view reads at another. Nothing else catches this: reading the
//!   wrong parent finds nothing, so nothing is written back, the round-trip is
//!   stable and every field involved is modelled. It is the one entry here
//!   that is almost always a defect.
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
//!   directions at once, one spelling unmodelled and the other invented. That
//!   pairing is only a false positive if the spelling being written is the one
//!   the engine reads, and this entry used to name `Utp`/`Utm`'s
//!   `Repos_Posy` to `Repos_PosY` rewrite as an example of policy working. It
//!   was not: no `Repos_PosY` string exists in the executable, so the rewrite
//!   put the value where nothing looks and round-tripping a vanilla file
//!   destroyed the grid position. The tool reported it in both directions,
//!   correctly, for as long as the note explained it away.
//!
//!   So a matched invented/unmodelled pair earns the same question every
//!   time: which spelling does the engine read? Nothing here can answer that,
//!   which is exactly why the pair is worth reporting rather than filtering.
//! - A view that writes a field unconditionally shows up as inventing it
//!   whenever vanilla omits the field at its default.
//! - A view that *conditionally* omits a field at an audited default shows up
//!   the same way, because the corpus only ever holds that default. `Ifo`'s
//!   `Mod_Hak` is the first of these: modelled, documented, correctly written
//!   only when set, and flagged anyway.
//!
//! That last class will grow as the write policy spreads, and it is
//! deliberately not suppressed here. A suppression list would hide the
//! genuine cases alongside the expected ones. The real fix is the defaults
//! axis: once a field's absent-value is recorded as an audited constant, the
//! tool can tell "omitted because it equals that constant" from "never
//! written because of a bug", which is the distinction a list cannot make.
//!
//! Paths rather than bare labels throughout, which is what makes the
//! wrong-level check possible. An earlier version reported labels alone and
//! turned a wiring defect into what looked like seven unmodelled leaves.
//!
//! ## Saves are a separate population for values and a shared one for labels
//!
//! `--saves` folds saved forms into the label census and reports their changed
//! values apart, and the split is deliberate. "Does any real file carry this
//! label" treats a save and an install file alike, so folding is right there
//! and keeping them apart would make a label only saves carry read as
//! invented. "Does our writer disagree with the engine" does not: the install
//! was authored by the toolset and a save by the engine's own writer, so a
//! divergence in one says nothing about the other.
//!
//! Without it a saved form's values are compared by nothing. `validate gff`
//! reaches install values, `validate struct-ids --saves` reaches element ids in
//! both corpora, and until this the fourth quadrant had no instrument at all.
//!
//! ## What the counts do and do not tell you
//!
//! Neither the file count nor the live-value count predicts whether a field
//! deserves modelling; see `LabelObservation::files_with_value` for the three
//! cases where each has been misleading. They order the work.

use std::collections::BTreeSet;
use std::path::Path;

use rakata_core::{ResRef, ResourceType};
use rakata_formats::gff_compare::{
    struct_id_differences, value_differences, CaseVariantGroup, InventedLabels, LabelCensus,
    LabelObservation,
};
use rakata_formats::schema::HasSchema;
use rakata_formats::{read_gff_from_bytes, Gff, GffStruct};
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

use crate::common::{make_corpus, open_game};

/// What one view's pass over the corpus found.
struct ViewReport {
    view: &'static str,
    files: usize,
    unparsed: usize,
    changed: BTreeSet<String>,
    /// Nested structs the rewrite gave a different id, as `path before->after`.
    struct_ids: BTreeSet<String>,
    /// Structs paired across every file, so a clean line says whether the
    /// check reached anything.
    structs_compared: usize,
    /// The same three, over saved forms.
    ///
    /// Kept apart from the install's rather than folded in, unlike the label
    /// census below. The census answers "does any real file carry this", where
    /// a save counts the same as an install file. A changed value answers
    /// "does our writer disagree with the engine", and the two corpora were
    /// authored by different writers: the install by the toolset, a save by
    /// the engine. Folding them would put one population behind one number.
    saves_files: usize,
    saves_unparsed: usize,
    saves_changed: BTreeSet<String>,
    saves_struct_ids: BTreeSet<String>,
    saves_structs_compared: usize,
    invented: InventedLabels,
    omit_rows_the_corpus_carries: Vec<String>,
    /// Root-level labels whose schema entry declares an omission.
    omit_opt_ins: usize,
    unmodelled: Vec<(String, LabelObservation)>,
    case_variants: Vec<CaseVariantGroup>,
    misplaced: Vec<(String, String, String)>,
    partial_leaves: Vec<PartialLeaf>,
}

/// Owned form of [`LeafPathSplit`](rakata_formats::gff_compare::LeafPathSplit),
/// since the report outlives the census it was read from.
struct PartialLeaf {
    leaf: String,
    modelled: Vec<String>,
    dropped: Vec<(String, LabelObservation)>,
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
    saves: Option<&Path>,
    // Passed rather than read off a schema trait, so the two schema
    // vocabularies can both feed this while the views move between them.
    omit_labels: &[&'static str],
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
        struct_ids: BTreeSet<String>,
        structs_compared: usize,
    }

    let folded = corpus.for_each(
        kind,
        || {
            (
                LabelCensus::new(),
                BTreeSet::new(),
                BTreeSet::new(),
                0_usize,
                0_usize,
                0_usize,
            )
        },
        |_resref: &ResRef, data: &[u8]| {
            let Ok(original) = read_gff_from_bytes(data) else {
                return FileOutcome {
                    parsed: None,
                    changed: BTreeSet::new(),
                    struct_ids: BTreeSet::new(),
                    structs_compared: 0,
                };
            };
            let Some(parsed) = read(&original) else {
                return FileOutcome {
                    parsed: None,
                    changed: BTreeSet::new(),
                    struct_ids: BTreeSet::new(),
                    structs_compared: 0,
                };
            };
            let rewritten = write(&parsed);
            let changed = value_differences(&original.root, &rewritten.root)
                .into_iter()
                .map(|difference| difference.label)
                .collect();
            let comparison = struct_id_differences(&original.root, &rewritten.root);
            let structs_compared = comparison.compared;
            let struct_ids = comparison
                .differences
                .into_iter()
                .map(|difference| {
                    let path = if difference.path.is_empty() {
                        "<root>"
                    } else {
                        &difference.path
                    };
                    format!("{path} {}->{}", difference.before, difference.after)
                })
                .collect();
            FileOutcome {
                parsed: Some((original.root, rewritten.root)),
                changed,
                struct_ids,
                structs_compared,
            }
        },
        |(
            mut census,
            mut changed,
            mut struct_ids,
            mut structs_compared,
            mut files,
            mut unparsed,
        ),
         outcome: FileOutcome| {
            match outcome.parsed {
                Some((original, rewritten)) => {
                    census.observe(&original, &rewritten);
                    changed.extend(outcome.changed);
                    struct_ids.extend(outcome.struct_ids);
                    structs_compared += outcome.structs_compared;
                    files += 1;
                }
                None => unparsed += 1,
            }
            (
                census,
                changed,
                struct_ids,
                structs_compared,
                files,
                unparsed,
            )
        },
    );

    let (census, changed, struct_ids, structs_compared, files, unparsed) = match folded {
        Ok(result) => result,
        Err(error) => {
            eprintln!("{view}: enumeration failed ({error}), reporting nothing for it");
            (
                LabelCensus::new(),
                BTreeSet::new(),
                BTreeSet::new(),
                0,
                0,
                0,
            )
        }
    };

    // Saves fold into the same census rather than a second one. The
    // invented question is "does any real file carry this label", and a save
    // is a real file: keeping them apart would make a label carried only by
    // saves read as invented, which is how the previous figure for `Git`
    // reported twenty-seven labels that saves in fact carry.
    let (mut census, files, unparsed) = (census, files, unparsed);
    let mut saves_files = 0_usize;
    let mut saves_unparsed = 0_usize;
    let mut saves_changed = BTreeSet::new();
    let mut saves_struct_ids = BTreeSet::new();
    let mut saves_structs_compared = 0_usize;
    if let Some(dir) = saves {
        crate::save::gffs::for_each(dir, Some(kind), |_, bytes| {
            match read_gff_from_bytes(bytes).ok().and_then(|gff| {
                let rewritten = read(&gff).map(|value| write(&value))?;
                Some((gff.root, rewritten.root))
            }) {
                Some((original, rewritten)) => {
                    census.observe(&original, &rewritten);
                    saves_changed.extend(
                        value_differences(&original, &rewritten)
                            .into_iter()
                            .map(|difference| difference.label),
                    );
                    let comparison = struct_id_differences(&original, &rewritten);
                    saves_structs_compared += comparison.compared;
                    saves_struct_ids.extend(comparison.differences.into_iter().map(|difference| {
                        let path = if difference.path.is_empty() {
                            "<root>"
                        } else {
                            &difference.path
                        };
                        format!("{path} {}->{}", difference.before, difference.after)
                    }));
                    saves_files += 1;
                }
                None => saves_unparsed += 1,
            }
        });
    }

    ViewReport {
        view,
        files,
        unparsed,
        changed,
        struct_ids,
        structs_compared,
        saves_files,
        saves_unparsed,
        saves_changed,
        saves_struct_ids,
        saves_structs_compared,
        // Asked of the census while it is still alive, and asked of the
        // corpus rather than of the invented set. A label we have stopped
        // writing leaves the invented set, so checking membership there would
        // report every successful omission as a failure.
        omit_rows_the_corpus_carries: omit_labels
            .iter()
            .filter(|label| census.corpus_carries(label))
            .map(|label| format!("{view}.{label}"))
            .collect(),
        omit_opt_ins: omit_labels.len(),
        invented: census.invented(),
        case_variants: census.case_variants(),
        misplaced: census
            .misplaced()
            .into_iter()
            .map(|(leaf, seen, written)| (leaf.to_string(), seen.to_string(), written.to_string()))
            .collect(),
        partial_leaves: census
            .partially_modelled_leaves()
            .into_iter()
            .map(|split| PartialLeaf {
                leaf: split.leaf.to_string(),
                modelled: split.modelled.iter().map(|p| (*p).to_string()).collect(),
                dropped: split
                    .unmodelled
                    .iter()
                    .map(|(path, observation)| ((*path).to_string(), (*observation).clone()))
                    .collect(),
            })
            .collect(),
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

        if report.saves_files > 0 {
            // Its own block with its own population. A save is written by the
            // engine and an install file by the toolset, so a divergence in
            // one says nothing about the other.
            print!("  saves: {} files", report.saves_files);
            if report.saves_unparsed > 0 {
                print!("  unparsed={}", report.saves_unparsed);
            }
            println!();
            if report.saves_changed.is_empty() {
                println!("    changed values: none");
            } else {
                println!("    changed values ({}):", report.saves_changed.len());
                for label in &report.saves_changed {
                    println!("      {label}");
                }
            }
            if report.saves_struct_ids.is_empty() {
                println!(
                    "    changed struct ids: none of {} compared",
                    report.saves_structs_compared
                );
            } else {
                println!(
                    "    changed struct ids ({}):",
                    report.saves_struct_ids.len()
                );
                for entry in &report.saves_struct_ids {
                    println!("      {entry}");
                }
            }
        }

        if report.struct_ids.is_empty() {
            println!(
                "  changed struct ids: none of {} compared",
                report.structs_compared
            );
        } else {
            println!(
                "  changed struct ids ({} of {} compared):",
                report.struct_ids.len(),
                report.structs_compared
            );
            for change in &report.struct_ids {
                println!("    {change}");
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

        // The wiring check comes first because it outranks everything else
        // in the report: a field read off the wrong parent is silently
        // dropped, and it looks like an unmodelled leaf until you see the
        // two paths side by side.
        if report.misplaced.is_empty() {
            println!("  fields read at the wrong level: none");
        } else {
            println!(
                "  fields read at the wrong level ({}):",
                report.misplaced.len()
            );
            for (leaf, seen, written) in &report.misplaced {
                println!("    {leaf}: corpus has {seen}, view reads/writes {written}");
            }
        }

        // Ranks above the plain unmodelled list because these are the entries
        // that list hides: the label is in the view, so a reader scanning
        // names finds it and stops looking.
        if report.partial_leaves.is_empty() {
            println!("  leaves modelled at some paths and not others: none");
        } else {
            println!(
                "  leaves modelled at some paths and not others ({}):",
                report.partial_leaves.len()
            );
            for split in &report.partial_leaves {
                println!("    {}", split.leaf);
                for path in &split.modelled {
                    println!("      modelled    {path}");
                }
                for (path, observation) in &split.dropped {
                    println!(
                        "      DROPPED     {:<44} {:>6} w/value {:>6} present  {}",
                        path,
                        observation.files_with_value,
                        observation.files,
                        type_names(observation)
                    );
                }
            }
        }

        // A family the view reads in only some of its spellings is a
        // reader defect waiting on a file that uses the other one.
        let partial: Vec<&CaseVariantGroup> = report
            .case_variants
            .iter()
            .filter(|group| group.written.len() < group.spellings.len())
            .collect();
        if partial.is_empty() {
            println!("  case-variant families read in every spelling: yes");
        } else {
            println!(
                "  case-variant families read in only some spellings ({}):",
                partial.len()
            );
            for group in partial {
                for (spelling, observation) in &group.spellings {
                    println!(
                        "    {:<24} {:>8} {:>8}  {}",
                        spelling,
                        observation.files_with_value,
                        observation.files,
                        if group.written.contains(spelling) {
                            "read+written"
                        } else {
                            "NOT READ"
                        }
                    );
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
            // Ranked by how many files hold a real value, not by how many
            // carry the label. A field present everywhere and empty
            // everywhere outranks nothing; a rare field with live values in
            // it is the one worth asking about.
            let mut ranked: Vec<_> = report.unmodelled.iter().collect();
            ranked.sort_by_key(|(label, o)| {
                (
                    std::cmp::Reverse(o.files_with_value),
                    std::cmp::Reverse(o.files),
                    label.clone(),
                )
            });
            println!(
                "    {:<24} {:>8} {:>8}  types",
                "label", "w/value", "present"
            );
            for (label, observation) in ranked {
                println!(
                    "    {:<24} {:>8} {:>8}  {}",
                    label,
                    observation.files_with_value,
                    observation.files,
                    type_names(observation)
                );
            }
        }
    }
}

/// Runs every view against the install.
pub fn run(game_dir: &Path, saves: Option<&Path>, threads: Option<usize>) {
    let game = open_game(game_dir);
    let corpus = make_corpus(&game, threads);

    // Each view is named rather than derived, because the mapping from a
    // resource type to the view that reads it is knowledge this tool has and
    // the type system does not.
    /// Runs one view, reading its omission list off its schema.
    macro_rules! model {
        ($name:literal, $kind:expr, $t:ty) => {
            check(
                &corpus,
                $name,
                $kind,
                |gff| <$t>::from_gff(gff).ok(),
                <$t>::to_gff,
                saves,
                &<$t as HasSchema>::schema()
                    .iter()
                    .filter(|field| field.omission.is_some())
                    .map(|field| field.label.as_str())
                    .collect::<Vec<_>>(),
            )
        };
    }

    let reports = vec![
        model!("Are", ResourceType::Are, Are),
        model!("Dlg", ResourceType::Dlg, Dlg),
        model!("Fac", ResourceType::Fac, Fac),
        model!("Git", ResourceType::Git, Git),
        model!("Ifo", ResourceType::Ifo, Ifo),
        model!("Utc", ResourceType::Utc, Utc),
        model!("Utd", ResourceType::Utd, Utd),
        model!("Ute", ResourceType::Ute, Ute),
        model!("Uti", ResourceType::Uti, Uti),
        model!("Utm", ResourceType::Utm, Utm),
        model!("Utp", ResourceType::Utp, Utp),
        model!("Uts", ResourceType::Uts, Uts),
        model!("Utt", ResourceType::Utt, Utt),
        model!("Utw", ResourceType::Utw, Utw),
    ];

    report(&reports);

    let changed: usize = reports.iter().map(|r| r.changed.len()).sum();
    let unmodelled: usize = reports.iter().map(|r| r.unmodelled.len()).sum();
    let saves_files: usize = reports.iter().map(|r| r.saves_files).sum();
    let saves_changed: usize = reports.iter().map(|r| r.saves_changed.len()).sum();
    println!("\n=== summary ===");
    println!(
        "  views with changed values: {}",
        reports.iter().filter(|r| !r.changed.is_empty()).count()
    );
    println!("  changed labels in total:   {changed}");
    println!("  unmodelled labels in total:{unmodelled}");
    match saves {
        None => println!(
            "  saves: not swept. A saved form's values are compared by nothing else, \
             so pass --saves <dir> to reach them."
        ),
        Some(dir) => println!(
            "  saves: {saves_files} files from {}, {} changed labels in total",
            dir.display(),
            saves_changed
        ),
    }

    check_omit_table(&reports);

    // Arrival rather than agreement. A sweep that reached no saved form prints
    // the same clean saves block as one that reached every save and found
    // nothing, and the two have to be told apart from outside.
    if saves.is_some() && saves_files == 0 {
        eprintln!("error: --saves was given and no saved resource was read, so no saved form was compared");
        std::process::exit(1);
    }
}

/// Fails when a label the views omit turns out to be one real files carry.
///
/// The omit list is a corpus claim and no unit test can reach a corpus, so
/// this is the only thing standing between a mistyped row and a label being
/// silently dropped from files that carry it. It runs here because this
/// command already computes the set the claim is about.
///
/// The converse is reported rather than failed. A label that qualifies and is
/// not yet omitted is work outstanding, not a defect, and the count is how
/// far the omit pass has got.
fn check_omit_table(reports: &[ViewReport]) {
    let carried: Vec<&String> = reports
        .iter()
        .flat_map(|report| report.omit_rows_the_corpus_carries.iter())
        .collect();
    let still_emitted: usize = reports
        .iter()
        .map(|report| match &report.invented {
            InventedLabels::Labels(labels) => {
                labels.iter().filter(|label| !label.contains('.')).count()
            }
            InventedLabels::Undecidable => 0,
        })
        .sum();

    println!("\n=== omit-at-default ===");
    let opted_in: usize = reports.iter().map(|report| report.omit_opt_ins).sum();
    println!("  labels declaring an omission:       {opted_in}");
    println!("  root-level invented still emitted: {still_emitted}");
    if carried.is_empty() {
        println!("  every listed label is absent from every file");
        return;
    }
    println!("  LISTED BUT CARRIED BY REAL FILES ({}):", carried.len());
    for label in carried {
        println!("    {label}");
    }
    std::process::exit(1);
}
