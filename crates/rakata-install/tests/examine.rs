//! What a directory is, checked against roots this test builds.
//!
//! Synthetic rather than against the machine's own installations, which are
//! not there on someone else's disk and not there in CI. The shapes are the
//! ones measured on real installations and each test says which.

use std::fs;
use std::path::Path;

use rakata_install::{examine_directory, Game, Marker};

/// A directory that looks like a game root: the key, and whatever else is
/// asked for.
fn root_at(path: &Path, contents: &[&str]) {
    fs::create_dir_all(path).expect("create the root");
    fs::write(path.join("chitin.key"), b"not really a key").expect("write the key");
    for name in contents {
        fs::create_dir_all(path.join(name)).expect("create a directory");
    }
}

#[test]
fn a_root_is_the_directory_holding_the_key() {
    let temp = tempfile::TempDir::new().expect("tempdir");
    root_at(temp.path(), &["modules", "Override", "streamwaves"]);

    let install = examine_directory(temp.path()).expect("the key is right there");
    assert_eq!(install.root, temp.path());
    assert_eq!(install.found_at, temp.path());
    assert_eq!(install.game(), Game::KOTOR1);
}

/// Aspyr's Linux port of K2 keeps its data under `steamassets`, so the
/// directory a store installed is not the directory a VFS mounts.
#[test]
fn a_root_below_the_directory_that_was_found_is_reported_as_both() {
    let temp = tempfile::TempDir::new().expect("tempdir");
    fs::create_dir_all(temp.path().join("resources")).expect("port scaffolding");
    let assets = temp.path().join("steamassets");
    root_at(&assets, &["modules", "override", "streamvoice"]);

    let install = examine_directory(temp.path()).expect("the key is one down");
    assert_eq!(install.root, assets);
    assert_eq!(install.found_at, temp.path());
    assert_eq!(install.game(), Game::KOTOR2);
}

#[test]
fn a_directory_with_no_key_beneath_it_is_not_an_installation() {
    let temp = tempfile::TempDir::new().expect("tempdir");
    fs::create_dir_all(temp.path().join("modules")).expect("a decoy");
    fs::create_dir_all(temp.path().join("Override")).expect("a decoy");
    assert!(examine_directory(temp.path()).is_none());
}

/// A compatibility prefix maps drive letters onto real paths through symlinks,
/// and on the machine this was written on one of them points at the whole home
/// directory. Following it found a stray key in a downloads folder and called
/// it an installation.
#[test]
fn the_search_does_not_follow_a_symlink_out_of_the_tree() {
    let temp = tempfile::TempDir::new().expect("tempdir");
    let elsewhere = temp.path().join("elsewhere");
    root_at(&elsewhere, &["modules"]);

    let prefix = temp.path().join("prefix");
    fs::create_dir_all(prefix.join("dosdevices")).expect("create the prefix");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&elsewhere, prefix.join("dosdevices").join("x:"))
        .expect("map a drive letter");

    assert!(
        examine_directory(&prefix).is_none(),
        "the search walked out through the drive-letter link"
    );
    // The target is still an installation when it is named directly, so the
    // refusal is about how it was reached rather than about what it is.
    assert!(examine_directory(&elsewhere).is_some());
}

/// The strongest marker, because it is a statement by the installer and it
/// survives the directory being copied anywhere.
#[test]
fn a_gog_manifest_names_the_game_outright() {
    let temp = tempfile::TempDir::new().expect("tempdir");
    // Both voice directories, so a wrong answer cannot come from the fallback.
    root_at(temp.path(), &["streamwaves", "streamvoice"]);
    fs::write(
        temp.path().join("goggame-1421404581.info"),
        br#"{"gameId":"1421404581","name":"Star Wars - Knights of the Old Republic II"}"#,
    )
    .expect("write the manifest");

    let install = examine_directory(temp.path()).expect("a root");
    assert_eq!(install.game(), Game::KOTOR2);
    assert_eq!(install.identified.marker, Marker::GogManifest);
}

/// The fallback, and the only thing a copied folder or a disc installation
/// has. Confirmed across a Windows-layout K1, a Windows-layout K2 and Aspyr's
/// Linux K2.
#[test]
fn the_voice_directory_tells_the_two_games_apart() {
    for (directory, expected) in [("streamwaves", Game::KOTOR1), ("streamvoice", Game::KOTOR2)] {
        let temp = tempfile::TempDir::new().expect("tempdir");
        root_at(temp.path(), &[directory]);
        let install = examine_directory(temp.path()).expect("a root");
        assert_eq!(install.game(), expected, "{directory}");
        assert_eq!(install.identified.marker, Marker::VoiceDirectory);
    }
}

/// Both would be a folder somebody merged, and neither is a root that carries
/// no voice directory at all. Answering either would be inventing a fact.
#[test]
fn a_root_the_fallback_cannot_read_is_left_unrecognised() {
    for contents in [vec!["streamwaves", "streamvoice"], vec![]] {
        let temp = tempfile::TempDir::new().expect("tempdir");
        root_at(temp.path(), &contents);
        let install = examine_directory(temp.path()).expect("a root");
        assert_eq!(install.game(), Game::Unrecognised, "{contents:?}");
        assert_eq!(install.identified.marker, Marker::Nothing);
    }
}

/// Casing varies by port and by what has edited the folder: across the
/// installations measured, `Override` is capitalised on some and lowercase on
/// others, and `StreamVoice` differs between two copies of the same game.
#[test]
fn every_lookup_ignores_case() {
    let temp = tempfile::TempDir::new().expect("tempdir");
    fs::create_dir_all(temp.path()).expect("create");
    fs::write(temp.path().join("CHITIN.KEY"), b"shouting").expect("the key, shouting");
    for name in ["MODULES", "override", "TeXtUrEpAcKs", "StreamVoice"] {
        fs::create_dir_all(temp.path().join(name)).expect("create");
    }
    fs::write(temp.path().join("MODULES").join("one.rim"), b"x").expect("a module");

    let install = examine_directory(temp.path()).expect("the key is found whatever its case");
    assert_eq!(install.game(), Game::KOTOR2);
    assert_eq!(install.modules, 1);
    assert!(install.has_texture_packs);
}

/// An empty `Override` is the cheapest signal that nothing has been dropped in,
/// and it is the one worth reading rather than the casing.
#[test]
fn an_override_is_counted_whether_or_not_it_is_there() {
    let temp = tempfile::TempDir::new().expect("tempdir");
    root_at(temp.path(), &["Override", "streamwaves"]);
    let empty = examine_directory(temp.path()).expect("a root");
    assert_eq!(empty.override_entries, 0);
    assert!(empty.is_override_empty());

    fs::write(temp.path().join("Override").join("a_mod.uti"), b"x").expect("drop a file in");
    let filled = examine_directory(temp.path()).expect("a root");
    assert_eq!(filled.override_entries, 1);
    assert!(!filled.is_override_empty());

    let bare = tempfile::TempDir::new().expect("tempdir");
    root_at(bare.path(), &[]);
    assert_eq!(
        examine_directory(bare.path())
            .expect("a root")
            .override_entries,
        0,
        "a root with no Override at all counts as none rather than refusing"
    );
}

/// The search widens before it deepens, so a shallower root wins over a deeper
/// one. Depth first would take whichever the filesystem sorted first, which is
/// not a decision anybody made.
///
/// Neither root is at the candidate itself: one at the top would be found
/// first either way, and the test would prove nothing about the order.
#[test]
fn the_shallowest_root_is_the_one_reported() {
    let temp = tempfile::TempDir::new().expect("tempdir");
    // Sorts first, so a depth-first walk reaches the deeper one before it ever
    // looks at the sibling holding the shallower.
    let deeper = temp.path().join("aaa").join("nested");
    root_at(&deeper, &["streamvoice"]);
    let shallower = temp.path().join("zzz");
    root_at(&shallower, &["streamwaves"]);

    let install = examine_directory(temp.path()).expect("a root");
    assert_eq!(
        install.root, shallower,
        "a deeper root was taken over a shallower"
    );
    assert_eq!(install.game(), Game::KOTOR1);
}

/// The depth bound, from both sides.
///
/// One is what Aspyr's Linux port needs, whose key sits under `steamassets`.
/// Zero is every Steam and Windows layout.
///
/// Bare chains, so what stops the second one is the depth and cannot be the
/// budget.
#[test]
fn a_root_one_directory_down_is_found_and_two_is_not() {
    let temp = tempfile::TempDir::new().expect("tempdir");
    let ported = temp.path().join("steamassets");
    root_at(&ported, &["streamwaves"]);

    let install = examine_directory(temp.path()).expect("one down is within reach");
    assert_eq!(install.root, ported);
    assert_eq!(install.game(), Game::KOTOR1);

    // The other side of the bound, without which one is only a floor.
    let beyond = tempfile::TempDir::new().expect("tempdir");
    let chain = beyond.path().join("a").join("b");
    root_at(&chain, &["streamwaves"]);
    assert!(
        examine_directory(beyond.path()).is_none(),
        "two down was reached, so the depth is not the bound it is written as"
    );
    // The same key, the same tree, one directory closer to the candidate.
    assert!(examine_directory(beyond.path().join("a")).is_some());
}

/// A candidate too wide to finish reading is given up on rather than read out.
///
/// Wide rather than deep, which is the shape a depth cap cannot bound: enough
/// siblings at one level to exhaust the budget, with the key past them. The
/// count is one more than the budget because the candidate itself is read
/// first.
///
/// What a caller sees here is `None`, the same as an empty directory, and that
/// is deliberate for a directory somebody named: the useful next step is to
/// point somewhere else either way. Discovery keeps the two apart.
#[test]
fn a_candidate_too_wide_to_finish_is_given_up_on() {
    let temp = tempfile::TempDir::new().expect("tempdir");
    for index in 0..1_100 {
        fs::create_dir_all(temp.path().join(format!("filler{index:04}"))).expect("create");
    }
    root_at(&temp.path().join("zzz_last"), &["streamwaves"]);

    assert!(
        examine_directory(temp.path()).is_none(),
        "the search kept going past the point where it was worth it"
    );
    // Named directly it is still an installation, so the budget is about how
    // much looking is worth doing rather than about what counts as a game.
    assert!(examine_directory(temp.path().join("zzz_last")).is_some());
}
