//! Integration tests for save discovery/index helpers.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use kotor_formats::{write_save_archive_to_vec, Erf, ErfFileType};

use kotor_save::{discover_saves, SaveLayoutKind};

#[test]
fn discover_saves_finds_embedded_and_split_layouts() {
    let root = unique_temp_path("discover-root");
    fs::create_dir_all(&root).expect("temp root should create");

    let embedded = root.join("Alpha.SAV");
    write_empty_savegame(&embedded);

    let split_dir = root.join("Slot1");
    fs::create_dir_all(&split_dir).expect("split dir should create");
    write_empty_savegame(&split_dir.join("SAVEGAME.sav"));
    fs::write(split_dir.join("savenfo.res"), b"stub").expect("savenfo stub should write");

    fs::write(root.join("ignore.txt"), b"noop").expect("noise file should write");
    fs::create_dir_all(root.join("not-a-save")).expect("noise dir should create");

    let discovered = discover_saves(&root).expect("discovery should succeed");
    assert_eq!(discovered.len(), 2);

    assert!(
        discovered
            .iter()
            .any(|entry| entry.input_path == embedded
                && entry.layout == SaveLayoutKind::EmbeddedInSav)
    );
    assert!(discovered
        .iter()
        .any(|entry| entry.input_path == split_dir && entry.layout == SaveLayoutKind::Directory));

    cleanup_path(&root);
}

#[test]
fn discover_saves_accepts_direct_embedded_path() {
    let path = unique_temp_path("direct.sav");
    write_empty_savegame(&path);

    let discovered = discover_saves(&path).expect("discovery should succeed");
    assert_eq!(discovered.len(), 1);
    assert_eq!(discovered[0].input_path, path);
    assert_eq!(discovered[0].layout, SaveLayoutKind::EmbeddedInSav);

    cleanup_path(&path);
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

fn unique_temp_path(name: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nonce = COUNTER.fetch_add(1, Ordering::Relaxed);
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time should be after epoch")
        .as_nanos();
    std::env::temp_dir().join(format!("kotor-save-discovery-{timestamp}-{nonce}-{name}"))
}

fn cleanup_path(path: &PathBuf) {
    if path.is_dir() {
        let _ = fs::remove_dir_all(path);
    } else {
        let _ = fs::remove_file(path);
    }
}
