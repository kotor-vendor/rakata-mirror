//! `SavedCreature` against every creature in the committed save corpus.
//!
//! This spans two crates: `rakata-extract` mounts the saves and walks their
//! nested module archives, `rakata-generics` parses the creature structs that
//! come out. It lives in the facade for that reason.
//!
//! The corpus is the point. Two defects in this area were found by reading
//! real creatures rather than the spec: a saved class carries
//! `SpellsPerDayList` that the blueprint type does not model, which only
//! showed up on Force users, and a duplicated property reader defaulted
//! `ChanceAppear` to the wrong value. Both are the kind of thing a synthetic
//! fixture cannot surface, because a synthetic fixture encodes the same
//! assumptions as the code under test.

use rakata::core::{ResRef, ResourceType};
use rakata::extract::SaveSource;
use rakata::formats::{read_gff_from_bytes, GffStruct, GffValue};
use rakata::generics::{Git, GitCreatures, SavedCreature};
use rakata_formats::gff_label;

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

/// Every `Creature List` element across every saved module of every fixture.
fn every_saved_creature() -> Vec<(String, GffStruct)> {
    let mut out = Vec::new();
    for path in SAVES {
        let save = SaveSource::open(path).expect("fixture save mounts");
        let modules: Vec<ResRef> = save.modules().copied().collect();
        for module in modules {
            let nested = save.module(&module).expect("module was enumerated");
            let Ok(Some(bytes)) =
                nested.resolve(&module_git_resref(nested), ResourceType::Git.into())
            else {
                continue;
            };
            let gff = read_gff_from_bytes(&bytes).expect("saved GIT parses");
            if let Some(GffValue::List(creatures)) = gff.root.field("Creature List") {
                for (index, creature) in creatures.iter().enumerate() {
                    out.push((format!("{module}[{index}]"), creature.clone()));
                }
            }
        }
    }
    out
}

/// The `ARE`/`GIT` inside a saved module are named after the *area*, which is
/// not derivable from the module name, so read it off the entry table.
fn module_git_resref(nested: &rakata::formats::erf::ErfIndex<std::fs::File>) -> ResRef {
    nested
        .entries()
        .iter()
        .find(|entry| entry.resource_type == ResourceType::Git.into())
        .map(|entry| entry.resref)
        .expect("every saved module carries a GIT")
}

#[test]
fn the_corpus_yields_creatures_to_test_against() {
    let creatures = every_saved_creature();

    assert!(
        creatures.len() > 100,
        "expected a substantial creature corpus, got {}",
        creatures.len()
    );
}

#[test]
fn every_saved_creature_parses() {
    for (label, structure) in every_saved_creature() {
        let creature = SavedCreature::read_element(&structure);

        // A creature the engine wrote always has a tag or a name; an entirely
        // blank parse means the field labels are wrong.
        assert!(
            !creature.tag.is_empty() || creature.object_id.is_valid(),
            "{label} parsed to an empty creature"
        );
    }
}

#[test]
fn every_saved_creature_survives_a_typed_round_trip() {
    for (label, structure) in every_saved_creature() {
        let creature = SavedCreature::read_element(&structure);

        let reparsed = SavedCreature::read_element(&{
            let mut e = GffStruct::new(0);
            creature.write_element(&mut e);
            e
        });

        assert_eq!(reparsed, creature, "{label} changed across a round-trip");
    }
}

#[test]
fn modelled_fields_keep_their_original_values() {
    // Self-consistency is not enough: a field could be read and written in a
    // different type or under a different label and still round-trip. Compare
    // what we write against what the engine wrote, for every field we model.
    for (label, original) in every_saved_creature() {
        let rewritten = {
            let mut e = GffStruct::new(0);
            SavedCreature::read_element(&original).write_element(&mut e);
            e
        };

        for field in &rewritten.fields {
            // Lists are compared separately below; their element ordering is
            // ours, not the file's.
            if matches!(field.value, GffValue::List(_)) {
                continue;
            }
            let Some(before) = original.field(field.label.as_str()) else {
                continue;
            };
            assert_eq!(
                *before, field.value,
                "{label}: field `{}` changed value on write",
                field.label
            );
        }
    }
}

#[test]
fn progression_survives_against_real_creatures() {
    let mut with_classes = 0_usize;
    let mut with_powers = 0_usize;
    let mut with_spells_per_day = 0_usize;

    for (label, structure) in every_saved_creature() {
        let creature = SavedCreature::read_element(&structure);
        if !creature.classes.is_empty() {
            with_classes += 1;
        }
        for class in &creature.classes {
            if !class.powers.is_empty() {
                with_powers += 1;
            }
            if !class.spells_per_day.is_empty() {
                with_spells_per_day += 1;
            }
        }

        let reparsed = SavedCreature::read_element(&{
            let mut e = GffStruct::new(0);
            creature.write_element(&mut e);
            e
        });
        assert_eq!(
            reparsed.classes, creature.classes,
            "{label}: classes changed across a round-trip"
        );
    }

    assert!(with_classes > 0, "no creature carried a class list");
    // The corpus has Force users, which is what surfaced SpellsPerDayList in
    // the first place. If this stops holding, the corpus changed.
    assert!(with_powers > 0, "no creature carried known powers");
    assert!(
        with_spells_per_day > 0,
        "no creature carried a spells-per-day list"
    );
}

#[test]
fn items_survive_against_real_creatures() {
    let mut carried = 0_usize;
    let mut equipped = 0_usize;
    let mut with_properties = 0_usize;

    for (label, structure) in every_saved_creature() {
        let creature = SavedCreature::read_element(&structure);
        carried += creature.inventory.len();
        equipped += creature.equipment.len();
        with_properties += creature
            .inventory
            .iter()
            .chain(creature.equipment.iter())
            .filter(|item| !item.properties.is_empty())
            .count();

        // Equipped items carry the two variation fields; carried ones do not.
        for item in &creature.inventory {
            assert_eq!(
                item.body_variation, None,
                "{label}: a carried item carried BodyVariation"
            );
        }

        let reparsed = SavedCreature::read_element(&{
            let mut e = GffStruct::new(0);
            creature.write_element(&mut e);
            e
        });
        assert_eq!(
            reparsed.inventory, creature.inventory,
            "{label}: inventory changed across a round-trip"
        );
        assert_eq!(
            reparsed.equipment, creature.equipment,
            "{label}: equipment changed across a round-trip"
        );
    }

    assert!(carried > 0, "no creature carried inventory");
    assert!(equipped > 0, "no creature had equipment");
    assert!(with_properties > 0, "no item carried properties");
}

#[test]
fn a_saved_git_dispatches_to_saved_creatures() {
    // A savegame GIT omits `UseTemplates`, so the loader default of 0 applies
    // and every creature element is a full snapshot rather than a placement.
    let mut modules_checked = 0_usize;

    for path in SAVES {
        let save = SaveSource::open(path).expect("fixture save mounts");
        let modules: Vec<ResRef> = save.modules().copied().collect();
        for module in modules {
            let nested = save.module(&module).expect("module was enumerated");
            let Ok(Some(bytes)) =
                nested.resolve(&module_git_resref(nested), ResourceType::Git.into())
            else {
                continue;
            };
            let gff = read_gff_from_bytes(&bytes).expect("saved GIT parses");

            // The engine never writes the flag into a save.
            assert!(
                gff.root.field("UseTemplates").is_none(),
                "{module}: a saved GIT carried UseTemplates"
            );

            let git = Git::from_gff(&gff).expect("saved GIT builds a typed view");
            assert!(
                matches!(git.creatures, GitCreatures::Saved(_)),
                "{module}: saved content dispatched to static placements"
            );
            assert!(!git.creatures.uses_templates());
            modules_checked += 1;
        }
    }

    assert!(modules_checked > 0, "no saved module GIT was examined");
}

#[test]
fn a_static_git_dispatches_to_placements() {
    // The mirror case: with the flag set, the same list is read as sparse
    // placements that carry a TemplateResRef.
    let mut root = rakata::formats::GffStruct::new(-1);
    root.push_field(gff_label!("UseTemplates"), GffValue::UInt8(1));
    let git = Git::from_gff(&rakata::formats::Gff::new(*b"GIT ", root)).expect("parses");

    assert!(matches!(git.creatures, GitCreatures::Static(_)));
    assert!(git.creatures.uses_templates());
}
