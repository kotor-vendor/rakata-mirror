use std::error::Error;

use kotor_core::ResRef;
use kotor_extract::resolver::OverrideInput;
use kotor_extract::{
    CompositeModule, CompositeModuleSource, KeyBifSource, OverrideSource, ResolutionProvenance,
    Resolver, ResolverSourceRef, TpcEmbeddedPayloadHint, TxiCouplingMode,
};
use kotor_formats::{write_tpc_to_vec, Bif, Erf, ErfFileType, Key, Rim, Tpc, TpcHeader};
use kotor_resource::{ResourceId, ResourceType, ResourceTypeCode};

const FIXTURE_TXI_CUBE: &[u8] =
    include_bytes!("../../PyKotor/Libraries/PyKotor/tests/test_files/textures/cube/cm_506ond.txi");
const FIXTURE_TXI_LABEL: &[u8] =
    include_bytes!("../../PyKotor/Libraries/PyKotor/tests/test_files/textures/lbl_menudarr.txi");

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
        resref: "module".to_string(),
        resource_type: dlg_type,
        data: b"override".to_vec(),
        source_label: "override/module.dlg".to_string(),
    }])?;

    let mut main_rim = Rim::new();
    main_rim.push_resource_with_type("module", dlg_type, b"main".to_vec());
    main_rim.push_resource_with_type("mainonly", dlg_type, b"main-only".to_vec());

    let mut supplemental_rim = Rim::new();
    supplemental_rim.push_resource_with_type("module", dlg_type, b"supp".to_vec());
    supplemental_rim.push_resource_with_type("supponly", dlg_type, b"supp-only".to_vec());

    let mut dialog_erf = Erf::new(ErfFileType::Erf);
    dialog_erf.push_resource_with_type("module", dlg_type, b"dialog".to_vec());
    dialog_erf.push_resource_with_type("dlgonly", dlg_type, b"dlg-only".to_vec());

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
    key.push_resource_with_type("module", dlg_type, shared_resource_id);
    key.push_resource_with_type("keyonly", dlg_type, key_only_resource_id);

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
                assert_eq!(found.data, expected_data);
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
        resref: "module".to_string(),
        resource_type: tpc_type,
        data: b"override-texture".to_vec(),
        source_label: "override/module.tpc".to_string(),
    }])?;

    let mut dialog_erf = Erf::new(ErfFileType::Erf);
    dialog_erf.push_resource_with_type("module", tpc_type, b"dialog-texture".to_vec());
    dialog_erf.push_resource_with_type("module", txi_type, b"dialog-txi".to_vec());
    let composite = CompositeModule::from_archives("m01aa", None, None, Some(dialog_erf))?;

    let resolver = Resolver::new()
        .with_source(ResolverSourceRef::Override(&override_source))
        .with_source(ResolverSourceRef::CompositeModule(&composite));

    let query = ResRef::new("MoDuLe")?;
    let resolved = resolver
        .resolve_texture_with_txi(&query, tpc_type)
        .expect("texture should resolve");
    assert_eq!(resolved.texture.provenance, ResolutionProvenance::Override);
    assert_eq!(resolved.texture.data, b"override-texture");
    let txi = resolved.txi.expect("txi should resolve");
    assert_eq!(
        txi.provenance,
        ResolutionProvenance::Composite(CompositeModuleSource::DialogErf)
    );
    assert_eq!(txi.data, b"dialog-txi");

    Ok(())
}

#[test]
fn resolver_texture_txi_parity_uses_global_source_precedence_for_txi() -> Result<(), Box<dyn Error>>
{
    let tga_type = ResourceTypeCode::from(ResourceType::Tga);
    let txi_type = ResourceTypeCode::from(ResourceType::Txi);

    // Higher-priority source provides TXI only.
    let override_source = OverrideSource::from_inputs(vec![OverrideInput {
        resref: "module".to_string(),
        resource_type: txi_type,
        data: FIXTURE_TXI_CUBE.to_vec(),
        source_label: "override/module.txi".to_string(),
    }])?;

    // Lower-priority source provides the texture and an alternate TXI.
    let mut dialog_erf = Erf::new(ErfFileType::Erf);
    dialog_erf.push_resource_with_type("module", tga_type, b"dialog-texture".to_vec());
    dialog_erf.push_resource_with_type("module", txi_type, FIXTURE_TXI_LABEL.to_vec());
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
    assert_eq!(resolved.texture.data, b"dialog-texture");
    let txi = resolved.txi.expect("txi should resolve");
    assert_eq!(txi.provenance, ResolutionProvenance::Override);
    assert_eq!(txi.data, FIXTURE_TXI_CUBE);

    Ok(())
}

#[test]
fn resolver_texture_txi_parity_supports_coupled_source_mode() -> Result<(), Box<dyn Error>> {
    let tga_type = ResourceTypeCode::from(ResourceType::Tga);
    let txi_type = ResourceTypeCode::from(ResourceType::Txi);

    // Higher-priority source provides TXI only.
    let override_source = OverrideSource::from_inputs(vec![OverrideInput {
        resref: "module".to_string(),
        resource_type: txi_type,
        data: FIXTURE_TXI_CUBE.to_vec(),
        source_label: "override/module.txi".to_string(),
    }])?;

    // Lower-priority source provides the texture and an alternate TXI.
    let mut dialog_erf = Erf::new(ErfFileType::Erf);
    dialog_erf.push_resource_with_type("module", tga_type, b"dialog-texture".to_vec());
    dialog_erf.push_resource_with_type("module", txi_type, FIXTURE_TXI_LABEL.to_vec());
    let composite = CompositeModule::from_archives("m01aa", None, None, Some(dialog_erf))?;

    let resolver = Resolver::new()
        .with_source(ResolverSourceRef::Override(&override_source))
        .with_source(ResolverSourceRef::CompositeModule(&composite))
        .with_txi_coupling(TxiCouplingMode::CoupledToTextureSource);

    let query = ResRef::new("MoDuLe")?;
    let resolved = resolver
        .resolve_texture_with_txi(&query, tga_type)
        .expect("texture should resolve");

    // Coupled mode keeps TXI from the same source that provided the texture.
    assert_eq!(
        resolved.texture.provenance,
        ResolutionProvenance::Composite(CompositeModuleSource::DialogErf)
    );
    assert_eq!(resolved.texture.data, b"dialog-texture");
    let txi = resolved.txi.expect("txi should resolve");
    assert_eq!(
        txi.provenance,
        ResolutionProvenance::Composite(CompositeModuleSource::DialogErf)
    );
    assert_eq!(txi.data, FIXTURE_TXI_LABEL);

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

#[test]
fn resolver_tpc_handoff_parity_for_ordered_sources() -> Result<(), Box<dyn Error>> {
    let tpc_type = ResourceTypeCode::from(ResourceType::Tpc);
    let txi_type = ResourceTypeCode::from(ResourceType::Txi);
    let embedded_payload = vec![0xAB; 16];
    let embedded_txi = b"embedded 1".to_vec();
    let tpc_bytes = sample_tpc_bytes(&embedded_payload, &embedded_txi)?;

    let override_source = OverrideSource::from_inputs(vec![OverrideInput {
        resref: "module".to_string(),
        resource_type: tpc_type,
        data: tpc_bytes.clone(),
        source_label: "override/module.tpc".to_string(),
    }])?;

    let mut dialog_erf = Erf::new(ErfFileType::Erf);
    dialog_erf.push_resource_with_type("module", txi_type, b"dialog-txi".to_vec());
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
    assert_eq!(handoff.resolved.texture.data, tpc_bytes);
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

    let cases = [
        (
            b"DDS \x7C\0\0\0rest".as_slice(),
            TpcEmbeddedPayloadHint::DdsByMagic,
        ),
        (
            // Minimal plausible TGA header (uncompressed truecolor, 1x1, 24bpp).
            [0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 24, 0].as_slice(),
            TpcEmbeddedPayloadHint::LikelyTga,
        ),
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
        let query = ResRef::new(&format!("module{index}"))?;

        let handoff = resolver
            .resolve_tpc_with_txi_handoff(&query)?
            .expect("tpc handoff should resolve");
        assert_eq!(handoff.embedded_payload_hint(), *expected_hint);
    }

    Ok(())
}
