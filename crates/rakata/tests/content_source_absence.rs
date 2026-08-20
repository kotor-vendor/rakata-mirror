//! A content source distinguishes "not there" from "I cannot say".
//!
//! This lives in the facade because it spans two crates: `NoSource` comes out
//! of `rakata-formats` and `InstallContent` out of `rakata-extract`, and
//! nothing below the facade can see both.
//!
//! The distinction is what the null source exists for. A caller with no
//! install must not be told a resource is missing, because it was never in a
//! position to look; a caller with one can answer either way.

use rakata::core::{ResRef, ResourceType, ResourceTypeCode};
use rakata::extract::game_vfs::{GameVfs, OverrideSource};
use rakata::extract::InstallContent;
use rakata::formats::content_source::{ContentSource, NoSource};
use rakata::formats::twoda::{write_twoda_to_vec, TwoDa, TwoDaRow};
use rakata::formats::{write_key_to_vec, Key};

use std::fs;
use tempfile::TempDir;

/// A `racialtypes.2da` carrying a label for every row a fixture might name.
fn racial_types() -> TwoDa {
    TwoDa {
        headers: vec!["label".to_string()],
        rows: (0..64)
            .map(|index| TwoDaRow {
                label: index.to_string(),
                cells: vec![format!("Race{index}")],
            })
            .collect(),
    }
}

/// An install holding nothing but `racialtypes.2da`.
fn install_with_racial_types(root: &TempDir) -> GameVfs {
    fs::write(
        root.path().join("chitin.key"),
        write_key_to_vec(&Key::new()).expect("write key"),
    )
    .expect("write fixture");

    let mut overrides = OverrideSource::new();
    overrides
        .add_entry(
            "racialtypes",
            ResourceTypeCode::from(ResourceType::TwoDa),
            write_twoda_to_vec(&racial_types()).expect("write 2da"),
            "test",
        )
        .expect("add override entry");

    GameVfs::from_game_root(root.path())
        .expect("mount the fixture root")
        .with_override(overrides)
}

#[test]
fn a_resref_check_tells_absent_from_unanswerable() {
    let root = TempDir::new().expect("create tempdir");
    let vfs = install_with_racial_types(&root);
    let mut installed = InstallContent::new(&vfs);
    let twoda = ResourceTypeCode::from(ResourceType::TwoDa);
    let absent = ResRef::new("appearance").expect("valid resref");

    assert_eq!(
        NoSource.resource_exists(&absent, twoda),
        None,
        "a source with no install must not claim the resource is missing"
    );
    assert_eq!(installed.resource_exists(&absent, twoda), Some(false));
    assert_eq!(
        installed.resource_exists(&ResRef::new("racialtypes").expect("valid resref"), twoda),
        Some(true)
    );
}

#[test]
fn an_install_answers_tables_without_a_talk_table() {
    // The capabilities are independent: a source missing one of them answers
    // the others rather than degrading wholesale.
    let root = TempDir::new().expect("create tempdir");
    let vfs = install_with_racial_types(&root);
    let mut installed = InstallContent::new(&vfs);

    assert!(
        installed.loaded_talk_table().is_none(),
        "the fixture root has no dialog.tlk"
    );
    assert!(installed.twoda("racialtypes").is_some());
}
