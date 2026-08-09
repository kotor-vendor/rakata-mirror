//! A caller with no install reaches the same resolved type as one with an install.
//!
//! This lives in the facade because it spans two crates: `NoSource` comes out
//! of `rakata-formats` and `InstallContent` out of `rakata-extract`, while the
//! view being resolved is `rakata-generics`. Nothing below the facade can see
//! all three.
//!
//! The property is what the null source exists for. Without it a CLI reading a
//! loose file would stop at a projection while a GUI with an install reached a
//! resolved view, and display code could not be shared between them.

use rakata::core::{ResRef, ResourceType, ResourceTypeCode};
use rakata::extract::game_vfs::{GameVfs, OverrideSource};
use rakata::extract::InstallContent;
use rakata::formats::content_source::NoSource;
use rakata::formats::twoda::{write_twoda_to_vec, TwoDa, TwoDaRow};
use rakata::formats::{read_gff_from_bytes, write_key_to_vec, Key};
use rakata::generics::{Utc, UtcResolved};

use std::fs;
use tempfile::TempDir;

const TEST_UTC: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.utc"
));

/// A `racialtypes.2da` carrying a label for every row the fixture might name.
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

fn fixture_utc() -> Utc {
    let gff = read_gff_from_bytes(TEST_UTC).expect("fixture parses");
    Utc::from_gff(&gff).expect("fixture is a valid UTC")
}

#[test]
fn resolving_with_and_without_an_install_yields_one_type() {
    let utc = fixture_utc();
    let root = TempDir::new().expect("create tempdir");
    let vfs = install_with_racial_types(&root);
    let mut installed = InstallContent::new(&vfs);

    // An array is the assertion: it will not build unless both resolutions
    // are the same type, and it is the property rather than a side effect of
    // two calls happening to compile in isolation.
    let views: [UtcResolved<'_>; 2] = [utc.resolve(&mut NoSource), utc.resolve(&mut installed)];

    // And one function reads both, which is the thing a shared display path
    // would be doing.
    fn label_of(view: &UtcResolved<'_>) -> Option<String> {
        view.race_label().map(str::to_string)
    }

    let [without_install, with_install] = &views;
    assert_eq!(
        label_of(without_install),
        None,
        "a source that answers nothing leaves the label unresolved"
    );
    assert_eq!(
        label_of(with_install),
        Some(format!("Race{}", utc.race_id)),
        "the install-backed source populates it from racialtypes.2da"
    );
}

#[test]
fn the_null_source_leaves_the_views_own_data_intact() {
    // Resolution failing to populate a label is not the same as resolution
    // producing nothing. Without this the assertion above would also pass
    // against a `resolve` that returned an empty view.
    let utc = fixture_utc();
    let view = utc.resolve(&mut NoSource);

    assert_eq!(view.as_utc().tag, utc.tag);
    assert_eq!(view.as_utc().race_id, utc.race_id);
}

#[test]
fn an_install_with_no_talk_table_still_resolves_tables() {
    // The capabilities are independent: a source missing one of them answers
    // the others rather than degrading wholesale.
    let utc = fixture_utc();
    let root = TempDir::new().expect("create tempdir");
    let vfs = install_with_racial_types(&root);
    let mut installed = InstallContent::new(&vfs);

    assert!(
        installed.loaded_talk_table().is_none(),
        "the fixture root has no dialog.tlk"
    );
    assert_eq!(
        utc.resolve(&mut installed).race_label(),
        Some(format!("Race{}", utc.race_id)).as_deref()
    );
}

#[test]
fn a_resref_check_tells_absent_from_unanswerable() {
    use rakata::formats::content_source::ContentSource;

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
