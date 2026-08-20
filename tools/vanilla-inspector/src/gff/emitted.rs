//! `validate emitted`: hash what each view writes, for diffing across a change.
//!
//! ```text
//! vanilla-inspector validate emitted --view Uti > before.txt
//! # ... migrate the view ...
//! vanilla-inspector validate emitted --view Uti > after.txt
//! diff before.txt after.txt
//! ```
//!
//! # Why a hash and not a comparison
//!
//! [`crate::gff::corpus`] already compares a view's output against the bytes
//! the engine wrote, and answers "is this view faithful to the format". This
//! answers a narrower question: **did a change to the view alter what it
//! emits**. That needs no notion of correct, only of same, so the output is
//! one line per resource and a diff does the work.
//!
//! It exists because the test suite cannot answer it. The readers accept
//! every integer encoding that can hold a value, by design, so a writer
//! emitting the wrong one still round-trips through its own reader: making
//! the view macro write an `Int32` for an `i16` field left the round trip
//! green. Anywhere a round trip is the only check, the tolerance of the
//! reader is the size of the hole.
//!
//! # What a dirty line means
//!
//! A changed hash is a finding rather than a failure. A migration that moves
//! a reader's fallback into a declaration unchanged leaves every hash alone;
//! one that improves the fallback on the way past does not, and that is worth
//! seeing rather than absorbing. A view whose old writer had a defect the
//! change fixes is a real case and belongs in the report with its reason.
//!
//! A resource the view cannot read is reported as `unreadable` rather than
//! skipped, so a change that breaks parsing shows up as a diff instead of as
//! a quietly shorter file.
//!
//! # A clean diff says less than it looks like
//!
//! This can only see a fallback that some input actually fires. Where every
//! file in the corpus carries a label, the view's absent-value for it is
//! never reached, so changing that value changes no byte here: moving `Uti`'s
//! `StackSize` fallback from `1` to `2` leaves the whole run identical.
//!
//! So the run reports its own coverage. Per view it counts the schema paths
//! omitted by at least one input, where a wrong fallback would show, against
//! those omitted by none, where it would not. Reading a clean diff as
//! "behaviour preserved" without that denominator is the mistake this
//! command would otherwise invite.
//!
//! # What we emit, against what the corpus carries
//!
//! The coverage report tallies the labels each input carries. The same tally
//! over what `to_gff()` produces answers the omit-rule question in its
//! general form: **which labels do we write that no vanilla file carries.**
//! That is one computation on each side of the same bytes, and every
//! migrated view wants it asked, so it lives here rather than in a one-off.
//!
//! A path we emit and the corpus never carries is a candidate for an
//! omission, not a defect on its own: a field the engine omits at its
//! default and we write at that default diverges structurally from every
//! shipped file while loading identically. Whether it should be omitted is
//! the entry's business, and this only says which paths are in that position.
//!
//! # One row per distinct content, not per resref
//!
//! The walk visits every copy, and a resref present in several containers is
//! visited once per container. Those copies are not always the same bytes:
//! 39 of the 810 `UTI` resrefs in the vanilla install have copies that
//! differ, `g_i_datapad002` in seven ways. Keying rows by resref alone would
//! drop all but one of them, and which one survived would depend on the
//! order a parallel walk happened to finish in. Rows are keyed by the
//! resref together with a hash of the bytes read, so every distinct input
//! gets a row and the output does not depend on scheduling.

use std::collections::BTreeMap;
use std::path::Path;

use rakata_core::{ResRef, ResourceType};
use rakata_formats::gff_schema::{walk, GffSchema, SchemaEntry};
use rakata_formats::{read_gff_from_bytes, write_gff_to_vec, Gff, GffStruct, GffValue};
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

use crate::common::{make_corpus, open_game};

/// FNV-1a, written out rather than pulled in.
///
/// The hash only has to be stable between two runs on one machine, so the
/// bar is "no dependency and no surprises" rather than any collision
/// property. Spelled here so a future toolchain cannot change it underneath
/// a differential the way a std hasher could.
fn fnv1a(bytes: &[u8]) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    bytes.iter().fold(OFFSET, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(PRIME)
    })
}

/// Per-label presence across the corpus, for the coverage report.
type Presence = BTreeMap<String, usize>;

/// Counts every label a struct carries, one level into each list.
///
/// Paths are spelled the way [`SchemaEntry::path_string`] spells them, so the
/// two can be joined without a second notion of what a path is.
fn tally_labels(structure: &GffStruct, prefix: &str, out: &mut Presence) {
    for field in &structure.fields {
        let path = if prefix.is_empty() {
            field.label.as_str().to_owned()
        } else {
            format!("{prefix}.{}", field.label)
        };
        *out.entry(path.clone()).or_default() += 1;
        match &field.value {
            GffValue::Struct(inner) => tally_labels(inner, &path, out),
            GffValue::List(items) => {
                for item in items {
                    // One tick per element, so a leaf under this list has a
                    // denominator of elements rather than of files. A list
                    // present in every file but empty in all of them has to
                    // read as no chances, not as one per file.
                    *out.entry(format!("{path}[]")).or_default() += 1;
                    tally_labels(item, &path, out);
                }
            }
            _ => {}
        }
    }
}

/// What one resource contributed.
enum Outcome {
    /// The view read it and this is the hash of what it wrote back.
    Emitted(u64),
    /// The view could not read it, or the result could not be serialised.
    Failed(&'static str),
}

/// Runs one view over every resource of its type.
fn hash_view<T, V, R, W>(
    corpus: &crate::common::Corpus<'_>,
    view: &str,
    kind: ResourceType,
    read: R,
    write: W,
) where
    R: Fn(&Gff) -> Option<T> + Send + Sync,
    W: Fn(&T) -> Gff + Send + Sync,
    T: Send,
    V: GffSchema,
{
    // Collected rather than printed as they arrive: the walk is parallel, and
    // a differential that depends on scheduling order is not a differential.
    let hashed = corpus.for_each(
        kind,
        || {
            (
                BTreeMap::<(ResRef, u64), Outcome>::new(),
                Presence::new(),
                Presence::new(),
                0usize,
            )
        },
        |resref, bytes| {
            let source = fnv1a(bytes);
            let mut labels = Presence::new();
            let mut written = Presence::new();
            let outcome = match read_gff_from_bytes(bytes) {
                Ok(gff) => {
                    tally_labels(&gff.root, "", &mut labels);
                    match read(&gff) {
                        Some(view) => {
                            let produced = write(&view);
                            tally_labels(&produced.root, "", &mut written);
                            match write_gff_to_vec(&produced) {
                                Ok(emitted) => Outcome::Emitted(fnv1a(&emitted)),
                                Err(_) => Outcome::Failed("unwritable"),
                            }
                        }
                        None => Outcome::Failed("unreadable"),
                    }
                }
                Err(_) => Outcome::Failed("unparseable"),
            };
            ((*resref, source), outcome, labels, written)
        },
        |(mut acc, mut presence, mut emitted, inputs), (key, outcome, labels, written)| {
            acc.insert(key, outcome);
            for (label, n) in labels {
                *presence.entry(label).or_default() += n;
            }
            for (label, n) in written {
                *emitted.entry(label).or_default() += n;
            }
            (acc, presence, emitted, inputs + 1)
        },
    );

    match hashed {
        Ok((hashed, presence, emitted, inputs)) => {
            for ((resref, source), outcome) in &hashed {
                match outcome {
                    Outcome::Emitted(hash) => {
                        println!("{view}\t{resref}\t{source:016x}\t{hash:016x}");
                    }
                    Outcome::Failed(why) => println!("{view}\t{resref}\t{source:016x}\t{why}"),
                }
            }
            // On its own line and after the rows, so a truncated run is
            // visible as a missing total rather than as a short list.
            println!("{view}\t# distinct contents {}", hashed.len());
            report_coverage::<V>(view, &presence, inputs);
            report_written_but_uncarried::<V>(view, &presence, &emitted);
        }
        Err(error) => {
            // Printed to stdout so it lands in the diffed artefact. A walk
            // that failed halfway would otherwise read as a clean removal.
            println!("{view}\t# walk failed: {error}");
        }
    }
}

/// Names every path this view writes that no input carried.
///
/// The omit-rule question in general form. A path here loads identically to
/// one the engine omits and differs structurally from every shipped file, so
/// it is a candidate for an omission rather than a defect on its own.
///
/// Scope is stated in the output because the answer is only as wide as the
/// corpus: a label absent from this install but present in a save would not
/// appear, and this walks the install alone.
fn report_written_but_uncarried<V: GffSchema>(view: &str, carried: &Presence, emitted: &Presence) {
    let mut found = 0;
    for entry in walk(V::schema()) {
        let path = entry.path_string();
        let we_write = emitted.get(&path).copied().unwrap_or(0);
        let corpus_has = carried.get(&path).copied().unwrap_or(0);
        if we_write > 0 && corpus_has == 0 {
            found += 1;
            println!("{view}\t# we write, corpus never carries: {path} ({we_write}x)");
        }
    }
    println!("{view}\t# written but uncarried, over this install: {found}");
}

/// Says how much of the view's absent-value surface the run actually reached.
///
/// A path no input omits has a fallback no input fires, so a change to it
/// moves no byte above. Naming that population beside the result is the
/// difference between "nothing changed" and "nothing that could change did".
fn report_coverage<V: GffSchema>(view: &str, presence: &Presence, inputs: usize) {
    let mut exercised = 0;
    let mut invisible: Vec<String> = Vec::new();

    for entry in walk(V::schema()) {
        let path = entry.path_string();
        // A leaf under a list has as many chances to appear as there are
        // elements, so the denominator is that label's parent count rather
        // than the file count.
        let denominator = parent_count(&entry, presence, inputs);
        let present = presence.get(&path).copied().unwrap_or(0);
        if denominator > present {
            exercised += 1;
        } else {
            invisible.push(path);
        }
    }

    println!(
        "{view}\t# fallback exercised by some input: {exercised}, by none: {}",
        invisible.len()
    );
    for path in invisible {
        println!("{view}\t# fallback invisible here: {path}");
    }

    // A nested path no input carries, whose absent-value is an audited
    // constant, is one this view writes into every file where vanilla writes
    // it into none. The omit opt-in could not reach these until it moved onto
    // the entry: the table it lived in was keyed by view and label, so it was
    // structurally flat and had nowhere to put a path.
    for entry in walk(V::schema()) {
        if entry.depth() < 2 || entry.field.absent.value().is_none() {
            continue;
        }
        // A path whose holder never occurs is trivially absent, which says
        // nothing about the label. Only a label its own holder carries and it
        // does not is evidence of anything.
        let holder = parent_count(&entry, presence, inputs);
        if holder > 0 && presence.get(&entry.path_string()).copied().unwrap_or(0) == 0 {
            println!(
                "{view}\t# nested, audited, holder carried {holder}x, label never: {}",
                entry.path_string()
            );
        }
    }
}

/// How many chances a path had to appear: its holder's count, or the input
/// count at the root.
fn parent_count(entry: &SchemaEntry, presence: &Presence, inputs: usize) -> usize {
    let path = entry.path_string();
    let Some((parent, _)) = path.rsplit_once('.') else {
        return inputs;
    };
    // A list holder counts elements; a struct holder counts itself.
    presence
        .get(&format!("{parent}[]"))
        .or_else(|| presence.get(parent))
        .copied()
        .unwrap_or(0)
}

/// Hashes what one view, or every view, emits across the install.
pub fn run(game_dir: &Path, view: Option<&str>, threads: Option<usize>) {
    let game = open_game(game_dir);
    let corpus = make_corpus(&game, threads);
    let mut matched = false;

    // Named rather than derived, for the same reason `validate gff` names
    // them: which view reads which resource type is this tool's knowledge.
    macro_rules! views {
        ($(($name:literal, $kind:expr, $t:ty)),* $(,)?) => {$(
            if view.is_none_or(|w| w == $name) {
                matched = true;
                hash_view::<_, $t, _, _>(
                    &corpus, $name, $kind,
                    |gff| <$t>::from_gff(gff).ok(),
                    <$t>::to_gff,
                );
            }
        )*};
    }
    views!(
        ("Are", ResourceType::Are, Are),
        ("Dlg", ResourceType::Dlg, Dlg),
        ("Fac", ResourceType::Fac, Fac),
        ("Git", ResourceType::Git, Git),
        ("Ifo", ResourceType::Ifo, Ifo),
        ("Utc", ResourceType::Utc, Utc),
        ("Utd", ResourceType::Utd, Utd),
        ("Ute", ResourceType::Ute, Ute),
        ("Uti", ResourceType::Uti, Uti),
        ("Utm", ResourceType::Utm, Utm),
        ("Utp", ResourceType::Utp, Utp),
        ("Uts", ResourceType::Uts, Uts),
        ("Utt", ResourceType::Utt, Utt),
        ("Utw", ResourceType::Utw, Utw),
    );

    if !matched {
        eprintln!("no view named {:?}", view.unwrap_or_default());
        std::process::exit(2);
    }
}
