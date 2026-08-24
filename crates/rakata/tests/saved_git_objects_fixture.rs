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

use rakata::core::{ResRef, ResourceType};
use rakata::extract::SaveSource;
use rakata::formats::gff_compare::{value_differences, InventedLabels, LabelCensus};
use rakata::formats::{read_gff_from_bytes, GffStruct, GffValue};
use rakata::generics::ObjectId;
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
    let mut census = LabelCensus::new();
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

        let differences = value_differences(&original, &rewritten);
        assert!(
            differences.is_empty(),
            "{label}: {list} changed values on write: {differences:?}"
        );

        census.observe(&original, &rewritten);
    }

    // Comparing values alone cannot see a label the original lacks, so a
    // label renamed on both the read and the write side passes it unremarked.
    // The census closes that. It works here, unlike for the blueprint views,
    // because the corpus and the type agree on the form: these are saved
    // objects checked against saved objects, so a label no engine file
    // contains is a label the engine does not write.
    match census.invented() {
        InventedLabels::Undecidable => panic!("{list}: no files to compare against"),
        InventedLabels::Labels(invented) => assert!(
            invented.is_empty(),
            "{list}: writes labels no engine file in the corpus contains: {invented:?}"
        ),
    }
}

#[test]
fn saved_doors_match_the_engines_own_fields() {
    assert_faithful(
        "Door List",
        50,
        SavedDoor::read_element,
        |value: &SavedDoor| {
            let mut e = GffStruct::new(0);
            value.write_element(&mut e);
            e
        },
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
        let door = SavedDoor::read_element(&structure);
        assert!(
            !door.tag.is_empty() || door.common.object_id.is_some_and(ObjectId::is_valid),
            "{label} parsed to an empty door"
        );
        if door.lock.locked {
            locked += 1;
        }
        if door.trap_type != 0 {
            trapped += 1;
        }
        if !door.common.linked_to.is_empty() {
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

        let door = SavedDoor::read_element(&structure);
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
        SavedPlaceable::read_element,
        |value: &SavedPlaceable| {
            let mut e = GffStruct::new(0);
            value.write_element(&mut e);
            e
        },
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
        let placeable = SavedPlaceable::read_element(&structure);
        let rewritten = {
            let mut e = GffStruct::new(0);
            placeable.write_element(&mut e);
            e
        };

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
            SavedPlaceable::read_element(&rewritten).items,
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
        SavedTrigger::read_element,
        |value: &SavedTrigger| {
            let mut e = GffStruct::new(0);
            value.write_element(&mut e);
            e
        },
    );
}

#[test]
fn a_saved_trigger_keeps_its_polygon_and_writes_no_trap_dcs() {
    // Geometry is the whole point of a trigger: lose it and the trigger
    // covers nothing. The DC fields are the mirror check, since reusing the
    // door trap block would add three fields the engine does not write here.
    let mut with_geometry = 0_usize;

    for (label, structure) in every_element("TriggerList") {
        let trigger = SavedTrigger::read_element(&structure);
        assert!(
            !trigger.geometry.is_empty(),
            "{label}: trigger came back with no polygon"
        );
        with_geometry += 1;

        let rewritten = {
            let mut e = GffStruct::new(0);
            trigger.write_element(&mut e);
            e
        };
        assert_eq!(
            SavedTrigger::read_element(&rewritten).geometry,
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
        SavedStore::read_element,
        |value: &SavedStore| {
            let mut e = GffStruct::new(0);
            value.write_element(&mut e);
            e
        },
    );
}

#[test]
fn a_saved_store_keeps_its_stock() {
    // Merchant stock is the reason to read a saved store at all: it is what
    // records that you already bought the good armour.
    let mut stocked = 0_usize;
    let mut infinite_items = 0_usize;

    for (label, structure) in every_element("StoreList") {
        let store = SavedStore::read_element(&structure);
        assert!(!store.items.is_empty(), "{label}: store came back empty");
        stocked += 1;
        infinite_items += store
            .items
            .iter()
            .filter(|item| item.infinite == Some(true))
            .count();

        assert_eq!(
            SavedStore::read_element(&{
                let mut e = GffStruct::new(0);
                store.write_element(&mut e);
                e
            })
            .items,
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
        SavedSound::read_element,
        |value: &SavedSound| {
            let mut e = GffStruct::new(0);
            value.write_element(&mut e);
            e
        },
    );
}

#[test]
fn a_saved_sound_keeps_its_playlist_and_has_no_orientation() {
    let mut with_playlist = 0_usize;

    for (label, structure) in every_element("SoundList") {
        let sound = SavedSound::read_element(&structure);
        assert!(
            !sound.sounds.is_empty(),
            "{label}: sound emitter came back with an empty playlist"
        );
        with_playlist += 1;

        let rewritten = {
            let mut e = GffStruct::new(0);
            sound.write_element(&mut e);
            e
        };
        assert_eq!(
            SavedSound::read_element(&rewritten).sounds,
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
    assert_faithful("List", 20, SavedItem::read_element, |item: &SavedItem| {
        let mut e = GffStruct::new(0);
        item.write_element(&mut e);
        e
    });
}

#[test]
fn waypoints_match_the_engines_own_fields() {
    assert_faithful(
        "WaypointList",
        500,
        GitWaypoint::read_element,
        |value: &GitWaypoint| {
            let mut e = GffStruct::new(0);
            value.write_element(&mut e);
            e
        },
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

        let waypoint = GitWaypoint::read_element(&structure);
        assert_eq!(waypoint.map_note.is_some(), has_text);
        if has_text {
            with_note += 1;
        } else {
            without += 1;
        }

        let rewritten = {
            let mut e = GffStruct::new(0);
            waypoint.write_element(&mut e);
            e
        };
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
