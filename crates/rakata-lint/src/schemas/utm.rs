//! UTM (Store / Merchant) field schema — 6 engine scalars + ItemList + 7 toolset-only.
//!
//! Source: `CSWSStore::LoadStore` (`0x005c7180`), evidence_log.md.
//! Simplest GFF generic audited — only 6 scalar fields matter at runtime.

use crate::schema::{FieldSchema, GffType};

/// Fields the K1 engine reads from UTM GFF resources.
///
/// The `ItemList` uses two paths: save-game reads `ObjectId` (DWORD) +
/// sub-struct load; template reads `InventoryRes` (CResRef) + `LoadFromTemplate`.
/// Both paths read `Infinite` (BYTE).
pub static SCHEMA: &[FieldSchema] = &[
    // --- Engine-read scalars (6) ---
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "LocName",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "MarkDown",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "MarkUp",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "OnOpenStore",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "BuySellFlag",
        expected_type: GffType::UInt8,
        required: false,
    },
    // --- Engine-read list ---
    FieldSchema {
        label: "ItemList",
        expected_type: GffType::List,
        required: false,
    },
    // --- Toolset-only fields (not engine-read, but common in files) ---
    FieldSchema {
        label: "ResRef",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Comment",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "ID",
        expected_type: GffType::UInt8,
        required: false,
    },
];

/// Fields the K1 engine reads from UTM `ItemList` entries.
pub static ITEM_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "InventoryRes",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Infinite",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
    },
    // --- Toolset-only item fields ---
    FieldSchema {
        label: "Dropable",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Repos_PosX",
        expected_type: GffType::UInt16,
        required: false,
    },
    FieldSchema {
        label: "Repos_PosY",
        expected_type: GffType::UInt16,
        required: false,
    },
    FieldSchema {
        label: "Repos_Posy",
        expected_type: GffType::UInt16,
        required: false,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::validate_schema;
    use rakata_formats::read_gff_from_bytes;

    const TEST_UTM: &[u8] = include_bytes!("../../../../fixtures/test.utm");

    #[test]
    fn test_utm_no_type_errors() {
        let gff = read_gff_from_bytes(TEST_UTM).expect("fixture should parse");
        let diags = validate_schema(&gff.root, SCHEMA, "UTM");
        let type_errors: Vec<_> = diags
            .iter()
            .filter(|d| d.rule_id == "SCHEMA-001")
            .collect();
        assert!(
            type_errors.is_empty(),
            "test.utm should have no type mismatches: {type_errors:?}"
        );
    }

    #[test]
    fn schema_field_count() {
        assert_eq!(SCHEMA.len(), 10); // 6 engine + 1 list + 3 toolset
        assert_eq!(ITEM_LIST_SCHEMA.len(), 7);
    }
}
