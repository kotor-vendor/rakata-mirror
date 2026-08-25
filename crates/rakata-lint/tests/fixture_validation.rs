//! Integration tests: run `rakata_lint::lint()` against real game fixtures.
//!
//! These tests verify that the schema validation pipeline (generics -> lint)
//! produces no type-mismatch errors on known-good game files.

use rakata_formats::read_gff_from_bytes;
use rakata_lint::{lint, LintDiagnostic};

/// Helper: lint a fixture and return only SCHEMA-001 (type mismatch) diagnostics.
fn type_errors(bytes: &[u8]) -> Vec<LintDiagnostic> {
    let gff = read_gff_from_bytes(bytes).expect("fixture should parse");
    let diags = lint(&gff);
    diags
        .into_iter()
        .filter(|d| d.rule_id == "SCHEMA-001")
        .collect()
}

/// Helper: lint a fixture and return only SCHEMA-003 (unrecognized) diagnostics.
fn unrecognized_fields(bytes: &[u8]) -> Vec<LintDiagnostic> {
    let gff = read_gff_from_bytes(bytes).expect("fixture should parse");
    let diags = lint(&gff);
    diags
        .into_iter()
        .filter(|d| d.rule_id == "SCHEMA-003")
        .collect()
}

// ---- UTW ----

const TEST_UTW: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.utw"
));
const TAR05_UTW: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/tar05_sw05aa10.utw"
));

#[test]
fn utw_test_no_type_errors() {
    let errors = type_errors(TEST_UTW);
    assert!(errors.is_empty(), "test.utw type mismatches: {errors:?}");
}

#[test]
fn utw_tar05_no_type_errors() {
    let errors = type_errors(TAR05_UTW);
    assert!(errors.is_empty(), "tar05 UTW type mismatches: {errors:?}");
}

#[test]
fn utw_unrecognized_fields_are_info() {
    for d in unrecognized_fields(TEST_UTW) {
        assert_eq!(
            d.severity,
            rakata_lint::Severity::Info,
            "unrecognized field '{}' should be Info",
            d.fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
}

// ---- UTS ----

const TEST_UTS: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.uts"
));
const TEST_K1_UTS: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test_k1.uts"
));

#[test]
fn uts_test_no_type_errors() {
    let errors = type_errors(TEST_UTS);
    assert!(errors.is_empty(), "test.uts type mismatches: {errors:?}");
}

#[test]
fn uts_k1_no_type_errors() {
    let errors = type_errors(TEST_K1_UTS);
    assert!(errors.is_empty(), "test_k1.uts type mismatches: {errors:?}");
}

// ---- UTD ----

const TEST_UTD: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.utd"
));

#[test]
fn utd_test_no_type_errors() {
    let errors = type_errors(TEST_UTD);
    assert!(errors.is_empty(), "test.utd type mismatches: {errors:?}");
}

// ---- UTM ----

const TEST_UTM: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.utm"
));

#[test]
fn utm_test_no_type_errors() {
    let errors = type_errors(TEST_UTM);
    assert!(errors.is_empty(), "test.utm type mismatches: {errors:?}");
}

// ---- UTI ----

const TEST_UTI: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.uti"
));

#[test]
fn uti_test_no_type_errors() {
    let errors = type_errors(TEST_UTI);
    assert!(errors.is_empty(), "test.uti type mismatches: {errors:?}");
}

// ---- UTT ----

const TEST_UTT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.utt"
));
const NEWTRANSITION_UTT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/newtransition9.utt"
));

#[test]
fn utt_test_no_type_errors() {
    let errors = type_errors(TEST_UTT);
    assert!(errors.is_empty(), "test.utt type mismatches: {errors:?}");
}

#[test]
fn utt_newtransition_no_type_errors() {
    let errors = type_errors(NEWTRANSITION_UTT);
    assert!(
        errors.is_empty(),
        "newtransition9.utt type mismatches: {errors:?}"
    );
}

// ---- UTP ----

const TEST_UTP: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.utp"
));

#[test]
fn utp_test_no_type_errors() {
    let errors = type_errors(TEST_UTP);
    assert!(errors.is_empty(), "test.utp type mismatches: {errors:?}");
}

// ---- UTC ----

const TEST_UTC: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.utc"
));

#[test]
fn utc_test_no_type_errors() {
    let errors = type_errors(TEST_UTC);
    assert!(errors.is_empty(), "test.utc type mismatches: {errors:?}");
}

// ---- ARE ----

const TEST_ARE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.are"
));

#[test]
fn are_test_no_type_errors() {
    let errors = type_errors(TEST_ARE);
    assert!(errors.is_empty(), "test.are type mismatches: {errors:?}");
}

// ---- GIT ----

const TEST_GIT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/test.git"
));
const K1_GIT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/k1_same_git_test.git"
));

#[test]
fn git_test_no_type_errors() {
    let errors = type_errors(TEST_GIT);
    assert!(errors.is_empty(), "test.git type mismatches: {errors:?}");
}

#[test]
fn git_k1_no_type_errors() {
    let errors = type_errors(K1_GIT);
    assert!(
        errors.is_empty(),
        "k1_same_git_test.git type mismatches: {errors:?}"
    );
}

// ---- Cross-cutting ----

#[test]
fn unknown_file_type_reports_that_it_was_not_checked() {
    let mut gff = read_gff_from_bytes(TEST_UTW).expect("fixture should parse");
    gff.file_type = *b"ZZZZ";
    let diags = lint(&gff);

    // This used to assert an empty result, which is the same answer a clean
    // file gets. A type nothing knows how to check is not a clean file.
    assert_eq!(diags.len(), 1, "got {diags:?}");
    assert_eq!(diags[0].rule_id, "LINT-001");
    assert!(diags[0].message.contains("ZZZZ"));
}
