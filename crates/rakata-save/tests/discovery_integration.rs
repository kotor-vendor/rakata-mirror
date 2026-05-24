//! Integration tests for save discovery/index helpers.

use std::fs;
use std::path::PathBuf;

use rakata_formats::{
    write_gff_to_vec, write_save_archive_to_vec, Erf, ErfFileType, Gff, GffStruct, GffValue,
};
use tempfile::TempDir;

use rakata_save::{discover_saves, SaveLayoutKind};

#[test]
fn discover_saves_finds_split_layouts() {
    let temp = TempDir::new().expect("create tempdir");
    let root = temp.path();

    let split_dir = root.join("Slot1");
    write_split_fixture_save(&split_dir);

    fs::write(root.join("ignore.txt"), b"noop").expect("noise file should write");
    fs::create_dir_all(root.join("not-a-save")).expect("noise dir should create");

    let discovered = discover_saves(root).expect("discovery should succeed");
    assert_eq!(discovered.len(), 1);
    assert!(discovered
        .iter()
        .any(|entry| entry.input_path == split_dir && entry.layout == SaveLayoutKind::Directory));
}

#[test]
fn discover_saves_accepts_direct_split_file_path() {
    let temp = TempDir::new().expect("create tempdir");
    let save_dir = temp.path().join("direct-split");
    write_split_fixture_save(&save_dir);
    let path = save_dir.join("savegame.sav");

    let discovered = discover_saves(&path).expect("discovery should succeed");
    assert_eq!(discovered.len(), 1);
    assert_eq!(discovered[0].input_path, save_dir);
    assert_eq!(discovered[0].layout, SaveLayoutKind::Directory);
}

#[test]
fn discover_saves_returns_empty_for_non_sav_file_path() {
    let temp = TempDir::new().expect("create tempdir");
    let path = temp.path().join("note.txt");
    fs::write(&path, b"no").expect("text file should write");

    let discovered = discover_saves(&path).expect("discovery should succeed");
    assert!(discovered.is_empty());
}

fn write_empty_savegame(path: &PathBuf) {
    let archive = Erf::new(ErfFileType::Mod);
    let bytes = write_save_archive_to_vec(&archive).expect("archive serialization should succeed");
    fs::write(path, bytes).expect("save bytes should write");
}

fn write_split_fixture_save(path: &PathBuf) {
    fs::create_dir_all(path).expect("split dir should create");
    write_empty_savegame(&path.join("savegame.sav"));
    let gff = Gff::generic(GffStruct::with_fields(
        -1,
        vec![
            rakata_formats::GffField {
                label: "SAVEGAMENAME".try_into().unwrap(),
                value: GffValue::String("Slot".into()),
            },
            rakata_formats::GffField {
                label: "AREANAME".try_into().unwrap(),
                value: GffValue::String("Area".into()),
            },
            rakata_formats::GffField {
                label: "LASTMODULE".try_into().unwrap(),
                value: GffValue::String("mod".into()),
            },
            rakata_formats::GffField {
                label: "CHEATUSED".try_into().unwrap(),
                value: GffValue::UInt8(0),
            },
            rakata_formats::GffField {
                label: "TIMEPLAYED".try_into().unwrap(),
                value: GffValue::UInt32(0),
            },
        ],
    ));
    let bytes = write_gff_to_vec(&gff).expect("gff should serialize");
    fs::write(path.join("savenfo.res"), bytes).expect("savenfo should write");
    fs::write(path.join("globalvars.res"), b"stub").expect("globalvars stub should write");
    fs::write(path.join("partytable.res"), b"stub").expect("partytable stub should write");
}
