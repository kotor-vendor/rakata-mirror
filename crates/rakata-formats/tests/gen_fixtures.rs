//! Fixture-generation helpers.
//!
//! These tests are `#[ignore]`-gated and must be run explicitly to regenerate
//! synthetic fixture files under `fixtures/`.
//!
//!   cargo test --test gen_fixtures -- --ignored
//!
//! Run this whenever the on-disk binary format changes or a new fixture is needed.

use rakata_formats::{
    pack_resource_id, read_dds_from_bytes, write_dds_to_vec, write_erf_to_vec, write_gff_to_vec,
    write_key_to_vec, write_lip_to_vec, write_ltr_to_vec, write_lyt_to_vec, write_rim_to_vec,
    write_ssf_to_vec, write_tga_to_vec, write_tlk_to_vec, write_tpc_to_vec, write_twoda_to_vec,
    write_vis_to_vec,
    write_wav_to_vec, Erf, ErfFileType, Gff, GffLocalizedString, GffLocalizedSubstring, GffStruct,
    GffValue, Key, Lip, Ltr, Lyt, LytDoorHook, LytObstacle, LytRoom, LytTrack, Quaternion, Rim,
    Ssf, SsfSoundSlot, Tga, Tlk, TlkEntry, Tpc, TpcHeader, Vec3, Vis, Wav, WavEncoding,
    WavEncodingCode, WavType, WavWaveMetadata,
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
/// are included — every value is fabricated for test coverage.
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
    key.push_resource("acbonus", 0x07e1, pack_resource_id(0, 0).unwrap());
    key.push_resource("aiscripts", 0x07e1, pack_resource_id(0, 1).unwrap());
    key.push_resource("ambientmusic", 0x07e1, pack_resource_id(0, 2).unwrap());
    // UTC templates  (type 0x07fa = 2042)
    key.push_resource("c_rakghoul", 0x07fa, pack_resource_id(1, 0).unwrap());
    key.push_resource("c_rancor", 0x07fa, pack_resource_id(1, 1).unwrap());
    // NCS scripts    (type 0x0004 = 4)
    key.push_resource("k_ai_master", 0x0004, pack_resource_id(2, 0).unwrap());
    key.push_resource("k_def_base01", 0x0004, pack_resource_id(2, 1).unwrap());
    key.push_resource("k_inc_force", 0x0004, pack_resource_id(2, 2).unwrap());

    let bytes = write_key_to_vec(&key).expect("write should succeed");
    let path = fixtures_dir().join("test.key");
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
    erf.push_resource("001ebo", 2012, b"are-placeholder".to_vec());
    erf.push_resource("001ebo", 2023, b"git-placeholder".to_vec());
    erf.push_resource("001ebo", 3003, b"ifo-placeholder".to_vec());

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
    erf.push_resource("1", 10, b"abc".to_vec());
    erf.push_resource("2", 10, b"def".to_vec());
    erf.push_resource("3", 10, b"ghi".to_vec());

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
    rim.push_resource("1", 10, b"abc".to_vec());
    rim.push_resource("2", 10, b"def".to_vec());
    rim.push_resource("3", 10, b"ghi".to_vec());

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
    rim.push_resource("m13aa", 2012, b"are-placeholder".to_vec());
    rim.push_resource("m13aa", 2023, b"git-placeholder".to_vec());
    rim.push_resource("module", 2014, b"ifo-placeholder".to_vec());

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
    root.push_field("uint8", GffValue::UInt8(255));
    root.push_field("int8", GffValue::Int8(-127));
    root.push_field("uint16", GffValue::UInt16(65535));
    root.push_field("int16", GffValue::Int16(-32768));
    root.push_field("uint32", GffValue::UInt32(u32::MAX));
    root.push_field("int32", GffValue::Int32(i32::MIN));
    root.push_field("uint64", GffValue::UInt64(4_294_967_296));
    root.push_field("int64", GffValue::Int64(2_147_483_647));
    root.push_field("single", GffValue::Single(12.34567));
    root.push_field("double", GffValue::Double(12.345678901234));
    root.push_field(
        "string",
        GffValue::String("abcdefghij123456789".into()),
    );
    root.push_field("resref", GffValue::ResRef("resref01".into()));
    root.push_field(
        "locstring",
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
    root.push_field("binary", GffValue::Binary(b"binarydata".to_vec()));
    root.push_field("orientation", GffValue::Vector4([1.0, 2.0, 3.0, 4.0]));
    root.push_field("position", GffValue::Vector3([11.0, 22.0, 33.0]));

    let mut child = GffStruct::new(0);
    child.push_field("child_uint8", GffValue::UInt8(4));
    root.push_field("child_struct", GffValue::Struct(Box::new(child)));
    root.push_field(
        "list",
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

