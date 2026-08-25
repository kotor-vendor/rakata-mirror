//! Writing a save back: what changes, and everything that must not.
//!
//! The first test here is the arrival check for the whole write path. If a
//! commit with nothing staged does not leave every byte where it was, nothing
//! after it means anything, and a green suite would not say so: every other
//! test in this file asserts about the one file it staged, and would pass just
//! as well while the commit quietly rewrote the other four.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rakata_extract::GameVfs;
use rakata_save::{MountedSave, SaveFileKind};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

/// Every committed save, because the two shapes differ: an autosave carries
/// `pifo.ifo` and a manual save carries `Screen.tga`.
const SLOTS: [&str; 4] = [
    "000000 - QUICKSAVE",
    "000001 - AUTOSAVE",
    "000007 - Game6",
    "000008 - Game7",
];

/// Copies a fixture save into a temp dir so a test can write to it.
fn workspace(slot: &str) -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::TempDir::new().expect("tempdir");
    let folder = temp.path().join(slot);
    std::fs::create_dir_all(&folder).expect("create");
    for entry in std::fs::read_dir(Path::new(FIXTURES).join(slot)).expect("read fixture") {
        let source = entry.expect("entry").path();
        if source.is_file() {
            let name = source.file_name().expect("file name");
            std::fs::copy(&source, folder.join(name)).expect("copy");
        }
    }
    (temp, folder)
}

/// Every file in a folder, by name, with its bytes.
fn snapshot(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(folder)
        .expect("read folder")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .map(|path| {
            let name = path
                .file_name()
                .expect("named")
                .to_string_lossy()
                .into_owned();
            (name, std::fs::read(&path).expect("read file"))
        })
        .collect()
}

fn mount(folder: &Path) -> MountedSave {
    MountedSave::open(folder, GameVfs::new()).expect("the fixture mounts")
}

/// The arrival check. Open a save, stage nothing, commit, and every byte of
/// every file is where it was, the archive included.
#[test]
fn a_commit_with_nothing_staged_changes_no_byte_of_any_file() {
    for slot in SLOTS {
        let (_temp, folder) = workspace(slot);
        let before = snapshot(&folder);
        assert!(before.len() > 1, "{slot}: a save is never one file");

        let mut save = mount(&folder);
        assert!(save.staged().is_empty(), "{slot}");
        assert!(save.dirty_files().is_empty(), "{slot}");

        let replaced = save.commit().expect("committing nothing succeeds");
        assert!(replaced.is_empty(), "{slot}: nothing was staged");

        assert_eq!(snapshot(&folder), before, "{slot}");
    }
}

/// A staged sidecar is replaced and nothing else is, which is copy-through at
/// the file level. The archive is the one that matters: it is megabytes, it is
/// the thing a rewrite would damage, and no code path here should have opened
/// it for writing at all.
#[test]
fn a_staged_sidecar_is_the_only_file_that_changes() {
    for slot in SLOTS {
        let (_temp, folder) = workspace(slot);
        let before = snapshot(&folder);

        let mut save = mount(&folder);
        save.stage()
            .sidecar("GLOBALVARS.res", b"deliberately not a GFF".to_vec());

        let dirty = save.dirty_files();
        assert_eq!(dirty.len(), 1, "{slot}");
        assert_eq!(dirty[0].kind, SaveFileKind::Sidecar, "{slot}");
        assert!(
            dirty[0].name().eq_ignore_ascii_case("GLOBALVARS.res"),
            "{slot}"
        );

        let replaced = save.commit().expect("commit");
        assert_eq!(replaced.len(), 1, "{slot}");

        let after = snapshot(&folder);
        assert_eq!(
            after.keys().collect::<Vec<_>>(),
            before.keys().collect::<Vec<_>>(),
            "{slot}: the folder gained or lost a file"
        );
        for (name, bytes) in &before {
            if name.eq_ignore_ascii_case("GLOBALVARS.res") {
                assert_ne!(&after[name], bytes, "{slot}: the staged file did change");
            } else {
                assert_eq!(&after[name], bytes, "{slot}: `{name}` was not staged");
            }
        }
        assert_eq!(after["GLOBALVARS.res"], b"deliberately not a GFF");
    }
}

/// Staging is forgotten by committing, so a second commit is the no-op the
/// first test describes rather than a second write of the same bytes.
#[test]
fn committing_clears_what_was_staged() {
    let (_temp, folder) = workspace("000007 - Game6");
    let mut save = mount(&folder);
    save.stage().sidecar("PARTYTABLE.res", b"one".to_vec());
    save.commit().expect("first commit");

    assert!(save.staged().is_empty());
    let after_first = snapshot(&folder);
    assert!(save.commit().expect("second commit").is_empty());
    assert_eq!(snapshot(&folder), after_first);
}

/// The engine spells its files inconsistently and a folder that has been
/// through a save manager may spell them differently again. Staging by any
/// casing has to replace the file that is there rather than create a second
/// one beside it.
#[test]
fn staging_by_a_different_casing_replaces_the_file_that_is_there() {
    let (_temp, folder) = workspace("000007 - Game6");
    let before = snapshot(&folder);

    let mut save = mount(&folder);
    save.stage().sidecar("globalvars.RES", b"replaced".to_vec());
    save.commit().expect("commit");

    let after = snapshot(&folder);
    assert_eq!(
        after.len(),
        before.len(),
        "a second file appeared: {:?}",
        after.keys().collect::<Vec<_>>()
    );
    assert_eq!(after["GLOBALVARS.res"], b"replaced");
}

/// A sidecar the folder does not have yet is created, in the engine's own
/// spelling rather than the caller's.
#[test]
fn staging_a_missing_sidecar_creates_it_the_way_the_engine_would() {
    let (_temp, folder) = workspace("000007 - Game6");
    assert!(!folder.join("pifo.ifo").exists());

    let mut save = mount(&folder);
    save.stage().sidecar("PIFO.IFO", b"staged".to_vec());
    assert_eq!(save.dirty_files()[0].name(), "pifo.ifo");

    save.commit().expect("commit");
    assert_eq!(
        std::fs::read(folder.join("pifo.ifo")).expect("read"),
        b"staged"
    );
}

/// Committing leaves no temp behind, and a temp that somehow survives is
/// disclosed as one rather than as a file worth copying.
#[test]
fn no_temp_survives_a_commit_and_a_stray_one_is_named() {
    let (_temp, folder) = workspace("000007 - Game6");
    let mut save = mount(&folder);
    save.stage().sidecar("PARTYTABLE.res", b"x".to_vec());
    save.commit().expect("commit");

    assert!(
        save.files()
            .iter()
            .all(|file| file.kind != SaveFileKind::Leftover),
        "{:?}",
        save.files()
    );

    std::fs::write(folder.join("PARTYTABLE.res.rakata-new"), b"interrupted").expect("plant");
    let reopened = mount(&folder);
    let stray = reopened
        .files()
        .iter()
        .find(|file| file.name().ends_with(".rakata-new"))
        .expect("a leftover is disclosed");
    assert_eq!(stray.kind, SaveFileKind::Leftover);
}

/// The two phases only buy anything when more than one file is staged: with a
/// single file there is nothing written-but-unrenamed for a failure to strand.
/// Stage one that succeeds and one that cannot, and the first must not reach
/// its target.
#[test]
fn a_failure_part_way_through_does_not_rename_what_was_already_written() {
    let (_temp, folder) = workspace("000007 - Game6");
    let before = snapshot(&folder);

    let mut save = mount(&folder);
    // Ordered by target, so the writable one is written first and is sitting
    // as a temp when the second fails.
    save.stage()
        .sidecar("GLOBALVARS.res", b"written first".to_vec());
    save.stage()
        .sidecar("nowhere/PARTYTABLE.res", b"cannot be".to_vec());

    let error = save
        .commit()
        .expect_err("the second temp cannot be created");
    assert!(
        matches!(error, rakata_save::CommitError::Write { .. }),
        "{error}"
    );
    assert_eq!(
        snapshot(&folder),
        before,
        "a file that was written but not staged for this failure reached its target"
    );
}

/// A failure while writing has to leave the save untouched, which is what the
/// two phases buy. Staging a sidecar whose target directory cannot be written
/// is the reachable version of a disk filling up.
#[test]
fn a_write_that_fails_leaves_every_file_as_it_was() {
    let (_temp, folder) = workspace("000007 - Game6");
    let before = snapshot(&folder);

    let mut save = mount(&folder);
    // A name with a path separator in it resolves to a directory that is not
    // there, so creating the temp fails before anything is renamed.
    save.stage()
        .sidecar("nowhere/PARTYTABLE.res", b"x".to_vec());
    let error = save.commit().expect_err("the temp cannot be created");

    assert!(
        matches!(error, rakata_save::CommitError::Write { .. }),
        "{error}"
    );
    assert_eq!(snapshot(&folder), before, "the save was modified anyway");
}

/// A commit replaces whole files, and this mount went on describing the ones
/// it was opened with: nothing failed, the reads just answered from before the
/// write.
#[test]
fn a_committed_sidecar_is_what_the_same_handle_reports() {
    let (_temp, folder) = workspace("000007 - Game6");
    let mut save = mount(&folder);
    assert!(save.globals().is_some(), "the fixture carries globals");
    assert!(!save.is_damaged());

    save.stage()
        .sidecar("GLOBALVARS.res", b"deliberately not a GFF".to_vec());
    save.commit().expect("the commit succeeds");

    assert!(
        save.globals().is_none(),
        "the mount still holds the globals it opened"
    );
    assert!(
        save.defects().iter().any(|defect| matches!(
            defect,
            rakata_save::SaveResourceDefect::SidecarWrongShape {
                name: "GLOBALVARS.res",
                ..
            }
        )),
        "{:?}",
        save.defects()
    );
}
