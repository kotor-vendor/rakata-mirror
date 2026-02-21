//! UTT (Trigger) field schema — 34 engine fields + Geometry list + 10 toolset-only.
//!
//! Source: `CSWSTrigger::LoadTrigger` (`0x0058da80`), evidence_log.md.
//!
//! Key behavioral quirks:
//! - `TrapDetectDC`/`DisarmDC` in GFF are ignored (engine derives from 2DA).
//! - `TrapFlag` is derived from `Type` by the engine.
//! - `PartyRequired` is never read by K1.
//! - `OnTrapTriggered` empty/"default" → auto-resolves from `traps.2da`.
//! - `PortraitId` < 0xFFFE → `Portrait` ResRef is ignored.

use crate::schema::{FieldSchema, GffType};

/// Fields the K1 engine reads from UTT GFF resources.
pub static SCHEMA: &[FieldSchema] = &[
    // --- Identity / interaction ---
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
        label: "Faction",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "Cursor",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "KeyName",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "PortraitId",
        expected_type: GffType::UInt16,
        required: false,
    },
    FieldSchema {
        label: "Portrait",
        expected_type: GffType::ResRef,
        required: false,
    },
    // --- Scripts (7) ---
    FieldSchema {
        label: "ScriptHeartbeat",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "ScriptOnEnter",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "ScriptOnExit",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "ScriptUserDefine",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnTrapTriggered",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnDisarm",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnClick",
        expected_type: GffType::ResRef,
        required: false,
    },
    // --- Trap (engine-read subset) ---
    FieldSchema {
        label: "TrapType",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "TrapOneShot",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "TrapDisarmable",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "TrapDetectable",
        expected_type: GffType::UInt8,
        required: false,
    },
    // --- Transition ---
    FieldSchema {
        label: "LinkedTo",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "LinkedToFlags",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "LinkedToModule",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "AutoRemoveKey",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "TransitionDestination",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    // --- Other engine-read ---
    FieldSchema {
        label: "Type",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "HighlightHeight",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "LoadScreenID",
        expected_type: GffType::UInt16,
        required: false,
    },
    FieldSchema {
        label: "SetByPlayerParty",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "CreatorId",
        expected_type: GffType::UInt32,
        required: false,
    },
    // --- Position / orientation (from GIT) ---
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
    // --- Engine-read list ---
    FieldSchema {
        label: "Geometry",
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
    // Toolset-only trap fields (engine derives from 2DA, not GFF):
    FieldSchema {
        label: "TrapDetectDC",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "DisarmDC",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "TrapFlag",
        expected_type: GffType::UInt8,
        required: false,
    },
    // PartyRequired is never read by K1 engine:
    FieldSchema {
        label: "PartyRequired",
        expected_type: GffType::UInt8,
        required: false,
    },
];

/// Fields the K1 engine reads from UTT `Geometry` list entries.
pub static GEOMETRY_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "PointX",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "PointY",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "PointZ",
        expected_type: GffType::Single,
        required: false,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::validate_schema;
    use rakata_formats::read_gff_from_bytes;

    const TEST_UTT: &[u8] = include_bytes!("../../../../fixtures/test.utt");
    const NEWTRANSITION_UTT: &[u8] = include_bytes!("../../../../fixtures/newtransition9.utt");

    #[test]
    fn test_utt_no_type_errors() {
        let gff = read_gff_from_bytes(TEST_UTT).expect("fixture should parse");
        let diags = validate_schema(&gff.root, SCHEMA, "UTT");
        let type_errors: Vec<_> = diags
            .iter()
            .filter(|d| d.rule_id == "SCHEMA-001")
            .collect();
        assert!(
            type_errors.is_empty(),
            "test.utt should have no type mismatches: {type_errors:?}"
        );
    }

    #[test]
    fn newtransition_utt_no_type_errors() {
        let gff = read_gff_from_bytes(NEWTRANSITION_UTT).expect("fixture should parse");
        let diags = validate_schema(&gff.root, SCHEMA, "UTT");
        let type_errors: Vec<_> = diags
            .iter()
            .filter(|d| d.rule_id == "SCHEMA-001")
            .collect();
        assert!(
            type_errors.is_empty(),
            "newtransition9.utt should have no type mismatches: {type_errors:?}"
        );
    }

    #[test]
    fn schema_field_count() {
        assert_eq!(SCHEMA.len(), 42); // 34 engine + 1 list + 7 toolset
        assert_eq!(GEOMETRY_SCHEMA.len(), 3);
    }
}
