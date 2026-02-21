//! UTI (Item) field schema — 20 engine scalars + PropertiesList + 8 toolset-only.
//!
//! Source: `CSWSItem::LoadDataFromGff` (`0x0055fcd0`), evidence_log.md.
//!
//! Key behavioral quirks:
//! - `Description` / `DescIdentified` cross-default to each other.
//! - `ModelVariation` falls back to `ModelPart1`; forced 0→1.
//! - `TextureVar` conditional on `baseitems.2da` model_type==1.
//! - `Cost` / `BodyVariation` are never GFF-read (engine computes / uses 2DA).
//! - `UpgradeLevel` is toolset-only.
//! - `PropertyName` ∈ {10,37,46,53} = active properties; others = passive.

use crate::schema::{FieldSchema, GffType};

/// Fields the K1 engine reads from UTI GFF resources.
pub static SCHEMA: &[FieldSchema] = &[
    // --- Engine-read scalars (20) ---
    FieldSchema {
        label: "BaseItem",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "Identified",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Description",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "DescIdentified",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "LocalizedName",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "StackSize",
        expected_type: GffType::UInt16,
        required: false,
    },
    FieldSchema {
        label: "Stolen",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Upgrades",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "Dropable",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Pickpocketable",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "NonEquippable",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "ModelVariation",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "TextureVar",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Charges",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "MaxCharges",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "NewItem",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "DELETING",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "AddCost",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "Plot",
        expected_type: GffType::UInt8,
        required: false,
    },
    // --- Engine-read list ---
    FieldSchema {
        label: "PropertiesList",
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
        label: "Comment",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "PaletteID",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Cost",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "BodyVariation",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "UpgradeLevel",
        expected_type: GffType::UInt8,
        required: false,
    },
    // ModelPart1 is the fallback source for ModelVariation:
    FieldSchema {
        label: "ModelPart1",
        expected_type: GffType::UInt8,
        required: false,
    },
];

/// Fields the K1 engine reads from UTI `PropertiesList` entries.
pub static PROPERTIES_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "PropertyName",
        expected_type: GffType::UInt16,
        required: false,
    },
    FieldSchema {
        label: "Subtype",
        expected_type: GffType::UInt16,
        required: false,
    },
    FieldSchema {
        label: "CostTable",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "CostValue",
        expected_type: GffType::UInt16,
        required: false,
    },
    FieldSchema {
        label: "Param1",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Param1Value",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "ChanceAppear",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Useable",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "UsesPerDay",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "UpgradeType",
        expected_type: GffType::UInt8,
        required: false,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::validate_schema;
    use rakata_formats::read_gff_from_bytes;

    const TEST_UTI: &[u8] = include_bytes!("../../../../fixtures/test.uti");

    #[test]
    fn test_uti_no_type_errors() {
        let gff = read_gff_from_bytes(TEST_UTI).expect("fixture should parse");
        let diags = validate_schema(&gff.root, SCHEMA, "UTI");
        let type_errors: Vec<_> = diags
            .iter()
            .filter(|d| d.rule_id == "SCHEMA-001")
            .collect();
        assert!(
            type_errors.is_empty(),
            "test.uti should have no type mismatches: {type_errors:?}"
        );
    }

    #[test]
    fn schema_field_count() {
        assert_eq!(SCHEMA.len(), 28); // 20 engine + 1 list + 7 toolset
        assert_eq!(PROPERTIES_LIST_SCHEMA.len(), 10);
    }
}
