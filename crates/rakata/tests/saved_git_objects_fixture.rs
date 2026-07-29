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
use rakata::formats::{read_gff_from_bytes, GffStruct, GffValue};
use rakata::generics::{SavedDoor, SavedPlaceable, SavedPortrait};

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
