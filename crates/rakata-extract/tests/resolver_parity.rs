//! Integration tests for `Resolver` tier behaviour against a stub
//! game install.
//!
//! The chitin tier (and the override-vs-chitin precedence) needs an
//! end-to-end test against a real `chitin.key` + BIF on disk because
//! the seek-based read path can only be exercised via the filesystem.
//! Unit tests in `resolver.rs` cover the in-memory tiers
//! (`OverrideSource`, extras) directly.

use std::error::Error;
use std::fs;

use rakata_core::ResRef;
use rakata_core::{ResourceId, ResourceType, ResourceTypeCode};
use rakata_extract::resolver::OverrideInput;
use rakata_extract::{OverrideSource, ResolutionProvenance, Resolver};
use rakata_formats::{write_bif_to_vec, write_key_to_vec, Bif, Key};
use tempfile::TempDir;

fn write_stub_install(temp_root: &std::path::Path) -> Result<ResourceId, Box<dyn Error>> {
    let dlg_type = ResourceTypeCode::from(ResourceType::Dlg);
    let resource_id = ResourceId::from_parts(0, 0)?;

    let mut bif = Bif::new();
    bif.push_resource(resource_id, dlg_type, b"chitin-data".to_vec());
    let bif_bytes = write_bif_to_vec(&bif)?;

    let mut key = Key::new();
    key.push_bif_entry(
        "data\\test.bif",
        u32::try_from(bif_bytes.len()).expect("test BIF size fits in u32"),
        0,
    );
    key.push_resource(
        ResRef::new("module").expect("valid resref"),
        dlg_type,
        resource_id,
    );
    let key_bytes = write_key_to_vec(&key)?;

    let data_dir = temp_root.join("data");
    fs::create_dir_all(&data_dir)?;
    fs::write(data_dir.join("test.bif"), bif_bytes)?;
    fs::write(temp_root.join("chitin.key"), key_bytes)?;
    Ok(resource_id)
}

#[test]
fn resolver_from_game_root_resolves_through_chitin() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    let resource_id = write_stub_install(temp.path())?;

    let resolver = Resolver::from_game_root(temp.path())?;
    let resref = ResRef::new("module")?;
    let dlg_type = ResourceTypeCode::from(ResourceType::Dlg);

    let resolved = resolver
        .resolve(&resref, dlg_type)
        .expect("must resolve from chitin");
    assert_eq!(
        resolved.provenance,
        ResolutionProvenance::KeyBif {
            bif_index: 0,
            resource_id,
        }
    );
    assert_eq!(&*resolved.data, b"chitin-data");

    // Missing resource returns None.
    let missing = ResRef::new("missing")?;
    assert!(resolver.resolve(&missing, dlg_type).is_none());

    Ok(())
}

#[test]
fn resolver_extra_override_takes_precedence_over_chitin() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;

    let dlg_type = ResourceTypeCode::from(ResourceType::Dlg);
    let extras = OverrideSource::from_inputs(vec![OverrideInput {
        resref: "module".into(),
        resource_type: dlg_type,
        data: b"override-data".to_vec(),
        source_label: "test/module.dlg".into(),
    }])?;

    let resolver = Resolver::from_game_root(temp.path())?.with_override(extras);

    let resref = ResRef::new("module")?;
    let resolved = resolver.resolve(&resref, dlg_type).expect("must resolve");
    assert_eq!(resolved.provenance, ResolutionProvenance::Override);
    assert_eq!(&*resolved.data, b"override-data");

    Ok(())
}

#[test]
fn resolver_from_game_root_loads_override_directory_files() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;

    // Add an Override/ directory at the install root with a loose
    // file that shadows nothing in chitin. Resolver::from_game_root
    // should pick it up.
    let override_dir = temp.path().join("Override");
    fs::create_dir(&override_dir)?;
    fs::write(override_dir.join("g_w_blstr.uti"), b"override-item")?;

    let resolver = Resolver::from_game_root(temp.path())?;
    let resref = ResRef::new("g_w_blstr")?;
    let resolved = resolver
        .resolve(&resref, ResourceTypeCode::from(ResourceType::Uti))
        .expect("loose override file must resolve");
    assert_eq!(resolved.provenance, ResolutionProvenance::Override);
    assert_eq!(&*resolved.data, b"override-item");

    Ok(())
}

#[test]
fn resolver_override_dir_loses_to_extra_override_layer() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;

    // Override/ holds a file; an extra override layer holds a
    // different value for the same resref. Extra layer wins.
    let override_dir = temp.path().join("Override");
    fs::create_dir(&override_dir)?;
    fs::write(override_dir.join("g_w_blstr.uti"), b"dir-version")?;

    let extras = OverrideSource::from_inputs(vec![OverrideInput {
        resref: "g_w_blstr".into(),
        resource_type: ResourceTypeCode::from(ResourceType::Uti),
        data: b"extras-version".to_vec(),
        source_label: "test/extra.uti".into(),
    }])?;

    let resolver = Resolver::from_game_root(temp.path())?.with_override(extras);
    let resref = ResRef::new("g_w_blstr")?;
    let resolved = resolver
        .resolve(&resref, ResourceTypeCode::from(ResourceType::Uti))
        .expect("must resolve");
    assert_eq!(&*resolved.data, b"extras-version");

    Ok(())
}
