//! `Fac` against real engine-written faction tables.
//!
//! Every committed save carries a `REPUTE` resource the engine wrote itself,
//! so the typed view can be checked against real output rather than against a
//! fixture we generated from the same assumptions it encodes.
//!
//! This lives in the facade because it spans two crates: `rakata-extract`
//! mounts the save, `rakata-generics` parses what comes out. Neither owns the
//! test, and putting it in either one would mean that crate depending on the
//! other just to run its tests.

use rakata::core::{ResRef, ResourceType};
use rakata::extract::SaveSource;
use rakata::generics::{author_fac_to_vec, read_fac_from_bytes, Fac, FacReaction};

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

/// Pulls the faction table out of one save.
fn faction_table(path: &str) -> Fac {
    let save = SaveSource::open(path).expect("fixture save mounts");
    let bytes = save
        .resolve(
            &ResRef::new("repute").expect("valid resref"),
            ResourceType::Fac.into(),
        )
        .expect("faction table is readable")
        .expect("every save carries a faction table");
    read_fac_from_bytes(&bytes).expect("engine-written faction table parses")
}

#[test]
fn every_fixture_save_carries_a_parsable_faction_table() {
    for path in SAVES {
        let fac = faction_table(path);

        assert!(
            !fac.factions.is_empty(),
            "{path} produced an empty faction roster"
        );
        assert!(
            !fac.reputations.is_empty(),
            "{path} produced an empty reputation list"
        );
    }
}

#[test]
fn stored_standings_are_all_within_the_engines_range() {
    for path in SAVES {
        let fac = faction_table(path);

        for entry in &fac.reputations {
            assert!(
                entry.standing <= 100,
                "{path}: standing {} is outside 0-100",
                entry.standing
            );
        }
    }
}

#[test]
fn the_table_is_stored_sparsely() {
    // The writer emits an entry only for pairs that differ from the default,
    // so a real table should never contain a stored 100 and should be smaller
    // than the full N x N matrix.
    for path in SAVES {
        let fac = faction_table(path);
        let factions = fac.factions.len();
        let full_matrix = factions * factions;

        assert!(
            fac.reputations.len() < full_matrix,
            "{path}: {} entries is not sparse against {full_matrix}",
            fac.reputations.len()
        );
        assert!(
            fac.reputations.iter().all(|entry| entry.standing != 100),
            "{path}: a pair at the default was stored, which the writer does not do"
        );
    }
}

#[test]
fn pairs_the_engine_left_out_read_back_as_friendly() {
    let fac = faction_table(SAVES[0]);
    let stored: std::collections::HashSet<(u32, u32)> = fac
        .reputations
        .iter()
        .map(|entry| (entry.source, entry.target))
        .collect();

    let count = u32::try_from(fac.factions.len()).expect("faction count fits u32");
    let mut absent = 0_usize;
    for source in 0..count {
        for target in 0..count {
            if stored.contains(&(source, target)) {
                continue;
            }
            absent += 1;
            assert_eq!(
                fac.reputation(source, target),
                100,
                "absent pair ({source}, {target}) should sit at the default"
            );
            assert_eq!(fac.reaction(source, target), FacReaction::Friendly);
        }
    }

    assert!(absent > 0, "fixture has no absent pairs to exercise");
}

#[test]
fn a_real_table_round_trips_through_the_typed_view() {
    for path in SAVES {
        let fac = faction_table(path);

        let bytes = author_fac_to_vec(&fac).expect("writes");
        let reparsed = read_fac_from_bytes(&bytes).expect("reads back");

        assert_eq!(reparsed, fac, "{path} did not survive a typed round-trip");
    }
}

#[test]
fn faction_ids_are_list_positions() {
    let fac = faction_table(SAVES[0]);

    for (index, faction) in fac.factions.iter().enumerate() {
        let id = u32::try_from(index).expect("index fits u32");
        assert_eq!(
            fac.faction(id).expect("id in range"),
            faction,
            "faction {id} did not resolve to its own list position"
        );
    }
}
