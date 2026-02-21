//! UTW (Waypoint) field schema — 11 engine fields + 6 toolset-only.
//!
//! Source: `CSWSWaypoint::LoadWaypoint` (`0x005c7f30`), evidence_log.md.

use crate::schema::{FieldSchema, GffType};

/// Fields the K1 engine reads from UTW GFF resources.
///
/// Position and orientation fields (X/Y/Z) are loaded from the GIT list
/// element, not the UTW template, but they appear in both contexts so we
/// include them here.
pub static SCHEMA: &[FieldSchema] = &[
    // --- Engine-read fields (11) ---
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "LocalizedName",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "HasMapNote",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "MapNoteEnabled",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "MapNote",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "XPosition",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "YPosition",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "ZPosition",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "XOrientation",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "YOrientation",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "ZOrientation",
        expected_type: GffType::Single,
        required: false,
    },
    // --- Toolset-only fields (not engine-read, but common in files) ---
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Appearance",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "PaletteID",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Comment",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "LinkedTo",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "Description",
        expected_type: GffType::LocalizedString,
        required: false,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::validate_schema;
    use rakata_formats::{read_gff_from_bytes, Gff};

    const TEST_UTW: &[u8] = include_bytes!("../../../../fixtures/test.utw");
    const TAR05_UTW: &[u8] = include_bytes!("../../../../fixtures/tar05_sw05aa10.utw");

    fn lint_utw_fixture(bytes: &[u8]) -> (Gff, Vec<crate::LintDiagnostic>) {
        let gff = read_gff_from_bytes(bytes).expect("fixture should parse");
        let diags = validate_schema(&gff.root, SCHEMA, "UTW");
        (gff, diags)
    }

    #[test]
    fn test_utw_no_type_errors() {
        let (_, diags) = lint_utw_fixture(TEST_UTW);
        let type_errors: Vec<_> = diags
            .iter()
            .filter(|d| d.rule_id == "SCHEMA-001")
            .collect();
        assert!(
            type_errors.is_empty(),
            "test.utw should have no type mismatches: {type_errors:?}"
        );
    }

    #[test]
    fn tar05_utw_no_type_errors() {
        let (_, diags) = lint_utw_fixture(TAR05_UTW);
        let type_errors: Vec<_> = diags
            .iter()
            .filter(|d| d.rule_id == "SCHEMA-001")
            .collect();
        assert!(
            type_errors.is_empty(),
            "tar05 UTW should have no type mismatches: {type_errors:?}"
        );
    }

    #[test]
    fn test_utw_unrecognized_fields_are_info_only() {
        let (_, diags) = lint_utw_fixture(TEST_UTW);
        for d in &diags {
            if d.rule_id == "SCHEMA-003" {
                assert_eq!(
                    d.severity,
                    crate::Severity::Info,
                    "unrecognized field '{}' should be Info, not {:?}",
                    d.field,
                    d.severity
                );
            }
        }
    }

    #[test]
    fn schema_covers_all_engine_fields() {
        // Verify the schema has exactly 11 engine + 6 toolset = 17 entries.
        assert_eq!(SCHEMA.len(), 17);
    }
}
