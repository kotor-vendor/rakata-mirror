//! Integration tests for save discovery/index helpers.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use rakata_formats::{
    write_gff_to_vec, write_save_archive_to_vec, Erf, ErfFileType, Gff, GffStruct, GffValue,
};

use rakata_save::{discover_saves, SaveLayoutKind};

#[test]
fn discover_saves_finds_split_layouts() {
    let root = unique_temp_path("discover-root");
    fs::create_dir_all(&root).expect("temp root should create");

    let split_dir = root.join("Slot1");
    write_split_fixture_save(&split_dir);

    fs::write(root.join("ignore.txt"), b"noop").expect("noise file should write");
    fs::create_dir_all(root.join("not-a-save")).expect("noise dir should create");

    let discovered = discover_saves(&root).expect("discovery should succeed");
    assert_eq!(discovered.len(), 1);
    assert!(discovered
        .iter()
        .any(|entry| entry.input_path == split_dir && entry.layout == SaveLayoutKind::Directory));

    cleanup_path(&root);
}

#[test]
fn discover_saves_accepts_direct_split_file_path() {
    let save_dir = unique_temp_path("direct-split");
    write_split_fixture_save(&save_dir);
    let path = save_dir.join("savegame.sav");

    let discovered = discover_saves(&path).expect("discovery should succeed");
    assert_eq!(discovered.len(), 1);
    assert_eq!(discovered[0].input_path, save_dir);
    assert_eq!(discovered[0].layout, SaveLayoutKind::Directory);

    cleanup_path(&discovered[0].input_path);
}

#[test]
fn discover_saves_returns_empty_for_non_sav_file_path() {
    let path = unique_temp_path("note.txt");
    fs::write(&path, b"no").expect("text file should write");

    let discovered = discover_saves(&path).expect("discovery should succeed");
    assert!(discovered.is_empty());

    cleanup_path(&path);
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

fn unique_temp_path(name: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nonce = COUNTER.fetch_add(1, Ordering::Relaxed);
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time should be after epoch")
        .as_nanos();
    std::env::temp_dir().join(format!("rakata-save-discovery-{timestamp}-{nonce}-{name}"))
}

fn cleanup_path(path: &PathBuf) {
    if path.is_dir() {
        let _ = fs::remove_dir_all(path);
    } else {
        let _ = fs::remove_file(path);
    }
}
