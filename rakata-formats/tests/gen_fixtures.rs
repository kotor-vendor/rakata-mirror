//! Fixture-generation helpers.
//!
//! These tests are `#[ignore]`-gated and must be run explicitly to regenerate
//! synthetic fixture files under `fixtures/`.
//!
//!   cargo test --test gen_fixtures -- --ignored
//!
//! Run this whenever the on-disk binary format changes or a new fixture is needed.

use rakata_formats::{
    write_ltr_to_vec, write_tpc_to_vec, write_twoda_to_vec, Ltr, Tpc, TpcHeader,
};

fn fixtures_dir() -> std::path::PathBuf {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().unwrap().join("fixtures")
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
