//! A document keeps the whole file, and a typed view read out of it does not.
//!
//! Asserted against a save GIT rather than a fixture built for the purpose. A
//! save area is where the loss would cost the most: it is the only copy of the
//! module's live state, so anything dropped on the way through is gone from the
//! save rather than recoverable from the install.

use rakata_core::ResourceType;
use rakata_formats::{read_erf_from_bytes, read_gff_from_bytes, GffDocument, GffValue};
use rakata_generics::Git;

/// The smallest committed save, so unpacking it in a test stays cheap.
const SAVEGAME: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/saves/000007 - Game6/SAVEGAME.sav"
));

/// Root labels this save area carries that the `Git` view has no member for.
const UNMODELLED: [&str; 5] = [
    "VarTable",
    "SWVarTable",
    "TransPending",
    "TransPendNextID",
    "TransPendCurrID",
];

/// The one area GIT inside the save, which lives in a per-module `.sav` nested
/// inside `SAVEGAME.sav`.
fn save_git() -> Vec<u8> {
    let outer = read_erf_from_bytes(SAVEGAME).expect("the save is an ERF");
    outer
        .resources
        .iter()
        .filter_map(|module| read_erf_from_bytes(&module.data).ok())
        .flat_map(|module| module.resources)
        .find(|res| res.resource_type == ResourceType::Git.into())
        .expect("the save carries one visited area")
        .data
}

#[test]
fn opening_and_saving_without_an_edit_returns_the_input_bytes() {
    let original = save_git();
    let doc = GffDocument::open(&original).expect("a save GIT parses");

    assert!(!doc.is_edited());
    assert_eq!(
        doc.save().expect("nothing to encode"),
        original,
        "an untouched document must hand back what it was opened with"
    );
}

/// Reading a view is not an edit, so the two facts have to hold together: the
/// view drops the five labels and the document still saves all of them.
#[test]
fn taking_a_view_does_not_disturb_the_document() {
    let original = save_git();
    let doc = GffDocument::open(&original).expect("parse");

    let git: Git = doc.view().expect("the fixture is a valid GIT");
    let projected = git.to_gff();
    for label in UNMODELLED {
        assert!(
            projected.root.field(label).is_none(),
            "`{label}` is supposed to be outside the view; if it is modelled \
             now, this test needs a label that still is not"
        );
    }

    assert_eq!(doc.save().expect("unedited"), original);
}

#[test]
fn an_edit_lands_and_changes_nothing_else_in_the_file() {
    let original = save_git();
    let before = read_gff_from_bytes(&original).expect("parse");
    assert_eq!(
        before.root.field("CurrentWeather"),
        Some(&GffValue::UInt8(0)),
        "the field the edit targets"
    );

    let mut doc = GffDocument::open(&original).expect("parse");
    let previous = doc.set("CurrentWeather", 3u8).expect("a modelled BYTE");
    assert_eq!(previous, GffValue::UInt8(0));
    assert!(doc.is_edited());

    let edited = doc.save().expect("encode");
    let after = read_gff_from_bytes(&edited).expect("re-read our own output");

    // Comparing whole trees rather than the five labels one at a time: this
    // fails on anything that moved, including inside the object lists, where
    // spot checks would not look.
    let mut expected = before.clone();
    expected
        .root
        .set(
            &"CurrentWeather".parse().expect("a label"),
            GffValue::UInt8(3),
        )
        .expect("present");
    assert_eq!(
        after, expected,
        "the edit changed something other than the field it named"
    );

    for label in UNMODELLED {
        assert!(
            after.root.field(label).is_some(),
            "`{label}` did not survive the edit"
        );
    }
}

/// Authoring from the view is the lossy path the document exists to avoid. If
/// this ever fails, either the view grew members for all five or the two write
/// paths have been merged.
#[test]
fn authoring_from_the_view_is_what_drops_them() {
    let original = save_git();
    let gff = read_gff_from_bytes(&original).expect("parse");
    let authored = rakata_generics::author_git_to_vec(&Git::from_gff(&gff).expect("valid GIT"))
        .expect("encode");
    let reread = read_gff_from_bytes(&authored).expect("parse back");

    assert!(
        reread.root.field("Creature List").is_some(),
        "a modelled label does survive, so the loss below is about being \
         unmodelled rather than about authoring producing nothing"
    );
    for label in UNMODELLED {
        assert!(
            reread.root.field(label).is_none(),
            "`{label}` survived authoring, so it is modelled now"
        );
    }
}
