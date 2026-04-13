use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use rakata_core::ResRef;
use rakata_core::{ResourceId, ResourceType, ResourceTypeCode};
use rakata_extract::resolver::OverrideInput;
use rakata_extract::{
    CompositeModule, CompositeModuleSource, KeyBifSource, KeyFile, OverrideSource,
    ResolutionProvenance, Resolver, ResolverSourceRef, TpcEmbeddedPayloadHint,
};
use rakata_formats::{
    write_bif_to_vec, write_dds_to_vec, write_key_to_vec, write_mdl_with_mdx_to_vec,
    write_tga_to_vec, write_tpc_to_vec, Bif, Dds, DdsD3dFormat, DdsNewD3dParams, Erf, ErfFileType,
    Key, Mdl, MdlMesh, MdlNode, MdlNodeData, Rim, Tga, Tpc, TpcHeader,
};

const FIXTURE_TXI_CUBE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/textures/cube/cm_506ond.txi"
));
const FIXTURE_TXI_LABEL: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/textures/lbl_menudarr.txi"
));

#[derive(Debug, Clone, Copy)]
struct QueryCase {
    source_order: &'static [&'static str],
    resref: &'static str,
    expected_provenance: Option<ExpectedProvenance>,
    expected_data: Option<&'static [u8]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExpectedProvenance {
    Override,
    Composite(CompositeModuleSource),
    KeyBif {
        bif_index: u32,
        resource_id: ResourceId,
    },
}

#[test]
fn resolver_feature_parity_for_ordered_source_families() -> Result<(), Box<dyn Error>> {
    let dlg_type = ResourceTypeCode::from(ResourceType::Dlg);

    let override_source = OverrideSource::from_inputs(vec![OverrideInput {
        resref: "module".into(),
        resource_type: dlg_type,
        data: b"override".to_vec(),
        source_label: "override/module.dlg".into(),
    }])?;

    let mut main_rim = Rim::new();
    main_rim.push_resource_with_type(
        ResRef::new("module").expect("valid resref"),
        dlg_type,
        b"main".to_vec(),
    );
    main_rim.push_resource_with_type(
        ResRef::new("mainonly").expect("valid resref"),
        dlg_type,
        b"main-only".to_vec(),
    );

    let mut supplemental_rim = Rim::new();
    supplemental_rim.push_resource_with_type(
        ResRef::new("module").expect("valid resref"),
        dlg_type,
        b"supp".to_vec(),
    );
    supplemental_rim.push_resource_with_type(
        ResRef::new("supponly").expect("valid resref"),
        dlg_type,
        b"supp-only".to_vec(),
    );

    let mut dialog_erf = Erf::new(ErfFileType::Erf);
    dialog_erf.push_resource_with_type(
        ResRef::new("module").expect("valid resref"),
        dlg_type,
        b"dialog".to_vec(),
    );
    dialog_erf.push_resource_with_type(
        ResRef::new("dlgonly").expect("valid resref"),
        dlg_type,
        b"dlg-only".to_vec(),
    );

    let composite = CompositeModule::from_archives(
        "m01aa",
        Some(main_rim),
        Some(supplemental_rim),
        Some(dialog_erf),
    )?;

    let shared_resource_id = ResourceId::from_parts(0, 1)?;
    let key_only_resource_id = ResourceId::from_parts(0, 2)?;

    let mut key = Key::new();
    key.push_bif_entry("chitin\\test.bif", 0, 0);
    key.push_resource_with_type(
        ResRef::new("module").expect("valid resref"),
        dlg_type,
        shared_resource_id,
    );
    key.push_resource_with_type(
        ResRef::new("keyonly").expect("valid resref"),
        dlg_type,
        key_only_resource_id,
    );

    let mut bif = Bif::new();
    bif.push_resource_with_type(shared_resource_id, dlg_type, b"key-shared".to_vec());
    bif.push_resource_with_type(key_only_resource_id, dlg_type, b"key-only".to_vec());

    let mut key_bif = KeyBifSource::new(&key);
    key_bif.push_bif(0, &bif);

    let cases = [
        QueryCase {
            source_order: &["override", "composite", "keybif"],
            resref: "module",
            expected_provenance: Some(ExpectedProvenance::Override),
            expected_data: Some(b"override"),
        },
        QueryCase {
            source_order: &["composite", "keybif"],
            resref: "MoDuLe",
            expected_provenance: Some(ExpectedProvenance::Composite(
                CompositeModuleSource::DialogErf,
            )),
            expected_data: Some(b"dialog"),
        },
        QueryCase {
            source_order: &["keybif", "composite"],
            resref: "module",
            expected_provenance: Some(ExpectedProvenance::KeyBif {
                bif_index: 0,
                resource_id: shared_resource_id,
            }),
            expected_data: Some(b"key-shared"),
        },
        QueryCase {
            source_order: &["override", "composite", "keybif"],
            resref: "dlgonly",
            expected_provenance: Some(ExpectedProvenance::Composite(
                CompositeModuleSource::DialogErf,
            )),
            expected_data: Some(b"dlg-only"),
        },
        QueryCase {
            source_order: &["override", "composite", "keybif"],
            resref: "supponly",
            expected_provenance: Some(ExpectedProvenance::Composite(
                CompositeModuleSource::SupplementalRim,
            )),
            expected_data: Some(b"supp-only"),
        },
        QueryCase {
            source_order: &["override", "composite", "keybif"],
            resref: "mainonly",
            expected_provenance: Some(ExpectedProvenance::Composite(
                CompositeModuleSource::MainRim,
            )),
            expected_data: Some(b"main-only"),
        },
        QueryCase {
            source_order: &["override", "composite", "keybif"],
            resref: "keyonly",
            expected_provenance: Some(ExpectedProvenance::KeyBif {
                bif_index: 0,
                resource_id: key_only_resource_id,
            }),
            expected_data: Some(b"key-only"),
        },
        QueryCase {
            source_order: &["override", "composite", "keybif"],
            resref: "missing",
            expected_provenance: None,
            expected_data: None,
        },
    ];

    for case in cases {
        let mut resolver = Resolver::new();
        for source in case.source_order {
            match *source {
                "override" => resolver.push_source(ResolverSourceRef::Override(&override_source)),
                "composite" => resolver.push_source(ResolverSourceRef::CompositeModule(&composite)),
                "keybif" => resolver.push_source(ResolverSourceRef::KeyBif(&key_bif)),
                _ => panic!("unknown test source family: {source}"),
            }
        }

        let query = ResRef::new(case.resref)?;
        let result = resolver.resolve(&query, dlg_type);
        match (result, case.expected_provenance, case.expected_data) {
            (None, None, None) => {}
            (Some(found), Some(expected_provenance), Some(expected_data)) => {
                assert_eq!(provenance(found.provenance), expected_provenance);
                assert_eq!(&*found.data, expected_data);
            }
            _ => panic!("unexpected resolver result for case {:?}", case),
        }
    }

    Ok(())
}

fn provenance(found: ResolutionProvenance) -> ExpectedProvenance {
    match found {
        ResolutionProvenance::Override => ExpectedProvenance::Override,
        ResolutionProvenance::Composite(source) => ExpectedProvenance::Composite(source),
        ResolutionProvenance::KeyBif {
            bif_index,
            resource_id,
        } => ExpectedProvenance::KeyBif {
            bif_index,
            resource_id,
        },
    }
}

#[test]
fn resolver_texture_txi_sidecar_parity_for_ordered_sources() -> Result<(), Box<dyn Error>> {
    let tpc_type = ResourceTypeCode::from(ResourceType::Tpc);
    let txi_type = ResourceTypeCode::from(ResourceType::Txi);

    let override_source = OverrideSource::from_inputs(vec![OverrideInput {
        resref: "module".into(),
        resource_type: tpc_type,
        data: b"override-texture".to_vec(),
        source_label: "override/module.tpc".into(),
    }])?;

    let mut dialog_erf = Erf::new(ErfFileType::Erf);
    dialog_erf.push_resource_with_type(
        ResRef::new("module").expect("valid resref"),
        tpc_type,
        b"dialog-texture".to_vec(),
    );
    dialog_erf.push_resource_with_type(
        ResRef::new("module").expect("valid resref"),
        txi_type,
        b"dialog-txi".to_vec(),
    );
    let composite = CompositeModule::from_archives("m01aa", None, None, Some(dialog_erf))?;

    let resolver = Resolver::new()
        .with_source(ResolverSourceRef::Override(&override_source))
        .with_source(ResolverSourceRef::CompositeModule(&composite));

    let query = ResRef::new("MoDuLe")?;
    let resolved = resolver
        .resolve_texture_with_txi(&query, tpc_type)
        .expect("texture should resolve");
    assert_eq!(resolved.texture.provenance, ResolutionProvenance::Override);
    assert_eq!(&*resolved.texture.data, b"override-texture");
    let txi = resolved.txi.expect("txi should resolve");
    assert_eq!(
        txi.provenance,
        ResolutionProvenance::Composite(CompositeModuleSource::DialogErf)
    );
    assert_eq!(&*txi.data, b"dialog-txi");

    Ok(())
}

#[test]
fn resolver_texture_txi_parity_uses_global_source_precedence_for_txi() -> Result<(), Box<dyn Error>>
{
    let tga_type = ResourceTypeCode::from(ResourceType::Tga);
    let txi_type = ResourceTypeCode::from(ResourceType::Txi);

    // Higher-priority source provides TXI only.
    let override_source = OverrideSource::from_inputs(vec![OverrideInput {
        resref: "module".into(),
        resource_type: txi_type,
        data: FIXTURE_TXI_CUBE.to_vec(),
        source_label: "override/module.txi".into(),
    }])?;

    // Lower-priority source provides the texture and an alternate TXI.
    let mut dialog_erf = Erf::new(ErfFileType::Erf);
    dialog_erf.push_resource_with_type(
        ResRef::new("module").expect("valid resref"),
        tga_type,
        b"dialog-texture".to_vec(),
    );
    dialog_erf.push_resource_with_type(
        ResRef::new("module").expect("valid resref"),
        txi_type,
        FIXTURE_TXI_LABEL.to_vec(),
    );
    let composite = CompositeModule::from_archives("m01aa", None, None, Some(dialog_erf))?;

    let resolver = Resolver::new()
        .with_source(ResolverSourceRef::Override(&override_source))
        .with_source(ResolverSourceRef::CompositeModule(&composite));

    let query = ResRef::new("MoDuLe")?;
    let resolved = resolver
        .resolve_texture_with_txi(&query, tga_type)
        .expect("texture should resolve");

    // Texture resolves from composite, but TXI resolves from higher-priority
    // override source (current independent TXI precedence semantics).
    assert_eq!(
        resolved.texture.provenance,
        ResolutionProvenance::Composite(CompositeModuleSource::DialogErf)
    );
    assert_eq!(&*resolved.texture.data, b"dialog-texture");
    let txi = resolved.txi.expect("txi should resolve");
    assert_eq!(txi.provenance, ResolutionProvenance::Override);
    assert_eq!(&*txi.data, FIXTURE_TXI_CUBE);

    Ok(())
}

fn sample_tpc_bytes(payload: &[u8], txi_footer: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let header = TpcHeader {
        data_size: 0,
        alpha_test: 0.5,
        width: 2,
        height: 2,
        pixel_type: 4,
        mipmap_count: 1,
        reserved: [0_u8; 114],
    };
    let tpc = Tpc::new(header, payload.to_vec(), txi_footer.to_vec());
    Ok(write_tpc_to_vec(&tpc)?)
}

fn sample_tpc_bytes_exact_payload(payload: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let width = u16::try_from(payload.len())?;
    let header = TpcHeader {
        data_size: 0,
        alpha_test: 0.0,
        width,
        height: 1,
        pixel_type: 1,
        mipmap_count: 1,
        reserved: [0_u8; 114],
    };
    let tpc = Tpc::new(header, payload.to_vec(), Vec::new());
    Ok(write_tpc_to_vec(&tpc)?)
}

fn sample_tga_bytes() -> Result<Vec<u8>, Box<dyn Error>> {
    let tga = Tga::new_rgba(1, 1, vec![0x11, 0x22, 0x33, 0x44])?;
    Ok(write_tga_to_vec(&tga)?)
}

fn sample_dds_bytes() -> Result<Vec<u8>, Box<dyn Error>> {
    let mut dds = Dds::new_d3d(DdsNewD3dParams {
        height: 4,
        width: 4,
        depth: None,
        format: DdsD3dFormat::DXT1,
        mipmap_levels: Some(1),
        caps2: None,
    })?;
    dds.data.fill(0x11);
    Ok(write_dds_to_vec(&dds)?)
}

#[test]
fn resolver_tpc_handoff_parity_for_ordered_sources() -> Result<(), Box<dyn Error>> {
    let tpc_type = ResourceTypeCode::from(ResourceType::Tpc);
    let txi_type = ResourceTypeCode::from(ResourceType::Txi);
    let embedded_payload = vec![0xAB; 16];
    let embedded_txi = b"embedded 1".to_vec();
    let tpc_bytes = sample_tpc_bytes(&embedded_payload, &embedded_txi)?;

    let override_source = OverrideSource::from_inputs(vec![OverrideInput {
        resref: "module".into(),
        resource_type: tpc_type,
        data: tpc_bytes.clone(),
        source_label: "override/module.tpc".into(),
    }])?;

    let mut dialog_erf = Erf::new(ErfFileType::Erf);
    dialog_erf.push_resource_with_type(
        ResRef::new("module").expect("valid resref"),
        txi_type,
        b"dialog-txi".to_vec(),
    );
    let composite = CompositeModule::from_archives("m01aa", None, None, Some(dialog_erf))?;

    let resolver = Resolver::new()
        .with_source(ResolverSourceRef::Override(&override_source))
        .with_source(ResolverSourceRef::CompositeModule(&composite));

    let query = ResRef::new("MoDuLe")?;
    let handoff = resolver
        .resolve_tpc_with_txi_handoff(&query)?
        .expect("tpc handoff should resolve");
    assert_eq!(
        handoff.resolved.texture.provenance,
        ResolutionProvenance::Override
    );
    assert_eq!(&*handoff.resolved.texture.data, &*tpc_bytes);
    assert_eq!(handoff.tpc.payload, embedded_payload);
    assert_eq!(handoff.tpc.txi_footer, embedded_txi);
    assert_eq!(
        handoff.resolved.txi.expect("txi should resolve").provenance,
        ResolutionProvenance::Composite(CompositeModuleSource::DialogErf)
    );

    Ok(())
}

#[test]
fn resolver_tpc_handoff_parity_embedded_payload_hints() -> Result<(), Box<dyn Error>> {
    let tpc_type = ResourceTypeCode::from(ResourceType::Tpc);
    let dds_payload = sample_dds_bytes()?;
    let tga_payload = sample_tga_bytes()?;

    let cases = [
        (dds_payload.as_slice(), TpcEmbeddedPayloadHint::DdsByMagic),
        (tga_payload.as_slice(), TpcEmbeddedPayloadHint::LikelyTga),
        (
            b"\xAA\xBB\xCC\xDD\xEE".as_slice(),
            TpcEmbeddedPayloadHint::Unknown,
        ),
    ];

    for (index, (payload, expected_hint)) in cases.iter().enumerate() {
        let tpc_bytes = sample_tpc_bytes_exact_payload(payload)?;
        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: format!("module{index}"),
            resource_type: tpc_type,
            data: tpc_bytes,
            source_label: format!("override/module{index}.tpc"),
        }])?;
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&override_source));
        let query = ResRef::new(format!("module{index}"))?;

        let handoff = resolver
            .resolve_tpc_with_txi_handoff(&query)?
            .expect("tpc handoff should resolve");
        assert_eq!(handoff.embedded_payload_hint(), *expected_hint);
    }

    Ok(())
}

fn unique_test_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock should be after unix epoch")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "rakata_extract_resolver_parity_{}_{}",
        std::process::id(),
        nanos
    ))
}

#[test]
fn resolver_key_file_seek_source_resolves_from_disk() -> Result<(), Box<dyn Error>> {
    let dlg_type = ResourceTypeCode::from(ResourceType::Dlg);
    let resource_id = ResourceId::from_parts(0, 0)?;

    let mut bif = Bif::new();
    bif.push_resource_with_type(resource_id, dlg_type, b"seek-data".to_vec());
    let bif_bytes = write_bif_to_vec(&bif)?;

    let mut key = Key::new();
    key.push_bif_entry(
        "data\\test.bif",
        u32::try_from(bif_bytes.len()).expect("test BIF size fits in u32"),
        0,
    );
    key.push_resource_with_type(
        ResRef::new("module").expect("valid resref"),
        dlg_type,
        resource_id,
    );
    let key_bytes = write_key_to_vec(&key)?;

    let root = unique_test_dir();
    let data_dir = root.join("data");
    fs::create_dir_all(&data_dir)?;
    fs::write(data_dir.join("test.bif"), bif_bytes)?;
    fs::write(root.join("chitin.key"), key_bytes)?;

    let key_file = KeyFile::read_from_file_with_base(root.join("chitin.key"), &root)?;

    // KeyFile source resolves via seek-based I/O (no BIF loaded in memory).
    let resolver = Resolver::new().with_source(ResolverSourceRef::KeyFile(&key_file));
    let resref = ResRef::new("module")?;
    let resolved = resolver
        .resolve(&resref, dlg_type)
        .expect("must resolve from key_file");

    assert_eq!(
        resolved.provenance,
        ResolutionProvenance::KeyBif {
            bif_index: 0,
            resource_id,
        }
    );
    assert_eq!(&*resolved.data, b"seek-data");

    // Missing resource returns None.
    let missing = ResRef::new("missing")?;
    assert!(resolver.resolve(&missing, dlg_type).is_none());

    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn resolver_key_file_respects_source_precedence_with_override() -> Result<(), Box<dyn Error>> {
    let dlg_type = ResourceTypeCode::from(ResourceType::Dlg);
    let resource_id = ResourceId::from_parts(0, 0)?;

    let mut bif = Bif::new();
    bif.push_resource_with_type(resource_id, dlg_type, b"bif-data".to_vec());
    let bif_bytes = write_bif_to_vec(&bif)?;

    let mut key = Key::new();
    key.push_bif_entry(
        "data\\test.bif",
        u32::try_from(bif_bytes.len()).expect("test BIF size fits in u32"),
        0,
    );
    key.push_resource_with_type(
        ResRef::new("module").expect("valid resref"),
        dlg_type,
        resource_id,
    );
    let key_bytes = write_key_to_vec(&key)?;

    let root = unique_test_dir();
    let data_dir = root.join("data");
    fs::create_dir_all(&data_dir)?;
    fs::write(data_dir.join("test.bif"), bif_bytes)?;
    fs::write(root.join("chitin.key"), key_bytes)?;

    let key_file = KeyFile::read_from_file_with_base(root.join("chitin.key"), &root)?;
    let override_source = OverrideSource::from_inputs(vec![OverrideInput {
        resref: "module".into(),
        resource_type: dlg_type,
        data: b"override-data".to_vec(),
        source_label: "override/module.dlg".into(),
    }])?;

    // Override takes precedence over KeyFile.
    let resolver = Resolver::new()
        .with_source(ResolverSourceRef::Override(&override_source))
        .with_source(ResolverSourceRef::KeyFile(&key_file));

    let resref = ResRef::new("module")?;
    let resolved = resolver.resolve(&resref, dlg_type).expect("must resolve");
    assert_eq!(resolved.provenance, ResolutionProvenance::Override);
    assert_eq!(&*resolved.data, b"override-data");

    fs::remove_dir_all(root)?;
    Ok(())
}

fn sample_mdl_mdx_bytes() -> Result<(Vec<u8>, Vec<u8>), Box<dyn Error>> {
    let model = Mdl {
        root_node: MdlNode {
            name: "test".into(),
            position: [0.0, 0.0, 0.0],
            rotation: [1.0, 0.0, 0.0, 0.0],
            controllers: vec![],
            orphan_controller_data: vec![],
            children: vec![MdlNode {
                name: "mesh0".into(),
                position: [1.0, 2.0, 3.0],
                rotation: [1.0, 0.0, 0.0, 0.0],
                controllers: vec![],
                orphan_controller_data: vec![],
                children: vec![],
                node_data: MdlNodeData::Mesh(MdlMesh {
                    positions: vec![[0.0, 1.0, 2.0], [3.0, 4.0, 5.0]],
                    normals: vec![[0.0, 0.0, 1.0], [0.0, 1.0, 0.0]],
                    vertex_colors: vec![],
                    uv1: vec![[0.0, 0.0], [1.0, 1.0]],
                    uv2: vec![],
                    uv3: vec![],
                    uv4: vec![],
                    tangent_space: vec![],
                    faces: vec![],
                    vertex_count: 2,
                    render: true,
                    shadow: false,
                    ..MdlMesh::default()
                }),
                header_padding_02: [0; 2],
                header_padding_06: [0; 2],
                parent_index: Some(0),
            }],
            node_data: MdlNodeData::Base,
            header_padding_02: [0; 2],
            header_padding_06: [0; 2],
            parent_index: None,
        },
        node_count: 2,
        supermodel_name: String::new(),
        classification: 0,
        subclassification: 0,
        affected_by_fog: 0,
        geometry_fn_ptr1: 0,
        geometry_fn_ptr2: 0,
        model_type: 2,
        bounding_box: [0.0; 6],
        radius: 0.0,
        animation_scale: 1.0,
        animations: vec![],
        anim_root_node: None,
    };
    let result = write_mdl_with_mdx_to_vec(&model)?;
    Ok((result.mdl_bytes, result.mdx_bytes))
}

#[test]
fn resolver_mdl_with_mdx_handoff_parity_for_ordered_sources() -> Result<(), Box<dyn Error>> {
    let mdl_type = ResourceTypeCode::from(ResourceType::Mdl);
    let mdx_type = ResourceTypeCode::from(ResourceType::Mdx);
    let (mdl_bytes, mdx_bytes) = sample_mdl_mdx_bytes()?;

    // MDL in Override, MDX in Composite - tests independent precedence.
    let override_source = OverrideSource::from_inputs(vec![OverrideInput {
        resref: "model".into(),
        resource_type: mdl_type,
        data: mdl_bytes.clone(),
        source_label: "override/model.mdl".into(),
    }])?;

    let mut dialog_erf = Erf::new(ErfFileType::Erf);
    dialog_erf.push_resource_with_type(
        ResRef::new("model").expect("valid resref"),
        mdx_type,
        mdx_bytes.clone(),
    );
    let composite = CompositeModule::from_archives("m01aa", None, None, Some(dialog_erf))?;

    let resolver = Resolver::new()
        .with_source(ResolverSourceRef::Override(&override_source))
        .with_source(ResolverSourceRef::CompositeModule(&composite));

    // Test raw resolution (no parse).
    let query = ResRef::new("MoDeL")?;
    let resolved = resolver
        .resolve_mdl_with_mdx(&query)
        .expect("mdl should resolve");
    assert_eq!(resolved.mdl.provenance, ResolutionProvenance::Override);
    assert_eq!(&*resolved.mdl.data, &*mdl_bytes);
    let mdx = resolved.mdx.expect("mdx should resolve");
    assert_eq!(
        mdx.provenance,
        ResolutionProvenance::Composite(CompositeModuleSource::DialogErf)
    );
    assert_eq!(&*mdx.data, &*mdx_bytes);

    // Test full handoff (resolve + parse).
    let handoff = resolver
        .resolve_mdl_with_mdx_handoff(&query)?
        .expect("mdl handoff should resolve");
    assert_eq!(
        handoff.resolved.mdl.provenance,
        ResolutionProvenance::Override
    );
    assert_eq!(handoff.model.root_node.name, "test");
    assert_eq!(handoff.model.node_count, 2);

    // Verify MDX vertex data was applied during parse.
    let mesh_node = &handoff.model.root_node.children[0];
    let mesh = mesh_node.node_data.mesh().expect("should be a mesh node");
    assert_eq!(mesh.positions.len(), 2);
    assert_eq!(mesh.normals.len(), 2);
    assert_eq!(mesh.uv1.len(), 2);

    Ok(())
}

#[test]
fn resolver_mdl_handoff_returns_none_when_mdl_missing() -> Result<(), Box<dyn Error>> {
    let mdx_type = ResourceTypeCode::from(ResourceType::Mdx);

    // Only MDX exists, no MDL - handoff should return None.
    let override_source = OverrideSource::from_inputs(vec![OverrideInput {
        resref: "model".into(),
        resource_type: mdx_type,
        data: vec![0u8; 64],
        source_label: "override/model.mdx".into(),
    }])?;

    let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&override_source));
    let query = ResRef::new("model")?;
    assert!(resolver.resolve_mdl_with_mdx(&query).is_none());
    assert!(resolver.resolve_mdl_with_mdx_handoff(&query)?.is_none());

    Ok(())
}
