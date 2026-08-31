//! Rewriting an archive by substituting entries and copying the rest.
//!
//! The whole point is that an entry nobody named comes out exactly as it went
//! in, so most of these assert what did *not* change. The no-op case is the
//! strongest of them: it pins the header, both tables, every offset and the
//! payload placement in one comparison.

use std::fs;
use std::io::Cursor;
use std::sync::{Arc, Mutex};

use rakata_core::{ResRef, ResourceTypeCode};
use rakata_formats::erf::{rewrite_erf_to_vec, Erf, ErfFileType, ErfIndex, ErfRewriteError};
use rakata_formats::section_reader::SectionReader;

const TEST_ERF: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.erf"
));

const CAPSULE_MOD: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/capsule.mod"
));

/// A save archive is an ERF holding per-module ERFs, so it covers the nesting
/// this exists to serve as well as a real engine-written layout.
const SAVE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/saves/000007 - Game6/SAVEGAME.sav"
);

fn index_over(bytes: &[u8]) -> ErfIndex<Cursor<Vec<u8>>> {
    let len = u64::try_from(bytes.len()).expect("fixture fits in u64");
    let source = Arc::new(Mutex::new(Cursor::new(bytes.to_vec())));
    ErfIndex::new(SectionReader::whole(source, len)).expect("fixture indexes")
}

fn resref(name: &str) -> ResRef {
    ResRef::new(name).expect("test resref is valid")
}

/// Every entry paired with the bytes the archive currently serves for it.
fn read_all(index: &ErfIndex<Cursor<Vec<u8>>>) -> Vec<(ResRef, ResourceTypeCode, Vec<u8>)> {
    (0..index.len())
        .map(|position| {
            let entry = &index.entries()[position];
            (
                entry.resref,
                entry.resource_type,
                index.read_entry(position).expect("entry reads"),
            )
        })
        .collect()
}

// -- Copying nothing --

#[test]
fn a_no_op_rewrite_reproduces_the_archive_byte_for_byte() {
    for (label, bytes) in [("test.erf", TEST_ERF), ("capsule.mod", CAPSULE_MOD)] {
        let index = index_over(bytes);
        let rewritten = rewrite_erf_to_vec(&index, []).expect("rewrite succeeds");
        assert_eq!(rewritten, bytes, "{label} did not survive a no-op rewrite");
    }
}

#[test]
fn a_no_op_rewrite_reproduces_an_engine_written_save_and_its_nested_archives() {
    let bytes = fs::read(SAVE).expect("save fixture is readable");
    let save = index_over(&bytes);
    assert_eq!(
        rewrite_erf_to_vec(&save, []).expect("rewrite succeeds"),
        bytes,
        "the outer save archive did not survive a no-op rewrite"
    );

    // Offsets inside a nested archive are relative to its own window, so this
    // is the case a rewrite that reasoned in absolute file positions would get
    // wrong while passing the test above.
    let mut nested = 0;
    for position in 0..save.len() {
        let window = save.entry_section(position).expect("entry is readable");
        let Ok(module) = ErfIndex::new(window) else {
            continue;
        };
        let original = save.read_entry(position).expect("entry reads");
        assert_eq!(
            rewrite_erf_to_vec(&module, []).expect("rewrite succeeds"),
            original,
            "nested {} did not survive a no-op rewrite",
            save.entries()[position].resref
        );
        nested += 1;
    }
    assert!(nested > 0, "the save carried no nested archive to check");
}

// -- Substituting --

#[test]
fn a_longer_and_a_shorter_substitution_leave_every_other_entry_alone() {
    let index = index_over(TEST_ERF);
    let before = read_all(&index);
    assert!(
        before.len() >= 3,
        "the fixture needs an untouched entry between the two substitutions"
    );

    let grown = vec![0xAB_u8; before[0].2.len() + 4096];
    let shrunk = vec![0xCD_u8; 1];
    let rewritten = rewrite_erf_to_vec(&index, [(0, grown.as_slice()), (1, shrunk.as_slice())])
        .expect("rewrite succeeds");

    let reread = index_over(&rewritten);
    let after = read_all(&reread);

    assert_eq!(after.len(), before.len(), "the entry set is unchanged");
    assert_eq!(after[0].2, grown, "the longer substitution landed");
    assert_eq!(after[1].2, shrunk, "the shorter substitution landed");
    for position in 2..before.len() {
        assert_eq!(
            after[position], before[position],
            "entry {position} was disturbed by a substitution it was not part of"
        );
    }
}

#[test]
fn the_key_and_resource_tables_stay_paired_when_the_source_permutes_them() {
    // Nothing in the format makes key entry `n` describe resource entry `n`,
    // and no reader checks it, so a rewrite that assumed the tables were
    // parallel would swap two resources' contents and report nothing.
    let mut erf = Erf::new(ErfFileType::Erf);
    erf.push_resource(
        resref("first"),
        ResourceTypeCode::from_raw_id(2037),
        b"AAAA".to_vec(),
    );
    erf.push_resource(
        resref("second"),
        ResourceTypeCode::from_raw_id(2037),
        b"BBBBBBBB".to_vec(),
    );
    let mut bytes = rakata_formats::write_erf_to_vec(&erf).expect("archive writes");

    // The writer emits `resource_id == n`; swap both the ids and the rows so
    // the pairing is preserved while the positions no longer line up.
    let keys_offset = 160_usize;
    let resources_offset = keys_offset + 2 * 24;
    bytes[keys_offset + 16..keys_offset + 20].copy_from_slice(&1_u32.to_le_bytes());
    bytes[keys_offset + 24 + 16..keys_offset + 24 + 20].copy_from_slice(&0_u32.to_le_bytes());
    let (row_a, row_b) = (resources_offset, resources_offset + 8);
    let mut swapped = bytes.clone();
    swapped[row_a..row_a + 8].copy_from_slice(&bytes[row_b..row_b + 8]);
    swapped[row_b..row_b + 8].copy_from_slice(&bytes[row_a..row_a + 8]);

    let index = index_over(&swapped);
    assert_eq!(
        index.read_entry(0).expect("first reads"),
        b"AAAA",
        "the permuted fixture must still pair each key with its own bytes"
    );

    let rewritten = rewrite_erf_to_vec(&index, [(1, b"CCCC".as_slice())]).expect("rewrite");
    let reread = index_over(&rewritten);

    assert_eq!(
        reread
            .resolve(&resref("first"), ResourceTypeCode::from_raw_id(2037))
            .expect("resolve")
            .expect("present"),
        b"AAAA",
        "the untouched entry kept its own bytes rather than its neighbour's"
    );
    assert_eq!(
        reread
            .resolve(&resref("second"), ResourceTypeCode::from_raw_id(2037))
            .expect("resolve")
            .expect("present"),
        b"CCCC"
    );
}

// -- Damaged sources --

/// Points the first resource row past the end of the file, which is what
/// `ErfIndex` records as a defect.
fn with_first_entry_out_of_bounds() -> Vec<u8> {
    let mut bytes = TEST_ERF.to_vec();
    let resources_offset = 160 + 3 * 24;
    bytes[resources_offset..resources_offset + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    bytes
}

#[test]
fn an_unreadable_entry_refuses_the_rewrite_rather_than_dropping_it() {
    let bytes = with_first_entry_out_of_bounds();
    let index = index_over(&bytes);
    let (position, _, _) = index.defects().next().expect("the fixture is damaged");

    let error = rewrite_erf_to_vec(&index, []).expect_err("an uncopyable entry is a failure");

    assert!(
        matches!(error, ErfRewriteError::UnreadableEntry { index, .. } if index == position),
        "expected the damaged entry to be named: {error}"
    );
}

#[test]
fn substituting_an_unreadable_entry_repairs_it() {
    // Supplying the bytes means the unreachable range is never touched, so
    // salvage is the way past the refusal above rather than a separate mode.
    let bytes = with_first_entry_out_of_bounds();
    let index = index_over(&bytes);
    let (position, _, _) = index.defects().next().expect("the fixture is damaged");

    let rewritten = rewrite_erf_to_vec(&index, [(position, b"recovered".as_slice())])
        .expect("a substituted entry needs no source bytes");

    let reread = index_over(&rewritten);
    assert!(!reread.has_defects(), "the output is a healthy archive");
    assert_eq!(reread.read_entry(position).expect("reads"), b"recovered");
}

// -- Caller mistakes --

#[test]
fn a_substitution_naming_an_entry_that_is_not_there_is_refused() {
    let index = index_over(TEST_ERF);
    let count = index.len();

    assert!(matches!(
        rewrite_erf_to_vec(&index, [(count, b"x".as_slice())]),
        Err(ErfRewriteError::NoSuchEntry { index, entry_count })
            if index == count && entry_count == count
    ));
}

#[test]
fn naming_the_same_entry_twice_is_refused_rather_than_resolved() {
    let index = index_over(TEST_ERF);

    assert!(matches!(
        rewrite_erf_to_vec(&index, [(0, b"x".as_slice()), (0, b"y".as_slice())]),
        Err(ErfRewriteError::DuplicateSubstitution { index: 0 })
    ));
}

#[test]
fn a_position_looked_up_by_name_is_the_one_the_rewrite_takes() {
    let index = index_over(TEST_ERF);
    let entry = &index.entries()[1];
    let position = index
        .position(&entry.resref, entry.resource_type)
        .expect("the entry is in the archive");
    assert_eq!(position, 1);

    let rewritten = rewrite_erf_to_vec(&index, [(position, b"named".as_slice())]).expect("rewrite");
    let reread = index_over(&rewritten);

    assert_eq!(
        reread
            .resolve(&entry.resref, entry.resource_type)
            .expect("resolve")
            .expect("present"),
        b"named"
    );
}
