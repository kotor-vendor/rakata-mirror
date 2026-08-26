//! Mounting the four committed saves and reaching everything they hold.
//!
//! Asserted against what each save actually contains rather than against a
//! call returning `Ok`. A `MountedSave` that mounts and exposes nothing would
//! satisfy every `is_ok()` in sight, so every accessor here has to produce a
//! count, a name or a value that came off the file.
//!
//! No install is needed and none is used: a save's own resources are all
//! inside it, and falling back to the install for a saved `GIT` would hand
//! back the module's pre-save state, which is a wrong answer rather than a
//! missing one.

use std::path::PathBuf;

use rakata_core::ResRef;
use rakata_extract::GameVfs;
use rakata_formats::GffValue;
use rakata_generics::Git;
use rakata_save::{MountedSave, SaveFileKind};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

/// Every committed save, with the module its sidecar names as active.
const SLOTS: [(&str, &str); 4] = [
    ("000000 - QUICKSAVE", "tar_m02ac"),
    ("000001 - AUTOSAVE", "unk_m41ad"),
    ("000007 - Game6", "tar_m02af"),
    ("000008 - Game7", "tar_m02ac"),
];

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(FIXTURES).join(name)
}

fn mount(name: &str) -> MountedSave {
    MountedSave::open(fixture(name), GameVfs::new()).unwrap_or_else(|error| {
        panic!("{name} should mount: {error}");
    })
}

#[test]
fn every_committed_save_mounts_undamaged() {
    for (slot, _) in SLOTS {
        let save = mount(slot);
        assert!(
            !save.is_damaged(),
            "{slot}: {:?} / archive damaged: {}",
            save.defects(),
            save.archive().is_damaged()
        );
        assert_eq!(save.folder(), fixture(slot));
    }
}

#[test]
fn the_sidecars_come_through_without_being_read_twice() {
    for (slot, last_module) in SLOTS {
        let save = mount(slot);

        let nfo = save.nfo().unwrap_or_else(|| panic!("{slot} has a savenfo"));
        assert_eq!(nfo.last_module, last_module, "{slot}");
        // The same value the folder-level read produced, because there is only
        // one read: `MountedSave` takes the slot's `Nfo` rather than parsing
        // the sidecar again.
        assert_eq!(Some(nfo), save.slot().nfo.as_ref(), "{slot}");

        assert!(save.party_table().is_some(), "{slot} has a party table");
        assert!(save.globals().is_some(), "{slot} has campaign globals");
    }
}

#[test]
fn the_flat_session_resources_decode() {
    for (slot, _) in SLOTS {
        let save = mount(slot);

        let factions = save
            .factions()
            .unwrap_or_else(|| panic!("{slot} carries REPUTE"));
        assert!(
            !factions.factions.is_empty(),
            "{slot} read an empty faction table"
        );

        let stash = save
            .stash()
            .unwrap_or_else(|| panic!("{slot} carries INVENTORY"));
        assert!(!stash.items.is_empty(), "{slot} read an empty stash");

        // Slot 0 is the first companion any playthrough recruits, and every
        // committed save is past that point.
        let recruited: Vec<usize> = save.companions().map(|(slot, _)| slot).collect();
        assert!(
            recruited.contains(&0),
            "{slot} recruited nobody, which no real save this late does: {recruited:?}"
        );
        for (index, companion) in save.companions() {
            assert!(
                !companion.tag.is_empty() || companion.appearance_type != 0,
                "{slot} slot {index} decoded to a blank creature"
            );
            assert_eq!(save.companion(index), Some(companion));
        }
        assert_eq!(save.companion(9), None, "there are nine slots, not ten");
    }
}

#[test]
fn the_active_module_hands_back_its_three_resources() {
    for (slot, last_module) in SLOTS {
        let save = mount(slot);
        let module = save
            .active_module()
            .unwrap_or_else(|| panic!("{slot} names a module the archive holds"));
        assert_eq!(module.module().to_string(), last_module);

        let ifo = module.ifo().unwrap_or_else(|e| panic!("{slot} IFO: {e}"));
        assert_eq!(&ifo.file_type, b"IFO ", "{slot}");
        assert!(!ifo.root.fields.is_empty(), "{slot} read an empty IFO");

        let are = module
            .are()
            .unwrap_or_else(|e| panic!("{slot} ARE: {e}"))
            .unwrap_or_else(|| panic!("{slot} is not an NWM module, so it has an ARE"));
        assert_eq!(&are.file_type, b"ARE ", "{slot}");

        let git = module.git().unwrap_or_else(|e| panic!("{slot} GIT: {e}"));
        assert_eq!(&git.file_type, b"GIT ", "{slot}");

        // The tree is the whole file, so a typed view is a separate step. Both
        // halves matter: the tree carries what the view drops, and the view is
        // what says the tree is a real GIT rather than any GFF.
        let typed = Git::from_gff(&git).unwrap_or_else(|e| panic!("{slot} Git: {e}"));
        assert!(
            typed.creatures.len() + typed.doors.len() + typed.placeables.len() > 0,
            "{slot} read a module with no objects in it at all"
        );
        assert!(
            git.root.field("SWVarTable").is_some(),
            "{slot} the tree keeps what the view does not model"
        );
    }
}

/// The archive is keyed by module while the `ARE` and `GIT` inside take the
/// area's name, and the two are not always equal. One committed save has a
/// module whose area name shares nothing with it.
#[test]
fn a_modules_area_name_is_read_rather_than_derived() {
    let save = mount("000001 - AUTOSAVE");
    let odd = ResRef::new("unk_m41ag").expect("literal fits a resref");
    let module = save.module(&odd).expect("the save visited it");

    assert_eq!(
        module.area().map(|area| area.to_string()),
        Some("152unk".to_owned()),
        "the area name is not derivable from the module name"
    );
    assert_eq!(&module.git().expect("GIT").file_type, b"GIT ");
}

#[test]
fn every_visited_module_is_reachable() {
    for (slot, _) in SLOTS {
        let save = mount(slot);
        let visited: Vec<ResRef> = save.modules().copied().collect();
        assert!(!visited.is_empty(), "{slot} visited no modules");

        for module in visited {
            let saved = save
                .module(&module)
                .unwrap_or_else(|| panic!("{slot} {module} enumerates but does not resolve"));
            assert!(saved.git().is_ok(), "{slot} {module} has no readable GIT");
        }
    }
}

/// A save can carry a resource no accessor names. `PC` is the known case: a
/// party-leader-swap buffer the working-directory sweep drags in, present in
/// every save taken after a swap fires. It rides along rather than being
/// rejected.
#[test]
fn an_incidental_resource_passes_through_rather_than_failing_the_mount() {
    let save = mount("000001 - AUTOSAVE");
    assert!(!save.is_damaged(), "{:?}", save.defects());

    let stray: Vec<String> = save
        .archive()
        .archive()
        .entries()
        .iter()
        .map(|entry| entry.resref.to_string())
        .filter(|name| name.eq_ignore_ascii_case("pc"))
        .collect();
    assert_eq!(
        stray.len(),
        1,
        "this fixture is the one carrying the swap buffer; if it stopped \
         doing so, this test no longer covers the incidental case"
    );
}

#[test]
fn a_folder_with_no_archive_will_not_mount() {
    let temp = tempfile::TempDir::new().expect("tempdir");
    let error =
        MountedSave::open(temp.path(), GameVfs::new()).expect_err("an empty folder is not a save");
    assert!(error.to_string().contains("SAVEGAME.sav"), "{error}");
}

/// Damage inside the folder is a diagnostic rather than a failed mount, which
/// is the whole reason opening is fallible only for the archive itself.
#[test]
fn a_damaged_sidecar_is_reported_and_the_archive_still_serves() {
    let temp = tempfile::TempDir::new().expect("tempdir");
    let folder = temp.path().join("000007 - Game6");
    std::fs::create_dir_all(&folder).expect("create");
    for entry in std::fs::read_dir(fixture("000007 - Game6")).expect("read fixture") {
        let source = entry.expect("entry").path();
        if source.is_file() {
            let name = source.file_name().expect("file name");
            std::fs::copy(&source, folder.join(name)).expect("copy");
        }
    }
    std::fs::write(folder.join("GLOBALVARS.res"), b"not a gff").expect("corrupt the sidecar");

    let save = MountedSave::open(&folder, GameVfs::new()).expect("the archive is intact");
    assert!(save.globals().is_none());
    assert!(save.is_damaged());
    assert_eq!(save.defects().len(), 1, "{:?}", save.defects());
    assert!(
        save.defects()[0].to_string().contains("GLOBALVARS.res"),
        "{:?}",
        save.defects()
    );

    // The rest of the save is untouched, which is the point.
    assert!(save.stash().is_some());
    assert!(save.active_module().is_some());
    assert!(save.nfo().is_some());
}

// -- The file set a caller needs before editing --

/// The screenshot the load menu draws, which three of the four committed saves
/// carry and the autosave does not. That split is the writer's rather than
/// damage: the autosave path leaves none.
#[test]
fn the_screenshot_decodes_where_a_writer_left_one() {
    let mut decoded = 0;
    for (slot, _) in SLOTS {
        let save = mount(slot);
        let Some(screenshot) = save
            .screenshot()
            .unwrap_or_else(|error| panic!("{slot}: {error}"))
        else {
            assert_eq!(
                slot, "000001 - AUTOSAVE",
                "{slot} should carry a screenshot"
            );
            continue;
        };
        decoded += 1;
        // Against the header rather than against a literal, so this asserts
        // the pixels match the picture rather than that both are 256.
        let width = usize::from(screenshot.header.width);
        let height = usize::from(screenshot.header.height);
        assert!(width > 0 && height > 0, "{slot} decoded to nothing");
        assert_eq!(
            screenshot.rgba_pixels.len(),
            width * height * 4,
            "{slot}: {width}x{height} did not fill its buffer"
        );
    }
    assert_eq!(decoded, 3, "the manual saves each carry a screenshot");
}

/// The roster in the module the player was standing in, which every save has.
///
/// Asserted through the five fields `SavePlayers` wraps a creature snapshot
/// in, because a list of anything at all would satisfy a length check.
#[test]
fn the_module_roster_names_the_party_standing_in_it() {
    for (slot, _) in SLOTS {
        let save = mount(slot);
        let module = save
            .active_module()
            .unwrap_or_else(|| panic!("{slot} has an active module"));
        let roster = module
            .roster()
            .unwrap_or_else(|error| panic!("{slot}: {error}"));

        assert!(
            !roster.is_empty(),
            "{slot} names nobody in {}",
            module.module()
        );
        for member in &roster {
            for label in [
                "Mod_CommntyName",
                "Mod_FirstName",
                "Mod_IsPrimaryPlr",
                "Mod_LastName",
                "ObjectId",
            ] {
                assert!(member.field(label).is_some(), "{slot}: no {label}");
            }
        }
        assert!(
            roster.iter().any(|member| matches!(
                member.field("Mod_IsPrimaryPlr"),
                Some(GffValue::UInt8(flag)) if *flag != 0
            )),
            "{slot}: no member is the primary player"
        );
    }
}

/// `pifo.ifo` is the autosave writer's alone, so one committed save answers
/// with a roster and the other three answer with none.
///
/// Its entries are not shaped like a module roster's. Both autosaves reachable
/// from here, this fixture and one on the vanilla install, carry the bare
/// creature snapshot without the five fields `SavePlayers` adds, and each
/// holds one member. That is the reason nothing models a roster entry: one
/// type would be wrong for one of the two places a roster lives.
#[test]
fn the_staged_roster_is_the_autosaves_alone_and_is_shaped_differently() {
    for (slot, _) in SLOTS {
        let save = mount(slot);
        let staged = save
            .pifo_roster()
            .unwrap_or_else(|error| panic!("{slot}: {error}"));

        let Some(staged) = staged else {
            assert_ne!(slot, "000001 - AUTOSAVE", "the autosave carries a pifo");
            continue;
        };
        assert_eq!(slot, "000001 - AUTOSAVE", "{slot} should carry no pifo");
        assert!(!staged.is_empty(), "{slot}: a pifo naming nobody");

        for member in &staged {
            // A creature snapshot, so it has these.
            assert!(member.field("FirstName").is_some(), "{slot}");
            // And none of what the module roster wraps one in.
            for label in ["Mod_CommntyName", "Mod_IsPrimaryPlr", "ObjectId"] {
                assert!(
                    member.field(label).is_none(),
                    "{slot}: a staged entry carries {label}, so the two rosters \
                     may share a shape after all"
                );
            }
        }
    }
}

/// A save is a folder, and the two committed shapes differ: an autosave
/// carries `pifo.ifo` and a manual save carries `Screen.tga`. Both have to
/// come back whole, or a backup built from this misses whichever the caller
/// did not happen to test against.
#[test]
fn every_file_in_the_folder_is_disclosed() {
    for (slot, _) in SLOTS {
        let save = mount(slot);
        let listed: Vec<String> = save
            .files()
            .iter()
            .map(|file| file.name().to_owned())
            .collect();

        let mut on_disk: Vec<String> = std::fs::read_dir(fixture(slot))
            .expect("the fixture is a directory")
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_file())
            .map(|path| {
                path.file_name()
                    .expect("named")
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        on_disk.sort();

        assert_eq!(listed, on_disk, "{slot}");
        assert!(
            listed
                .iter()
                .any(|name| name.eq_ignore_ascii_case("SAVEGAME.sav")),
            "{slot} has an archive"
        );
        assert!(listed.len() > 1, "{slot}: a save is never one file");
    }
}

#[test]
fn each_file_is_classified_by_what_the_engine_does_with_it() {
    let autosave = mount("000001 - AUTOSAVE");
    let kinds: Vec<(String, SaveFileKind)> = autosave
        .files()
        .iter()
        .map(|file| (file.name().to_ascii_lowercase(), file.kind))
        .collect();

    assert!(kinds.contains(&("savegame.sav".to_owned(), SaveFileKind::Archive)));
    // The one the autosave path writes and the manual path does not.
    assert!(kinds.contains(&("pifo.ifo".to_owned(), SaveFileKind::Sidecar)));
    assert!(kinds.contains(&("savenfo.res".to_owned(), SaveFileKind::Sidecar)));
    assert!(
        !kinds
            .iter()
            .any(|(_, kind)| *kind == SaveFileKind::Unrecognised),
        "a committed fixture holds only what the engine writes: {kinds:?}"
    );

    let manual = mount("000007 - Game6");
    assert!(manual
        .files()
        .iter()
        .any(|file| file.name().eq_ignore_ascii_case("Screen.tga")
            && file.kind == SaveFileKind::Sidecar));
}

/// A folder can hold anything a save manager left there, and a caller copying
/// the save wants it. Reported as unrecognised rather than dropped, since this
/// layer has no basis for deciding it does not belong.
#[test]
fn a_file_no_engine_wrote_is_still_part_of_the_save() {
    let temp = tempfile::TempDir::new().expect("tempdir");
    let folder = temp.path().join("000007 - Game6");
    std::fs::create_dir_all(&folder).expect("create");
    for entry in std::fs::read_dir(fixture("000007 - Game6")).expect("read fixture") {
        let source = entry.expect("entry").path();
        if source.is_file() {
            let name = source.file_name().expect("file name");
            std::fs::copy(&source, folder.join(name)).expect("copy");
        }
    }
    std::fs::write(folder.join("notes.txt"), b"a save manager left this").expect("plant");

    let save = MountedSave::open(&folder, GameVfs::new()).expect("mount");
    let stray = save
        .files()
        .iter()
        .find(|file| file.name() == "notes.txt")
        .expect("the stray file is disclosed");
    assert_eq!(stray.kind, SaveFileKind::Unrecognised);
    assert!(!save.is_damaged(), "an unknown file is not damage");
}

/// A folder whose sidecars have been swapped is reported rather than decoded.
///
/// Reading a view off a root struct cannot tell: a root carries no fourcc, so
/// a party table put where the globals belong decodes to a table of defaults
/// and the save reads as one that simply records no plot state. That is the
/// worst shape available, because nothing about it looks wrong.
#[test]
fn a_sidecar_holding_another_file_is_a_defect_rather_than_an_empty_view() {
    let temp = tempfile::TempDir::new().expect("tempdir");
    let folder = temp.path().join("000000 - QUICKSAVE");
    std::fs::create_dir_all(&folder).expect("create the slot");
    for entry in std::fs::read_dir(fixture("000000 - QUICKSAVE"))
        .expect("read the fixture")
        .flatten()
    {
        std::fs::copy(entry.path(), folder.join(entry.file_name())).expect("copy");
    }
    // The party table put where the globals belong, which is what a save
    // manager or a hand-copied folder produces.
    std::fs::copy(folder.join("PARTYTABLE.res"), folder.join("GLOBALVARS.res")).expect("swap them");

    let save = MountedSave::open(&folder, GameVfs::new()).expect("it still mounts");
    assert!(save.globals().is_none(), "a party table decoded as globals");
    assert!(
        save.defects().iter().any(|defect| matches!(
            defect,
            rakata_save::mounted::SaveResourceDefect::SidecarWrongShape { name, .. }
                if *name == "GLOBALVARS.res"
        )),
        "nothing was reported: {:?}",
        save.defects()
    );
    // The neighbour is unaffected, so the refusal is about the one file.
    assert!(save.party_table().is_some());
}
