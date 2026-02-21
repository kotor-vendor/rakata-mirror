//! UTS (Sound Object) field schema — 23 engine scalars + Sounds list + 6 toolset-only.
//!
//! Source: `CSWSSoundObject::Load` (`0x005c9040`), evidence_log.md.
//! Note: `GeneratedType` is read as DWORD but only the low byte is used
//! (cast to char). `FixedVariance` (FLOAT) is engine-read but not in
//! the typed Rust model — passes through via `source_root`.

use crate::schema::{FieldSchema, GffType};

/// Fields the K1 engine reads from UTS GFF resources.
pub static SCHEMA: &[FieldSchema] = &[
    // --- Engine-read scalars (23) ---
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "Active",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Positional",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Looping",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Volume",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "VolumeVrtn",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Times",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "PitchVariation",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Hours",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "GeneratedType",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "Interval",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "IntervalVrtn",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "MinDistance",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "MaxDistance",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Continuous",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Random",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "FixedVariance",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "RandomPosition",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "RandomRangeX",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "RandomRangeY",
        expected_type: GffType::Single,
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
    // --- Engine-read list ---
    FieldSchema {
        label: "Sounds",
        expected_type: GffType::List,
        required: false,
    },
    // --- Toolset-only fields (not engine-read, but common in files) ---
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "LocName",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "Comment",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "Elevation",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Priority",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "PaletteID",
        expected_type: GffType::UInt8,
        required: false,
    },
];

/// Fields the K1 engine reads from UTS `Sounds` list entries.
pub static SOUNDS_SCHEMA: &[FieldSchema] = &[FieldSchema {
    label: "Sound",
    expected_type: GffType::ResRef,
    required: false,
}];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::validate_schema;
    use rakata_formats::read_gff_from_bytes;

    const TEST_UTS: &[u8] = include_bytes!("../../../../fixtures/test.uts");
    const TEST_K1_UTS: &[u8] = include_bytes!("../../../../fixtures/test_k1.uts");

    #[test]
    fn test_uts_no_type_errors() {
        let gff = read_gff_from_bytes(TEST_UTS).expect("fixture should parse");
        let diags = validate_schema(&gff.root, SCHEMA, "UTS");
        let type_errors: Vec<_> = diags
            .iter()
            .filter(|d| d.rule_id == "SCHEMA-001")
            .collect();
        assert!(
            type_errors.is_empty(),
            "test.uts should have no type mismatches: {type_errors:?}"
        );
    }

    #[test]
    fn test_k1_uts_no_type_errors() {
        let gff = read_gff_from_bytes(TEST_K1_UTS).expect("fixture should parse");
        let diags = validate_schema(&gff.root, SCHEMA, "UTS");
        let type_errors: Vec<_> = diags
            .iter()
            .filter(|d| d.rule_id == "SCHEMA-001")
            .collect();
        assert!(
            type_errors.is_empty(),
            "test_k1.uts should have no type mismatches: {type_errors:?}"
        );
    }

    #[test]
    fn schema_field_count() {
        assert_eq!(SCHEMA.len(), 30); // 23 engine + 1 list + 6 toolset
        assert_eq!(SOUNDS_SCHEMA.len(), 1);
    }
}
