//! Integration tests for `GameVfs` tier behaviour against a stub
//! game install.
//!
//! The chitin tier (and the override-vs-chitin precedence) needs an
//! end-to-end test against a real `chitin.key` + BIF on disk because
//! the seek-based read path can only be exercised via the filesystem.
//! Unit tests in `resolver.rs` cover the in-memory tiers
//! (`OverrideSource`, extras) directly.

use std::error::Error;
use std::fs;
use std::path::Path;

use rakata_core::ResRef;
use rakata_core::{ResourceId, ResourceType, ResourceTypeCode};
use rakata_extract::game_vfs::OverrideInput;
use rakata_extract::OverridePayload;
use rakata_extract::{GameVfs, GameVfsError, OverrideSource, ResolutionProvenance};
use rakata_formats::{write_bif_to_vec, write_key_to_vec, write_rim_to_vec, Bif, Key, Rim};
use tempfile::TempDir;

fn write_module_rim(
    modules_dir: &Path,
    module_root: &str,
    resref: &str,
    resource_type: ResourceTypeCode,
    payload: &[u8],
) -> Result<(), Box<dyn Error>> {
    let mut rim = Rim::new();
    rim.push_resource(ResRef::new(resref)?, resource_type, payload.to_vec());
    let bytes = write_rim_to_vec(&rim)?;
    fs::write(modules_dir.join(format!("{module_root}.rim")), bytes)?;
    Ok(())
}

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

    let resolver = GameVfs::from_game_root(temp.path())?;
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
        payload: OverridePayload::Bytes(b"override-data".to_vec()),
        source_label: "test/module.dlg".into(),
    }])?;

    let resolver = GameVfs::from_game_root(temp.path())?.with_override(extras);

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
    // file that shadows nothing in chitin. GameVfs::from_game_root
    // should pick it up.
    let override_dir = temp.path().join("Override");
    fs::create_dir(&override_dir)?;
    fs::write(override_dir.join("g_w_blstr.uti"), b"override-item")?;

    let resolver = GameVfs::from_game_root(temp.path())?;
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
        payload: OverridePayload::Bytes(b"extras-version".to_vec()),
        source_label: "test/extra.uti".into(),
    }])?;

    let resolver = GameVfs::from_game_root(temp.path())?.with_override(extras);
    let resref = ResRef::new("g_w_blstr")?;
    let resolved = resolver
        .resolve(&resref, ResourceTypeCode::from(ResourceType::Uti))
        .expect("must resolve");
    assert_eq!(&*resolved.data, b"extras-version");

    Ok(())
}

// -- Active-module tier (load_module / unload_module) --

#[test]
fn load_module_mounts_active_module_tier() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;

    let dlg_type = ResourceTypeCode::from(ResourceType::Dlg);
    let modules_dir = temp.path().join("modules");
    fs::create_dir(&modules_dir)?;
    write_module_rim(
        &modules_dir,
        "danm13",
        "danm13_dlg",
        dlg_type,
        b"module-data",
    )?;

    let mut vfs = GameVfs::from_game_root(temp.path())?;
    assert!(vfs.active_module().is_none());

    let module_only = ResRef::new("danm13_dlg")?;
    assert!(
        vfs.resolve(&module_only, dlg_type).is_none(),
        "module resource must not resolve before load_module"
    );

    vfs.load_module("danm13")?;
    assert_eq!(vfs.active_module(), Some("danm13"));

    let resolved = vfs
        .resolve(&module_only, dlg_type)
        .expect("module tier must serve the resource after load_module");
    assert!(matches!(
        resolved.provenance,
        ResolutionProvenance::Composite(_)
    ));
    assert_eq!(&*resolved.data, b"module-data");

    Ok(())
}

#[test]
fn unload_module_clears_active_module_tier() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;

    let dlg_type = ResourceTypeCode::from(ResourceType::Dlg);
    let modules_dir = temp.path().join("modules");
    fs::create_dir(&modules_dir)?;
    write_module_rim(
        &modules_dir,
        "danm13",
        "danm13_dlg",
        dlg_type,
        b"module-data",
    )?;

    let mut vfs = GameVfs::from_game_root(temp.path())?;
    vfs.load_module("danm13")?;
    let module_only = ResRef::new("danm13_dlg")?;
    assert!(vfs.resolve(&module_only, dlg_type).is_some());

    vfs.unload_module();
    assert!(vfs.active_module().is_none());
    assert!(
        vfs.resolve(&module_only, dlg_type).is_none(),
        "module-only resource must stop resolving after unload"
    );

    Ok(())
}

#[test]
fn load_module_reloading_same_name_is_idempotent() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;

    let dlg_type = ResourceTypeCode::from(ResourceType::Dlg);
    let modules_dir = temp.path().join("modules");
    fs::create_dir(&modules_dir)?;
    write_module_rim(
        &modules_dir,
        "danm13",
        "danm13_dlg",
        dlg_type,
        b"first-load",
    )?;

    let mut vfs = GameVfs::from_game_root(temp.path())?;
    vfs.load_module("danm13")?;
    let module_only = ResRef::new("danm13_dlg")?;
    assert_eq!(
        &*vfs.resolve(&module_only, dlg_type).unwrap().data,
        b"first-load"
    );

    // Rewrite the underlying RIM, then reload. The active module
    // should reflect the new bytes.
    write_module_rim(&modules_dir, "danm13", "danm13_dlg", dlg_type, b"reloaded")?;
    vfs.load_module("danm13")?;
    assert_eq!(
        &*vfs.resolve(&module_only, dlg_type).unwrap().data,
        b"reloaded"
    );

    Ok(())
}

#[test]
fn load_module_different_name_swaps_active_module() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;

    let dlg_type = ResourceTypeCode::from(ResourceType::Dlg);
    let modules_dir = temp.path().join("modules");
    fs::create_dir(&modules_dir)?;
    write_module_rim(
        &modules_dir,
        "danm13",
        "danm13_dlg",
        dlg_type,
        b"danm13-data",
    )?;
    write_module_rim(&modules_dir, "m01aa", "m01aa_dlg", dlg_type, b"m01aa-data")?;

    let mut vfs = GameVfs::from_game_root(temp.path())?;
    vfs.load_module("danm13")?;
    assert_eq!(vfs.active_module(), Some("danm13"));
    let danm13_resource = ResRef::new("danm13_dlg")?;
    let m01aa_resource = ResRef::new("m01aa_dlg")?;
    assert!(vfs.resolve(&danm13_resource, dlg_type).is_some());
    assert!(vfs.resolve(&m01aa_resource, dlg_type).is_none());

    vfs.load_module("m01aa")?;
    assert_eq!(vfs.active_module(), Some("m01aa"));
    assert!(
        vfs.resolve(&danm13_resource, dlg_type).is_none(),
        "previously-active module's resources stop resolving after swap"
    );
    assert!(vfs.resolve(&m01aa_resource, dlg_type).is_some());

    Ok(())
}

#[test]
fn load_module_missing_name_returns_module_not_found() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;
    let modules_dir = temp.path().join("modules");
    fs::create_dir(&modules_dir)?;

    let mut vfs = GameVfs::from_game_root(temp.path())?;
    let err = vfs
        .load_module("nope")
        .expect_err("no module files for `nope` must surface as ModuleNotFound");
    assert!(matches!(err, GameVfsError::ModuleNotFound { ref name } if name == "nope"));
    assert!(vfs.active_module().is_none());

    Ok(())
}

#[test]
fn load_module_without_game_root_returns_no_game_root() -> Result<(), Box<dyn Error>> {
    let mut vfs = GameVfs::new();
    let err = vfs
        .load_module("danm13")
        .expect_err("GameVfs::new has no game root, load_module must fail");
    assert!(matches!(err, GameVfsError::NoGameRoot));
    Ok(())
}

#[test]
fn override_dir_takes_precedence_over_active_module() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;

    let uti_type = ResourceTypeCode::from(ResourceType::Uti);
    // Override/ and the module both hold `g_w_blstr`. The override wins:
    // the engine's key-table walk probes the override directory ahead of
    // any ERF or RIM, and a module is built from those. Replacing a file a
    // module ships is what the directory is for.
    let override_dir = temp.path().join("Override");
    fs::create_dir(&override_dir)?;
    fs::write(override_dir.join("g_w_blstr.uti"), b"override-version")?;

    // The module also carries a resref the override does not, so the module
    // tier still has to be reachable rather than merely outranked.
    let modules_dir = temp.path().join("modules");
    fs::create_dir(&modules_dir)?;
    let mut rim = Rim::new();
    rim.push_resource(
        ResRef::new("g_w_blstr")?,
        uti_type,
        b"module-version".to_vec(),
    );
    rim.push_resource(
        ResRef::new("g_a_mod_only")?,
        uti_type,
        b"module-only".to_vec(),
    );
    fs::write(modules_dir.join("danm13.rim"), write_rim_to_vec(&rim)?)?;

    let mut vfs = GameVfs::from_game_root(temp.path())?;
    vfs.load_module("danm13")?;

    let contested = ResRef::new("g_w_blstr")?;
    let resolved = vfs.resolve(&contested, uti_type).expect("must resolve");
    assert_eq!(resolved.provenance, ResolutionProvenance::Override);
    assert_eq!(&*resolved.data, b"override-version");

    // The override tier sitting above the module must not shadow resrefs it
    // does not carry. Without this the same assertions would pass against a
    // walk that had dropped the module tier entirely.
    let module_only = ResRef::new("g_a_mod_only")?;
    let resolved = vfs
        .resolve(&module_only, uti_type)
        .expect("module-only resource must still resolve");
    assert!(matches!(
        resolved.provenance,
        ResolutionProvenance::Composite(_)
    ));
    assert_eq!(&*resolved.data, b"module-only");

    // Unloading takes the module tier away, and the override is unaffected.
    vfs.unload_module();
    assert!(vfs.resolve(&module_only, uti_type).is_none());
    let resolved = vfs
        .resolve(&contested, uti_type)
        .expect("must still resolve");
    assert_eq!(resolved.provenance, ResolutionProvenance::Override);
    assert_eq!(&*resolved.data, b"override-version");

    Ok(())
}

// -- Install-wide enumeration (for_each_resource / _pair) --

#[test]
fn for_each_resource_walks_every_tier_and_every_module() -> Result<(), Box<dyn Error>> {
    use rakata_extract::ResourceOrigin;

    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;

    let uti_type = ResourceTypeCode::from(ResourceType::Uti);
    // Override/ contributes one UTI.
    let override_dir = temp.path().join("Override");
    fs::create_dir(&override_dir)?;
    fs::write(override_dir.join("override_item.uti"), b"override-bytes")?;

    // Two modules, each contributing one UTI.
    let modules_dir = temp.path().join("modules");
    fs::create_dir(&modules_dir)?;
    write_module_rim(
        &modules_dir,
        "danm13",
        "danm13_item",
        uti_type,
        b"danm13-bytes",
    )?;
    write_module_rim(
        &modules_dir,
        "m01aa",
        "m01aa_item",
        uti_type,
        b"m01aa-bytes",
    )?;

    let vfs = GameVfs::from_game_root(temp.path())?;

    let mut hits: Vec<(String, Vec<u8>, ResourceOrigin)> = Vec::new();
    vfs.for_each_resource(ResourceType::Uti, |resref, data, origin| {
        hits.push((resref.to_string(), data.to_vec(), origin));
    })?;

    // Three distinct resrefs, one per source.
    let names: std::collections::BTreeSet<&str> = hits.iter().map(|(n, _, _)| n.as_str()).collect();
    assert_eq!(
        names,
        ["danm13_item", "m01aa_item", "override_item"]
            .iter()
            .copied()
            .collect()
    );

    // Origins match where each came from.
    for (name, _, origin) in &hits {
        match name.as_str() {
            "override_item" => assert!(matches!(origin, ResourceOrigin::OverrideDir { .. })),
            "danm13_item" | "m01aa_item" => {
                assert!(matches!(origin, ResourceOrigin::Module { .. }))
            }
            other => panic!("unexpected resource: {other}"),
        }
    }

    Ok(())
}

#[test]
fn for_each_resource_dedupes_with_first_tier_winning() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;

    let uti_type = ResourceTypeCode::from(ResourceType::Uti);
    // Same resref in three tiers: extra override, Override/, module.
    let override_dir = temp.path().join("Override");
    fs::create_dir(&override_dir)?;
    fs::write(override_dir.join("g_w_blstr.uti"), b"override-dir")?;

    let modules_dir = temp.path().join("modules");
    fs::create_dir(&modules_dir)?;
    write_module_rim(&modules_dir, "danm13", "g_w_blstr", uti_type, b"module")?;

    let extras = OverrideSource::from_inputs(vec![OverrideInput {
        resref: "g_w_blstr".into(),
        resource_type: uti_type,
        payload: OverridePayload::Bytes(b"extra".to_vec()),
        source_label: "test/extra.uti".into(),
    }])?;
    let vfs = GameVfs::from_game_root(temp.path())?.with_override(extras);

    let mut hits = Vec::new();
    vfs.for_each_resource(ResourceType::Uti, |_resref, data, _origin| {
        hits.push(data.to_vec());
    })?;

    // Only one yield, extra-override wins because it's highest tier.
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0], b"extra");

    Ok(())
}

#[test]
fn for_each_resource_ranks_override_dir_above_the_active_module() -> Result<(), Box<dyn Error>> {
    use rakata_extract::ResourceOrigin;

    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;

    // Deliberately no extra-override layer. With one present the extra wins
    // whichever way the remaining tiers are ordered, so a test carrying one
    // cannot tell the two orders apart.
    let uti_type = ResourceTypeCode::from(ResourceType::Uti);
    let override_dir = temp.path().join("Override");
    fs::create_dir(&override_dir)?;
    fs::write(override_dir.join("g_w_blstr.uti"), b"override-dir")?;

    let modules_dir = temp.path().join("modules");
    fs::create_dir(&modules_dir)?;
    write_module_rim(&modules_dir, "danm13", "g_w_blstr", uti_type, b"module")?;

    let mut vfs = GameVfs::from_game_root(temp.path())?;
    vfs.load_module("danm13")?;

    let mut hits = Vec::new();
    vfs.for_each_resource(ResourceType::Uti, |_resref, data, origin| {
        hits.push((data.to_vec(), origin));
    })?;

    assert_eq!(hits.len(), 1, "one resref, one yield");
    assert_eq!(hits[0].0, b"override-dir");
    assert!(
        matches!(hits[0].1, ResourceOrigin::OverrideDir { .. }),
        "enumeration reported {:?}, not the override directory",
        hits[0].1
    );

    // Pinned against resolve in the same test on purpose. Enumeration's
    // contract is the set of resources resolve could return, and the two are
    // separate hardcoded tier walks that have no shared ordering to keep them
    // honest. Asserting them apart is how they drifted in the first place.
    let resolved = vfs
        .resolve(&ResRef::new("g_w_blstr")?, uti_type)
        .expect("must resolve");
    assert_eq!(resolved.provenance, ResolutionProvenance::Override);
    assert_eq!(&*resolved.data, &hits[0].0[..]);

    Ok(())
}

// -- Catalogue primitives (list_modules, open_module, has_module,
//    module_files, modules_dir, load_module_at) --

#[test]
fn list_modules_dedupes_and_sorts_by_root() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;
    let dlg_type = ResourceTypeCode::from(ResourceType::Dlg);
    let modules_dir = temp.path().join("modules");
    fs::create_dir(&modules_dir)?;
    // m01aa has three archives (rim + _s.rim + _dlg.erf), but the
    // root only appears once. danm13 has just the base rim.
    write_module_rim(&modules_dir, "m01aa", "x", dlg_type, b"x")?;
    fs::write(modules_dir.join("m01aa_s.rim"), b"")?;
    fs::write(modules_dir.join("m01aa_dlg.erf"), b"")?;
    write_module_rim(&modules_dir, "danm13", "y", dlg_type, b"y")?;
    // An unrecognized-suffix file should be ignored.
    fs::write(modules_dir.join("readme.txt"), b"")?;

    let vfs = GameVfs::from_game_root(temp.path())?;
    let names = vfs.list_modules()?;
    assert_eq!(names, vec!["danm13".to_string(), "m01aa".to_string()]);
    Ok(())
}

#[test]
fn list_modules_returns_empty_when_modules_dir_missing() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;
    // No modules/ directory.
    let vfs = GameVfs::from_game_root(temp.path())?;
    assert!(vfs.list_modules()?.is_empty());
    Ok(())
}

#[test]
fn list_modules_without_game_root_errors() {
    let vfs = GameVfs::new();
    let err = vfs.list_modules().expect_err("no game root");
    assert!(matches!(err, GameVfsError::NoGameRoot));
}

#[test]
fn has_module_returns_true_when_files_exist() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;
    let modules_dir = temp.path().join("modules");
    fs::create_dir(&modules_dir)?;
    let dlg_type = ResourceTypeCode::from(ResourceType::Dlg);
    write_module_rim(&modules_dir, "danm13", "x", dlg_type, b"x")?;

    let vfs = GameVfs::from_game_root(temp.path())?;
    assert!(vfs.has_module("danm13")?);
    assert!(!vfs.has_module("nope")?);
    Ok(())
}

#[test]
fn open_module_does_not_touch_active_module() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;
    let dlg_type = ResourceTypeCode::from(ResourceType::Dlg);
    let modules_dir = temp.path().join("modules");
    fs::create_dir(&modules_dir)?;
    write_module_rim(&modules_dir, "danm13", "danm13_dlg", dlg_type, b"danm13")?;
    write_module_rim(&modules_dir, "m01aa", "m01aa_dlg", dlg_type, b"m01aa")?;

    let mut vfs = GameVfs::from_game_root(temp.path())?;
    vfs.load_module("danm13")?;
    assert_eq!(vfs.active_module(), Some("danm13"));

    // open_module a different module; active stays as danm13.
    let m01aa = vfs.open_module("m01aa")?;
    assert_eq!(m01aa.module_root(), "m01aa");
    assert_eq!(vfs.active_module(), Some("danm13"));
    Ok(())
}

#[test]
fn module_files_lists_files_in_engine_precedence_order() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;
    let modules_dir = temp.path().join("modules");
    fs::create_dir(&modules_dir)?;
    // Out-of-order on disk; module_files should return them in
    // precedence order regardless.
    fs::write(modules_dir.join("danm13.rim"), b"")?;
    fs::write(modules_dir.join("danm13_s.rim"), b"")?;
    fs::write(modules_dir.join("danm13_dlg.erf"), b"")?;
    fs::write(modules_dir.join("danm13.mod"), b"")?;

    let vfs = GameVfs::from_game_root(temp.path())?;
    let files = vfs.module_files("danm13")?;
    let names: Vec<String> = files
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        vec![
            "danm13_dlg.erf".to_string(),
            "danm13_s.rim".to_string(),
            "danm13.rim".to_string(),
            "danm13.mod".to_string(),
        ]
    );
    Ok(())
}

#[test]
fn module_files_returns_empty_when_no_files_match() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;
    fs::create_dir(temp.path().join("modules"))?;

    let vfs = GameVfs::from_game_root(temp.path())?;
    assert!(vfs.module_files("nope")?.is_empty());
    Ok(())
}

#[test]
fn modules_dir_returns_install_modules_path() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;
    let modules = temp.path().join("Modules");
    fs::create_dir(&modules)?;

    let vfs = GameVfs::from_game_root(temp.path())?;
    let resolved = vfs.modules_dir().expect("game_root set");
    assert_eq!(resolved, modules.as_path());
    Ok(())
}

#[test]
fn modules_dir_none_without_game_root() {
    let vfs = GameVfs::new();
    assert!(vfs.modules_dir().is_none());
}

#[test]
fn load_module_at_loads_from_arbitrary_directory() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    // No game root for this VFS; we mount directly from a build
    // directory outside the install layout.
    let build_dir = temp.path().join("build");
    fs::create_dir(&build_dir)?;
    let dlg_type = ResourceTypeCode::from(ResourceType::Dlg);
    write_module_rim(
        &build_dir,
        "wip_module",
        "wip_dlg",
        dlg_type,
        b"build-output",
    )?;

    let mut vfs = GameVfs::new();
    vfs.load_module_at(&build_dir, "wip_module")?;
    assert_eq!(vfs.active_module(), Some("wip_module"));
    let resref = ResRef::new("wip_dlg")?;
    let resolved = vfs.resolve(&resref, dlg_type).expect("must resolve");
    assert_eq!(&*resolved.data, b"build-output");
    Ok(())
}

#[test]
fn load_module_at_missing_returns_module_not_found() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    let mut vfs = GameVfs::new();
    let err = vfs
        .load_module_at(temp.path(), "nope")
        .expect_err("must fail");
    assert!(matches!(err, GameVfsError::ModuleNotFound { ref name } if name == "nope"));
    Ok(())
}

#[test]
fn for_each_resource_pair_yields_companion_when_present() -> Result<(), Box<dyn Error>> {
    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;

    // Override/ contributes an MDL and its MDX companion.
    let override_dir = temp.path().join("Override");
    fs::create_dir(&override_dir)?;
    fs::write(override_dir.join("model.mdl"), b"mdl-bytes")?;
    fs::write(override_dir.join("model.mdx"), b"mdx-bytes")?;
    // And a second MDL with no companion.
    fs::write(override_dir.join("lonely.mdl"), b"lonely-mdl")?;

    let vfs = GameVfs::from_game_root(temp.path())?;

    let mut hits: Vec<(String, Vec<u8>, Option<Vec<u8>>)> = Vec::new();
    vfs.for_each_resource_pair(
        ResourceType::Mdl,
        ResourceType::Mdx,
        |resref, primary, companion, _origin| {
            hits.push((
                resref.to_string(),
                primary.to_vec(),
                companion.map(|c| c.to_vec()),
            ));
        },
    )?;

    hits.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].0, "lonely");
    assert_eq!(hits[0].1, b"lonely-mdl");
    assert_eq!(hits[0].2, None);
    assert_eq!(hits[1].0, "model");
    assert_eq!(hits[1].1, b"mdl-bytes");
    assert_eq!(hits[1].2, Some(b"mdx-bytes".to_vec()));

    Ok(())
}

#[test]
fn for_each_resource_pair_finds_companion_in_same_transient_module() -> Result<(), Box<dyn Error>> {
    // Regression: the companion lookup for a primary yielded from a
    // transient (non-active) module must consult that same module
    // first. Previously the pair callback used GameVfs::resolve,
    // which only knows about self.active_module and so returned None
    // for every per-module MDL/MDX pair.
    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;

    let mdl_type = ResourceTypeCode::from(ResourceType::Mdl);
    let mdx_type = ResourceTypeCode::from(ResourceType::Mdx);

    let modules_dir = temp.path().join("modules");
    fs::create_dir(&modules_dir)?;
    let mut rim = Rim::new();
    rim.push_resource(ResRef::new("c_drd")?, mdl_type, b"mdl-bytes".to_vec());
    rim.push_resource(ResRef::new("c_drd")?, mdx_type, b"mdx-bytes".to_vec());
    fs::write(modules_dir.join("danm13.rim"), write_rim_to_vec(&rim)?)?;

    let vfs = GameVfs::from_game_root(temp.path())?;
    assert!(vfs.active_module().is_none());

    let mut hits: Vec<(String, Vec<u8>, Option<Vec<u8>>)> = Vec::new();
    vfs.for_each_resource_pair(
        ResourceType::Mdl,
        ResourceType::Mdx,
        |resref, primary, companion, _origin| {
            hits.push((
                resref.to_string(),
                primary.to_vec(),
                companion.map(|c| c.to_vec()),
            ));
        },
    )?;

    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].0, "c_drd");
    assert_eq!(hits[0].1, b"mdl-bytes");
    assert_eq!(hits[0].2, Some(b"mdx-bytes".to_vec()));

    Ok(())
}

// -- Read failures are distinguishable from absence (#88) --

#[test]
fn a_damaged_entry_is_distinguishable_from_an_absent_one() -> Result<(), Box<dyn Error>> {
    use rakata_extract::DefectTier;

    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;

    let bif = temp.path().join("data").join("test.bif");
    let intact = fs::read(&bif)?;
    assert!(intact.len() > 20, "stub BIF is long enough to truncate");

    // Control: intact, the resource resolves and reports nothing wrong. Without
    // this the damaged assertions below would also pass against a stub that
    // never resolved anything for an unrelated reason.
    {
        let healthy = GameVfs::from_game_root(temp.path())?;
        let found = healthy.resolve_reporting(
            &ResRef::new("module")?,
            ResourceTypeCode::from(ResourceType::Dlg),
        );
        assert!(
            found.hit.is_some(),
            "control must resolve before truncation"
        );
        assert!(!found.is_damaged());
    }

    // The KEY still names `module`, so the resource exists as far as lookup is
    // concerned. Truncating the BIF makes the payload read fail, which is the
    // exact shape the old code discarded: present, and did not come back.
    fs::write(&bif, &intact[..20])?;

    let vfs = GameVfs::from_game_root(temp.path())?;
    let dlg_type = ResourceTypeCode::from(ResourceType::Dlg);

    let damaged = ResRef::new("module")?;
    let absent = ResRef::new("nosuchthing")?;

    // Both come back as `None`, which is the whole problem.
    assert!(vfs.resolve(&damaged, dlg_type).is_none());
    assert!(vfs.resolve(&absent, dlg_type).is_none());

    // And they are now told apart.
    let damaged = vfs.resolve_reporting(&damaged, dlg_type);
    assert!(damaged.hit.is_none());
    assert!(damaged.is_damaged(), "a failed read must be reported");
    assert!(!damaged.is_absent());
    assert_eq!(damaged.defects.len(), 1);
    assert_eq!(damaged.defects[0].tier, DefectTier::Chitin);
    assert_eq!(damaged.defects[0].resref, Some(ResRef::new("module")?));
    assert!(!damaged.defects[0].reason.is_empty(), "reason must say why");

    let absent = vfs.resolve_reporting(&absent, dlg_type);
    assert!(absent.hit.is_none());
    assert!(absent.is_absent(), "nothing held it and nothing failed");
    assert!(!absent.is_damaged());
    assert!(absent.defects.is_empty());

    Ok(())
}

#[test]
fn enumeration_reports_the_same_defects_the_resolve_walk_does() -> Result<(), Box<dyn Error>> {
    use rakata_extract::DefectTier;

    let temp = TempDir::new()?;
    write_stub_install(temp.path())?;

    let bif = temp.path().join("data").join("test.bif");
    let intact = fs::read(&bif)?;
    fs::write(&bif, &intact[..20])?;

    let vfs = GameVfs::from_game_root(temp.path())?;

    // The two walks are separate hardcoded tier ladders. Asserting only the
    // resolve side would let enumeration keep swallowing errors silently, which
    // is how the tier order drifted before.
    let mut yielded = 0usize;
    let defects = vfs.for_each_resource(ResourceType::Dlg, |_r, _d, _o| yielded += 1)?;

    assert_eq!(yielded, 0, "the only DLG is unreadable, so none is yielded");
    assert_eq!(defects.len(), 1);
    assert_eq!(defects[0].tier, DefectTier::Chitin);

    Ok(())
}

// -- The override tier reads on resolve, not on mount --

/// Mounting an override directory does not read what is in it.
///
/// The guard uses a populated directory of deliberately large files. Every
/// measurement before this one was taken against a vanilla install, whose
/// `Override` is empty, so it reported this tier as free whether it read the
/// files or not: a test that mounts an empty directory cannot exhibit the
/// property at all.
///
/// The numbers are a size ratio rather than an absolute. What is asserted is
/// that mounting costs something unrelated to what the directory holds, which
/// is the property; how many bytes a process happens to occupy is not.
#[test]
fn mounting_an_override_does_not_read_its_files() -> Result<(), Box<dyn Error>> {
    let temp = tempfile::TempDir::new()?;
    let override_dir = temp.path().join("Override");
    fs::create_dir_all(&override_dir)?;

    // Eight megabytes of payload under names the loader accepts. Read eagerly
    // this is eight megabytes of `Vec<u8>`; indexed it is eight paths.
    let bulk = vec![b'x'; 1024 * 1024];
    for index in 0..8 {
        fs::write(override_dir.join(format!("bulk{index:03}.tga")), &bulk)?;
    }
    // And one real resource, so the tier is asserted to still work rather than
    // merely to be cheap.
    fs::write(override_dir.join("g_w_test001.uti"), b"item bytes")?;

    let source = OverrideSource::load_from_directory(&override_dir)?;
    assert_eq!(source.len(), 9, "every file should be indexed");

    // The index holds paths. Summing what it retains is a fraction of what the
    // directory holds, and it is the assertion that the bytes were not read.
    let retained: usize = source
        .entries()
        .iter()
        .map(|entry| match &entry.payload {
            OverridePayload::Bytes(bytes) => bytes.len(),
            OverridePayload::File(path) => path.as_os_str().len(),
        })
        .sum();
    assert!(
        retained < 8 * 1024 * 1024 / 100,
        "the mount retained {retained} bytes, which is too close to what the directory holds \
         for the files to have gone unread"
    );

    // And the tier still answers, reading the file at the point it is asked.
    let resref = ResRef::new("g_w_test001")?;
    let resolved = source
        .resolve(&resref, ResourceTypeCode::from(ResourceType::Uti))
        .expect("the indexed resource resolves");
    assert_eq!(resolved.as_ref(), b"item bytes");
    Ok(())
}

/// A file that goes away between mounting and resolving is reported missing
/// rather than served from a copy taken at mount.
///
/// This is the behaviour change the laziness brings, and it is the honest
/// answer: the resource is not there when it is asked for.
#[test]
fn an_override_file_removed_after_mounting_no_longer_resolves() -> Result<(), Box<dyn Error>> {
    let temp = tempfile::TempDir::new()?;
    let override_dir = temp.path().join("Override");
    fs::create_dir_all(&override_dir)?;
    let file = override_dir.join("g_w_test001.uti");
    fs::write(&file, b"item bytes")?;

    let source = OverrideSource::load_from_directory(&override_dir)?;
    let resref = ResRef::new("g_w_test001")?;
    let uti = ResourceTypeCode::from(ResourceType::Uti);
    assert!(
        source.resolve(&resref, uti).is_some(),
        "it resolves at first"
    );

    fs::remove_file(&file)?;
    assert!(
        source.resolve(&resref, uti).is_none(),
        "a deleted override was still served from memory"
    );
    Ok(())
}
