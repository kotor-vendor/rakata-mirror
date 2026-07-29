//! Whole typed views against real engine output from the save corpus.
//!
//! The symmetry guard in `rakata-generics` proves a view writes back what it
//! read. It cannot prove the label or the type was right, because a view that
//! reads and writes the same wrong label round-trips perfectly. Only real
//! engine bytes settle that, which is what this file is for.
//!
//! ## Which views this can cover, and which it cannot
//!
//! The committed saves carry `UTC`, `FAC`, `ARE`, `IFO` and `GIT` resources
//! and nothing else. `Fac` and `Git` already have their own corpus files, so
//! the three added here are `Utc`, `Are` and `Ifo`.
//!
//! The nine remaining views (`Dlg`, `Ute`, `Uti`, `Utd`, `Utm`, `Utp`, `Uts`,
//! `Utt`, `Utw`) have no real engine output in the repository at all. The
//! single-file fixtures under `fixtures/` are synthetic, and a synthetic
//! fixture cannot serve as ground truth here because it encodes the same
//! assumptions as the code under test. Covering those nine needs blueprint
//! fixtures that do not exist yet, not a cleverer test.

use rakata::core::{ResRef, ResourceType};
use rakata::extract::SaveSource;
use rakata::formats::gff_compare::value_differences;
use rakata::formats::{read_gff_from_bytes, Gff};
use rakata::generics::{Are, Ifo, Utc};

const SAVES: &[&str] = &[
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/saves/000007 - Game6/SAVEGAME.sav"
    ),
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/saves/000008 - Game7/SAVEGAME.sav"
    ),
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/saves/000000 - QUICKSAVE/SAVEGAME.sav"
    ),
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/saves/000001 - AUTOSAVE/SAVEGAME.sav"
    ),
];

/// Every resource of one type sitting directly in the save archives.
fn flat_resources(kind: ResourceType) -> Vec<(String, Gff)> {
    let mut out = Vec::new();
    for path in SAVES {
        let save = SaveSource::open(path).expect("fixture save mounts");
        let refs: Vec<ResRef> = save
            .archive()
            .entries()
            .iter()
            .filter(|entry| entry.resource_type == kind.into())
            .map(|entry| entry.resref)
            .collect();
        for resref in refs {
            let Ok(Some(bytes)) = save.resolve(&resref, kind.into()) else {
                continue;
            };
            out.push((
                format!("{path}:{resref}"),
                read_gff_from_bytes(&bytes).expect("engine output parses"),
            ));
        }
    }
    out
}

/// Every resource of one type inside the saves' per-module archives.
fn module_resources(kind: ResourceType) -> Vec<(String, Gff)> {
    let mut out = Vec::new();
    for path in SAVES {
        let save = SaveSource::open(path).expect("fixture save mounts");
        let modules: Vec<ResRef> = save.modules().copied().collect();
        for module in modules {
            let nested = save.module(&module).expect("module was enumerated");
            // The ARE and GIT inside a saved module are named after the area,
            // which is not derivable from the module name.
            let refs: Vec<ResRef> = nested
                .entries()
                .iter()
                .filter(|entry| entry.resource_type == kind.into())
                .map(|entry| entry.resref)
                .collect();
            for resref in refs {
                let Ok(Some(bytes)) = nested.resolve(&resref, kind.into()) else {
                    continue;
                };
                out.push((
                    format!("{module}/{resref}"),
                    read_gff_from_bytes(&bytes).expect("engine output parses"),
                ));
            }
        }
    }
    out
}

/// Compares every scalar a view writes against the value the engine wrote
/// under the same label, for every file in the set.
///
/// The comparison itself is [`value_differences`], shared with
/// `vanilla-inspector` so the tool's verdict and this one cannot drift apart.
///
/// The invented-label half of the check is deliberately not run here. These
/// are blueprint views and the committed corpus is savegame-sourced, so they
/// legitimately write fields a save never carries (`TemplateResRef`,
/// `PaletteID`, `Comment`). That is a property of this corpus rather than of
/// these views: point the same check at a real install and it becomes
/// meaningful. `saved_git_objects_fixture` runs it, because there the corpus
/// and the views agree on the resource form.
fn assert_faithful<T, R, W>(kind: &str, files: &[(String, Gff)], minimum: usize, read: R, write: W)
where
    R: Fn(&Gff) -> T,
    W: Fn(&T) -> Gff,
    T: PartialEq + std::fmt::Debug,
{
    assert!(
        files.len() >= minimum,
        "{kind}: expected at least {minimum} files in the corpus, got {}",
        files.len()
    );

    for (label, original) in files {
        let parsed = read(original);
        let rewritten = write(&parsed);

        assert_eq!(
            read(&rewritten),
            parsed,
            "{label}: {kind} changed across a round-trip"
        );

        let differences = value_differences(&original.root, &rewritten.root);
        assert!(
            differences.is_empty(),
            "{label}: {kind} changed values on write: {differences:?}"
        );
    }
}

#[test]
fn saved_creatures_match_the_engines_own_fields() {
    // The party-member snapshots the save keeps outside any module.
    let files = flat_resources(ResourceType::Utc);
    assert_faithful(
        "Utc",
        &files,
        12,
        |gff| Utc::from_gff(gff).expect("parses"),
        Utc::to_gff,
    );
}

#[test]
fn saved_areas_match_the_engines_own_fields() {
    let files = module_resources(ResourceType::Are);
    assert_faithful(
        "Are",
        &files,
        12,
        |gff| Are::from_gff(gff).expect("parses"),
        Are::to_gff,
    );
}

#[test]
fn saved_module_info_matches_the_engines_own_fields() {
    let files = module_resources(ResourceType::Ifo);
    assert_faithful(
        "Ifo",
        &files,
        12,
        |gff| Ifo::from_gff(gff).expect("parses"),
        Ifo::to_gff,
    );
}

#[test]
fn the_corpus_covers_only_the_views_it_claims_to() {
    // If a future fixture adds a blueprint resource, these views become
    // corpus-testable and this test is the prompt to write the guard rather
    // than leaving the new coverage unused.
    for kind in [
        ResourceType::Uti,
        ResourceType::Utd,
        ResourceType::Utp,
        ResourceType::Utt,
        ResourceType::Uts,
        ResourceType::Utm,
        ResourceType::Utw,
        ResourceType::Ute,
        ResourceType::Dlg,
    ] {
        assert!(
            flat_resources(kind).is_empty() && module_resources(kind).is_empty(),
            "{kind:?} now appears in the save corpus; it can finally get a corpus guard"
        );
    }
}
