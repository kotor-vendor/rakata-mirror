//! Fixture-generation helpers.
//!
//! These tests are `#[ignore]`-gated and must be run explicitly to regenerate
//! synthetic fixture files under `fixtures/`.
//!
//!   cargo test --test gen_fixtures -- --ignored
//!
//! Run this whenever the on-disk binary format changes or a new fixture is needed.

use rakata_core::{ResRef, ResourceId, ResourceTypeCode};
use rakata_formats::gff_label;
use rakata_formats::{
    pack_resource_id, read_dds_from_bytes, write_bif_to_vec, write_dds_to_vec, write_erf_to_vec,
    write_gff_to_vec, write_key_to_vec, write_lip_to_vec, write_ltr_to_vec, write_lyt_to_vec,
    write_rim_to_vec, write_ssf_to_vec, write_tga_to_vec, write_tlk_to_vec, write_tpc_to_vec,
    write_twoda_to_vec, write_vis_to_vec, write_wav_to_vec, Bif, Erf, ErfFileType, Gff,
    GffLocalizedString, GffLocalizedSubstring, GffStruct, GffValue, Key, Lip, Ltr, Lyt,
    LytDoorHook, LytObstacle, LytRoom, LytTrack, Quaternion, Rim, Ssf, SsfSoundSlot, Tga, Tlk,
    TlkEntry, Tpc, TpcHeader, Vec3, Vis, Wav, WavEncoding, WavEncodingCode, WavType,
    WavWaveMetadata,
};

fn fixtures_dir() -> std::path::PathBuf {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("fixtures")
}

/// Regenerates `fixtures/test.key` from a synthetic KEY index.
///
/// The table uses K1-style layout conventions (`drives=1`, `build_year=103`
/// for 2003) with three BIF entries and a handful of resource entries covering
/// a range of resource types.  No actual game asset filenames or resource names
/// are included - every value is fabricated for test coverage.
#[test]
#[ignore]
fn generate_test_key() {
    let mut key = Key::new();
    key.build_year = 103; // 1900 + 103 = 2003 (K1 era)
    key.build_day = 309;

    key.push_bif_entry("data\\2da.bif", 430_000, 1);
    key.push_bif_entry("data\\templates.bif", 6_200_000, 1);
    key.push_bif_entry("data\\scripts.bif", 4_700_000, 1);

    // 2DA resources  (type 0x07e1 = 2017)
    key.push_resource(
        ResRef::new("acbonus").unwrap(),
        ResourceTypeCode::from_raw_id(0x07e1),
        pack_resource_id(0, 0).unwrap().into(),
    );
    key.push_resource(
        ResRef::new("aiscripts").unwrap(),
        ResourceTypeCode::from_raw_id(0x07e1),
        pack_resource_id(0, 1).unwrap().into(),
    );
    key.push_resource(
        ResRef::new("ambientmusic").unwrap(),
        ResourceTypeCode::from_raw_id(0x07e1),
        pack_resource_id(0, 2).unwrap().into(),
    );
    // UTC templates  (type 0x07fa = 2042)
    key.push_resource(
        ResRef::new("c_rakghoul").unwrap(),
        ResourceTypeCode::from_raw_id(0x07fa),
        pack_resource_id(1, 0).unwrap().into(),
    );
    key.push_resource(
        ResRef::new("c_rancor").unwrap(),
        ResourceTypeCode::from_raw_id(0x07fa),
        pack_resource_id(1, 1).unwrap().into(),
    );
    // NCS scripts    (type 0x0004 = 4)
    key.push_resource(
        ResRef::new("k_ai_master").unwrap(),
        ResourceTypeCode::from_raw_id(0x0004),
        pack_resource_id(2, 0).unwrap().into(),
    );
    key.push_resource(
        ResRef::new("k_def_base01").unwrap(),
        ResourceTypeCode::from_raw_id(0x0004),
        pack_resource_id(2, 1).unwrap().into(),
    );
    key.push_resource(
        ResRef::new("k_inc_force").unwrap(),
        ResourceTypeCode::from_raw_id(0x0004),
        pack_resource_id(2, 2).unwrap().into(),
    );

    let bytes = write_key_to_vec(&key).expect("write should succeed");
    let path = fixtures_dir().join("test.key");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

/// Regenerates `fixtures/k1_player.bif` from a synthetic BIF archive.
///
/// Three resources with K1-style resource IDs (BIF index 20, offsets 0-2)
/// and representative type IDs. Replaces the original 4.8 MB game asset
/// with a compact synthetic fixture.
#[test]
#[ignore]
fn generate_k1_player_bif() {
    let mut bif = Bif::new();
    bif.push_resource(
        ResourceId::from_raw(0x0140_0000),
        ResourceTypeCode::from_raw_id(2002),
        b"mdl-placeholder".to_vec(),
    );
    bif.push_resource(
        ResourceId::from_raw(0x0140_0001),
        ResourceTypeCode::from_raw_id(3008),
        b"mdx-placeholder".to_vec(),
    );
    bif.push_resource(
        ResourceId::from_raw(0x0140_0002),
        ResourceTypeCode::from_raw_id(2017),
        b"twoda-placeholder".to_vec(),
    );

    let bytes = write_bif_to_vec(&bif).expect("write should succeed");
    let path = fixtures_dir().join("k1_player.bif");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

/// Regenerates `fixtures/test.2da` from the canonical synthetic table used in
/// `synthetic_roundtrip_twoda`.  The file is written with our writer, so
/// `fixture_roundtrip_twoda` can assert byte-exact parity.
#[test]
#[ignore]
fn generate_test_2da() {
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
    let path = fixtures_dir().join("test.2da");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

/// Regenerates `fixtures/test.ltr` from the canonical synthetic LTR used in
/// `synthetic_roundtrip_ltr`.  The file is written with our writer, so
/// `fixture_roundtrip_ltr` can assert byte-exact parity.
#[test]
#[ignore]
fn generate_test_ltr() {
    let mut ltr = Ltr::new();
    ltr.singles.start[0] = 0.9;
    ltr.doubles[1].middle[2] = 0.7;
    ltr.triples[3][4].end[5] = 0.5;

    let bytes = write_ltr_to_vec(&ltr).expect("write should succeed");
    let path = fixtures_dir().join("test.ltr");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

/// Regenerates `fixtures/test.tpc` from the canonical synthetic TPC used in
/// `synthetic_roundtrip_tpc`.  The file is written with our writer, so
/// `fixture_roundtrip_tpc` can assert byte-exact parity.
#[test]
#[ignore]
fn generate_test_tpc() {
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
    let path = fixtures_dir().join("test.tpc");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

/// Regenerates `fixtures/test.lyt` from a synthetic LYT layout.
///
/// The layout exercises all four section types (rooms, tracks, obstacles,
/// doorhooks) with a mix of integer-valued and fractional coordinates.
/// Integer-valued coordinates (e.g. `0.0`, `100.0`) verify that the writer
/// emits `"0.0"` / `"100.0"` rather than `"0"` / `"100"` (vanilla KotOR
/// always includes at least one decimal place).
#[test]
#[ignore]
fn generate_test_lyt() {
    let mut lyt = Lyt::new();

    lyt.rooms.push(LytRoom {
        model: "test_room_01".into(),
        position: Vec3::new(0.0, 0.0, 0.0),
    });
    lyt.rooms.push(LytRoom {
        model: "test_room_02".into(),
        position: Vec3::new(100.5, 200.25, 0.0),
    });

    lyt.tracks.push(LytTrack {
        model: "test_track_01".into(),
        position: Vec3::new(50.0, 0.0, 0.0),
    });

    lyt.obstacles.push(LytObstacle {
        model: "test_obs_01".into(),
        position: Vec3::new(25.5, 25.5, 0.0),
    });

    lyt.doorhooks.push(LytDoorHook {
        room: "test_room_01".into(),
        door: "door_00".into(),
        position: Vec3::new(10.0, 0.0, 0.0),
        orientation: Quaternion::new(0.0, 0.0, 0.0, 1.0),
    });
    lyt.doorhooks.push(LytDoorHook {
        room: "test_room_02".into(),
        door: "door_01".into(),
        position: Vec3::new(75.25, 150.5, 0.0),
        orientation: Quaternion::new(
            std::f32::consts::FRAC_1_SQRT_2,
            0.0,
            0.0,
            std::f32::consts::FRAC_1_SQRT_2,
        ),
    });

    let bytes = write_lyt_to_vec(&lyt).expect("write should succeed");
    let path = fixtures_dir().join("test.lyt");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

/// Regenerates `fixtures/test.vis` from the canonical synthetic VIS graph used
/// in `fixture_roundtrip_vis`.  The file is written with our writer (LF line
/// endings, two-space indent, rooms and children in alphabetical order), so
/// `fixture_roundtrip_vis` can assert byte-exact parity.
///
/// The graph encodes the same logical visibility as the original PyKotor fixture:
/// - room_01 sees room_02, room_03, room_04
/// - room_02 sees room_01
/// - room_03 sees room_01, room_04
/// - room_04 sees room_01, room_03
#[test]
#[ignore]
fn generate_test_vis() {
    let mut vis = Vis::new();
    vis.add_room("room_01");
    vis.add_room("room_02");
    vis.add_room("room_03");
    vis.add_room("room_04");
    vis.set_visible("room_01", "room_02", true)
        .expect("rooms exist");
    vis.set_visible("room_01", "room_03", true)
        .expect("rooms exist");
    vis.set_visible("room_01", "room_04", true)
        .expect("rooms exist");
    vis.set_visible("room_02", "room_01", true)
        .expect("rooms exist");
    vis.set_visible("room_03", "room_01", true)
        .expect("rooms exist");
    vis.set_visible("room_03", "room_04", true)
        .expect("rooms exist");
    vis.set_visible("room_04", "room_01", true)
        .expect("rooms exist");
    vis.set_visible("room_04", "room_03", true)
        .expect("rooms exist");

    let bytes = write_vis_to_vec(&vis).expect("write should succeed");
    let path = fixtures_dir().join("test.vis");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

/// Regenerates `fixtures/test_corrupted.vis` with malformed visibility data.
///
/// The file has a room header claiming 77 visible rooms (wildly wrong),
/// inconsistent indentation, and a room_03 block that claims 2 children
/// but the first "child" line has no leading whitespace (parsed as a new
/// room header instead). This exercises the parser's error path.
#[test]
#[ignore]
fn generate_corrupted_vis() {
    let content = "\
room_01 77\n\
  room_02\n\
     room_03\n\
  room_04\n\
room_02 1\n\
     room_01\n\
room_03 2\n\
room_01\n\
  room_04\n\
room_04 2\n\
  room_03\n\
 room_01\n";

    let path = fixtures_dir().join("test_corrupted.vis");
    std::fs::write(&path, content.as_bytes()).expect("write fixture to disk");
    println!("wrote {} bytes to {}", content.len(), path.display());
}

/// Regenerates `fixtures/test.dds` from a synthetic CResDDS-prefix container.
///
/// The file is a 4×4 DXT1 texture (single mip level, 8-byte payload) with a
/// non-zero `alpha_mean` and zero reserved gap bytes.  The CResDDS prefix path
/// is the one that needed a writer; the standard `DDS ` path was already tested
/// by `synthetic_roundtrip_dds`.
///
/// Layout of the generated file (28 bytes total):
/// - `+0x00..+0x03` `u32 LE` = 4 (width)
/// - `+0x04..+0x07` `u32 LE` = 4 (height)
/// - `+0x08` `u8` = 3 (DXT1 code)
/// - `+0x09..+0x0B` = `[0, 0, 0]` (reserved gap)
/// - `+0x0C..+0x0F` `u32 LE` = 8 (base-level size for 4×4 DXT1)
/// - `+0x10..+0x13` `f32 LE` = 0.5 (alpha_mean)
/// - `+0x14..+0x1B` = `[0x42; 8]` (DXT1 mip payload)
#[test]
#[ignore]
fn generate_test_dds() {
    // Construct a raw CResDDS byte sequence for a 4×4 DXT1 texture.
    let mut raw = Vec::with_capacity(28);
    raw.extend_from_slice(&4u32.to_le_bytes()); // width
    raw.extend_from_slice(&4u32.to_le_bytes()); // height
    raw.push(3u8); // bytes_per_pixel_code: DXT1
    raw.extend_from_slice(&[0u8; 3]); // reserved gap
    raw.extend_from_slice(&8u32.to_le_bytes()); // base_level_data_size
    raw.extend_from_slice(&0.5f32.to_le_bytes()); // alpha_mean
    raw.extend_from_slice(&[0x42u8; 8]); // 4×4 DXT1 payload

    let dds = read_dds_from_bytes(&raw).expect("construct CResDDS fixture");
    let out = write_dds_to_vec(&dds).expect("write should succeed");
    assert_eq!(out, raw, "CResDDS write must be byte-exact");

    let path = fixtures_dir().join("test.dds");
    std::fs::write(&path, &out).expect("write fixture to disk");
    println!("wrote {} bytes to {}", out.len(), path.display());
}

/// Regenerates `fixtures/capsule.mod` from a synthetic MOD archive.
///
/// Three resources all named "001ebo" with KotOR module resource types
/// (ARE=2012, GIT=2023, IFO=3003) containing short placeholder payloads.
/// No localized strings.
#[test]
#[ignore]
fn generate_capsule_mod() {
    let mut erf = Erf::new(ErfFileType::Mod);
    erf.push_resource(
        ResRef::new("001ebo").unwrap(),
        ResourceTypeCode::from_raw_id(2012),
        b"are-placeholder".to_vec(),
    );
    erf.push_resource(
        ResRef::new("001ebo").unwrap(),
        ResourceTypeCode::from_raw_id(2023),
        b"git-placeholder".to_vec(),
    );
    erf.push_resource(
        ResRef::new("001ebo").unwrap(),
        ResourceTypeCode::from_raw_id(3003),
        b"ifo-placeholder".to_vec(),
    );

    let bytes = write_erf_to_vec(&erf).expect("write should succeed");
    let path = fixtures_dir().join("capsule.mod");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

/// Regenerates `fixtures/test.erf` from a synthetic ERF archive.
///
/// Three resources with resrefs "1", "2", "3" (type id 10) containing
/// payloads "abc", "def", "ghi". No localized strings.
#[test]
#[ignore]
fn generate_test_erf() {
    let mut erf = Erf::new(ErfFileType::Erf);
    erf.push_resource(
        ResRef::new("1").unwrap(),
        ResourceTypeCode::from_raw_id(10),
        b"abc".to_vec(),
    );
    erf.push_resource(
        ResRef::new("2").unwrap(),
        ResourceTypeCode::from_raw_id(10),
        b"def".to_vec(),
    );
    erf.push_resource(
        ResRef::new("3").unwrap(),
        ResourceTypeCode::from_raw_id(10),
        b"ghi".to_vec(),
    );

    let bytes = write_erf_to_vec(&erf).expect("write should succeed");
    let path = fixtures_dir().join("test.erf");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

/// Regenerates `fixtures/test.rim` from a synthetic RIM archive.
///
/// Three resources with resrefs "1", "2", "3" (type id 10) containing
/// payloads "abc", "def", "ghi". Same structure as `test.erf` but in RIM
/// format.
#[test]
#[ignore]
fn generate_test_rim() {
    let mut rim = Rim::new();
    rim.push_resource(
        ResRef::new("1").unwrap(),
        ResourceTypeCode::from_raw_id(10),
        b"abc".to_vec(),
    );
    rim.push_resource(
        ResRef::new("2").unwrap(),
        ResourceTypeCode::from_raw_id(10),
        b"def".to_vec(),
    );
    rim.push_resource(
        ResRef::new("3").unwrap(),
        ResourceTypeCode::from_raw_id(10),
        b"ghi".to_vec(),
    );

    let bytes = write_rim_to_vec(&rim).expect("write should succeed");
    let path = fixtures_dir().join("test.rim");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

/// Regenerates `fixtures/capsule.rim` from a synthetic RIM archive.
///
/// Three resources named "m13aa" with KotOR module resource types
/// (ARE=2012, GIT=2023, IFO=2014) containing short placeholder payloads.
#[test]
#[ignore]
fn generate_capsule_rim() {
    let mut rim = Rim::new();
    rim.push_resource(
        ResRef::new("m13aa").unwrap(),
        ResourceTypeCode::from_raw_id(2012),
        b"are-placeholder".to_vec(),
    );
    rim.push_resource(
        ResRef::new("m13aa").unwrap(),
        ResourceTypeCode::from_raw_id(2023),
        b"git-placeholder".to_vec(),
    );
    rim.push_resource(
        ResRef::new("module").unwrap(),
        ResourceTypeCode::from_raw_id(2014),
        b"ifo-placeholder".to_vec(),
    );

    let bytes = write_rim_to_vec(&rim).expect("write should succeed");
    let path = fixtures_dir().join("capsule.rim");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

/// Regenerates `fixtures/test_corrupted.rim` with an invalid key-table offset.
///
/// The file has a valid RIM magic and version but the keys-offset field
/// points well past end-of-file, causing the reader to reject it.
#[test]
#[ignore]
fn generate_corrupted_rim() {
    let mut header = vec![0u8; 120]; // RIM header size
    header[0..4].copy_from_slice(b"RIM ");
    header[4..8].copy_from_slice(b"V1.0");
    // entry_count = 3
    header[12..16].copy_from_slice(&3u32.to_le_bytes());
    // keys_offset = 0xFFFF_0000 (well past EOF)
    header[16..20].copy_from_slice(&0xFFFF_0000u32.to_le_bytes());

    let path = fixtures_dir().join("test_corrupted.rim");
    std::fs::write(&path, &header).expect("write fixture to disk");
    println!("wrote {} bytes to {}", header.len(), path.display());
}

/// Regenerates `fixtures/test.lip` from a synthetic LIP animation.
///
/// Three keyframes at times 0.0, 0.7777, and 1.25 with shape IDs 0, 5,
/// and 10 respectively. Total animation length is 1.5 seconds.
#[test]
#[ignore]
fn generate_test_lip() {
    let mut lip = Lip::new();
    lip.length = 1.5;
    lip.push_keyframe(0.0, 0);
    lip.push_keyframe(0.7777, 5);
    lip.push_keyframe(1.25, 10);

    let bytes = write_lip_to_vec(&lip).expect("write should succeed");
    let path = fixtures_dir().join("test.lip");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

/// Regenerates `fixtures/test_corrupted.lip` with a truncated keyframe table.
///
/// The header claims 3 keyframes but the file is truncated after the header
/// plus one partial keyframe entry, causing the reader to reject it.
#[test]
#[ignore]
fn generate_corrupted_lip() {
    let mut data = vec![0u8; 16]; // LIP header size
    data[0..4].copy_from_slice(b"LIP ");
    data[4..8].copy_from_slice(b"V1.0");
    // length = 1.0
    data[8..12].copy_from_slice(&1.0f32.to_le_bytes());
    // entry_count = 3 (but we only provide partial data)
    data[12..16].copy_from_slice(&3u32.to_le_bytes());
    // Append one partial keyframe (5 bytes instead of 8)
    data.extend_from_slice(&[0u8; 5]);

    let path = fixtures_dir().join("test_corrupted.lip");
    std::fs::write(&path, &data).expect("write fixture to disk");
    println!("wrote {} bytes to {}", data.len(), path.display());
}

/// Regenerates `fixtures/test.ssf` from a synthetic SSF sound set.
///
/// Populates BattleCry1 (123075), BattleCry6 (123070), Select1 (123069),
/// and Poisoned (123048) with specific StrRef values matching the test
/// assertions. All other slots and reserved entries are left invalid.
#[test]
#[ignore]
fn generate_test_ssf() {
    use rakata_core::StrRef;

    let mut ssf = Ssf::new();
    ssf.set(SsfSoundSlot::BattleCry1, StrRef::from_raw(123_075));
    ssf.set(SsfSoundSlot::BattleCry6, StrRef::from_raw(123_070));
    ssf.set(SsfSoundSlot::Select1, StrRef::from_raw(123_069));
    ssf.set(SsfSoundSlot::Poisoned, StrRef::from_raw(123_048));

    let bytes = write_ssf_to_vec(&ssf).expect("write should succeed");
    let path = fixtures_dir().join("test.ssf");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

/// Regenerates `fixtures/n_ithorian.ssf` from a synthetic SSF sound set.
///
/// A second SSF fixture with different StrRef values to exercise the
/// parser on multiple inputs. Uses Select1 (50000) and Dead (50001).
#[test]
#[ignore]
fn generate_ithorian_ssf() {
    use rakata_core::StrRef;

    let mut ssf = Ssf::new();
    ssf.set(SsfSoundSlot::Select1, StrRef::from_raw(50_000));
    ssf.set(SsfSoundSlot::Dead, StrRef::from_raw(50_001));

    let bytes = write_ssf_to_vec(&ssf).expect("write should succeed");
    let path = fixtures_dir().join("n_ithorian.ssf");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

/// Regenerates `fixtures/test_corrupted.ssf` with a bogus sound-table offset.
///
/// Valid SSF magic and version but the sound-table offset field points
/// well past end-of-file, causing the reader to reject it.
#[test]
#[ignore]
fn generate_corrupted_ssf() {
    let mut header = vec![0u8; 12]; // SSF header: magic(4) + version(4) + offset(4)
    header[0..4].copy_from_slice(b"SSF ");
    header[4..8].copy_from_slice(b"V1.1");
    // sound_table_offset = 0xFFFF_0000 (well past EOF)
    header[8..12].copy_from_slice(&0xFFFF_0000u32.to_le_bytes());

    let path = fixtures_dir().join("test_corrupted.ssf");
    std::fs::write(&path, &header).expect("write fixture to disk");
    println!("wrote {} bytes to {}", header.len(), path.display());
}

/// Regenerates `fixtures/textures/lbl_menudarr.txi` with two mipmap directives.
#[test]
#[ignore]
fn generate_menu_font_txi() {
    let content = "mipmap 0\nmipmap 0\n";
    let dir = fixtures_dir().join("textures");
    std::fs::create_dir_all(&dir).expect("create textures dir");
    let path = dir.join("lbl_menudarr.txi");
    std::fs::write(&path, content).expect("write fixture to disk");
    println!("wrote {} bytes to {}", content.len(), path.display());
}

/// Regenerates `fixtures/textures/cube/cm_506ond.txi` with a cube-map directive.
#[test]
#[ignore]
fn generate_cube_txi() {
    let content = "cube 1\n";
    let dir = fixtures_dir().join("textures/cube");
    std::fs::create_dir_all(&dir).expect("create textures/cube dir");
    let path = dir.join("cm_506ond.txi");
    std::fs::write(&path, content).expect("write fixture to disk");
    println!("wrote {} bytes to {}", content.len(), path.display());
}

/// Regenerates `fixtures/test.tlk` from a synthetic TLK string table.
///
/// Three entries with resrefs and text payloads. All flags set to
/// text+sound+sound_length for entries with resrefs, matching the
/// original fixture's flags=0x7 convention.
#[test]
#[ignore]
fn generate_test_tlk() {
    use rakata_core::{LanguageId, ResRef};

    let mut tlk = Tlk::new(LanguageId::from_raw(0));
    tlk.entries.push(TlkEntry {
        text: "abcdef".into(),
        voiceover: ResRef::new("resref01").expect("valid resref"),
        text_present: true,
        sound_present: true,
        sound_length_present: true,
        sound_length: 0.0,
        volume_var: 0,
        pitch_var: 0,
    });
    tlk.entries.push(TlkEntry {
        text: "ghijklmnop".into(),
        voiceover: ResRef::new("resref02").expect("valid resref"),
        text_present: true,
        sound_present: true,
        sound_length_present: true,
        sound_length: 0.0,
        volume_var: 0,
        pitch_var: 0,
    });
    tlk.entries.push(TlkEntry {
        text: "qrstuvwxyz".into(),
        voiceover: ResRef::blank(),
        text_present: true,
        sound_present: true,
        sound_length_present: true,
        sound_length: 0.0,
        volume_var: 0,
        pitch_var: 0,
    });

    let bytes = write_tlk_to_vec(&tlk).expect("write should succeed");
    let path = fixtures_dir().join("test.tlk");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

/// Regenerates `fixtures/test_wav_mono_22k_16bit.wav` from a synthetic WAV.
///
/// Mono 22050 Hz 16-bit PCM, 1 second of audio data (22050 samples).
/// The sample payload is all zeros (silence).
#[test]
#[ignore]
fn generate_test_wav() {
    let metadata = WavWaveMetadata {
        encoding: WavEncodingCode::from(WavEncoding::Pcm),
        channels: 1,
        sample_rate: 22050,
        bytes_per_sec: 44100,
        block_align: 2,
        bits_per_sample: 16,
    };
    // 22050 samples * 2 bytes/sample = 44100 bytes (1 second of silence)
    let wav = Wav::new_wave(WavType::Standard, metadata, vec![0u8; 44100]);

    let bytes = write_wav_to_vec(&wav).expect("write should succeed");
    let path = fixtures_dir().join("test_wav_mono_22k_16bit.wav");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

/// Regenerates `fixtures/test.gff` from a synthetic GFF with all core field types.
///
/// The root struct contains one field of every GFF value variant (UInt8 through
/// Vector4), a child struct, and a two-element list. Values match the assertions
/// in `parses_gff_fixture`.
#[test]
#[ignore]
fn generate_test_gff() {
    use rakata_core::StrRef;

    let mut root = GffStruct::new(-1);
    root.push_field(gff_label!("uint8"), GffValue::UInt8(255));
    root.push_field(gff_label!("int8"), GffValue::Int8(-127));
    root.push_field(gff_label!("uint16"), GffValue::UInt16(65535));
    root.push_field(gff_label!("int16"), GffValue::Int16(-32768));
    root.push_field(gff_label!("uint32"), GffValue::UInt32(u32::MAX));
    root.push_field(gff_label!("int32"), GffValue::Int32(i32::MIN));
    root.push_field(gff_label!("uint64"), GffValue::UInt64(4_294_967_296));
    root.push_field(gff_label!("int64"), GffValue::Int64(2_147_483_647));
    root.push_field(gff_label!("single"), GffValue::Single(12.34567));
    root.push_field(gff_label!("double"), GffValue::Double(12.345678901234));
    root.push_field(
        gff_label!("string"),
        GffValue::String("abcdefghij123456789".into()),
    );
    root.push_field(gff_label!("resref"), GffValue::resref_lit("resref01"));
    root.push_field(
        gff_label!("locstring"),
        GffValue::LocalizedString(GffLocalizedString {
            string_ref: StrRef::invalid(),
            substrings: vec![
                GffLocalizedSubstring {
                    string_id: 0,
                    text: "male_eng".into(),
                },
                GffLocalizedSubstring {
                    string_id: 5,
                    text: "fem_german".into(),
                },
            ],
        }),
    );
    root.push_field(
        gff_label!("binary"),
        GffValue::Binary(b"binarydata".to_vec()),
    );
    root.push_field(
        gff_label!("orientation"),
        GffValue::Vector4([1.0, 2.0, 3.0, 4.0]),
    );
    root.push_field(
        gff_label!("position"),
        GffValue::Vector3([11.0, 22.0, 33.0]),
    );

    let mut child = GffStruct::new(0);
    child.push_field(gff_label!("child_uint8"), GffValue::UInt8(4));
    root.push_field(
        gff_label!("child_struct"),
        GffValue::Struct(Box::new(child)),
    );
    root.push_field(
        gff_label!("list"),
        GffValue::List(vec![GffStruct::new(1), GffStruct::new(2)]),
    );

    let gff = Gff::generic(root);
    let bytes = write_gff_to_vec(&gff).expect("write should succeed");
    let path = fixtures_dir().join("test.gff");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

/// Regenerates `fixtures/textures/cube/cm_506ond.tga` from a synthetic 4x4 RGBA TGA.
///
/// A small uncompressed TGA image with a gradient pattern. Replaces the
/// original 64x384 cube-map game asset with a compact synthetic fixture.
#[test]
#[ignore]
fn generate_cube_tga() {
    // 4x4 RGBA: 64 bytes of pixel data with a simple gradient
    let mut pixels = Vec::with_capacity(4 * 4 * 4);
    for y in 0..4u8 {
        for x in 0..4u8 {
            pixels.extend_from_slice(&[x * 64, y * 64, 128, 255]);
        }
    }
    let tga = Tga::new_rgba(4, 4, pixels).expect("create tga");
    let bytes = write_tga_to_vec(&tga).expect("write should succeed");

    let dir = fixtures_dir().join("textures/cube");
    std::fs::create_dir_all(&dir).expect("create textures/cube dir");
    let path = dir.join("cm_506ond.tga");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

// ---------------------------------------------------------------------------
// GFF-generic fixture helpers
// ---------------------------------------------------------------------------

/// Builds a GFF fixture from a file type tag and root struct.
fn write_gff_fixture(file_type: &[u8; 4], root: GffStruct, name: &str) {
    let gff = Gff::new(*file_type, root);
    let bytes = write_gff_to_vec(&gff).expect("write should succeed");
    let path = fixtures_dir().join(name);
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

/// Regenerates `fixtures/test.utm` from a synthetic UTM merchant template.
///
/// Droid vendor "dan_droid" with 100% markup, 25% markdown, on-open script,
/// and two inventory items (one standard, one infinite-stock).
#[test]
#[ignore]
fn generate_test_utm() {
    use rakata_core::StrRef;

    let mut root = GffStruct::new(-1);
    root.push_field(gff_label!("ResRef"), GffValue::resref_lit("dan_droid"));
    root.push_field(gff_label!("Tag"), GffValue::String("dan_droid".into()));
    root.push_field(
        gff_label!("LocName"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(33_399))),
    );
    root.push_field(gff_label!("MarkUp"), GffValue::Int32(100));
    root.push_field(gff_label!("MarkDown"), GffValue::Int32(25));
    root.push_field(
        gff_label!("OnOpenStore"),
        GffValue::resref_lit("onopenstore"),
    );
    root.push_field(gff_label!("Comment"), GffValue::String("comment".into()));
    root.push_field(gff_label!("ID"), GffValue::UInt8(5));
    // BuySellFlag: bit 0 = can_buy, bit 1 = can_sell -> 0b11 = 3
    root.push_field(gff_label!("BuySellFlag"), GffValue::UInt8(3));

    let mut item0 = GffStruct::new(0);
    item0.push_field(
        gff_label!("InventoryRes"),
        GffValue::resref_lit("g_i_drdltplat001"),
    );
    item0.push_field(gff_label!("Dropable"), GffValue::UInt8(0));
    item0.push_field(gff_label!("Infinite"), GffValue::UInt8(0));
    item0.push_field(gff_label!("Repos_PosX"), GffValue::UInt16(0));
    item0.push_field(gff_label!("Repos_PosY"), GffValue::UInt16(0));

    let mut item1 = GffStruct::new(1);
    item1.push_field(
        gff_label!("InventoryRes"),
        GffValue::resref_lit("g_i_drdltplat002"),
    );
    item1.push_field(gff_label!("Dropable"), GffValue::UInt8(0));
    item1.push_field(gff_label!("Infinite"), GffValue::UInt8(1));
    item1.push_field(gff_label!("Repos_PosX"), GffValue::UInt16(1));
    item1.push_field(gff_label!("Repos_PosY"), GffValue::UInt16(0));

    root.push_field(gff_label!("ItemList"), GffValue::List(vec![item0, item1]));

    write_gff_fixture(b"UTM ", root, "test.utm");
}

/// Regenerates `fixtures/test.utw` from a synthetic UTW waypoint template.
#[test]
#[ignore]
fn generate_test_utw() {
    use rakata_core::StrRef;

    let mut root = GffStruct::new(-1);
    root.push_field(
        gff_label!("TemplateResRef"),
        GffValue::resref_lit("sw_mapnote011"),
    );
    root.push_field(gff_label!("Tag"), GffValue::String("MN_106PER2".into()));
    root.push_field(
        gff_label!("LocalizedName"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(76_857))),
    );
    root.push_field(
        gff_label!("Description"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::invalid())),
    );
    root.push_field(gff_label!("Appearance"), GffValue::UInt8(1));
    root.push_field(gff_label!("HasMapNote"), GffValue::UInt8(1));
    root.push_field(gff_label!("MapNoteEnabled"), GffValue::UInt8(1));
    root.push_field(
        gff_label!("MapNote"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(76_858))),
    );
    root.push_field(gff_label!("PaletteID"), GffValue::UInt8(5));
    root.push_field(gff_label!("Comment"), GffValue::String("comment".into()));
    root.push_field(gff_label!("LinkedTo"), GffValue::String(String::new()));

    write_gff_fixture(b"UTW ", root, "test.utw");
}

/// Regenerates `fixtures/tar05_sw05aa10.utw` from a synthetic UTW with all
/// fields at defaults/zeroed values.
#[test]
#[ignore]
fn generate_tar05_utw() {
    use rakata_core::{ResRef, StrRef};

    let mut root = GffStruct::new(-1);
    root.push_field(
        gff_label!("TemplateResRef"),
        GffValue::ResRef(ResRef::blank()),
    );
    root.push_field(gff_label!("Tag"), GffValue::String(String::new()));
    root.push_field(
        gff_label!("LocalizedName"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::invalid())),
    );
    root.push_field(
        gff_label!("Description"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::invalid())),
    );
    root.push_field(gff_label!("Appearance"), GffValue::UInt8(0));
    root.push_field(gff_label!("HasMapNote"), GffValue::UInt8(0));
    root.push_field(gff_label!("MapNoteEnabled"), GffValue::UInt8(0));
    root.push_field(
        gff_label!("MapNote"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::invalid())),
    );
    root.push_field(gff_label!("PaletteID"), GffValue::UInt8(0));
    root.push_field(gff_label!("Comment"), GffValue::String(String::new()));
    root.push_field(gff_label!("LinkedTo"), GffValue::String(String::new()));

    write_gff_fixture(b"UTW ", root, "tar05_sw05aa10.utw");
}

/// Regenerates `fixtures/newtransition9.utt` from a synthetic UTT trigger template.
///
/// Area transition trigger with faction 1, enter script "ebon_11", and no trap.
#[test]
#[ignore]
fn generate_newtransition_utt() {
    use rakata_core::StrRef;

    let mut root = GffStruct::new(-1);
    root.push_field(
        gff_label!("TemplateResRef"),
        GffValue::resref_lit("newtransition9"),
    );
    root.push_field(gff_label!("Tag"), GffValue::String("AreaTransition".into()));
    root.push_field(
        gff_label!("LocalizedName"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::invalid())),
    );
    root.push_field(gff_label!("Cursor"), GffValue::UInt8(1));
    root.push_field(gff_label!("Faction"), GffValue::UInt32(1));
    root.push_field(gff_label!("Type"), GffValue::Int32(1));
    root.push_field(gff_label!("AutoRemoveKey"), GffValue::UInt8(0));
    root.push_field(gff_label!("TrapFlag"), GffValue::UInt8(0));
    root.push_field(gff_label!("ScriptOnEnter"), GffValue::resref_lit("ebon_11"));
    root.push_field(gff_label!("PaletteID"), GffValue::UInt8(5));
    root.push_field(gff_label!("LinkedTo"), GffValue::String(String::new()));
    root.push_field(gff_label!("LinkedToFlags"), GffValue::UInt8(0));
    root.push_field(gff_label!("PartyRequired"), GffValue::UInt8(0));

    write_gff_fixture(b"UTT ", root, "newtransition9.utt");
}

/// Regenerates `fixtures/test.utt` from a synthetic UTT trigger template.
///
/// Generic trigger with traps enabled, detection/disarm DCs, highlight height,
/// and a full set of event scripts.
#[test]
#[ignore]
fn generate_test_utt() {
    use rakata_core::StrRef;

    let mut root = GffStruct::new(-1);
    root.push_field(
        gff_label!("TemplateResRef"),
        GffValue::resref_lit("generictrigge001"),
    );
    root.push_field(
        gff_label!("Tag"),
        GffValue::String("GenericTrigger001".into()),
    );
    root.push_field(
        gff_label!("LocalizedName"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(42968))),
    );
    root.push_field(gff_label!("Comment"), GffValue::String("comment".into()));
    root.push_field(gff_label!("AutoRemoveKey"), GffValue::UInt8(1));
    root.push_field(gff_label!("Faction"), GffValue::UInt32(1));
    root.push_field(gff_label!("Cursor"), GffValue::UInt8(1));
    root.push_field(gff_label!("HighlightHeight"), GffValue::Single(3.0));
    root.push_field(gff_label!("KeyName"), GffValue::String("somekey".into()));
    root.push_field(gff_label!("Type"), GffValue::Int32(1));
    root.push_field(gff_label!("TrapDetectable"), GffValue::UInt8(1));
    root.push_field(gff_label!("TrapDetectDC"), GffValue::UInt8(10));
    root.push_field(gff_label!("TrapDisarmable"), GffValue::UInt8(1));
    root.push_field(gff_label!("DisarmDC"), GffValue::UInt8(10));
    root.push_field(gff_label!("TrapFlag"), GffValue::UInt8(1));
    root.push_field(gff_label!("TrapOneShot"), GffValue::UInt8(1));
    root.push_field(gff_label!("TrapType"), GffValue::UInt8(1));
    root.push_field(gff_label!("OnDisarm"), GffValue::resref_lit("ondisarm"));
    root.push_field(
        gff_label!("OnTrapTriggered"),
        GffValue::resref_lit("ontraptriggered"),
    );
    root.push_field(gff_label!("OnClick"), GffValue::resref_lit("onclick"));
    root.push_field(
        gff_label!("ScriptHeartbeat"),
        GffValue::resref_lit("onheartbeat"),
    );
    root.push_field(gff_label!("ScriptOnEnter"), GffValue::resref_lit("onenter"));
    root.push_field(gff_label!("ScriptOnExit"), GffValue::resref_lit("onexit"));
    root.push_field(
        gff_label!("ScriptUserDefine"),
        GffValue::resref_lit("onuserdefined"),
    );
    root.push_field(gff_label!("PaletteID"), GffValue::UInt8(6));
    root.push_field(gff_label!("PortraitId"), GffValue::UInt16(0));
    root.push_field(gff_label!("LoadScreenID"), GffValue::UInt16(0));

    write_gff_fixture(b"UTT ", root, "test.utt");
}

/// Regenerates `fixtures/test.uts` from a synthetic UTS sound template.
///
/// 3D positional sound with 4 sound entries, random positioning, looping,
/// and pitch/volume variation.
#[test]
#[ignore]
fn generate_test_uts() {
    use rakata_core::StrRef;

    let mut root = GffStruct::new(-1);
    root.push_field(
        gff_label!("TemplateResRef"),
        GffValue::resref_lit("3csounds"),
    );
    root.push_field(gff_label!("Tag"), GffValue::String("3Csounds".into()));
    root.push_field(
        gff_label!("LocName"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(128551))),
    );
    root.push_field(gff_label!("Comment"), GffValue::String("comment".into()));
    root.push_field(gff_label!("Active"), GffValue::UInt8(1));
    root.push_field(gff_label!("Continuous"), GffValue::UInt8(1));
    root.push_field(gff_label!("Looping"), GffValue::UInt8(1));
    root.push_field(gff_label!("Positional"), GffValue::UInt8(1));
    root.push_field(gff_label!("RandomPosition"), GffValue::UInt8(1));
    root.push_field(gff_label!("Random"), GffValue::UInt8(1));
    root.push_field(gff_label!("Elevation"), GffValue::Single(1.5));
    root.push_field(gff_label!("MaxDistance"), GffValue::Single(8.0));
    root.push_field(gff_label!("MinDistance"), GffValue::Single(5.0));
    root.push_field(gff_label!("RandomRangeX"), GffValue::Single(0.1));
    root.push_field(gff_label!("RandomRangeY"), GffValue::Single(0.2));
    root.push_field(gff_label!("Interval"), GffValue::UInt32(4000));
    root.push_field(gff_label!("IntervalVrtn"), GffValue::UInt32(100));
    root.push_field(gff_label!("PitchVariation"), GffValue::Single(0.1));
    root.push_field(gff_label!("Priority"), GffValue::UInt8(22));
    root.push_field(gff_label!("Volume"), GffValue::UInt8(120));
    root.push_field(gff_label!("VolumeVrtn"), GffValue::UInt8(7));
    root.push_field(gff_label!("Hours"), GffValue::UInt32(0));
    root.push_field(gff_label!("Times"), GffValue::UInt8(3));
    root.push_field(gff_label!("PaletteID"), GffValue::UInt8(6));

    let mut sound0 = GffStruct::new(0);
    sound0.push_field(gff_label!("Sound"), GffValue::resref_lit("c_drdastro_dead"));
    let mut sound1 = GffStruct::new(1);
    sound1.push_field(gff_label!("Sound"), GffValue::resref_lit("c_drdastro_atk1"));
    let mut sound2 = GffStruct::new(2);
    sound2.push_field(gff_label!("Sound"), GffValue::resref_lit("p_t3-m4_dead"));
    let mut sound3 = GffStruct::new(3);
    sound3.push_field(gff_label!("Sound"), GffValue::resref_lit("c_drdastro_atk2"));
    root.push_field(
        gff_label!("Sounds"),
        GffValue::List(vec![sound0, sound1, sound2, sound3]),
    );

    write_gff_fixture(b"UTS ", root, "test.uts");
}

/// Regenerates `fixtures/test_k1.uts` from a synthetic K1-era UTS sound template.
///
/// Computer sound with random playback, 3 sound entries, and K1-style field set.
#[test]
#[ignore]
fn generate_test_k1_uts() {
    use rakata_core::StrRef;

    let mut root = GffStruct::new(-1);
    root.push_field(
        gff_label!("TemplateResRef"),
        GffValue::resref_lit("computersoundsrn"),
    );
    root.push_field(
        gff_label!("Tag"),
        GffValue::String("computersoundsrnd".into()),
    );
    root.push_field(
        gff_label!("LocName"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(45774))),
    );
    root.push_field(gff_label!("Comment"), GffValue::String(String::new()));
    root.push_field(gff_label!("Active"), GffValue::UInt8(1));
    root.push_field(gff_label!("Continuous"), GffValue::UInt8(1));
    root.push_field(gff_label!("Looping"), GffValue::UInt8(0));
    root.push_field(gff_label!("Positional"), GffValue::UInt8(1));
    root.push_field(gff_label!("RandomPosition"), GffValue::UInt8(0));
    root.push_field(gff_label!("Random"), GffValue::UInt8(1));
    root.push_field(gff_label!("MinDistance"), GffValue::Single(3.0));
    root.push_field(gff_label!("MaxDistance"), GffValue::Single(10.0));
    root.push_field(gff_label!("Interval"), GffValue::UInt32(7000));
    root.push_field(gff_label!("IntervalVrtn"), GffValue::UInt32(4000));
    root.push_field(gff_label!("Volume"), GffValue::UInt8(70));
    root.push_field(gff_label!("VolumeVrtn"), GffValue::UInt8(0));

    let mut sound0 = GffStruct::new(0);
    sound0.push_field(
        gff_label!("Sound"),
        GffValue::resref_lit("as_el_compsnd_01"),
    );
    let mut sound1 = GffStruct::new(1);
    sound1.push_field(
        gff_label!("Sound"),
        GffValue::resref_lit("as_el_compsnd_02"),
    );
    let mut sound2 = GffStruct::new(2);
    sound2.push_field(
        gff_label!("Sound"),
        GffValue::resref_lit("as_el_compsnd_04"),
    );
    root.push_field(
        gff_label!("Sounds"),
        GffValue::List(vec![sound0, sound1, sound2]),
    );

    write_gff_fixture(b"UTS ", root, "test_k1.uts");
}

/// Regenerates `fixtures/test.utd` from a synthetic UTD door template.
///
/// Locked, trapped door with full event script set, health/hardness values,
/// and save throws.
#[test]
#[ignore]
fn generate_test_utd() {
    use rakata_core::StrRef;

    let mut root = GffStruct::new(-1);
    root.push_field(
        gff_label!("TemplateResRef"),
        GffValue::resref_lit("door_tel014"),
    );
    root.push_field(gff_label!("Tag"), GffValue::String("TelosDoor13".into()));
    root.push_field(
        gff_label!("LocName"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(123731))),
    );
    root.push_field(
        gff_label!("Description"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::invalid())),
    );
    root.push_field(gff_label!("Comment"), GffValue::String("abcdefg".into()));
    root.push_field(
        gff_label!("Conversation"),
        GffValue::resref_lit("convoresref"),
    );
    root.push_field(gff_label!("Interruptable"), GffValue::UInt8(1));
    root.push_field(gff_label!("Faction"), GffValue::UInt32(1));
    root.push_field(gff_label!("GenericType"), GffValue::UInt8(110));
    root.push_field(gff_label!("Appearance"), GffValue::UInt32(1));
    root.push_field(gff_label!("OpenState"), GffValue::UInt8(1));
    root.push_field(gff_label!("AnimationState"), GffValue::UInt8(1));
    root.push_field(gff_label!("AutoRemoveKey"), GffValue::UInt8(1));
    root.push_field(gff_label!("KeyName"), GffValue::String("keyname".into()));
    root.push_field(gff_label!("KeyRequired"), GffValue::UInt8(1));
    root.push_field(gff_label!("Lockable"), GffValue::UInt8(1));
    root.push_field(gff_label!("Locked"), GffValue::UInt8(1));
    root.push_field(gff_label!("OpenLockDC"), GffValue::UInt8(28));
    root.push_field(gff_label!("CloseLockDC"), GffValue::UInt8(0));
    root.push_field(gff_label!("OpenLockDiff"), GffValue::UInt8(1));
    root.push_field(gff_label!("OpenLockDiffMod"), GffValue::Int8(1));
    root.push_field(gff_label!("CurrentHP"), GffValue::Int16(60));
    root.push_field(gff_label!("HP"), GffValue::Int16(20));
    root.push_field(gff_label!("Hardness"), GffValue::UInt8(5));
    root.push_field(gff_label!("Fort"), GffValue::UInt8(28));
    root.push_field(gff_label!("Ref"), GffValue::UInt8(0));
    root.push_field(gff_label!("Will"), GffValue::UInt8(0));
    root.push_field(gff_label!("Plot"), GffValue::UInt8(1));
    root.push_field(gff_label!("Min1HP"), GffValue::UInt8(1));
    root.push_field(gff_label!("Static"), GffValue::UInt8(1));
    root.push_field(gff_label!("NotBlastable"), GffValue::UInt8(1));
    root.push_field(gff_label!("PortraitId"), GffValue::UInt16(0));
    root.push_field(gff_label!("PaletteID"), GffValue::UInt8(1));
    root.push_field(gff_label!("TrapDetectable"), GffValue::UInt8(1));
    root.push_field(gff_label!("TrapDetectDC"), GffValue::UInt8(0));
    root.push_field(gff_label!("TrapDisarmable"), GffValue::UInt8(1));
    root.push_field(gff_label!("DisarmDC"), GffValue::UInt8(28));
    root.push_field(gff_label!("TrapFlag"), GffValue::UInt8(0));
    root.push_field(gff_label!("TrapOneShot"), GffValue::UInt8(1));
    root.push_field(gff_label!("TrapType"), GffValue::UInt8(2));
    root.push_field(gff_label!("OnClosed"), GffValue::resref_lit("onclosed"));
    root.push_field(gff_label!("OnDamaged"), GffValue::resref_lit("ondamaged"));
    root.push_field(gff_label!("OnDeath"), GffValue::resref_lit("ondeath"));
    root.push_field(gff_label!("OnDisarm"), GffValue::resref_lit("ondisarm"));
    root.push_field(
        gff_label!("OnHeartbeat"),
        GffValue::resref_lit("onheartbeat"),
    );
    root.push_field(gff_label!("OnLock"), GffValue::resref_lit("onlock"));
    root.push_field(
        gff_label!("OnMeleeAttacked"),
        GffValue::resref_lit("onmeleeattacked"),
    );
    root.push_field(gff_label!("OnOpen"), GffValue::resref_lit("onopen"));
    root.push_field(
        gff_label!("OnSpellCastAt"),
        GffValue::resref_lit("onspellcastat"),
    );
    root.push_field(
        gff_label!("OnTrapTriggered"),
        GffValue::resref_lit("ontraptriggered"),
    );
    root.push_field(gff_label!("OnUnlock"), GffValue::resref_lit("onunlock"));
    root.push_field(
        gff_label!("OnUserDefined"),
        GffValue::resref_lit("onuserdefined"),
    );
    root.push_field(gff_label!("OnClick"), GffValue::resref_lit("onclick"));
    root.push_field(
        gff_label!("OnFailToOpen"),
        GffValue::resref_lit("onfailtoopen"),
    );

    write_gff_fixture(b"UTD ", root, "test.utd");
}

/// Regenerates `fixtures/test.uti` from a synthetic UTI item template.
///
/// Class 4 armor with two item properties, model/body/texture variations,
/// and cost/charge values.
#[test]
#[ignore]
fn generate_test_uti() {
    use rakata_core::StrRef;

    let mut root = GffStruct::new(-1);
    root.push_field(
        gff_label!("TemplateResRef"),
        GffValue::resref_lit("g_a_class4001"),
    );
    root.push_field(gff_label!("BaseItem"), GffValue::Int32(38));
    root.push_field(
        gff_label!("LocalizedName"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(5632))),
    );
    root.push_field(
        gff_label!("Description"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(456))),
    );
    root.push_field(
        gff_label!("DescIdentified"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(5633))),
    );
    root.push_field(gff_label!("Tag"), GffValue::String("G_A_CLASS4001".into()));
    root.push_field(gff_label!("Charges"), GffValue::UInt8(13));
    root.push_field(gff_label!("MaxCharges"), GffValue::UInt8(13));
    root.push_field(gff_label!("Cost"), GffValue::UInt32(50));
    root.push_field(gff_label!("StackSize"), GffValue::UInt16(1));
    root.push_field(gff_label!("Plot"), GffValue::UInt8(1));
    root.push_field(gff_label!("AddCost"), GffValue::UInt32(50));
    root.push_field(gff_label!("PaletteID"), GffValue::UInt8(1));
    root.push_field(gff_label!("Comment"), GffValue::String("itemo".into()));
    root.push_field(gff_label!("ModelVariation"), GffValue::UInt8(2));
    root.push_field(gff_label!("BodyVariation"), GffValue::UInt8(3));
    root.push_field(gff_label!("TextureVar"), GffValue::UInt8(1));
    root.push_field(gff_label!("UpgradeLevel"), GffValue::UInt8(0));
    root.push_field(gff_label!("Stolen"), GffValue::UInt8(1));
    root.push_field(gff_label!("Identified"), GffValue::UInt8(1));
    root.push_field(gff_label!("Dropable"), GffValue::UInt8(0));
    root.push_field(gff_label!("Pickpocketable"), GffValue::UInt8(0));
    root.push_field(gff_label!("NonEquippable"), GffValue::UInt8(0));
    root.push_field(gff_label!("NewItem"), GffValue::UInt8(0));
    root.push_field(gff_label!("DELETING"), GffValue::UInt8(0));
    root.push_field(gff_label!("Upgrades"), GffValue::UInt32(0));

    let mut prop0 = GffStruct::new(0);
    prop0.push_field(gff_label!("PropertyName"), GffValue::UInt16(45));
    prop0.push_field(gff_label!("Subtype"), GffValue::UInt16(6));
    prop0.push_field(gff_label!("CostTable"), GffValue::UInt8(1));
    prop0.push_field(gff_label!("CostValue"), GffValue::UInt16(1));
    prop0.push_field(gff_label!("Param1"), GffValue::UInt8(255));
    prop0.push_field(gff_label!("Param1Value"), GffValue::UInt8(1));
    prop0.push_field(gff_label!("ChanceAppear"), GffValue::UInt8(100));

    let mut prop1 = GffStruct::new(0);
    prop1.push_field(gff_label!("PropertyName"), GffValue::UInt16(45));
    prop1.push_field(gff_label!("Subtype"), GffValue::UInt16(6));
    prop1.push_field(gff_label!("CostTable"), GffValue::UInt8(1));
    prop1.push_field(gff_label!("CostValue"), GffValue::UInt16(1));
    prop1.push_field(gff_label!("Param1"), GffValue::UInt8(255));
    prop1.push_field(gff_label!("Param1Value"), GffValue::UInt8(1));
    prop1.push_field(gff_label!("ChanceAppear"), GffValue::UInt8(100));
    prop1.push_field(gff_label!("UpgradeType"), GffValue::UInt8(24));

    root.push_field(
        gff_label!("PropertiesList"),
        GffValue::List(vec![prop0, prop1]),
    );

    write_gff_fixture(b"UTI ", root, "test.uti");
}

/// Regenerates `fixtures/test.utp` from a synthetic UTP placeable template.
///
/// Locked locker with inventory, full event script set, health/hardness,
/// and save throws.
#[test]
#[ignore]
fn generate_test_utp() {
    use rakata_core::StrRef;

    let mut root = GffStruct::new(-1);
    root.push_field(
        gff_label!("TemplateResRef"),
        GffValue::resref_lit("lockerlg002"),
    );
    root.push_field(gff_label!("Tag"), GffValue::String("SecLoc".into()));
    root.push_field(
        gff_label!("LocName"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(74450))),
    );
    root.push_field(
        gff_label!("Description"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::invalid())),
    );
    root.push_field(
        gff_label!("Comment"),
        GffValue::String("Large standup locker".into()),
    );
    root.push_field(
        gff_label!("Conversation"),
        GffValue::resref_lit("conversation"),
    );
    root.push_field(gff_label!("Interruptable"), GffValue::UInt8(1));
    root.push_field(gff_label!("Faction"), GffValue::UInt32(1));
    root.push_field(gff_label!("Appearance"), GffValue::UInt32(67));
    root.push_field(gff_label!("AnimationState"), GffValue::UInt8(2));
    root.push_field(gff_label!("AutoRemoveKey"), GffValue::UInt8(1));
    root.push_field(gff_label!("KeyName"), GffValue::String("somekey".into()));
    root.push_field(gff_label!("KeyRequired"), GffValue::UInt8(1));
    root.push_field(gff_label!("Lockable"), GffValue::UInt8(0));
    root.push_field(gff_label!("Locked"), GffValue::UInt8(1));
    root.push_field(gff_label!("OpenLockDC"), GffValue::UInt8(28));
    root.push_field(gff_label!("CloseLockDC"), GffValue::UInt8(13));
    root.push_field(gff_label!("OpenLockDiff"), GffValue::UInt8(1));
    root.push_field(gff_label!("OpenLockDiffMod"), GffValue::Int8(1));
    root.push_field(gff_label!("CurrentHP"), GffValue::Int16(15));
    root.push_field(gff_label!("HP"), GffValue::Int16(15));
    root.push_field(gff_label!("Hardness"), GffValue::UInt8(5));
    root.push_field(gff_label!("Fort"), GffValue::UInt8(16));
    root.push_field(gff_label!("Ref"), GffValue::UInt8(0));
    root.push_field(gff_label!("Will"), GffValue::UInt8(0));
    root.push_field(gff_label!("Plot"), GffValue::UInt8(1));
    root.push_field(gff_label!("Min1HP"), GffValue::UInt8(1));
    root.push_field(gff_label!("Static"), GffValue::UInt8(1));
    root.push_field(gff_label!("NotBlastable"), GffValue::UInt8(1));
    root.push_field(gff_label!("Useable"), GffValue::UInt8(1));
    root.push_field(gff_label!("PartyInteract"), GffValue::UInt8(1));
    root.push_field(gff_label!("HasInventory"), GffValue::UInt8(1));
    root.push_field(gff_label!("PortraitId"), GffValue::UInt16(0));
    root.push_field(gff_label!("PaletteID"), GffValue::UInt8(6));
    root.push_field(gff_label!("BodyBag"), GffValue::UInt8(0));
    root.push_field(gff_label!("Type"), GffValue::UInt8(0));
    root.push_field(gff_label!("TrapDetectable"), GffValue::UInt8(1));
    root.push_field(gff_label!("TrapDetectDC"), GffValue::UInt8(0));
    root.push_field(gff_label!("TrapDisarmable"), GffValue::UInt8(1));
    root.push_field(gff_label!("DisarmDC"), GffValue::UInt8(15));
    root.push_field(gff_label!("TrapFlag"), GffValue::UInt8(0));
    root.push_field(gff_label!("TrapOneShot"), GffValue::UInt8(1));
    root.push_field(gff_label!("TrapType"), GffValue::UInt8(0));
    root.push_field(gff_label!("OnClosed"), GffValue::resref_lit("onclosed"));
    root.push_field(gff_label!("OnDamaged"), GffValue::resref_lit("ondamaged"));
    root.push_field(gff_label!("OnDeath"), GffValue::resref_lit("ondeath"));
    root.push_field(gff_label!("OnDisarm"), GffValue::resref_lit("ondisarm"));
    root.push_field(
        gff_label!("OnHeartbeat"),
        GffValue::resref_lit("onheartbeat"),
    );
    root.push_field(gff_label!("OnLock"), GffValue::resref_lit("onlock"));
    root.push_field(
        gff_label!("OnMeleeAttacked"),
        GffValue::resref_lit("onmeleeattacked"),
    );
    root.push_field(gff_label!("OnOpen"), GffValue::resref_lit("onopen"));
    root.push_field(
        gff_label!("OnSpellCastAt"),
        GffValue::resref_lit("onspellcastat"),
    );
    root.push_field(
        gff_label!("OnTrapTriggered"),
        GffValue::resref_lit("ontraptriggered"),
    );
    root.push_field(gff_label!("OnUnlock"), GffValue::resref_lit("onunlock"));
    root.push_field(
        gff_label!("OnUserDefined"),
        GffValue::resref_lit("onuserdefined"),
    );
    root.push_field(
        gff_label!("OnInvDisturbed"),
        GffValue::resref_lit("oninvdisturbed"),
    );
    root.push_field(gff_label!("OnUsed"), GffValue::resref_lit("onused"));
    root.push_field(
        gff_label!("OnEndDialogue"),
        GffValue::resref_lit("onenddialogue"),
    );
    root.push_field(
        gff_label!("OnFailToOpen"),
        GffValue::resref_lit("onfailtoopen"),
    );

    let mut inv0 = GffStruct::new(0);
    inv0.push_field(
        gff_label!("InventoryRes"),
        GffValue::resref_lit("g_w_iongren01"),
    );
    inv0.push_field(gff_label!("Repos_PosX"), GffValue::UInt16(0));
    inv0.push_field(gff_label!("Repos_PosY"), GffValue::UInt16(0));
    inv0.push_field(gff_label!("Dropable"), GffValue::UInt8(0));

    let mut inv1 = GffStruct::new(1);
    inv1.push_field(
        gff_label!("InventoryRes"),
        GffValue::resref_lit("g_w_iongren02"),
    );
    inv1.push_field(gff_label!("Repos_PosX"), GffValue::UInt16(1));
    inv1.push_field(gff_label!("Repos_PosY"), GffValue::UInt16(0));
    inv1.push_field(gff_label!("Dropable"), GffValue::UInt8(1));

    root.push_field(gff_label!("ItemList"), GffValue::List(vec![inv0, inv1]));

    write_gff_fixture(b"UTP ", root, "test.utp");
}

/// Regenerates `fixtures/test.are` from a synthetic ARE area definition.
///
/// Covers scalar fields (int, float, string, resref), localized strings,
/// nested structs (Map), and lists (Rooms, Expansion_List) including empty
/// sub-lists (PartSounds).
#[test]
#[ignore]
fn generate_test_are() {
    use rakata_core::StrRef;

    let mut root = GffStruct::new(-1);

    root.push_field(gff_label!("ID"), GffValue::Int32(0));
    root.push_field(gff_label!("Creator_ID"), GffValue::Int32(0));
    root.push_field(gff_label!("Version"), GffValue::UInt32(88));
    root.push_field(gff_label!("Tag"), GffValue::String("Untitled".into()));
    root.push_field(
        gff_label!("Name"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(75_101))),
    );
    root.push_field(gff_label!("Comments"), GffValue::String("comments".into()));
    root.push_field(gff_label!("AlphaTest"), GffValue::Single(0.2));
    root.push_field(gff_label!("CameraStyle"), GffValue::Int32(1));
    root.push_field(
        gff_label!("DefaultEnvMap"),
        GffValue::resref_lit("defaultenvmap"),
    );
    root.push_field(
        gff_label!("Grass_TexName"),
        GffValue::resref_lit("grasstexture"),
    );
    root.push_field(gff_label!("Grass_Density"), GffValue::Single(1.0));
    root.push_field(gff_label!("Grass_QuadSize"), GffValue::Single(1.0));
    root.push_field(gff_label!("Grass_Prob_LL"), GffValue::Single(0.25));
    root.push_field(gff_label!("Grass_Prob_LR"), GffValue::Single(0.25));
    root.push_field(gff_label!("Grass_Prob_UL"), GffValue::Single(0.25));
    root.push_field(gff_label!("Grass_Prob_UR"), GffValue::Single(0.25));

    root.push_field(gff_label!("SunAmbientColor"), GffValue::UInt32(16_777_215));
    root.push_field(gff_label!("SunDiffuseColor"), GffValue::UInt32(16_777_215));
    root.push_field(gff_label!("DynAmbientColor"), GffValue::UInt32(16_777_215));
    root.push_field(gff_label!("SunFogColor"), GffValue::UInt32(16_777_215));
    root.push_field(gff_label!("Grass_Ambient"), GffValue::UInt32(16_777_215));
    root.push_field(gff_label!("Grass_Diffuse"), GffValue::UInt32(16_777_215));
    root.push_field(gff_label!("Grass_Emissive"), GffValue::UInt32(16_777_215));

    root.push_field(gff_label!("SunFogOn"), GffValue::UInt8(1));
    root.push_field(gff_label!("SunFogNear"), GffValue::Single(99.0));
    root.push_field(gff_label!("SunFogFar"), GffValue::Single(100.0));
    root.push_field(gff_label!("SunShadows"), GffValue::UInt8(1));
    root.push_field(gff_label!("ShadowOpacity"), GffValue::UInt8(205));
    root.push_field(gff_label!("WindPower"), GffValue::Int32(1));

    root.push_field(gff_label!("Unescapable"), GffValue::UInt8(1));
    root.push_field(gff_label!("DisableTransit"), GffValue::UInt8(1));
    root.push_field(gff_label!("StealthXPEnabled"), GffValue::UInt8(1));
    root.push_field(gff_label!("StealthXPLoss"), GffValue::UInt32(25));
    root.push_field(gff_label!("StealthXPMax"), GffValue::UInt32(25));

    root.push_field(gff_label!("OnEnter"), GffValue::resref_lit("k_on_enter"));
    root.push_field(gff_label!("OnExit"), GffValue::resref_lit("onexit"));
    root.push_field(
        gff_label!("OnHeartbeat"),
        GffValue::resref_lit("onheartbeat"),
    );
    root.push_field(
        gff_label!("OnUserDefined"),
        GffValue::resref_lit("onuserdefined"),
    );

    root.push_field(gff_label!("Flags"), GffValue::UInt32(0));
    root.push_field(gff_label!("ChanceRain"), GffValue::Int32(99));
    root.push_field(gff_label!("ChanceSnow"), GffValue::Int32(99));
    root.push_field(gff_label!("ChanceLightning"), GffValue::Int32(99));

    root.push_field(gff_label!("ModSpotCheck"), GffValue::Int32(0));
    root.push_field(gff_label!("ModListenCheck"), GffValue::Int32(0));

    root.push_field(gff_label!("MoonAmbientColor"), GffValue::UInt32(0));
    root.push_field(gff_label!("MoonDiffuseColor"), GffValue::UInt32(0));
    root.push_field(gff_label!("MoonFogColor"), GffValue::UInt32(0));
    root.push_field(gff_label!("MoonFogOn"), GffValue::UInt8(0));
    root.push_field(gff_label!("MoonFogNear"), GffValue::Single(99.0));
    root.push_field(gff_label!("MoonFogFar"), GffValue::Single(100.0));
    root.push_field(gff_label!("MoonShadows"), GffValue::UInt8(0));

    root.push_field(gff_label!("DirtyARGBOne"), GffValue::Int32(123));
    root.push_field(gff_label!("DirtySizeOne"), GffValue::Int32(1));
    root.push_field(gff_label!("DirtyFormulaOne"), GffValue::Int32(1));
    root.push_field(gff_label!("DirtyFuncOne"), GffValue::Int32(1));

    root.push_field(gff_label!("DirtyARGBTwo"), GffValue::Int32(1234));
    root.push_field(gff_label!("DirtySizeTwo"), GffValue::Int32(1));
    root.push_field(gff_label!("DirtyFormulaTwo"), GffValue::Int32(1));
    root.push_field(gff_label!("DirtyFuncTwo"), GffValue::Int32(1));

    root.push_field(gff_label!("DirtyARGBThree"), GffValue::Int32(12_345));
    root.push_field(gff_label!("DirtySizeThree"), GffValue::Int32(1));
    // Note: truncated label (GFF labels are max 16 chars).
    root.push_field(gff_label!("DirtyFormulaThre"), GffValue::Int32(1));
    root.push_field(gff_label!("DirtyFuncThree"), GffValue::Int32(1));

    root.push_field(gff_label!("IsNight"), GffValue::UInt8(0));
    root.push_field(gff_label!("LightingScheme"), GffValue::UInt8(0));
    root.push_field(gff_label!("DayNightCycle"), GffValue::UInt8(0));
    root.push_field(gff_label!("NoRest"), GffValue::UInt8(0));
    root.push_field(gff_label!("NoHangBack"), GffValue::UInt8(0));
    root.push_field(gff_label!("PlayerOnly"), GffValue::UInt8(0));
    root.push_field(gff_label!("PlayerVsPlayer"), GffValue::UInt8(3));

    // Map struct (struct_id 14)
    let mut map = GffStruct::new(14);
    map.push_field(gff_label!("MapZoom"), GffValue::Int32(1));
    map.push_field(gff_label!("MapResX"), GffValue::Int32(18));
    root.push_field(gff_label!("Map"), GffValue::Struct(Box::new(map)));

    // Rooms list
    let mut room0 = GffStruct::new(6);
    room0.push_field(gff_label!("RoomName"), GffValue::String("002ebo".into()));
    room0.push_field(gff_label!("DisableWeather"), GffValue::UInt8(1));
    room0.push_field(gff_label!("PartSounds"), GffValue::List(vec![]));

    let mut room1 = GffStruct::new(6);
    room1.push_field(
        gff_label!("RoomName"),
        GffValue::String("002ebo_lava".into()),
    );
    room1.push_field(gff_label!("DisableWeather"), GffValue::UInt8(0));
    room1.push_field(gff_label!("PartSounds"), GffValue::List(vec![]));

    root.push_field(gff_label!("Rooms"), GffValue::List(vec![room0, room1]));
    root.push_field(gff_label!("Expansion_List"), GffValue::List(vec![]));

    write_gff_fixture(b"ARE ", root, "test.are");
}

/// Regenerates `fixtures/test.utc` from a synthetic UTC creature template.
///
/// Covers ability scores, skill ranks, dual-class with force powers,
/// equipment slots (body + creature hide), inventory with optional position
/// fields, feat lists, and all standard script hooks.
#[test]
#[ignore]
fn generate_test_utc() {
    use rakata_core::StrRef;

    let mut root = GffStruct::new(-1);

    root.push_field(
        gff_label!("TemplateResRef"),
        GffValue::resref_lit("n_minecoorta"),
    );
    root.push_field(gff_label!("Tag"), GffValue::String("Coorta".into()));
    root.push_field(gff_label!("Comment"), GffValue::String("comment".into()));
    root.push_field(gff_label!("Conversation"), GffValue::resref_lit("coorta"));

    root.push_field(
        gff_label!("FirstName"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(76_046))),
    );
    root.push_field(
        gff_label!("LastName"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(123))),
    );
    root.push_field(
        gff_label!("Description"),
        GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(123))),
    );

    root.push_field(gff_label!("Age"), GffValue::Int32(25));
    root.push_field(gff_label!("StartingPackage"), GffValue::UInt8(3));
    root.push_field(gff_label!("Gold"), GffValue::UInt32(500));
    root.push_field(gff_label!("Invulnerable"), GffValue::UInt8(1));
    root.push_field(gff_label!("Experience"), GffValue::UInt32(1200));

    root.push_field(gff_label!("Color_Skin"), GffValue::UInt8(2));
    root.push_field(gff_label!("Color_Hair"), GffValue::UInt8(4));
    root.push_field(gff_label!("Color_Tattoo1"), GffValue::UInt8(1));
    root.push_field(gff_label!("Color_Tattoo2"), GffValue::UInt8(3));
    root.push_field(gff_label!("Appearance_Head"), GffValue::UInt8(5));
    root.push_field(gff_label!("DuplicatingHead"), GffValue::UInt8(0));
    root.push_field(gff_label!("UseBackupHead"), GffValue::UInt8(0));

    root.push_field(gff_label!("Appearance_Type"), GffValue::UInt16(636));
    root.push_field(gff_label!("Gender"), GffValue::UInt8(2));
    root.push_field(gff_label!("Race"), GffValue::UInt8(6));
    root.push_field(gff_label!("FactionID"), GffValue::UInt16(5));
    root.push_field(gff_label!("PerceptionRange"), GffValue::UInt8(11));
    root.push_field(gff_label!("WalkRate"), GffValue::Int32(7));
    root.push_field(gff_label!("AIState"), GffValue::Int32(100));
    root.push_field(gff_label!("SkillPoints"), GffValue::UInt16(8));
    root.push_field(gff_label!("MovementRate"), GffValue::UInt8(7));
    root.push_field(gff_label!("SoundSetFile"), GffValue::UInt16(46));
    root.push_field(gff_label!("PortraitId"), GffValue::UInt16(1));
    root.push_field(gff_label!("Portrait"), GffValue::resref_lit(""));

    root.push_field(gff_label!("SaveWill"), GffValue::UInt8(0));
    root.push_field(gff_label!("SaveFortitude"), GffValue::UInt8(0));
    root.push_field(gff_label!("Morale"), GffValue::UInt8(0));
    root.push_field(gff_label!("MoraleRecovery"), GffValue::UInt8(0));
    root.push_field(gff_label!("MoraleBreakpoint"), GffValue::UInt8(0));

    root.push_field(gff_label!("GoodEvil"), GffValue::UInt8(50));
    root.push_field(gff_label!("ChallengeRating"), GffValue::Single(1.0));
    root.push_field(gff_label!("BlindSpot"), GffValue::Single(120.0));
    root.push_field(gff_label!("NaturalAC"), GffValue::UInt8(1));

    root.push_field(gff_label!("refbonus"), GffValue::Int16(1));
    root.push_field(gff_label!("willbonus"), GffValue::Int16(1));
    root.push_field(gff_label!("fortbonus"), GffValue::Int16(1));

    root.push_field(gff_label!("Str"), GffValue::UInt8(10));
    root.push_field(gff_label!("Dex"), GffValue::UInt8(10));
    root.push_field(gff_label!("Con"), GffValue::UInt8(10));
    root.push_field(gff_label!("Int"), GffValue::UInt8(10));
    root.push_field(gff_label!("Wis"), GffValue::UInt8(10));
    root.push_field(gff_label!("Cha"), GffValue::UInt8(10));

    root.push_field(gff_label!("CurrentHitPoints"), GffValue::Int16(8));
    root.push_field(gff_label!("MaxHitPoints"), GffValue::Int16(8));
    root.push_field(gff_label!("HitPoints"), GffValue::Int16(8));
    root.push_field(gff_label!("CurrentForce"), GffValue::Int16(1));
    root.push_field(gff_label!("ForcePoints"), GffValue::Int16(1));

    root.push_field(gff_label!("NotReorienting"), GffValue::UInt8(1));
    root.push_field(gff_label!("PartyInteract"), GffValue::UInt8(1));
    root.push_field(gff_label!("NoPermDeath"), GffValue::UInt8(1));
    root.push_field(gff_label!("Min1HP"), GffValue::UInt8(1));
    root.push_field(gff_label!("Plot"), GffValue::UInt8(1));
    root.push_field(gff_label!("Interruptable"), GffValue::UInt8(1));
    root.push_field(gff_label!("IsPC"), GffValue::UInt8(1));
    root.push_field(gff_label!("Disarmable"), GffValue::UInt8(1));
    root.push_field(gff_label!("IgnoreCrePath"), GffValue::UInt8(1));
    root.push_field(gff_label!("Hologram"), GffValue::UInt8(1));

    root.push_field(gff_label!("LawfulChaotic"), GffValue::UInt8(0));
    root.push_field(gff_label!("Phenotype"), GffValue::Int32(0));
    root.push_field(gff_label!("Deity"), GffValue::String("".into()));
    root.push_field(gff_label!("Subrace"), GffValue::String("".into()));

    // Script hooks
    root.push_field(
        gff_label!("ScriptAttacked"),
        GffValue::resref_lit("k_def_attacked01"),
    );
    root.push_field(
        gff_label!("ScriptDamaged"),
        GffValue::resref_lit("k_def_damage01"),
    );
    root.push_field(
        gff_label!("ScriptDeath"),
        GffValue::resref_lit("k_def_death01"),
    );
    root.push_field(
        gff_label!("ScriptDialogue"),
        GffValue::resref_lit("k_def_dialogue01"),
    );
    root.push_field(
        gff_label!("ScriptDisturbed"),
        GffValue::resref_lit("k_def_disturb01"),
    );
    root.push_field(
        gff_label!("ScriptEndDialogu"),
        GffValue::resref_lit("k_def_endconv"),
    );
    root.push_field(
        gff_label!("ScriptEndRound"),
        GffValue::resref_lit("k_def_combend01"),
    );
    root.push_field(
        gff_label!("ScriptHeartbeat"),
        GffValue::resref_lit("k_def_heartbt01"),
    );
    root.push_field(
        gff_label!("ScriptOnBlocked"),
        GffValue::resref_lit("k_def_blocked01"),
    );
    root.push_field(
        gff_label!("ScriptOnNotice"),
        GffValue::resref_lit("k_def_percept01"),
    );
    root.push_field(
        gff_label!("ScriptSpawn"),
        GffValue::resref_lit("k_def_spawn01"),
    );
    root.push_field(
        gff_label!("ScriptSpellAt"),
        GffValue::resref_lit("k_def_spellat01"),
    );
    root.push_field(
        gff_label!("ScriptUserDefine"),
        GffValue::resref_lit("k_def_userdef01"),
    );

    // SkillList: 8 skills with ranks 1..=8
    let skills: Vec<GffStruct> = (1..=8u8)
        .map(|rank| {
            let mut s = GffStruct::new(0);
            s.push_field(gff_label!("Rank"), GffValue::UInt8(rank));
            s
        })
        .collect();
    root.push_field(gff_label!("SkillList"), GffValue::List(skills));

    // ClassList: two classes
    let mut class0 = GffStruct::new(2);
    class0.push_field(gff_label!("Class"), GffValue::Int32(0));
    class0.push_field(gff_label!("ClassLevel"), GffValue::Int16(1));

    let mut class1 = GffStruct::new(2);
    class1.push_field(gff_label!("Class"), GffValue::Int32(1));
    class1.push_field(gff_label!("ClassLevel"), GffValue::Int16(3));

    let mut power0 = GffStruct::new(3);
    power0.push_field(gff_label!("Spell"), GffValue::UInt16(9));
    let mut power1 = GffStruct::new(3);
    power1.push_field(gff_label!("Spell"), GffValue::UInt16(11));
    class1.push_field(
        gff_label!("KnownList0"),
        GffValue::List(vec![power0, power1]),
    );

    root.push_field(
        gff_label!("ClassList"),
        GffValue::List(vec![class0, class1]),
    );

    // FeatList
    let mut feat0 = GffStruct::new(1);
    feat0.push_field(gff_label!("Feat"), GffValue::UInt16(93));
    let mut feat1 = GffStruct::new(1);
    feat1.push_field(gff_label!("Feat"), GffValue::UInt16(94));
    root.push_field(gff_label!("FeatList"), GffValue::List(vec![feat0, feat1]));

    // Equip_ItemList: body (struct_id 2) and creature hide (struct_id 131072)
    let mut equip0 = GffStruct::new(2);
    equip0.push_field(
        gff_label!("EquippedRes"),
        GffValue::resref_lit("mineruniform"),
    );
    equip0.push_field(gff_label!("Dropable"), GffValue::UInt8(1));

    let mut equip1 = GffStruct::new(131_072);
    equip1.push_field(
        gff_label!("EquippedRes"),
        GffValue::resref_lit("g_i_crhide008"),
    );
    equip1.push_field(gff_label!("Dropable"), GffValue::UInt8(0));

    root.push_field(
        gff_label!("Equip_ItemList"),
        GffValue::List(vec![equip0, equip1]),
    );

    // ItemList: 4 inventory items
    let mut inv0 = GffStruct::new(0);
    inv0.push_field(
        gff_label!("InventoryRes"),
        GffValue::resref_lit("g_w_thermldet01"),
    );
    inv0.push_field(gff_label!("Dropable"), GffValue::UInt8(1));

    let mut inv1 = GffStruct::new(1);
    inv1.push_field(
        gff_label!("InventoryRes"),
        GffValue::resref_lit("g_w_thermldet01"),
    );
    inv1.push_field(gff_label!("Dropable"), GffValue::UInt8(0));

    let mut inv2 = GffStruct::new(2);
    inv2.push_field(
        gff_label!("InventoryRes"),
        GffValue::resref_lit("g_w_thermldet01"),
    );

    let mut inv3 = GffStruct::new(3);
    inv3.push_field(
        gff_label!("InventoryRes"),
        GffValue::resref_lit("g_w_thermldet02"),
    );
    inv3.push_field(gff_label!("Repos_PosX"), GffValue::UInt16(3));
    inv3.push_field(gff_label!("Repos_Posy"), GffValue::UInt16(0));

    root.push_field(
        gff_label!("ItemList"),
        GffValue::List(vec![inv0, inv1, inv2, inv3]),
    );

    write_gff_fixture(b"UTC ", root, "test.utc");
}

/// Regenerates `fixtures/test_lyt_vanilla.lyt` with NWNmax-style preamble and
/// irregular whitespace mimicking real exporter output.
#[test]
#[ignore]
fn generate_lyt_vanilla() {
    let content = "\
#SYNTHETIC_LYT ASCII\n\
   filedependancy syn.max\n\
beginlayout\n\
     roomcount    2\n\
           syn_room_01a    100.0   100.0 0.0\n\
         syn_room_01b 150.0  200.0 0.0\n\
   trackcount 2\n\
      syn_mgt01   0.0 0.0 0.0\n\
         syn_mgt02 112.047 209.04 0.0\n\
   obstaclecount 2\n\
      syn_mgo01 103.309 3691.61 0.0\n\
         syn_mgo02 118.969 3688.0 0.0\n\
     doorhookcount 2\n\
      syn_room_01a door_01 0 170.475 66.375 0.0 0.707107 0.0 0.0 -0.707107\n\
         syn_room_01b door_06 0 90.0 129.525 0.0 1.0 0.0 0.0 0.0\n\
    donelayout\n";

    let path = fixtures_dir().join("test_lyt_vanilla.lyt");
    std::fs::write(&path, content).expect("write fixture to disk");
    println!("wrote {} bytes to {}", content.len(), path.display());
}

/// Regenerates `fixtures/test_corrupted.lyt` with a roomcount mismatch.
///
/// The header claims 5 rooms but only 2 follow, causing the parser to
/// reject the file.
#[test]
#[ignore]
fn generate_corrupted_lyt() {
    let content = "\
#SYNTHETIC_LYT ASCII\n\
   filedependancy syn.max\n\
beginlayout\n\
     roomcount    5\n\
           syn_room_01a    100.0   100.0 0.0\n\
         syn_room_01b 100.0  100.0 0.0\n\
   trackcount 2\n\
      syn_mgt01   0.0 0.0 0.0\n\
         syn_mgt02 112.047 209.04 0.0\n\
   obstaclecount 2\n\
      syn_mgo01 103.309 3691.61 0.0\n\
         syn_mgo02 118.969 3688.0 0.0\n\
     doorhookcount 2\n\
      syn_room_01a door_01 0 170.475 66.375 0.0 0.707107 0.0 0.0 -0.707107\n\
         syn_room_01b door_06 0 90.0 129.525 0.0 1.0 0.0 0.0 0.0\n\
    donelayout\n";

    let path = fixtures_dir().join("test_corrupted.lyt");
    std::fs::write(&path, content).expect("write fixture to disk");
    println!("wrote {} bytes to {}", content.len(), path.display());
}

/// Regenerates `fixtures/test.wok` from a synthetic BWM walkmesh.
///
/// A 4-triangle walkmesh (6 vertices) with an AABB tree, adjacency data,
/// and edges. Replaces the original 114-vertex game asset.
#[test]
#[ignore]
fn generate_test_wok() {
    use rakata_formats::{
        write_bwm_to_vec, Bwm, BwmAabbNode, BwmAdjacency, BwmEdge, BwmFace, BwmType, BwmTypeCode,
        BwmVec3,
    };

    let bwm = Bwm {
        walkmesh_type: BwmTypeCode::from(BwmType::AreaModel),
        relative_hook1: BwmVec3::new(0.0, 0.0, 0.0),
        relative_hook2: BwmVec3::new(0.0, 0.0, 0.0),
        absolute_hook1: BwmVec3::new(0.0, 0.0, 0.0),
        absolute_hook2: BwmVec3::new(0.0, 0.0, 0.0),
        position: BwmVec3::new(0.0, 0.0, 0.0),
        unknown: 4,
        vertices: vec![
            BwmVec3::new(0.0, 0.0, 0.0),
            BwmVec3::new(10.0, 0.0, 0.0),
            BwmVec3::new(10.0, 10.0, 0.0),
            BwmVec3::new(0.0, 10.0, 0.0),
            BwmVec3::new(5.0, 5.0, 1.0),
            BwmVec3::new(5.0, 0.0, 0.5),
        ],
        faces: vec![
            BwmFace {
                vertex_indices: [0, 1, 5],
                material_id: 1,
                normal: BwmVec3::new(0.0, 0.0, 1.0),
                planar_distance: 0.0,
            },
            BwmFace {
                vertex_indices: [1, 2, 4],
                material_id: 1,
                normal: BwmVec3::new(0.0, 0.0, 1.0),
                planar_distance: 0.0,
            },
            BwmFace {
                vertex_indices: [2, 3, 4],
                material_id: 2,
                normal: BwmVec3::new(0.0, 0.0, 1.0),
                planar_distance: 0.0,
            },
            BwmFace {
                vertex_indices: [3, 0, 4],
                material_id: 2,
                normal: BwmVec3::new(0.0, 0.0, 1.0),
                planar_distance: 0.0,
            },
        ],
        aabb_nodes: vec![BwmAabbNode {
            bb_min: BwmVec3::new(0.0, 0.0, 0.0),
            bb_max: BwmVec3::new(10.0, 10.0, 1.0),
            face_index: 0,
            unknown: 4,
            split_axis: 0,
            left_child: 0xFFFF_FFFF,
            right_child: 0xFFFF_FFFF,
        }],
        adjacencies: vec![
            BwmAdjacency {
                edge_refs: [-1, -1, -1],
            },
            BwmAdjacency {
                edge_refs: [-1, -1, -1],
            },
            BwmAdjacency {
                edge_refs: [-1, -1, -1],
            },
            BwmAdjacency {
                edge_refs: [-1, -1, -1],
            },
        ],
        edges: vec![BwmEdge {
            edge_index: 0,
            transition: -1,
        }],
        perimeters: vec![1],
    };

    let bytes = write_bwm_to_vec(&bwm).expect("write should succeed");
    let path = fixtures_dir().join("test.wok");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

/// Regenerates `fixtures/zio006j.wok` from a synthetic BWM walkmesh.
///
/// A simple 2-triangle walkmesh representing a "toolset-exported" WOK.
#[test]
#[ignore]
fn generate_toolset_wok() {
    use rakata_formats::{
        write_bwm_to_vec, Bwm, BwmAabbNode, BwmAdjacency, BwmEdge, BwmFace, BwmType, BwmTypeCode,
        BwmVec3,
    };

    let bwm = Bwm {
        walkmesh_type: BwmTypeCode::from(BwmType::AreaModel),
        relative_hook1: BwmVec3::new(0.0, 0.0, 0.0),
        relative_hook2: BwmVec3::new(0.0, 0.0, 0.0),
        absolute_hook1: BwmVec3::new(0.0, 0.0, 0.0),
        absolute_hook2: BwmVec3::new(0.0, 0.0, 0.0),
        position: BwmVec3::new(0.0, 0.0, 0.0),
        unknown: 4,
        vertices: vec![
            BwmVec3::new(0.0, 0.0, 0.0),
            BwmVec3::new(5.0, 0.0, 0.0),
            BwmVec3::new(5.0, 5.0, 0.0),
            BwmVec3::new(0.0, 5.0, 0.0),
        ],
        faces: vec![
            BwmFace {
                vertex_indices: [0, 1, 2],
                material_id: 1,
                normal: BwmVec3::new(0.0, 0.0, 1.0),
                planar_distance: 0.0,
            },
            BwmFace {
                vertex_indices: [0, 2, 3],
                material_id: 1,
                normal: BwmVec3::new(0.0, 0.0, 1.0),
                planar_distance: 0.0,
            },
        ],
        aabb_nodes: vec![BwmAabbNode {
            bb_min: BwmVec3::new(0.0, 0.0, 0.0),
            bb_max: BwmVec3::new(5.0, 5.0, 0.0),
            face_index: 0,
            unknown: 4,
            split_axis: 0,
            left_child: 0xFFFF_FFFF,
            right_child: 0xFFFF_FFFF,
        }],
        adjacencies: vec![
            BwmAdjacency {
                edge_refs: [-1, -1, -1],
            },
            BwmAdjacency {
                edge_refs: [-1, -1, -1],
            },
        ],
        edges: vec![BwmEdge {
            edge_index: 0,
            transition: -1,
        }],
        perimeters: vec![1],
    };

    let bytes = write_bwm_to_vec(&bwm).expect("write should succeed");
    let path = fixtures_dir().join("zio006j.wok");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}

/// Regenerates `fixtures/test.git` from a synthetic GIT instance file.
///
/// A minimal GIT with one creature, one waypoint, and empty lists for
/// all other instance types. Used as a "wrong module" fixture in door
/// parsing tests.
#[test]
#[ignore]
fn generate_test_git() {
    let mut root = GffStruct::new(-1);

    // One creature so instance total > 0
    let mut creature = GffStruct::new(4);
    creature.push_field(
        gff_label!("TemplateResRef"),
        GffValue::resref_lit("test_creature"),
    );
    creature.push_field(gff_label!("XPosition"), GffValue::Single(1.0));
    creature.push_field(gff_label!("YPosition"), GffValue::Single(2.0));
    creature.push_field(gff_label!("ZPosition"), GffValue::Single(0.0));
    creature.push_field(gff_label!("XOrientation"), GffValue::Single(0.0));
    creature.push_field(gff_label!("YOrientation"), GffValue::Single(1.0));
    creature.push_field(gff_label!("ZOrientation"), GffValue::Single(0.0));
    root.push_field(gff_label!("Creature List"), GffValue::List(vec![creature]));

    // One waypoint
    let mut waypoint = GffStruct::new(5);
    waypoint.push_field(gff_label!("XPosition"), GffValue::Single(5.0));
    waypoint.push_field(gff_label!("YPosition"), GffValue::Single(5.0));
    waypoint.push_field(gff_label!("ZPosition"), GffValue::Single(0.0));
    root.push_field(gff_label!("WaypointList"), GffValue::List(vec![waypoint]));

    // Empty lists for remaining instance types
    root.push_field(gff_label!("List"), GffValue::List(Vec::new())); // items
    root.push_field(gff_label!("Door List"), GffValue::List(Vec::new()));
    root.push_field(gff_label!("Placeable List"), GffValue::List(Vec::new()));
    root.push_field(gff_label!("SoundList"), GffValue::List(Vec::new()));
    root.push_field(gff_label!("TriggerList"), GffValue::List(Vec::new()));
    root.push_field(gff_label!("StoreList"), GffValue::List(Vec::new()));
    root.push_field(gff_label!("Encounter List"), GffValue::List(Vec::new()));
    root.push_field(gff_label!("CameraList"), GffValue::List(Vec::new()));

    write_gff_fixture(b"GIT ", root, "test.git");
}

/// Regenerates `fixtures/k1_same_git_test.git` from a synthetic GIT.
///
/// A GIT with one door (tag "ldr_static"), one creature, and one placeable
/// to exercise door-parsing and leader-matching in rakata-save integration
/// tests. The door tag is specifically tested.
#[test]
#[ignore]
fn generate_k1_git() {
    let mut root = GffStruct::new(-1);

    // Door with tag "ldr_static" (asserted in io_integration tests)
    let mut door = GffStruct::new(8);
    door.push_field(gff_label!("Tag"), GffValue::String("ldr_static".into()));
    door.push_field(
        gff_label!("TemplateResRef"),
        GffValue::resref_lit("ldr_door001"),
    );
    door.push_field(gff_label!("Bearing"), GffValue::Single(0.0));
    door.push_field(gff_label!("X"), GffValue::Single(10.0));
    door.push_field(gff_label!("Y"), GffValue::Single(20.0));
    door.push_field(gff_label!("Z"), GffValue::Single(0.0));
    door.push_field(gff_label!("Locked"), GffValue::UInt8(0));
    door.push_field(gff_label!("OpenState"), GffValue::UInt8(0));
    root.push_field(gff_label!("Door List"), GffValue::List(vec![door]));

    // One creature so instance total > 0
    let mut creature = GffStruct::new(4);
    creature.push_field(
        gff_label!("TemplateResRef"),
        GffValue::resref_lit("n_testcreature"),
    );
    creature.push_field(gff_label!("XPosition"), GffValue::Single(5.0));
    creature.push_field(gff_label!("YPosition"), GffValue::Single(5.0));
    creature.push_field(gff_label!("ZPosition"), GffValue::Single(0.0));
    creature.push_field(gff_label!("XOrientation"), GffValue::Single(0.0));
    creature.push_field(gff_label!("YOrientation"), GffValue::Single(1.0));
    creature.push_field(gff_label!("ZOrientation"), GffValue::Single(0.0));
    root.push_field(gff_label!("Creature List"), GffValue::List(vec![creature]));

    // One placeable
    let mut placeable = GffStruct::new(9);
    placeable.push_field(
        gff_label!("TemplateResRef"),
        GffValue::resref_lit("plc_footlckr"),
    );
    placeable.push_field(gff_label!("Bearing"), GffValue::Single(0.0));
    placeable.push_field(gff_label!("X"), GffValue::Single(15.0));
    placeable.push_field(gff_label!("Y"), GffValue::Single(15.0));
    placeable.push_field(gff_label!("Z"), GffValue::Single(0.0));
    root.push_field(
        gff_label!("Placeable List"),
        GffValue::List(vec![placeable]),
    );

    // Empty lists for remaining instance types
    root.push_field(gff_label!("List"), GffValue::List(Vec::new())); // items
    root.push_field(gff_label!("WaypointList"), GffValue::List(Vec::new()));
    root.push_field(gff_label!("SoundList"), GffValue::List(Vec::new()));
    root.push_field(gff_label!("TriggerList"), GffValue::List(Vec::new()));
    root.push_field(gff_label!("StoreList"), GffValue::List(Vec::new()));
    root.push_field(gff_label!("Encounter List"), GffValue::List(Vec::new()));
    root.push_field(gff_label!("CameraList"), GffValue::List(Vec::new()));

    write_gff_fixture(b"GIT ", root, "k1_same_git_test.git");
}
