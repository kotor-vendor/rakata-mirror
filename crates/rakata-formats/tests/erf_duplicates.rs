//! Both ERF readers resolve a duplicated resref the way the engine does.
//!
//! The engine mounts the key table into a hash table keyed on resref and type
//! together. A second entry landing on a matching occupied slot is detected as
//! a duplicate and discarded without touching the table, so the entry that
//! appears **first in file order** resolves and the later one is unreachable
//! rather than merged or overriding. Uniform across `.mod`, `.erf`, `.hak`,
//! `.sav` and `.nwm`, which all mount through the same path. Recorded on
//! `docs/src/formats/archives/erf.md` under "A duplicate resref and type is
//! dropped, and the first one wins".
//!
//! Two readers have to agree with that, and with each other: the eager reader
//! scans `Erf::resources` and the lazy index builds its own lookup map. Both
//! halves are asserted here because an archive that mounts as one set of
//! resources and reads back as another, from the same bytes, is the failure
//! nothing else in the suite would catch.

use std::io::Cursor;
use std::sync::{Arc, Mutex};

use rakata_core::{ResRef, ResourceType, ResourceTypeCode};
use rakata_formats::erf::{read_erf_from_bytes, write_erf_to_vec, Erf, ErfFileType, ErfIndex};
use rakata_formats::section_reader::SectionReader;

const FIRST: &[u8] = b"the entry that wins";
const LATER: &[u8] = b"the entry that is unreachable";

fn resref() -> ResRef {
    ResRef::new("m01aa").expect("test resref is valid")
}

fn resource_type() -> ResourceTypeCode {
    ResourceTypeCode::from(ResourceType::Are)
}

/// An archive holding the same resref and type twice with different payloads.
///
/// `Erf::push_resource` neither dedupes nor refuses, so this needs no byte
/// patching: the writer emits both entries and both tables stay in step.
fn archive_with_a_duplicate() -> Vec<u8> {
    let mut erf = Erf::new(ErfFileType::Erf);
    erf.push_resource(resref(), resource_type(), FIRST.to_vec());
    erf.push_resource(resref(), resource_type(), LATER.to_vec());
    write_erf_to_vec(&erf).expect("archive writes")
}

#[test]
fn both_readers_resolve_the_first_of_a_duplicated_pair() {
    let bytes = archive_with_a_duplicate();

    let eager = read_erf_from_bytes(&bytes).expect("archive parses eagerly");
    assert_eq!(
        eager.resources.len(),
        2,
        "the fixture must actually carry the duplicate, or neither assertion means anything"
    );
    let from_eager = eager
        .resource(&resref(), resource_type())
        .expect("the eager reader finds it");

    let len = u64::try_from(bytes.len()).expect("fixture fits in u64");
    let index = ErfIndex::new(SectionReader::whole(
        Arc::new(Mutex::new(Cursor::new(bytes.clone()))),
        len,
    ))
    .expect("archive indexes");
    assert_eq!(index.len(), 2, "the index sees both entries");
    let from_index = index
        .resolve(&resref(), resource_type())
        .expect("resolve succeeds")
        .expect("the index finds it");

    assert_eq!(from_eager, FIRST, "the eager reader takes the first entry");
    assert_eq!(from_index, FIRST, "the index takes the first entry");
    assert_eq!(
        from_eager, from_index,
        "the two readers must not disagree about which entry a name means"
    );
}

#[test]
fn the_later_entry_is_reachable_only_by_position() {
    // The duplicate is dropped from the lookup, not from the archive: both
    // entries are still in the tables and a caller walking positions sees
    // both. That is what "unreachable rather than merged" means, and it is
    // the discriminator against a reader that simply drops the second entry.
    let bytes = archive_with_a_duplicate();
    let len = u64::try_from(bytes.len()).expect("fixture fits in u64");
    let index = ErfIndex::new(SectionReader::whole(
        Arc::new(Mutex::new(Cursor::new(bytes))),
        len,
    ))
    .expect("archive indexes");

    assert_eq!(index.read_entry(0).expect("first entry reads"), FIRST);
    assert_eq!(index.read_entry(1).expect("second entry reads"), LATER);
    assert_eq!(
        index.position(&resref(), resource_type()),
        Some(0),
        "the name resolves to the first position, so the second is namable only by index"
    );
}
