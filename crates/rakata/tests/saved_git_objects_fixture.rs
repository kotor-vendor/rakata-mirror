//! Every saved object type against every module in the committed save corpus.
//!
//! Three checks per type, run over real engine output rather than synthetic
//! fixtures:
//!
//! 1. every element parses into something non-blank,
//! 2. parse -> write -> parse is stable,
//! 3. every field written back carries the value the engine originally wrote.
//!
//! The third is the one that earns its keep. Self-consistency alone passes
//! even when a field is read and written under the wrong label or the wrong
//! type, because both directions make the same mistake. Comparing against the
//! engine's own bytes does not.
//!
//! This spans two crates: `rakata-extract` mounts the saves, `rakata-generics`
//! parses what comes out, so it lives in the facade.

use std::collections::BTreeSet;

use rakata::core::{ResRef, ResourceType};
use rakata::extract::SaveSource;
use rakata::formats::{read_gff_from_bytes, GffStruct, GffValue};
use rakata::generics::{
    GitWaypoint, SavedDoor, SavedItem, SavedPlaceable, SavedPortrait, SavedSound, SavedStore,
    SavedTrigger,
};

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

/// Every element of one named list across every saved module of every save,
/// labelled `module[index]` so a failure points at the object that broke.
fn every_element(list: &str) -> Vec<(String, GffStruct)> {
    let mut out = Vec::new();
    for path in SAVES {
        let save = SaveSource::open(path).expect("fixture save mounts");
        let modules: Vec<ResRef> = save.modules().copied().collect();
        for module in modules {
            let nested = save.module(&module).expect("module was enumerated");
            // The ARE/GIT inside a saved module are named after the area,
            // which is not derivable from the module name.
            let Some(git) = nested
                .entries()
                .iter()
                .find(|entry| entry.resource_type == ResourceType::Git.into())
                .map(|entry| entry.resref)
            else {
                continue;
            };
            let Ok(Some(bytes)) = nested.resolve(&git, ResourceType::Git.into()) else {
                continue;
            };
            let gff = read_gff_from_bytes(&bytes).expect("saved GIT parses");
            if let Some(GffValue::List(elements)) = gff.root.field(list) {
                for (index, element) in elements.iter().enumerate() {
                    out.push((format!("{module}[{index}]"), element.clone()));
                }
            }
        }
    }
    out
}

/// Asserts that what a typed view writes back matches what the engine wrote,
/// field by field, for every element of one list in the corpus.
fn assert_faithful<T, R, W>(list: &str, minimum: usize, read: R, write: W)
where
    R: Fn(&GffStruct) -> T,
    W: Fn(&T) -> GffStruct,
    T: PartialEq + std::fmt::Debug,
{
    let elements = every_element(list);
    let mut written = BTreeSet::new();
    let mut seen = BTreeSet::new();
    assert!(
        elements.len() >= minimum,
        "{list}: expected at least {minimum} elements in the corpus, got {}",
        elements.len()
    );

    for (label, original) in elements {
        let parsed = read(&original);
        let rewritten = write(&parsed);

        assert_eq!(
            read(&rewritten),
            parsed,
            "{label}: {list} element changed across a round-trip"
        );

        for field in &rewritten.fields {
            // List ordering is ours, not the file's; nested lists get their
            // own comparison in the per-type tests that model them.
            if matches!(field.value, GffValue::List(_)) {
                continue;
            }
            let Some(before) = original.field(field.label.as_str()) else {
                continue;
            };
            assert_eq!(
                *before, field.value,
                "{label}: {list} field `{}` changed value on write",
                field.label
            );
        }

        collect_labels(&rewritten, &mut written);
        collect_labels(&original, &mut seen);
    }

    // The loop above walks the rewritten fields and skips any label the
    // original lacks, so a label renamed on both the read and the write side
    // slips past it: the writer emits the new name, the original has no such
    // field, and the comparison is skipped. This is the check that catches
    // that. It works here, unlike for the blueprint views, because the corpus
    // and the type agree on the form: these are saved objects checked against
    // saved objects, so a label no engine file contains is a label the engine
    // does not write.
    let invented: Vec<&String> = written.difference(&seen).collect();
    assert!(
        invented.is_empty(),
        "{list}: writes labels no engine file in the corpus contains: {invented:?}"
    );
}

/// Every label anywhere in the struct tree, nested structs and lists included.
fn collect_labels(structure: &GffStruct, out: &mut BTreeSet<String>) {
    for field in &structure.fields {
        out.insert(field.label.as_str().to_string());
        match &field.value {
            GffValue::Struct(inner) => collect_labels(inner, out),
            GffValue::List(elements) => {
                for element in elements {
                    collect_labels(element, out);
                }
            }
            _ => {}
        }
    }
}

#[test]
fn saved_doors_match_the_engines_own_fields() {
    assert_faithful(
        "Door List",
        50,
        SavedDoor::from_struct,
        |door: &SavedDoor| door.to_struct(0),
    );
}

#[test]
fn saved_doors_carry_state_worth_reading() {
    // A blank parse across the board would pass the faithfulness check by
    // writing nothing, so assert the corpus actually exercises the fields.
    let mut locked = 0_usize;
    let mut trapped = 0_usize;
    let mut with_transition = 0_usize;

    for (label, structure) in every_element("Door List") {
        let door = SavedDoor::from_struct(&structure);
        assert!(
            !door.tag.is_empty() || door.object_id != 0,
            "{label} parsed to an empty door"
        );
        if door.locked {
            locked += 1;
        }
        if door.trap.trap_type != 0 {
            trapped += 1;
        }
        if !door.linked_to.is_empty() {
            with_transition += 1;
        }
    }

    assert!(locked > 0, "no door in the corpus was locked");
    assert!(trapped > 0, "no door in the corpus carried a trap");
    assert!(with_transition > 0, "no door led anywhere");
}

#[test]
fn every_saved_door_names_its_portrait_exactly_one_way() {
    // The two fields are complementary in the corpus, which is what makes
    // SavedPortrait a single value rather than two Options.
    for (label, structure) in every_element("Door List") {
        let has_resref = structure.field("Portrait").is_some();
        let has_id = structure.field("PortraitId").is_some();
        assert!(
            has_resref != has_id,
            "{label}: expected exactly one of Portrait / PortraitId"
        );

        let door = SavedDoor::from_struct(&structure);
        match door.portrait {
            SavedPortrait::ResRef(_) => assert!(has_resref),
            SavedPortrait::Id(_) => assert!(has_id),
        }
    }
}

#[test]
fn saved_placeables_match_the_engines_own_fields() {
    assert_faithful(
        "Placeable List",
        500,
        SavedPlaceable::from_struct,
        |placeable: &SavedPlaceable| placeable.to_struct(0),
    );
}

#[test]
fn a_placeables_item_list_appears_only_when_it_holds_something() {
    // The engine writes ItemList only for a container with contents, and
    // plenty of placeables set HasInventory while carrying none. Writing an
    // empty list back would put a field on hundreds of objects that never
    // had one.
    let mut with_contents = 0_usize;
    let mut flagged_but_empty = 0_usize;

    for (label, structure) in every_element("Placeable List") {
        let placeable = SavedPlaceable::from_struct(&structure);
        let rewritten = placeable.to_struct(0);

        assert_eq!(
            structure.field("ItemList").is_some(),
            rewritten.field("ItemList").is_some(),
            "{label}: ItemList presence changed on write"
        );
        if let Some(GffValue::List(items)) = structure.field("ItemList") {
            assert!(!items.is_empty(), "{label}: engine wrote an empty ItemList");
            with_contents += 1;
        } else if placeable.has_inventory {
            flagged_but_empty += 1;
        }

        assert_eq!(
            SavedPlaceable::from_struct(&rewritten).items,
            placeable.items,
            "{label}: contents changed across a round-trip"
        );
    }

    assert!(with_contents > 0, "no placeable in the corpus held items");
    assert!(
        flagged_but_empty > 0,
        "no empty container to prove presence tracks contents rather than the flag"
    );
}

#[test]
fn saved_triggers_match_the_engines_own_fields() {
    assert_faithful(
        "TriggerList",
        100,
        SavedTrigger::from_struct,
        |trigger: &SavedTrigger| trigger.to_struct(0),
    );
}

#[test]
fn a_saved_trigger_keeps_its_polygon_and_writes_no_trap_dcs() {
    // Geometry is the whole point of a trigger: lose it and the trigger
    // covers nothing. The DC fields are the mirror check, since reusing the
    // door trap block would add three fields the engine does not write here.
    let mut with_geometry = 0_usize;

    for (label, structure) in every_element("TriggerList") {
        let trigger = SavedTrigger::from_struct(&structure);
        assert!(
            !trigger.geometry.is_empty(),
            "{label}: trigger came back with no polygon"
        );
        with_geometry += 1;

        let rewritten = trigger.to_struct(0);
        assert_eq!(
            SavedTrigger::from_struct(&rewritten).geometry,
            trigger.geometry,
            "{label}: polygon changed across a round-trip"
        );
        for absent in ["TrapDetectDC", "DisarmDC", "TrapFlag"] {
            assert!(
                structure.field(absent).is_none() && rewritten.field(absent).is_none(),
                "{label}: {absent} should appear on neither side"
            );
        }
    }

    assert!(with_geometry > 0, "no trigger in the corpus had geometry");
}

#[test]
fn saved_stores_match_the_engines_own_fields() {
    assert_faithful(
        "StoreList",
        10,
        SavedStore::from_struct,
        |store: &SavedStore| store.to_struct(0),
    );
}

#[test]
fn a_saved_store_keeps_its_stock() {
    // Merchant stock is the reason to read a saved store at all: it is what
    // records that you already bought the good armour.
    let mut stocked = 0_usize;
    let mut infinite_items = 0_usize;

    for (label, structure) in every_element("StoreList") {
        let store = SavedStore::from_struct(&structure);
        assert!(!store.items.is_empty(), "{label}: store came back empty");
        stocked += 1;
        infinite_items += store
            .items
            .iter()
            .filter(|item| item.infinite == Some(true))
            .count();

        assert_eq!(
            SavedStore::from_struct(&store.to_struct(0)).items,
            store.items,
            "{label}: stock changed across a round-trip"
        );
    }

    assert!(stocked > 0, "no store in the corpus carried stock");
    assert!(infinite_items > 0, "no store item restocked without limit");
}

#[test]
fn saved_sounds_match_the_engines_own_fields() {
    assert_faithful(
        "SoundList",
        100,
        SavedSound::from_struct,
        |sound: &SavedSound| sound.to_struct(0),
    );
}

#[test]
fn a_saved_sound_keeps_its_playlist_and_has_no_orientation() {
    let mut with_playlist = 0_usize;

    for (label, structure) in every_element("SoundList") {
        let sound = SavedSound::from_struct(&structure);
        assert!(
            !sound.sounds.is_empty(),
            "{label}: sound emitter came back with an empty playlist"
        );
        with_playlist += 1;

        let rewritten = sound.to_struct(0);
        assert_eq!(
            SavedSound::from_struct(&rewritten).sounds,
            sound.sounds,
            "{label}: playlist changed across a round-trip"
        );
        for absent in ["XOrientation", "YOrientation", "ZOrientation"] {
            assert!(
                structure.field(absent).is_none() && rewritten.field(absent).is_none(),
                "{label}: {absent} should appear on neither side"
            );
        }
    }

    assert!(with_playlist > 0, "no sound in the corpus had a playlist");
}

#[test]
fn saved_area_items_match_the_engines_own_fields() {
    // Loose items dropped on the ground live in the GIT's `List`, and the
    // corpus shows their struct is a SavedItem field for field.
    assert_faithful("List", 20, SavedItem::from_struct, |item: &SavedItem| {
        item.to_struct(0)
    });
}

#[test]
fn waypoints_match_the_engines_own_fields() {
    assert_faithful(
        "WaypointList",
        500,
        GitWaypoint::from_gff_struct,
        |waypoint: &GitWaypoint| waypoint.to_gff_struct(),
    );
}

#[test]
fn a_waypoints_map_note_tracks_the_text_not_the_flag() {
    // HasMapNote and MapNote agree on every waypoint in the corpus, which is
    // what lets one Option stand in for a flag plus two optional fields.
    let mut with_note = 0_usize;
    let mut without = 0_usize;

    for (label, structure) in every_element("WaypointList") {
        let flagged = matches!(structure.field("HasMapNote"), Some(GffValue::UInt8(1)));
        let has_text = structure.field("MapNote").is_some();
        assert_eq!(
            flagged, has_text,
            "{label}: HasMapNote disagrees with MapNote"
        );

        let waypoint = GitWaypoint::from_gff_struct(&structure);
        assert_eq!(waypoint.map_note.is_some(), has_text);
        if has_text {
            with_note += 1;
        } else {
            without += 1;
        }

        let rewritten = waypoint.to_gff_struct();
        assert_eq!(
            rewritten.field("MapNote").is_some(),
            has_text,
            "{label}: MapNote presence changed on write"
        );
        assert_eq!(
            rewritten.field("MapNoteEnabled").is_some(),
            has_text,
            "{label}: MapNoteEnabled presence changed on write"
        );
    }

    assert!(
        with_note > 0,
        "no waypoint in the corpus carried a map note"
    );
    assert!(without > 0, "every waypoint carried a map note");
}

#[test]
fn the_corpus_still_has_nothing_to_check_area_effects_against() {
    // GitAreaEffect's field set comes from the engine's load and save paths
    // rather than from real data, because no save here carries an
    // area-of-effect object. This is the tripwire: add a save with one and
    // this fails, which is the prompt to verify the type against it.
    assert!(
        every_element("AreaEffectList").is_empty(),
        "a save now carries area effects; check GitAreaEffect against them"
    );
}

#[test]
fn the_corpus_still_has_nothing_to_check_encounters_against() {
    // Encounters are the one object list with no saved form modelled, for
    // the same reason and with the same tripwire.
    assert!(
        every_element("Encounter List").is_empty(),
        "a save now carries encounters; they can finally be modelled"
    );
}
