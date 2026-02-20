//! Fixture-generation helpers.
//!
//! These tests are `#[ignore]`-gated and must be run explicitly to regenerate
//! synthetic fixture files under `fixtures/`.
//!
//!   cargo test --test gen_fixtures -- --ignored
//!
//! Run this whenever the on-disk binary format changes or a new fixture is needed.

use rakata_formats::{
    pack_resource_id, write_key_to_vec, write_ltr_to_vec, write_lyt_to_vec, write_tpc_to_vec,
    write_twoda_to_vec, Key, Ltr, Lyt, LytDoorHook, LytObstacle, LytRoom, LytTrack, Quaternion,
    Tpc, TpcHeader, Vec3,
};

fn fixtures_dir() -> std::path::PathBuf {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().unwrap().join("fixtures")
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
    key.push_resource("acbonus",      0x07e1, pack_resource_id(0,  0).unwrap());
    key.push_resource("aiscripts",    0x07e1, pack_resource_id(0,  1).unwrap());
    key.push_resource("ambientmusic", 0x07e1, pack_resource_id(0,  2).unwrap());
    // UTC templates  (type 0x07fa = 2042)
    key.push_resource("c_rakghoul",   0x07fa, pack_resource_id(1,  0).unwrap());
    key.push_resource("c_rancor",     0x07fa, pack_resource_id(1,  1).unwrap());
    // NCS scripts    (type 0x0004 = 4)
    key.push_resource("k_ai_master",  0x0004, pack_resource_id(2,  0).unwrap());
    key.push_resource("k_def_base01", 0x0004, pack_resource_id(2,  1).unwrap());
    key.push_resource("k_inc_force",  0x0004, pack_resource_id(2,  2).unwrap());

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
    let mut table =
        rakata_formats::TwoDa::new(vec!["col3".into(), "col2".into(), "col1".into()]);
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
        orientation: Quaternion::new(0.707107, 0.0, 0.0, 0.707107),
    });

    let bytes = write_lyt_to_vec(&lyt).expect("write should succeed");
    let path = fixtures_dir().join("test.lyt");
    std::fs::write(&path, &bytes).expect("write fixture to disk");
    println!("wrote {} bytes to {}", bytes.len(), path.display());
}
