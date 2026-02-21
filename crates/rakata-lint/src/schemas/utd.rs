//! UTD (Door) field schema — 42 scalars + 15 scripts + 7 trap + 8 toolset-only.
//!
//! Source: `CSWSDoor::LoadDoor` (`0x0058a1f0`), evidence_log.md.
//!
//! Key behavioral quirks:
//! - `Appearance` is read as DWORD but only low byte used (>255 wraps).
//! - `Static` != 0 forces `Plot` = 1.
//! - `Invulnerable` defaults to `Plot` value if absent.
//! - `OnTrapTriggered` empty/null/"default" → auto-resolves from `traps.2da`.
//! - `PortraitId` ≥ 0xFFFE → fallback to `Portrait` ResRef; 0 → maps to 0x22E.
//! - `AnimationState` is NOT engine-read for doors (derived from OpenState).
//! - `OnFailToOpen` is door-specific (not in placeables).

use crate::schema::{FieldSchema, GffType};

/// Fields the K1 engine reads from UTD GFF resources.
pub static SCHEMA: &[FieldSchema] = &[
    // --- Identity ---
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
        label: "Description",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "Conversation",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Faction",
        expected_type: GffType::UInt32,
        required: false,
    },
    // --- Appearance ---
    FieldSchema {
        label: "Appearance",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "GenericType",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "OpenState",
        expected_type: GffType::UInt8,
        required: false,
    },
    // --- Combat / durability ---
    FieldSchema {
        label: "HP",
        expected_type: GffType::Int16,
        required: false,
    },
    FieldSchema {
        label: "CurrentHP",
        expected_type: GffType::Int16,
        required: false,
    },
    FieldSchema {
        label: "Hardness",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Fort",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Ref",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Will",
        expected_type: GffType::UInt8,
        required: false,
    },
    // --- Flags ---
    FieldSchema {
        label: "Plot",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Static",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Invulnerable",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Min1HP",
        expected_type: GffType::UInt8,
        required: false,
    },
    // --- Lock / key ---
    FieldSchema {
        label: "Locked",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Lockable",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "OpenLockDC",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "CloseLockDC",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "SecretDoorDC",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "KeyName",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "KeyRequired",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "AutoRemoveKey",
        expected_type: GffType::UInt8,
        required: false,
    },
    // --- Bearing ---
    FieldSchema {
        label: "Bearing",
        expected_type: GffType::Single,
        required: false,
    },
    // --- Portrait ---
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
    // --- Transition ---
    FieldSchema {
        label: "LinkedToFlags",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "LinkedTo",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "LinkedToModule",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "TransitionDestination",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "LoadScreenID",
        expected_type: GffType::UInt16,
        required: false,
    },
    // --- Trap fields (7) ---
    FieldSchema {
        label: "TrapType",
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
    FieldSchema {
        label: "DisarmDC",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "TrapDetectDC",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "TrapFlag",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "TrapOneShot",
        expected_type: GffType::UInt8,
        required: false,
    },
    // --- Scripts (15) ---
    FieldSchema {
        label: "OnClosed",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnDamaged",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnDeath",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnDisarm",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnHeartbeat",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnLock",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnMeleeAttacked",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnOpen",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnSpellCastAt",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnTrapTriggered",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnUnlock",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnUserDefined",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnClick",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnFailToOpen",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnDialog",
        expected_type: GffType::ResRef,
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
    // AnimationState is derived from OpenState in doors (not engine-read):
    FieldSchema {
        label: "AnimationState",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "OpenLockDiff",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "OpenLockDiffMod",
        expected_type: GffType::Int8,
        required: false,
    },
    FieldSchema {
        label: "NotBlastable",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Interruptable",
        expected_type: GffType::UInt8,
        required: false,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::validate_schema;
    use rakata_formats::read_gff_from_bytes;

    const TEST_UTD: &[u8] = include_bytes!("../../../../fixtures/test.utd");

    #[test]
    fn test_utd_no_type_errors() {
        let gff = read_gff_from_bytes(TEST_UTD).expect("fixture should parse");
        let diags = validate_schema(&gff.root, SCHEMA, "UTD");
        let type_errors: Vec<_> = diags
            .iter()
            .filter(|d| d.rule_id == "SCHEMA-001")
            .collect();
        assert!(
            type_errors.is_empty(),
            "test.utd should have no type mismatches: {type_errors:?}"
        );
    }

    #[test]
    fn schema_field_count() {
        // 34 core scalars + 7 trap + 15 scripts + 8 toolset = 64
        assert_eq!(SCHEMA.len(), 64);
    }
}
