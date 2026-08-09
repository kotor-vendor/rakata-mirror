//! Editing through a path keeps fields a typed view does not model.
//!
//! This is the reason the path API exists, so it is asserted against the thing
//! it replaces rather than on its own. `to_gff()` rebuilds from an empty struct
//! and is right to: authoring a file has no original to lose. Editing one does,
//! and going through a typed view to change a single value drops everything the
//! view never knew about.
//!
//! The second half of each test is what stops the write path being
//! "simplified" back into the lossy one later.

use std::str::FromStr;

use rakata_formats::{read_gff_from_bytes, write_gff_to_vec, GffPath, GffValue};
use rakata_generics::Utc;

const TEST_UTC: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.utc"
));

/// A label no schema in the workspace declares, so no typed view carries it.
const UNMODELLED: &str = "RakataProbe";

fn path(text: &str) -> GffPath {
    GffPath::from_str(text).expect("test path parses")
}

/// A UTC carrying one field nothing models, returned as bytes.
fn utc_with_unmodelled_field() -> Vec<u8> {
    let mut gff = read_gff_from_bytes(TEST_UTC).expect("fixture parses");
    gff.root
        .insert(&path(UNMODELLED), GffValue::UInt32(0xABCD_1234))
        .expect("the fixture does not already carry the probe label");
    write_gff_to_vec(&gff).expect("encode")
}

#[test]
fn a_path_edit_keeps_a_field_no_typed_view_models() {
    let original = utc_with_unmodelled_field();

    let mut gff = read_gff_from_bytes(&original).expect("parse");
    let before = gff.root.get(&path("Con")).expect("fixture has Con").clone();
    let GffValue::UInt8(constitution) = before else {
        panic!("Con is a BYTE");
    };

    gff.root
        .set(&path("Con"), GffValue::UInt8(constitution.wrapping_add(1)))
        .expect("edit one field");
    let edited = write_gff_to_vec(&gff).expect("encode");

    let reread = read_gff_from_bytes(&edited).expect("parse back");
    assert_eq!(
        reread.root.get(&path("Con")).expect("the edit landed"),
        &GffValue::UInt8(constitution.wrapping_add(1))
    );
    assert_eq!(
        reread.root.get(&path(UNMODELLED)).expect("survives"),
        &GffValue::UInt32(0xABCD_1234),
        "a path edit must not disturb a field it did not name"
    );
}

#[test]
fn the_typed_view_round_trip_drops_it_which_is_why_the_path_api_exists() {
    let original = utc_with_unmodelled_field();

    let gff = read_gff_from_bytes(&original).expect("parse");
    assert!(
        gff.root.get(&path(UNMODELLED)).is_ok(),
        "the probe field is there before the round trip"
    );

    let utc = Utc::from_gff(&gff).expect("fixture is a valid UTC");
    let rebuilt = utc.to_gff();

    // Without this the assertion below would also pass against a `to_gff` that
    // produced nothing at all, which is a different failure wearing the same
    // result.
    assert!(
        rebuilt.root.get(&path("Con")).is_ok(),
        "a modelled field does survive, so the loss below is about being \
         unmodelled rather than about the rebuild producing nothing"
    );

    assert!(
        rebuilt.root.get(&path(UNMODELLED)).is_err(),
        "to_gff models the fields it knows and reconstructs from empty, so an \
         unmodelled field cannot survive it. If this ever passes, the two write \
         paths have been merged and the path API's reason for existing is gone."
    );
}
