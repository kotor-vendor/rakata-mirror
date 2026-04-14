use rakata_core::ResRef;
use rakata_formats::{
    pack_resource_id, read_bif_from_bytes, read_bwm_from_bytes, read_dds_from_bytes,
    read_erf_from_bytes, read_gff_from_bytes, read_key_from_bytes, read_lip_from_bytes,
    read_ltr_from_bytes, read_lyt_from_bytes, read_rim_from_bytes, read_ssf_from_bytes,
    read_tga_from_bytes, read_tlk_from_bytes, read_tpc_from_bytes, read_twoda_from_bytes,
    read_txi_from_bytes, read_vis_from_bytes, read_wav_from_bytes, write_bif_to_vec,
    write_bwm_to_vec, write_dds_to_vec, write_erf_to_vec, write_gff_to_vec, write_key_to_vec,
    write_lip_to_vec, write_ltr_to_vec, write_lyt_to_vec, write_rim_to_vec, write_ssf_to_vec,
    write_tga_to_vec, write_tlk_to_vec, write_tpc_to_vec, write_twoda_to_vec, write_txi_to_vec,
    write_vis_to_vec, write_wav_to_vec, Bif, Dds, DdsD3dFormat, DdsNewD3dParams, Key, Ltr, Tpc,
    TpcHeader, Wav, WavEncoding, WavEncodingCode, WavType, WavWaveMetadata,
};

const TEST_TLK: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.tlk"
));
const TEST_GFF: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.gff"
));
const TEST_ERF: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.erf"
));
const TEST_RIM: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.rim"
));
const TEST_BIF: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/k1_player.bif"
));
const TEST_LIP: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.lip"
));
const TEST_SSF: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.ssf"
));
const TEST_LYT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.lyt"
));
const TEST_VIS: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.vis"
));
const TEST_TXI: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/textures/lbl_menudarr.txi"
));
const TEST_TGA: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/textures/cube/cm_506ond.tga"
));
const TEST_WAV: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test_wav_mono_22k_16bit.wav"
));
const TEST_WOK: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.wok"
));
const TEST_KEY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.key"
));
const TEST_2DA: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.2da"
));
const TEST_LTR: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.ltr"
));
const TEST_TPC: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.tpc"
));
const TEST_DDS: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.dds"
));

#[test]
fn synthetic_roundtrip_twoda() {
    let mut table = rakata_formats::TwoDa::new(vec!["col3".into(), "col2".into(), "col1".into()]);
    table
        .push_row("10", vec!["ghi".into(), "def".into(), "abc".into()])
        .expect("valid row");
    table
        .push_row("1", vec!["123".into(), "ghi".into(), "def".into()])
        .expect("valid row");
    table
        .push_row("2", vec!["abc".into(), "".into(), "123".into()])
        .expect("valid row");

    let bytes = write_twoda_to_vec(&table).expect("write should succeed");
    let reparsed = read_twoda_from_bytes(&bytes).expect("read should succeed");
    assert_eq!(reparsed, table);
}

#[test]
fn fixture_roundtrip_twoda() {
    let parsed = read_twoda_from_bytes(TEST_2DA).expect("fixture should parse");
    let bytes = write_twoda_to_vec(&parsed).expect("write should succeed");
    assert_eq!(bytes.as_slice(), TEST_2DA, "2DA write must be byte-exact");
    let reparsed = read_twoda_from_bytes(&bytes).expect("re-read should succeed");
    assert_eq!(reparsed, parsed);
}

#[test]
fn fixture_roundtrip_ltr() {
    let parsed = read_ltr_from_bytes(TEST_LTR).expect("fixture should parse");
    let bytes = write_ltr_to_vec(&parsed).expect("write should succeed");
    assert_eq!(bytes.as_slice(), TEST_LTR, "LTR write must be byte-exact");
    let reparsed = read_ltr_from_bytes(&bytes).expect("re-read should succeed");
    assert_eq!(reparsed, parsed);
}

#[test]
fn fixture_roundtrip_tpc() {
    let parsed = read_tpc_from_bytes(TEST_TPC).expect("fixture should parse");
    let bytes = write_tpc_to_vec(&parsed).expect("write should succeed");
    assert_eq!(bytes.as_slice(), TEST_TPC, "TPC write must be byte-exact");
    let reparsed = read_tpc_from_bytes(&bytes).expect("re-read should succeed");
    assert_eq!(reparsed, parsed);
}

#[test]
fn fixture_roundtrip_tlk() {
    let parsed = read_tlk_from_bytes(TEST_TLK).expect("fixture should parse");
    let bytes_once = write_tlk_to_vec(&parsed).expect("first write should succeed");
    // TLK writer normalizes inconsistent flags (sound_present without resref), so raw
    // byte equality against the original fixture is not expected. Idempotency below is
    // the correct invariant: two sequential writes must agree.
    let reparsed_once = read_tlk_from_bytes(&bytes_once).expect("first re-read should succeed");
    let bytes_twice = write_tlk_to_vec(&reparsed_once).expect("second write should succeed");
    let reparsed_twice = read_tlk_from_bytes(&bytes_twice).expect("second re-read should succeed");
    assert_eq!(reparsed_twice, reparsed_once);
}

#[test]
fn fixture_roundtrip_gff() {
    let parsed = read_gff_from_bytes(TEST_GFF).expect("fixture should parse");
    let bytes = write_gff_to_vec(&parsed).expect("write should succeed");
    assert_eq!(bytes.as_slice(), TEST_GFF, "GFF write must be byte-exact");
    let reparsed = read_gff_from_bytes(&bytes).expect("re-read should succeed");
    assert_eq!(reparsed, parsed);
}

#[test]
fn fixture_roundtrip_erf() {
    let parsed = read_erf_from_bytes(TEST_ERF).expect("fixture should parse");
    let bytes = write_erf_to_vec(&parsed).expect("write should succeed");
    assert_eq!(bytes.as_slice(), TEST_ERF, "ERF write must be byte-exact");
    let reparsed = read_erf_from_bytes(&bytes).expect("re-read should succeed");
    assert_eq!(reparsed, parsed);
}

#[test]
fn fixture_roundtrip_rim() {
    let parsed = read_rim_from_bytes(TEST_RIM).expect("fixture should parse");
    let bytes = write_rim_to_vec(&parsed).expect("write should succeed");
    assert_eq!(bytes.as_slice(), TEST_RIM, "RIM write must be byte-exact");
    let reparsed = read_rim_from_bytes(&bytes).expect("re-read should succeed");
    assert_eq!(reparsed, parsed);
}

#[test]
fn fixture_roundtrip_bif() {
    let parsed = read_bif_from_bytes(TEST_BIF).expect("fixture should parse");
    let bytes = write_bif_to_vec(&parsed).expect("write should succeed");
    assert_eq!(bytes.as_slice(), TEST_BIF, "BIF write must be byte-exact");
    let reparsed = read_bif_from_bytes(&bytes).expect("re-read should succeed");
    assert_eq!(reparsed, parsed);
}

#[test]
fn synthetic_roundtrip_key() {
    let mut key = Key::new();
    key.push_bif_entry("data/sample.bif", 128, 0);
    let resource_id = pack_resource_id(0, 0).expect("resource id should pack");
    key.push_resource(
        ResRef::new("test_res").expect("valid resref"),
        rakata_core::ResourceTypeCode::from_raw_id(2010),
        resource_id.into(),
    );

    let bytes = write_key_to_vec(&key).expect("write should succeed");
    let reparsed = read_key_from_bytes(&bytes).expect("read should succeed");
    assert_eq!(reparsed, key);
}

#[test]
fn fixture_roundtrip_key() {
    let parsed = read_key_from_bytes(TEST_KEY).expect("fixture should parse");
    let bytes = write_key_to_vec(&parsed).expect("write should succeed");
    assert_eq!(bytes.as_slice(), TEST_KEY, "KEY write must be byte-exact");
    let reparsed = read_key_from_bytes(&bytes).expect("re-read should succeed");
    assert_eq!(reparsed, parsed);
}

#[test]
fn fixture_roundtrip_lip() {
    let parsed = read_lip_from_bytes(TEST_LIP).expect("fixture should parse");
    let bytes = write_lip_to_vec(&parsed).expect("write should succeed");
    assert_eq!(bytes.as_slice(), TEST_LIP, "LIP write must be byte-exact");
    let reparsed = read_lip_from_bytes(&bytes).expect("re-read should succeed");
    assert_eq!(reparsed, parsed);
}

#[test]
fn fixture_roundtrip_ssf() {
    let parsed = read_ssf_from_bytes(TEST_SSF).expect("fixture should parse");
    let bytes = write_ssf_to_vec(&parsed).expect("write should succeed");
    assert_eq!(bytes.as_slice(), TEST_SSF, "SSF write must be byte-exact");
    let reparsed = read_ssf_from_bytes(&bytes).expect("re-read should succeed");
    assert_eq!(reparsed, parsed);
}

#[test]
fn fixture_roundtrip_lyt() {
    let parsed = read_lyt_from_bytes(TEST_LYT).expect("fixture should parse");
    let bytes = write_lyt_to_vec(&parsed).expect("write should succeed");
    assert_eq!(bytes.as_slice(), TEST_LYT, "LYT write must be byte-exact");
    let reparsed = read_lyt_from_bytes(&bytes).expect("re-read should succeed");
    assert_eq!(reparsed, parsed);
}

#[test]
fn fixture_roundtrip_vis() {
    let parsed = read_vis_from_bytes(TEST_VIS).expect("fixture should parse");
    let bytes = write_vis_to_vec(&parsed).expect("write should succeed");
    assert_eq!(bytes.as_slice(), TEST_VIS, "VIS write must be byte-exact");
    let reparsed = read_vis_from_bytes(&bytes).expect("re-read should succeed");
    assert_eq!(reparsed, parsed);
}

#[test]
fn synthetic_roundtrip_ltr() {
    let mut ltr = Ltr::new();
    ltr.singles.start[0] = 0.9;
    ltr.doubles[1].middle[2] = 0.7;
    ltr.triples[3][4].end[5] = 0.5;

    let bytes = write_ltr_to_vec(&ltr).expect("write should succeed");
    let reparsed = read_ltr_from_bytes(&bytes).expect("read should succeed");
    assert_eq!(reparsed, ltr);
}

#[test]
fn fixture_roundtrip_txi() {
    let parsed = read_txi_from_bytes(TEST_TXI).expect("fixture should parse");
    let bytes = write_txi_to_vec(&parsed).expect("write should succeed");
    assert_eq!(bytes.as_slice(), TEST_TXI, "TXI write must be byte-exact");
    let reparsed = read_txi_from_bytes(&bytes).expect("re-read should succeed");
    assert_eq!(reparsed, parsed);
}

#[test]
fn synthetic_roundtrip_tpc() {
    let header = TpcHeader {
        data_size: 0,
        alpha_test: 1.0,
        width: 2,
        height: 2,
        pixel_type: 4,
        mipmap_count: 1,
        reserved: [0_u8; 114],
    };
    let tpc = Tpc::new(header, vec![0x11; 16], b"mipmap 0\n".to_vec());

    let bytes = write_tpc_to_vec(&tpc).expect("write should succeed");
    let reparsed = read_tpc_from_bytes(&bytes).expect("read should succeed");
    assert_eq!(reparsed, tpc);
}

#[test]
fn fixture_roundtrip_dds() {
    // TEST_DDS is a synthetic CResDDS-prefix file (20-byte header + 8-byte DXT1 payload).
    // The byte-exact assertion exercises the CResDDS write path added alongside this test.
    let parsed = read_dds_from_bytes(TEST_DDS).expect("fixture should parse");
    let bytes = write_dds_to_vec(&parsed).expect("write should succeed");
    assert_eq!(
        bytes.as_slice(),
        TEST_DDS,
        "CResDDS write must be byte-exact"
    );
    let reparsed = read_dds_from_bytes(&bytes).expect("re-read should succeed");
    assert_eq!(reparsed.width(), parsed.width());
    assert_eq!(reparsed.height(), parsed.height());
    assert_eq!(reparsed.d3d_format(), parsed.d3d_format());
    assert_eq!(reparsed.data, parsed.data);
}

#[test]
fn synthetic_roundtrip_dds() {
    let dds = Dds::new_d3d(DdsNewD3dParams {
        height: 4,
        width: 4,
        depth: None,
        format: DdsD3dFormat::DXT1,
        mipmap_levels: Some(1),
        caps2: None,
    })
    .expect("create should succeed");

    let bytes = write_dds_to_vec(&dds).expect("write should succeed");
    let reparsed = read_dds_from_bytes(&bytes).expect("read should succeed");

    assert_eq!(reparsed.width(), dds.width());
    assert_eq!(reparsed.height(), dds.height());
    assert_eq!(reparsed.d3d_format(), dds.d3d_format());
    assert_eq!(reparsed.data.len(), dds.data.len());
}

#[test]
fn fixture_roundtrip_tga() {
    let parsed = read_tga_from_bytes(TEST_TGA).expect("fixture should parse");
    let bytes_once = write_tga_to_vec(&parsed).expect("first write should succeed");
    let reparsed_once = read_tga_from_bytes(&bytes_once).expect("first re-read should succeed");
    let bytes_twice = write_tga_to_vec(&reparsed_once).expect("second write should succeed");
    let reparsed_twice = read_tga_from_bytes(&bytes_twice).expect("second re-read should succeed");

    assert_eq!(reparsed_twice, reparsed_once);
    assert_eq!(reparsed_once.header.width, parsed.header.width);
    assert_eq!(reparsed_once.header.height, parsed.header.height);
    assert_eq!(reparsed_once.rgba_pixels, parsed.rgba_pixels);
}

#[test]
fn fixture_roundtrip_wav() {
    let parsed = read_wav_from_bytes(TEST_WAV).expect("fixture should parse");
    let bytes = write_wav_to_vec(&parsed).expect("write should succeed");
    assert_eq!(bytes.as_slice(), TEST_WAV, "WAV write must be byte-exact");
    let reparsed = read_wav_from_bytes(&bytes).expect("re-read should succeed");
    assert_eq!(reparsed, parsed);
}

#[test]
fn synthetic_roundtrip_wav_mp3_wrapper_modes() {
    let wav = Wav::new_wave(
        WavType::Vo,
        WavWaveMetadata {
            encoding: WavEncodingCode::from(WavEncoding::Pcm),
            channels: 1,
            sample_rate: 22_050,
            bytes_per_sec: 44_100,
            block_align: 2,
            bits_per_sample: 16,
        },
        vec![1, 2, 3, 4, 5, 6, 7, 8],
    );

    let bytes = write_wav_to_vec(&wav).expect("write should succeed");
    let reparsed = read_wav_from_bytes(&bytes).expect("read should succeed");
    assert_eq!(reparsed, wav);
}

#[test]
fn fixture_roundtrip_bwm() {
    let parsed = read_bwm_from_bytes(TEST_WOK).expect("fixture should parse");
    let bytes = write_bwm_to_vec(&parsed).expect("write should succeed");
    assert_eq!(bytes.as_slice(), TEST_WOK, "BWM write must be byte-exact");
    let reparsed = read_bwm_from_bytes(&bytes).expect("re-read should succeed");
    assert_eq!(reparsed, parsed);
}

#[test]
fn synthetic_roundtrip_bif_for_small_payload() {
    let mut bif = Bif::new();
    bif.push_resource(
        rakata_core::ResourceId::from_raw(0_u32),
        rakata_core::ResourceTypeCode::from_raw_id(2010),
        vec![0xDE, 0xAD, 0xBE, 0xEF],
    );

    let bytes = write_bif_to_vec(&bif).expect("write should succeed");
    let reparsed = read_bif_from_bytes(&bytes).expect("read should succeed");
    assert_eq!(reparsed, bif);
}
