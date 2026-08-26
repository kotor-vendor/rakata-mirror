//! What a corpus writes on a list element, against what we declare and what we
//! would write back.
//!
//! Two questions per list path, and they fail differently.
//!
//! **The element's struct id.** Read as a discriminator by several formats and
//! by no label search, so a writer inventing one changes the file with nothing
//! reporting it. The schema states the answer per list, which makes the
//! question two-sided: a disagreement is either a wrong declaration or a wrong
//! writer.
//!
//! **The element's labels.** Nothing guarded these until they caught a real
//! gap: the party stash is the one item list in the format that carries no
//! `ObjectId`, and its element schema was inherited by analogy from the lists
//! that do. A label our writer emits that no file at that path carries is the
//! same defect one level down from `validate gff`'s root-level column.
//!
//! # Why the writer and not only the schema
//!
//! A schema-only check answers "does the declaration match the corpus" and
//! stays green while the writer does something else entirely. Both halves here
//! compare against a real round trip: the view reads the file and writes it
//! back, and what comes out is what authoring would put on disk.
//!
//! # Every id verdict has to agree about what is checkable
//!
//! There are two verdicts per path and both can speak about ids: one compares
//! the declaration against the corpus, the other compares our own output. They
//! have to agree about whether an id is checkable at that path, or a single
//! divergence gets reported twice and counted twice.
//!
//! This has happened three times, once per id variant that is not a plain
//! constant. An unenforced id, a list nothing models, and any future variant
//! that says "no claim here" all leave the writer comparison with nothing to
//! say, so `writer_verdict` takes the declaration and stays quiet where the
//! schema verdict already spoke. A new verdict that reads ids belongs on the
//! same footing.
//!
//! # An invented default hides more than it misstates
//!
//! The element id used to fall through to `Positional` for a list nothing
//! models. One of the ten such paths disagreed with the corpus and reported
//! itself; another matched by accident and reported clean over a path with no
//! element schema behind it at all. When a default like that is replaced by a
//! real non-answer, the paths worth reading are the ones that *stop being
//! silent*, because a wrong default is least visible exactly where it happens
//! to be right.
//!
//! # Saves are a separate corpus
//!
//! The install ships no saved object form at all, so a list under a saved
//! creature, placeable or store is unreachable from it and reads as
//! declared-but-never-carried. `--saves` sweeps a directory of save folders
//! and reports them apart, since a save's provenance is not the install's and
//! folding the two would put one population behind one number.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rakata_core::ResourceType;
use rakata_extract::GameVfs;
use rakata_formats::gff::read_gff_from_bytes;
use rakata_formats::schema::{ElementId, Field, HasSchema, Omission, OmitWhen, Shape};
use rakata_formats::{Gff, GffStruct, GffValue};
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};
use rakata_save::inventory::Inv;
use rakata_save::MountedSave;

use crate::common::open_game;

/// Reads a container through a typed view and writes it back.
///
/// `None` when the view refuses the file, which takes it out of the population
/// rather than counting as a disagreement.
type RoundTrip = fn(&Gff) -> Option<Gff>;

/// Every list path a schema declares, with the id it says each element carries.
fn declared(
    parts: &[&'static [Field]],
    prefix: &str,
    out: &mut BTreeMap<String, ElementId>,
    filtered: &mut BTreeMap<String, &'static str>,
) {
    for field in parts.iter().flat_map(|part| part.iter()) {
        let path = if prefix.is_empty() {
            field.label.as_str().to_owned()
        } else {
            format!("{prefix}.{}", field.label.as_str())
        };
        match field.shape {
            Shape::Scalar(_) => {}
            Shape::Struct { fields } => declared(fields, &path, out, filtered),
            Shape::List {
                element,
                element_id,
                split,
            } => {
                out.insert(path.clone(), element_id);
                if let Some(Omission {
                    when: OmitWhen::Elements(why),
                    ..
                }) = field.omission
                {
                    filtered.insert(path.clone(), why);
                }
                declared(element, &path, out, filtered);
                // A split's arms are where GIT's saved forms keep their own
                // lists, so skipping them would leave every list under a
                // saved object looking undeclared.
                if let Some(split) = split {
                    declared(split.when_set, &path, out, filtered);
                    declared(split.when_clear, &path, out, filtered);
                }
            }
        }
    }
}

/// One side of a comparison: what a set of trees put on one list path.
#[derive(Default, Clone)]
struct Side {
    /// Non-empty lists seen at this path.
    lists: usize,
    /// Lists holding more than one element.
    ///
    /// The count that separates a fixed id of `0` from a positional one. A
    /// one-element list satisfies both readings, and most creature inventories
    /// hold one item, so a population without this figure cannot say whether
    /// the two answers were ever distinguishable.
    multi: usize,
    /// Elements seen at this path.
    elements: usize,
    /// Struct id to how many elements carried it.
    ids: BTreeMap<i32, usize>,
    /// Label to how many elements carried it.
    labels: BTreeMap<String, usize>,
}

impl Side {
    fn record(&mut self, elements: &[GffStruct]) {
        if elements.is_empty() {
            return;
        }
        self.lists += 1;
        if elements.len() > 1 {
            self.multi += 1;
        }
        self.elements += elements.len();
        for element in elements {
            *self.ids.entry(element.struct_id).or_default() += 1;
            for field in &element.fields {
                *self.labels.entry(field.label.to_string()).or_default() += 1;
            }
        }
    }

    /// Whether the ids here are exactly `0..n` for each list, which is what a
    /// positional writer produces and what no fixed id can imitate past a list
    /// of one.
    fn looks_positional(&self) -> bool {
        self.ids.len() > 1
            && self
                .ids
                .keys()
                .copied()
                .eq(0..i32::try_from(self.ids.len()).unwrap_or(0))
    }

    fn only_id(&self) -> Option<i32> {
        (self.ids.len() == 1).then(|| *self.ids.keys().next().expect("one key"))
    }
}

/// What one list path looked like in the files and in our own output.
#[derive(Default, Clone)]
struct PathObs {
    file: Side,
    emitted: Side,
}

fn observe(structure: &GffStruct, prefix: &str, out: &mut BTreeMap<String, PathObs>, side: bool) {
    for field in &structure.fields {
        let path = if prefix.is_empty() {
            field.label.as_str().to_owned()
        } else {
            format!("{prefix}.{}", field.label.as_str())
        };
        match &field.value {
            GffValue::Struct(inner) => observe(inner, &path, out, side),
            GffValue::List(items) => {
                let obs = out.entry(path.clone()).or_default();
                if side {
                    obs.file.record(items);
                } else {
                    obs.emitted.record(items);
                }
                for item in items {
                    observe(item, &path, out, side);
                }
            }
            _ => {}
        }
    }
}

/// The population behind one path's numbers, printed with every verdict.
fn population(obs: &PathObs) -> String {
    format!(
        "{} lists ({} multi-element), {} elements",
        obs.file.lists, obs.file.multi, obs.file.elements
    )
}

/// The declaration against the corpus.
fn schema_verdict(declared: Option<ElementId>, files: &Side) -> Option<String> {
    if files.ids.is_empty() {
        return None;
    }
    let only = files.only_id();
    match declared {
        None => Some(match only {
            Some(id) => format!("UNDECLARED  the corpus writes {id} throughout"),
            None if files.looks_positional() => {
                format!("UNDECLARED  the corpus writes 0..{}", files.ids.len() - 1)
            }
            None => format!(
                "UNDECLARED  the corpus writes {} distinct ids",
                files.ids.len()
            ),
        }),
        Some(ElementId::Fixed(want)) => match only {
            Some(id) if id == want => None,
            Some(id) => Some(format!(
                "DISAGREES   declared fixed {want}, corpus writes {id}"
            )),
            None if files.looks_positional() => Some(format!(
                "DISAGREES   declared fixed {want}, corpus writes 0..{}",
                files.ids.len() - 1
            )),
            None => Some(format!(
                "DISAGREES   declared fixed {want}, corpus writes {} distinct",
                files.ids.len()
            )),
        },
        Some(ElementId::Positional) => {
            if files.looks_positional() {
                None
            } else if files.multi == 0 {
                // Nothing here could have told the two apart, so it is a gap in
                // the population rather than agreement.
                Some("unattested  declared positional, and every list holds one element".to_owned())
            } else {
                Some(format!(
                    "DISAGREES   declared positional, corpus writes {:?} across {} \
                     multi-element lists",
                    files.ids.keys().collect::<Vec<_>>(),
                    files.multi
                ))
            }
        }
        Some(ElementId::Meaningful) => None,
        // The entry declares a label and models no element, so nothing here
        // writes one and there is no claim to check. Printed rather than
        // skipped: what the corpus puts there is the answer somebody would
        // need before this list could be modelled.
        Some(ElementId::Unexamined) => Some(format!(
            "no id        nothing is modelled here; the corpus writes {:?}",
            files.ids.keys().collect::<Vec<_>>()
        )),
        // Reported and not counted. Nothing in the engine tests this id, so a
        // corpus writing something else is the engine's own two writers
        // disagreeing rather than a defect. Failing on it is how a guard gets
        // ignored; going silent on it loses the fact that they disagree.
        Some(ElementId::Unenforced { writes, why }) => (only != Some(writes)).then(|| {
            format!(
                "unenforced  we write {writes}, the corpus writes {:?}; {why}",
                files.ids.keys().collect::<Vec<_>>()
            )
        }),
    }
}

/// Our own output against the corpus, which is what authoring would do.
fn writer_verdict(
    declared: Option<ElementId>,
    filtered: Option<&'static str>,
    obs: &PathObs,
) -> Vec<String> {
    let mut out = Vec::new();
    if obs.emitted.elements == 0 || obs.file.elements == 0 {
        return out;
    }
    // An unenforced id has already been reported with the reason nothing
    // checks it. Repeating it here would state the same fact a second time and
    // keep the guard failing on something the declaration says is fine.
    let checked = !matches!(declared, Some(ElementId::Unenforced { .. }));
    // A list whose writer drops elements produces a shorter one, so its ids
    // are a prefix of the corpus's by construction. Reported once, with the
    // reason, rather than counted as a disagreement.
    if let Some(why) = filtered {
        if obs.emitted.elements < obs.file.elements {
            out.push(format!(
                "filtered    we write {} elements of {}; {why}",
                obs.emitted.elements, obs.file.elements
            ));
            return out;
        }
    }
    // The id *set*, not how often each was seen. A round trip can emit a
    // different number of elements for reasons that have nothing to do with
    // ids, and comparing occurrence counts reports those as id disagreements.
    let carried: BTreeSet<i32> = obs.file.ids.keys().copied().collect();
    let written: BTreeSet<i32> = obs.emitted.ids.keys().copied().collect();
    if checked && carried != written {
        out.push(format!(
            "WRITER      ids: corpus {carried:?}, we emit {written:?}"
        ));
    }
    let invented: Vec<&String> = obs
        .emitted
        .labels
        .keys()
        .filter(|label| !obs.file.labels.contains_key(*label))
        .collect();
    if !invented.is_empty() {
        out.push(format!(
            "WRITER      labels we emit that no element carries: {invented:?}"
        ));
    }
    out
}

/// A view and the resource type its files are filed under.
struct Plan {
    name: &'static str,
    kind: ResourceType,
    want: BTreeMap<String, ElementId>,
    filtered: BTreeMap<String, &'static str>,
    round_trip: RoundTrip,
    obs: BTreeMap<String, PathObs>,
    files: usize,
}

fn plans() -> Vec<Plan> {
    let mut plans = Vec::new();
    macro_rules! plan {
        ($name:literal, $kind:expr, $view:ty) => {{
            let mut want = BTreeMap::new();
            let mut filtered = BTreeMap::new();
            declared(&[<$view>::schema()], "", &mut want, &mut filtered);
            plans.push(Plan {
                name: $name,
                kind: $kind,
                want,
                filtered,
                round_trip: |gff| <$view>::from_gff(gff).ok().map(|view| view.to_gff()),
                obs: BTreeMap::new(),
                files: 0,
            });
        }};
    }
    plan!("Are", ResourceType::Are, Are);
    plan!("Dlg", ResourceType::Dlg, Dlg);
    plan!("Fac", ResourceType::Fac, Fac);
    plan!("Ifo", ResourceType::Ifo, Ifo);
    plan!("Utc", ResourceType::Utc, Utc);
    plan!("Utd", ResourceType::Utd, Utd);
    plan!("Ute", ResourceType::Ute, Ute);
    plan!("Uti", ResourceType::Uti, Uti);
    plan!("Utm", ResourceType::Utm, Utm);
    plan!("Utp", ResourceType::Utp, Utp);
    plan!("Uts", ResourceType::Uts, Uts);
    plan!("Utt", ResourceType::Utt, Utt);
    plan!("Utw", ResourceType::Utw, Utw);
    plan!("Git", ResourceType::Git, Git);
    plans
}

/// The stash's own plan.
///
/// Filed under the generic resource type `0` and found by name, so it cannot
/// join the table above, and it exists in no install.
fn stash_plan() -> Plan {
    let mut want = BTreeMap::new();
    let mut filtered = BTreeMap::new();
    declared(&[Inv::schema()], "", &mut want, &mut filtered);
    Plan {
        name: "Inv",
        kind: ResourceType::Gff,
        want,
        filtered,
        round_trip: |gff| Some(Gff::new(*b"INV ", Inv::from_root(&gff.root).to_gff())),
        obs: BTreeMap::new(),
        files: 0,
    }
}

impl Plan {
    fn feed(&mut self, data: &[u8]) {
        let Ok(gff) = read_gff_from_bytes(data) else {
            return;
        };
        self.files += 1;
        observe(&gff.root, "", &mut self.obs, true);
        if let Some(written) = (self.round_trip)(&gff) {
            observe(&written.root, "", &mut self.obs, false);
        }
    }

    /// Prints the paths with something to say and returns the tally.
    ///
    /// Quiet paths are counted rather than listed. A view has up to forty list
    /// paths and a saved corpus reaches most of them, so printing every
    /// agreement buries the handful that do not.
    fn report(&self, count_undeclared: bool) -> Tally {
        let paths: BTreeSet<&String> = self.want.keys().chain(self.obs.keys()).collect();
        let mut tally = Tally::default();
        let mut body = Vec::new();
        let mut quiet = 0usize;
        let mut unreached = 0usize;

        for path in paths {
            let Some(obs) = self.obs.get(path).filter(|obs| obs.file.elements > 0) else {
                unreached += 1;
                continue;
            };
            let mut lines = Vec::new();
            let mut skip = false;
            if let Some(line) = schema_verdict(self.want.get(path).copied(), &obs.file) {
                // A saved form carries live runtime state no view models, so an
                // undeclared list there is the projection working rather than a
                // gap. Counted either way, printed only where it is a gap.
                skip = line.starts_with("UNDECLARED") && !count_undeclared;
                tally.count(&line, count_undeclared);
                lines.push(line);
            }
            if skip {
                quiet += 1;
                continue;
            }
            for line in writer_verdict(
                self.want.get(path).copied(),
                self.filtered.get(path).copied(),
                obs,
            ) {
                tally.count(&line, count_undeclared);
                lines.push(line);
            }
            if lines.is_empty() {
                quiet += 1;
                continue;
            }
            // One path, however many verdicts it printed. A path clearing one
            // of two id lines is not a path that got clean, and watching a line
            // total fall is how a survivor on the same path stayed hidden once.
            tally.noisy += 1;
            body.push(format!("  {path}: {}", population(obs)));
            for line in lines {
                body.push(format!("      {line}"));
            }
        }

        println!(
            "== {}: {} files, {quiet} paths agree, {unreached} unreached by this corpus",
            self.name, self.files
        );
        for line in body {
            println!("{line}");
        }
        tally
    }
}

/// What one corpus turned up, kept apart because the two mean different things.
#[derive(Default)]
struct Tally {
    /// Declarations or writer behaviour the corpus contradicts.
    disagreements: usize,
    /// Lists the corpus carries that no view declares.
    undeclared: usize,
    /// Paths where the population could not tell the two answers apart.
    unattested: usize,
    /// Paths where a corpus writes something else and nothing checks.
    unenforced: usize,
    /// Paths carrying elements this layer declares a label for and models
    /// nothing behind.
    unmodelled: usize,
    /// Paths whose writer drops elements on purpose.
    filtered: usize,
    /// Paths this printed, however many lines each took.
    ///
    /// A path can print two verdicts and both can be about ids, so counting
    /// lines answers "how much did this print" where the question is "how many
    /// subjects are not clean". Clearing one line and watching a line total
    /// fall is how a survivor on the same path stayed hidden once already.
    noisy: usize,
}

impl Tally {
    /// Files one verdict by its prefix.
    ///
    /// Both verdicts go through here. Classifying in one place and defaulting
    /// to a disagreement in the other is how a line that says the writer is
    /// behaving correctly came to be counted as a defect.
    fn count(&mut self, line: &str, count_undeclared: bool) {
        if line.starts_with("UNDECLARED") {
            self.undeclared += 1;
            if count_undeclared {
                self.disagreements += 1;
            }
        } else if line.starts_with("unenforced") {
            self.unenforced += 1;
        } else if line.starts_with("no id") {
            self.unmodelled += 1;
        } else if line.starts_with("filtered") {
            self.filtered += 1;
        } else if line.starts_with("unattested") {
            self.unattested += 1;
        } else {
            self.disagreements += 1;
        }
    }

    fn add(&mut self, other: Tally) {
        self.disagreements += other.disagreements;
        self.undeclared += other.undeclared;
        self.unattested += other.unattested;
        self.unenforced += other.unenforced;
        self.unmodelled += other.unmodelled;
        self.filtered += other.filtered;
        self.noisy += other.noisy;
    }
}

/// Walks the install, and a directory of saves when one is given.
pub fn run(game_dir: &Path, saves_dir: Option<&Path>) {
    let vfs = open_game(game_dir);
    let mut install = plans();
    for plan in &mut install {
        let kind = plan.kind;
        let mut bytes = Vec::new();
        vfs.for_each_resource_copy(kind, |_r, data, _o| bytes.push(data.to_vec()))
            .unwrap_or_default();
        for data in &bytes {
            plan.feed(data);
        }
    }

    println!("### install corpus: {}", game_dir.display());
    let mut tally = Tally::default();
    for plan in &install {
        // The install ships authored content only, all of which a view models,
        // so a list it carries and no view declares is a real gap.
        tally.add(plan.report(true));
    }
    println!(
        "\n  install: {} paths reported -- {} disagreements, {} undeclared, \
         {} unattested, {} unenforced, {} unmodelled, {} filtered",
        tally.noisy,
        tally.disagreements,
        tally.undeclared,
        tally.unattested,
        tally.unenforced,
        tally.unmodelled,
        tally.filtered
    );

    let install_files: usize = install.iter().map(|plan| plan.files).sum();

    let mut swept_saves = 0usize;
    match saves_dir {
        None => println!(
            "\n### saves: not swept. The install ships no saved object form, so every \
             list under one is unreached above. Pass --saves <dir> to include them."
        ),
        Some(dir) => {
            let (saves, mounted) = run_saves(dir);
            tally.add(saves);
            swept_saves = mounted;
        }
    }

    println!(
        "\npaths reported: {}   of which disagreements: {}",
        tally.noisy, tally.disagreements
    );

    // Arrival, not agreement. A run that reached no file prints a clean table
    // for the same reason a run that reached everything and found nothing
    // does, and the two have to be told apart from outside.
    if install_files == 0 {
        eprintln!("error: read no GFF out of the install, so nothing above was compared");
        std::process::exit(1);
    }
    if saves_dir.is_some() && swept_saves == 0 {
        eprintln!(
            "error: --saves was given and no save mounted, so the saved forms \
                   were not compared"
        );
        std::process::exit(1);
    }
}

/// Sweeps `<dir>/*/SAVEGAME.sav`, reported as its own corpus.
fn run_saves(dir: &Path) -> (Tally, usize) {
    let mut plans = plans();
    let mut stash = stash_plan();
    let mut folders = 0usize;
    let mut mounted = 0usize;
    let mut modules = 0usize;

    let Ok(entries) = std::fs::read_dir(dir) else {
        println!("\n### saves: `{}` could not be read", dir.display());
        return (Tally::default(), 0);
    };
    let mut folder_paths: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    folder_paths.sort();

    for folder in &folder_paths {
        folders += 1;
        // A folder that will not mount is counted and skipped: a save backup is
        // a directory rather than a curated set, and one damaged archive should
        // not cost the rest.
        let Ok(save) = MountedSave::open(folder, GameVfs::new()) else {
            continue;
        };
        mounted += 1;

        let archive = save.archive().archive();
        for (at, entry) in archive.entries().iter().enumerate() {
            if !entry.resref.to_string().eq_ignore_ascii_case("INVENTORY") {
                continue;
            }
            if let Ok(bytes) = archive.read_entry(at) {
                stash.feed(&bytes);
            }
        }

        let visited: Vec<_> = save.modules().copied().collect();
        for module in visited {
            let Some(saved) = save.module(&module) else {
                continue;
            };
            modules += 1;
            let index = saved.index();
            for (at, entry) in index.entries().iter().enumerate() {
                let Some(plan) = plans
                    .iter_mut()
                    .find(|plan| entry.resource_type == plan.kind.into())
                else {
                    continue;
                };
                if let Ok(bytes) = index.read_entry(at) {
                    plan.feed(&bytes);
                }
            }
        }
    }

    println!(
        "\n### saves corpus: {}\n    {folders} folders, {mounted} mounted, \
         {modules} module archives",
        dir.display()
    );
    if mounted == 0 {
        println!(
            "    nothing mounted, so every result below is empty by arrival rather than \
                  by agreement"
        );
    }
    let mut tally = Tally::default();
    for plan in plans.iter().chain(std::iter::once(&stash)) {
        if plan.files > 0 {
            tally.add(plan.report(false));
        }
    }
    println!(
        "\n  saves: {} paths reported -- {} disagreements, {} undeclared, \
         {} unattested, {} unenforced, {} unmodelled, {} filtered",
        tally.noisy,
        tally.disagreements,
        tally.undeclared,
        tally.unattested,
        tally.unenforced,
        tally.unmodelled,
        tally.filtered
    );
    println!(
        "    undeclared is an observation here rather than a gap: a saved form carries \n\
         \x20   live runtime state (event queues, effect stacks, action lists) that no view \n\
         \x20   models on purpose."
    );
    (tally, mounted)
}
