//! Writing a save back: what changes, and everything that must not.
//!
//! The first test here is the arrival check for the whole write path. If a
//! commit with nothing staged does not leave every byte where it was, nothing
//! after it means anything, and a green suite would not say so: every other
//! test in this file asserts about the one file it staged, and would pass just
//! as well while the commit quietly rewrote the other four.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rakata_core::{ResRef, ResourceType};
use rakata_extract::GameVfs;
use rakata_formats::erf::ErfIndex;
use rakata_formats::{read_gff_from_bytes, GffDocument};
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

/// The `GIT` root labels no typed view models, which every committed fixture
/// carries. A rebuild that re-encoded a resource instead of substituting the
/// bytes it was handed would drop these, and nothing else in the file would
/// say so.
const UNMODELLED_GIT_LABELS: [&str; 5] = [
    "VarTable",
    "SWVarTable",
    "TransPending",
    "TransPendNextID",
    "TransPendCurrID",
];

/// Fields this reads straight out of an ERF header, from
/// `docs/src/formats/archives/erf.md`: where the key table starts, where the
/// resource table starts, and the fixed size of the header itself.
const KEYS_OFFSET_FIELD: usize = 24;
const RESOURCES_OFFSET_FIELD: usize = 28;
const HEADER_SIZE: usize = 0xa0;

fn u32_field(bytes: &[u8], at: usize) -> usize {
    let raw: [u8; 4] = bytes[at..at + 4].try_into().expect("four bytes");
    u32::from_le_bytes(raw)
        .try_into()
        .expect("an offset inside a save fits a usize")
}

/// How far `now` sits from `was`.
fn shift(now: u64, was: u64) -> i64 {
    let of = |value: u64| i64::try_from(value).expect("a save's offsets fit an i64");
    of(now) - of(was)
}

/// The archive's own resref, read off its entry table rather than guessed.
fn resource_of(index: &ErfIndex, resource: ResourceType) -> usize {
    index
        .entries()
        .iter()
        .position(|entry| entry.resource_type == resource.into())
        .expect("a saved module carries this resource")
}

/// The rebuild. Staging one module's `GIT` substitutes those bytes into the
/// module's nested archive and rebuilds the outer file around it.
///
/// Four claims, kept apart so a failure names which one broke. The first three
/// are fidelity: the header block, the localized string block and the key
/// table are sized from the entry counts alone and depend on no payload's
/// length, so a commit may not move any of them. None of the three was
/// assertable while the writer re-derived key casing, because the key table
/// changed on every rewrite and the assertion would have been protecting the
/// bug. The fourth is that an entry nobody staged comes through byte for byte,
/// the other module archives included. That one reads on the output rather
/// than on the work: rebuilding an archive and substituting nothing produces
/// the same bytes, so what separates a copy from a faithful rebuild is the
/// test below, which hands a commit an archive it cannot open.
#[test]
fn a_staged_module_git_moves_nothing_but_the_payloads_after_it() {
    // The fixture with the most visited modules, so "only the one that changed
    // was rebuilt" has something to be true of.
    let slot = "000001 - AUTOSAVE";
    let (_temp, folder) = workspace(slot);
    let archive_path = folder.join("SAVEGAME.sav");
    let original = Path::new(FIXTURES).join(slot).join("SAVEGAME.sav");

    let mut save = mount(&folder);
    assert!(
        save.archive().module_count() > 1,
        "one module would make the copy-through claim vacuous"
    );
    let module = save
        .active_module()
        .expect("the fixture names an active module")
        .module();

    let nested = save
        .archive()
        .module(&module)
        .expect("the module is mounted");
    let git_at = resource_of(nested, ResourceType::Git);
    let source = nested.read_entry(git_at).expect("the GIT reads");

    // A longer tag, so the rebuilt archive is a different size and the entries
    // after it have somewhere to shift to. An equal-sized edit would leave the
    // shift arithmetic below untested.
    let mut document = GffDocument::open(&source).expect("the GIT is a GFF");
    document
        .set(
            "Creature List[0].Tag",
            "a_tag_longer_than_the_one_that_was_there".to_owned(),
        )
        .expect("a saved creature carries a tag");
    let staged = document.save().expect("the edited document serializes");
    save.stage()
        .module_resource(module, ResourceType::Git, staged.clone());

    let before = ErfIndex::open(&original).expect("the fixture indexes");
    let replaced = save.commit().expect("the commit succeeds");
    assert_eq!(replaced, vec![archive_path.clone()]);
    let after = ErfIndex::open(&archive_path).expect("the rebuilt archive indexes");

    let before_bytes = std::fs::read(&original).expect("read the fixture");
    let after_bytes = std::fs::read(&archive_path).expect("read the rebuilt archive");
    let keys_at = u32_field(&before_bytes, KEYS_OFFSET_FIELD);
    let resources_at = u32_field(&before_bytes, RESOURCES_OFFSET_FIELD);
    // A save declares no localized strings, so its key table starts where the
    // header ends and there is no string block in between. Asserted rather
    // than assumed: the comparison below would pass over an empty span
    // without saying it had nothing to compare.
    assert_eq!(
        keys_at, HEADER_SIZE,
        "the fixture carries a localized string block, which this does not cover"
    );
    assert!(keys_at < resources_at, "the tables are not in header order");

    assert_eq!(
        after_bytes[..HEADER_SIZE],
        before_bytes[..HEADER_SIZE],
        "the header block changed"
    );
    assert_eq!(
        after_bytes[keys_at..resources_at],
        before_bytes[keys_at..resources_at],
        "the key table changed"
    );

    let changed = before
        .position(&module, ResourceType::Sav.into())
        .expect("the module's archive is an entry of the save");
    let moved_from = before.entries()[changed].offset;
    let delta = shift(
        after.entries()[changed].size,
        before.entries()[changed].size,
    );
    assert_ne!(delta, 0, "the rebuilt archive is the same size as before");
    assert_eq!(before.len(), after.len(), "the entry count changed");

    let mut copied = 0;
    for (at, (was, now)) in before.entries().iter().zip(after.entries()).enumerate() {
        assert_eq!(now.resref, was.resref, "entry {at} was renamed");
        assert_eq!(now.resource_type, was.resource_type, "entry {at} retyped");
        if at == changed {
            assert_eq!(now.offset, was.offset, "the rebuilt archive moved");
            continue;
        }
        if was.offset < moved_from {
            assert_eq!(
                (now.offset, now.size),
                (was.offset, was.size),
                "entry {at} sits before the change and moved anyway"
            );
        } else {
            assert_eq!(now.size, was.size, "entry {at} changed size");
            assert_eq!(
                shift(now.offset, was.offset),
                delta,
                "entry {at} did not shift with the change"
            );
        }
        assert_eq!(
            after.read_entry(at).expect("the entry reads"),
            before.read_entry(at).expect("the entry reads"),
            "entry {at} ({}) was re-encoded",
            was.resref
        );
        copied += 1;
    }
    assert_eq!(copied, before.len() - 1, "some entry was never compared");

    // The staged bytes are what came back, and what came back still carries
    // every root label no view models.
    let nested = save.archive().module(&module).expect("still mounted");
    let written = nested
        .read_entry(resource_of(nested, ResourceType::Git))
        .expect("the rebuilt GIT reads");
    assert_eq!(written, staged);
    let git = read_gff_from_bytes(&written).expect("the rebuilt GIT is a GFF");
    for label in UNMODELLED_GIT_LABELS {
        assert!(
            git.root.fields.iter().any(|field| field.label == *label),
            "`{label}` did not survive the commit"
        );
    }
}

/// A resource stored directly in the archive, which is the other half of the
/// rebuild. Looked up by name alone, because the flat set spans three resource
/// types and one of them is the untyped `0` the party stash is filed under.
#[test]
fn a_staged_session_resource_leaves_every_sidecar_alone() {
    let (_temp, folder) = workspace("000001 - AUTOSAVE");
    let before = snapshot(&folder);

    let mut save = mount(&folder);
    let name = ResRef::new("availnpc1").expect("a valid resref");
    let outer = save.archive().archive();
    let at = outer
        .position(&name, ResourceType::Utc.into())
        .expect("the fixture carries this companion");
    let source = outer.read_entry(at).expect("the snapshot reads");

    let mut document = GffDocument::open(&source).expect("the snapshot is a GFF");
    document
        .set("Gold", 4_321_u32)
        .expect("a creature carries gold");
    let staged = document.save().expect("the edited document serializes");
    save.stage().session_resource(name, staged.clone());

    assert_eq!(save.dirty_files().len(), 1);
    let replaced = save.commit().expect("the commit succeeds");
    assert_eq!(replaced.len(), 1);

    let after = snapshot(&folder);
    for (file, bytes) in &before {
        if file.eq_ignore_ascii_case("SAVEGAME.sav") {
            assert_ne!(&after[file], bytes, "the archive did not change");
        } else {
            assert_eq!(&after[file], bytes, "`{file}` was not staged");
        }
    }

    let outer = save.archive().archive();
    let at = outer
        .position(&name, ResourceType::Utc.into())
        .expect("still there");
    assert_eq!(outer.read_entry(at).expect("reads"), staged);
}

/// Which resources a save holds is not something a commit changes, so a target
/// the archive does not already carry is refused rather than added. Every one
/// of them leaves the save exactly as it was.
#[test]
fn staging_something_the_archive_does_not_hold_writes_nothing() {
    let unvisited = ResRef::new("tat_m17aa").expect("a valid resref");
    let missing = ResRef::new("no_such_resource").expect("a valid resref");

    for stage in [
        &(|staged: &mut rakata_save::Staged, visited: ResRef| {
            staged.module_resource(unvisited, ResourceType::Git, b"x".to_vec());
            let _ = visited;
        }) as &dyn Fn(&mut rakata_save::Staged, ResRef),
        &|staged, visited| staged.module_resource(visited, ResourceType::Utd, b"x".to_vec()),
        &|staged, _| staged.session_resource(missing, b"x".to_vec()),
    ] {
        let (_temp, folder) = workspace("000007 - Game6");
        let before = snapshot(&folder);
        let mut save = mount(&folder);
        let visited = save
            .active_module()
            .expect("the fixture names an active module")
            .module();

        stage(save.stage(), visited);
        let error = save.commit().expect_err("the target names nothing");
        assert!(
            matches!(
                error,
                rakata_save::CommitError::NoSuchModule { .. }
                    | rakata_save::CommitError::NoSuchModuleResource { .. }
                    | rakata_save::CommitError::NoSuchSessionResource { .. }
            ),
            "{error}"
        );
        assert_eq!(
            snapshot(&folder),
            before,
            "{error}: the save was written to"
        );
        assert!(
            !folder.join("SAVEGAME.sav.rakata-new").exists(),
            "a temp was created for a target that resolves to nothing"
        );
    }
}

/// A rename replaces the archive rather than editing it, so the open handle
/// behind the mount would go on serving the bytes that were there when the
/// save was opened. Nothing fails; the reads just answer with the old save.
/// Committing rereads for that reason, and this is what would break without
/// it: edit, commit, read back, and get the version without the edit.
#[test]
fn a_second_edit_starts_from_what_the_first_commit_wrote() {
    let (_temp, folder) = workspace("000007 - Game6");
    let mut save = mount(&folder);
    let module = save
        .active_module()
        .expect("the fixture names an active module")
        .module();

    for weather in [3_u8, 9_u8] {
        let nested = save.archive().module(&module).expect("mounted");
        let source = nested
            .read_entry(resource_of(nested, ResourceType::Git))
            .expect("the GIT reads");
        let mut document = GffDocument::open(&source).expect("the GIT is a GFF");
        document
            .set("CurrentWeather", weather)
            .expect("a GIT root field");
        save.stage().module_resource(
            module,
            ResourceType::Git,
            document.save().expect("serializes"),
        );
        save.commit().expect("the commit succeeds");

        let git = save
            .module(&module)
            .expect("mounted")
            .git()
            .expect("the rebuilt GIT reads");
        assert_eq!(
            git.root.field("CurrentWeather"),
            Some(&rakata_formats::GffValue::UInt8(weather)),
            "the commit before this one is not what was read back"
        );
    }
}

/// Copy-through where it is a behaviour rather than an equal output. A save
/// carrying a module archive whose tables will not parse is still editable
/// everywhere else, and the damaged bytes come back exactly as they went in.
///
/// A commit that opened every nested archive to write the outer file could do
/// neither.
#[test]
fn a_module_archive_that_will_not_open_is_copied_through_a_commit() {
    let (_temp, folder) = workspace("000001 - AUTOSAVE");
    let archive_path = folder.join("SAVEGAME.sav");

    let save = mount(&folder);
    let active = save
        .active_module()
        .expect("the fixture names an active module")
        .module();
    drop(save);

    // Overwrite one untouched module archive's signature, which is what
    // indexing it reads first.
    let (at, offset, size) = {
        let outer = ErfIndex::open(&archive_path).expect("the copy indexes");
        let (at, entry) = outer
            .entries()
            .iter()
            .enumerate()
            .find(|(_, entry)| {
                entry.resource_type == ResourceType::Sav.into() && entry.resref != active
            })
            .expect("the fixture holds a module besides the active one");
        (at, entry.offset, entry.size)
    };
    let mut bytes = std::fs::read(&archive_path).expect("read");
    let start = usize::try_from(offset).expect("an offset inside a save fits a usize");
    let end = start + usize::try_from(size).expect("a size inside a save fits a usize");
    bytes[start..start + 4].copy_from_slice(b"junk");
    std::fs::write(&archive_path, &bytes).expect("write");
    let damaged = bytes[start..end].to_vec();

    let mut save = mount(&folder);
    assert!(save.is_damaged(), "the corruption was not noticed");
    assert_eq!(save.archive().module_defects().len(), 1);

    let nested = save.archive().module(&active).expect("the active module");
    let git_at = resource_of(nested, ResourceType::Git);
    let source = nested.read_entry(git_at).expect("the GIT reads");
    let mut document = GffDocument::open(&source).expect("the GIT is a GFF");
    document
        .set("CurrentWeather", 5_u8)
        .expect("a GIT root field");
    save.stage().module_resource(
        active,
        ResourceType::Git,
        document.save().expect("serializes"),
    );
    save.commit()
        .expect("a damaged module elsewhere does not block the commit");

    let outer = ErfIndex::open(&archive_path).expect("the rebuilt archive indexes");
    assert_eq!(
        outer.read_entry(at).expect("the damaged entry still reads"),
        damaged,
        "the damaged archive did not come through untouched"
    );
}
