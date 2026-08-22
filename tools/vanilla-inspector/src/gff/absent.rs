//! `survey absent`: which unexamined absent-defaults actually fire.
//!
//! An entry marked `Unexamined` is a value nobody has checked. That only
//! matters where the fallback runs: a label present in every file the engine
//! ships never reaches its default, so the entry is latent and the audit can
//! close over it. This walks both corpora and splits the unexamined set into
//! the two, which is the close condition for the absent-default audit rather
//! than a progress report.
//!
//! It also reports the `Unanswered` entries that fire. Those are terminal
//! states, so they do not block a close, but a fallback that runs on real
//! files whose value no page states is the danger list: we do not know what
//! we are producing and it happens often.
//!
//! Four outcomes per entry, and the last two are why this cannot be a single
//! number. A path the corpus never reached says nothing either way, and
//! reporting it as a zero firing rate would read as evidence the fallback is
//! safe. A path no typed view carries is unanswerable for a different reason
//! again: the corpus may hit it constantly, but nothing downstream can observe
//! what the engine substituted, because there is no field to observe it
//! through.

use std::collections::HashMap;
use std::path::Path;

use rakata_core::{ResRef, ResourceType};
use rakata_formats::gff_compare::{AbsenceCensus, SchemaShape};
use rakata_formats::gff_schema::{walk, AbsentDefault, GffSchema};
use rakata_formats::{read_gff_from_bytes, GffStruct};
use rakata_generics::coverage;
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt};

use crate::common::{make_corpus, open_game};

/// One unaudited entry that fires, with where it was measured.
struct Firing {
    view: &'static str,
    path: String,
    absent: usize,
    occasions: usize,
    corpus: &'static str,
}

/// What one view's unexamined and unanswered entries came to.
#[derive(Default)]
struct Tally {
    live: usize,
    latent: usize,
    unreached: usize,
    unmodelled: usize,
}

/// Sweep both corpora and report which unaudited fallbacks run.
pub fn run(game_dir: &Path, saves_dir: Option<&Path>, threads: Option<usize>) {
    let saved = saves_dir.map(sweep_saves).unwrap_or_default();
    let game = open_game(game_dir);
    let corpus = make_corpus(&game, threads);

    let mut unexamined: Vec<Firing> = Vec::new();
    let mut unanswered: Vec<Firing> = Vec::new();
    let mut tallies: Vec<(&'static str, Tally, Tally)> = Vec::new();
    // Named rather than counted. A path no corpus reaches is a different
    // residual from one audited off a page that no corpus can verify, and a
    // bare count invites the two being read as one.
    let mut unreached: Vec<String> = Vec::new();

    macro_rules! sweep {
        ($($view:ty => $kind:ident),+ $(,)?) => {
            $({
                let name = stringify!($view);
                let installed = sweep_install(&corpus, ResourceType::$kind);
                let from_save = saved.get(&ResourceType::$kind);
                let (a, b) = classify::<$view>(
                    name, &installed, from_save, &mut unexamined, &mut unanswered,
                    &mut unreached);
                tallies.push((name, a, b));
            })+
        };
    }

    // Utw is gone from this list because its schema is no longer a
    // `FieldSchema`, not because it has nothing to report. This command has
    // not moved to the new vocabulary yet, so the sweep names what it covered
    // rather than reading as though it covered the views.
    sweep!(
        Are => Are, Dlg => Dlg, Fac => Fac, Git => Git, Ifo => Ifo, Utc => Utc,
        Utd => Utd, Ute => Ute, Uti => Uti, Utm => Utm, Utp => Utp, Uts => Uts,
        Utt => Utt,
    );

    println!(
        "Swept: {}",
        tallies
            .iter()
            .map(|(name, _, _)| *name)
            .collect::<Vec<_>>()
            .join(", ")
    );

    report("Unexamined", &tallies, |t| &t.1, &unexamined);
    report("Unanswered", &tallies, |t| &t.2, &unanswered);

    println!(
        "\nUnaudited and reached by neither corpus: {}",
        unreached.len()
    );
    unreached.sort();
    for path in &unreached {
        println!("  {path}");
    }
}

/// Splits a view's unaudited entries by whether their fallback runs.
///
/// Dead entries are dropped: a value nothing reads cannot matter however often
/// the fallback executes, so counting them would put permanent false alarms at
/// the head of the list.
///
/// So are the paths no typed view carries, per
/// [`coverage::NOT_CARRIED`]. What the
/// engine substitutes for an absent field cannot reach a caller through a
/// field the view has no slot for, so an entry there is unanswerable and
/// harmless in the same breath. That list is a declaration kept honest by the
/// reader-defaults guard rather than something recomputed here, because two
/// definitions of "the view models this" would eventually disagree and the
/// disagreement would look like a change in the audit.
fn classify<T: GffSchema>(
    view: &'static str,
    installed: &AbsenceCensus,
    saved: Option<&AbsenceCensus>,
    unexamined: &mut Vec<Firing>,
    unanswered: &mut Vec<Firing>,
    unreached: &mut Vec<String>,
) -> (Tally, Tally) {
    let (mut ux, mut ua) = (Tally::default(), Tally::default());
    // `UseTemplates` is the only field that picks between two readings of a
    // whole file. `Mod_IsSaveGame` is the next candidate if `Ifo` grows a
    // saved form.
    let shape = if T::schema().iter().any(|f| f.label == "UseTemplates") {
        SchemaShape::Union
    } else {
        SchemaShape::SingleForm
    };

    for entry in walk(T::schema()) {
        if entry.field.life.is_dead() {
            continue;
        }
        let (bucket, tally) = match entry.field.absent {
            AbsentDefault::Unexamined(_) => (&mut *unexamined, &mut ux),
            AbsentDefault::Unanswered(..) => (&mut *unanswered, &mut ua),
            _ => continue,
        };
        // Counted rather than skipped. A filter that removes rows without
        // saying so turns into a coverage claim the moment somebody reads the
        // live figure as "everything that matters".
        if !coverage::carries(view, &entry.path) {
            tally.unmodelled += 1;
            continue;
        }

        let path = entry.path.as_slice();
        let install_rate = installed.firing_rate(path, shape);
        let save_rate = saved.and_then(|census| census.firing_rate(path, shape));

        let firing = [("install", install_rate), ("save", save_rate)]
            .into_iter()
            .filter_map(|(corpus, rate)| rate.map(|r| (corpus, r)))
            .filter(|(_, rate)| rate.absent() > 0)
            .max_by_key(|(_, rate)| rate.absent());

        match firing {
            Some((corpus, rate)) => {
                tally.live += 1;
                bucket.push(Firing {
                    view,
                    path: entry.path_string(),
                    absent: rate.absent(),
                    occasions: rate.occasions,
                    corpus,
                });
            }
            None if installed.rate(path).is_some()
                || saved.and_then(|c| c.rate(path)).is_some() =>
            {
                tally.latent += 1;
            }
            None => {
                tally.unreached += 1;
                unreached.push(format!("{view}.{}", entry.path_string()));
            }
        }
    }

    (ux, ua)
}

/// Folds every resource of one type in the install into a census.
fn sweep_install(corpus: &crate::common::Corpus<'_>, kind: ResourceType) -> AbsenceCensus {
    corpus
        .for_each(
            kind,
            AbsenceCensus::new,
            |_resref: &ResRef, data: &[u8]| read_gff_from_bytes(data).ok().map(|gff| gff.root),
            |mut census: AbsenceCensus, parsed: Option<GffStruct>| {
                if let Some(root) = parsed {
                    census.observe(&root);
                }
                census
            },
        )
        .unwrap_or_default()
}

/// Folds every GFF a save carries, keyed by resource type.
fn sweep_saves(saves_dir: &Path) -> HashMap<ResourceType, AbsenceCensus> {
    let mut out: HashMap<ResourceType, AbsenceCensus> = HashMap::new();
    crate::save::gffs::for_each(saves_dir, None, |kind, bytes| {
        if let Ok(gff) = read_gff_from_bytes(bytes) {
            out.entry(kind).or_default().observe(&gff.root);
        }
    });
    out
}

/// Prints one bucket's tallies and its firing entries.
fn report(
    label: &str,
    tallies: &[(&'static str, Tally, Tally)],
    pick: impl for<'a> Fn(&'a (&'static str, Tally, Tally)) -> &'a Tally,
    firing: &[Firing],
) {
    let (mut live, mut latent, mut unreached, mut unmodelled) = (0, 0, 0, 0);
    for row in tallies {
        let t = pick(row);
        live += t.live;
        latent += t.latent;
        unreached += t.unreached;
        unmodelled += t.unmodelled;
    }

    println!(
        "\n{label}: {live} live, {latent} latent, {unreached} unreached by either corpus, \
         {unmodelled} on paths no view carries"
    );
    if live == 0 {
        return;
    }
    println!(
        "  {:<6} {:>18}  {:<8} path",
        "view", "absent/occasions", "corpus"
    );
    let mut rows: Vec<&Firing> = firing.iter().collect();
    rows.sort_by(|a, b| b.absent.cmp(&a.absent).then(a.path.cmp(&b.path)));
    for row in rows {
        println!(
            "  {:<6} {:>8}/{:<9} {:<8} {}",
            row.view, row.absent, row.occasions, row.corpus, row.path
        );
    }
}
