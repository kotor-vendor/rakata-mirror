//! UTP (Placeable) field schema — 46 scalars + 16 scripts + 7 trap + 12 toolset-only.
//!
//! Source: `CSWSPlaceable::LoadPlaceable` (`0x00585670`), evidence_log.md.
//!
//! Key behavioral quirks:
//! - `GroundPile` is read then immediately forced to 1 (any value discarded).
//! - `Static` defaults to `!Useable` when absent.
//! - `AnimationState` IS engine-read (unlike UTD where it's derived).
//! - `OnFailToOpen` is NOT read by placeables (door-specific).
//! - `Invulnerable` defaults to `Plot` value if absent.
//! - `Appearance` DWORD→byte truncation (same as UTD).

use crate::schema::{FieldSchema, GffType};

/// Fields the K1 engine reads from UTP GFF resources.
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
    // --- Appearance / state ---
    FieldSchema {
        label: "Appearance",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "AnimationState",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Open",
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
        label: "Useable",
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
    FieldSchema {
        label: "PartyInteract",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "HasInventory",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "DieWhenEmpty",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "GroundPile",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "BodyBag",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "LightState",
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
    // --- Misc ---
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
    // --- Scripts (16) ---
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
        label: "OnInvDisturbed",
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
        label: "OnUsed",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnUserDefined",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnDialog",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnEndDialogue",
        expected_type: GffType::ResRef,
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
    FieldSchema {
        label: "Type",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "IsBodyBag",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "IsCorpse",
        expected_type: GffType::UInt8,
        required: false,
    },
];

/// Fields the K1 engine reads from UTP `ItemList` entries.
///
/// Same inventory item schema as UTM — save-game reads `ObjectId` + sub-struct;
/// template reads `InventoryRes` + `LoadFromTemplate`. Both read `Infinite`.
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

    const TEST_UTP: &[u8] = include_bytes!("../../../../fixtures/test.utp");

    #[test]
    fn test_utp_no_type_errors() {
        let gff = read_gff_from_bytes(TEST_UTP).expect("fixture should parse");
        let diags = validate_schema(&gff.root, SCHEMA, "UTP");
        let type_errors: Vec<_> = diags
            .iter()
            .filter(|d| d.rule_id == "SCHEMA-001")
            .collect();
        assert!(
            type_errors.is_empty(),
            "test.utp should have no type mismatches: {type_errors:?}"
        );
    }

    #[test]
    fn schema_field_count() {
        // 35 core scalars + 7 trap + 16 scripts + 1 list + 10 toolset = 69
        assert_eq!(SCHEMA.len(), 69);
        assert_eq!(ITEM_LIST_SCHEMA.len(), 7);
    }
}
