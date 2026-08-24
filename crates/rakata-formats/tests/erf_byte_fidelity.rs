//! Reading a real archive and writing it back reproduces its bytes.
//!
//! The claim the save write path rests on. A commit rebuilds an archive
//! because one entry changed, so every entry it did *not* touch has to come
//! out as it went in. A writer that agrees on layout and disagrees on any
//! field renames or moves things nobody edited, and does it silently.
//!
//! Byte parity is a stronger check than the layout invariant alone and is not
//! itself the requirement: the format leaves entry ordering free, so a
//! rewrite that reordered entries would still load. It is asserted because it
//! is available, and because anything that breaks it is worth looking at.

use rakata_formats::erf::{read_erf_from_bytes, write_erf_to_vec};

/// The smallest committed save, and the only one small enough to embed. It
/// carries four flat resources and one nested module archive, which is both
/// levels the save write path rebuilds.
const SAVEGAME: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/saves/000007 - Game6/SAVEGAME.sav"
));

#[test]
fn a_save_archive_round_trips_byte_for_byte() {
    let erf = read_erf_from_bytes(SAVEGAME).expect("the fixture is an ERF");
    assert_eq!(
        write_erf_to_vec(&erf).expect("write"),
        SAVEGAME,
        "the outer archive did not come back as it went in"
    );
}

/// The nested archive is where a save's module state lives, and a rebuild of
/// the outer file byte-copies it whole. If it does not round-trip on its own,
/// a commit that has to rebuild *it* loses the same way one level down.
#[test]
fn a_nested_module_archive_round_trips_byte_for_byte() {
    let erf = read_erf_from_bytes(SAVEGAME).expect("parse");
    let nested: Vec<_> = erf
        .resources
        .iter()
        .filter(|res| read_erf_from_bytes(&res.data).is_ok())
        .collect();
    assert_eq!(nested.len(), 1, "this fixture holds one visited module");

    for res in nested {
        let inner = read_erf_from_bytes(&res.data).expect("nested parse");
        assert_eq!(
            write_erf_to_vec(&inner).expect("write"),
            res.data,
            "`{}` did not come back as it went in",
            res.resref
        );
    }
}

/// The difference that made the two above fail: the engine spells most keys
/// uppercase and a `ResRef` folds case, so a key derived from one renames the
/// entry. Asserted directly rather than only through byte parity, so a failure
/// says which of the two properties broke.
#[test]
fn a_key_keeps_the_casing_the_file_spelled_it_with() {
    let erf = read_erf_from_bytes(SAVEGAME).expect("parse");
    let uppercase: Vec<String> = erf
        .resources
        .iter()
        .filter_map(|res| {
            let raw = res.name_as_read?;
            let text = std::str::from_utf8(&raw).ok()?.trim_end_matches('\0');
            text.chars()
                .any(char::is_uppercase)
                .then_some(text.to_owned())
        })
        .collect();
    assert!(
        !uppercase.is_empty(),
        "this fixture is the one whose keys are uppercase; if that changed, \
         the test no longer covers the folding it exists for"
    );

    // An entry built rather than read has nothing to put back, and writes what
    // it would have written anyway.
    let mut built = rakata_formats::erf::Erf::new(rakata_formats::erf::ErfFileType::Erf);
    built.push_resource(
        rakata_core::ResRef::new("Mixed_Case").expect("fits"),
        rakata_core::ResourceType::Utc.into(),
        b"x".to_vec(),
    );
    let parsed = read_erf_from_bytes(&write_erf_to_vec(&built).expect("write")).expect("parse");
    assert_eq!(
        parsed.resources[0].name_as_read,
        Some(parsed.resources[0].resref.to_padded()),
        "a built entry's key is its resref, folded, which is what it always was"
    );
}
