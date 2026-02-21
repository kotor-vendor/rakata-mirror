//! UTC (Creature) field schema — 57+13 scalars + 14 scripts + 6 lists + 17 toolset.
//!
//! Source: `CSWSCreatureStats::ReadStatsFromGff` (`0x005afce0`),
//! `CSWSCreature::LoadCreature` (`0x00500350`), `ReadScriptsFromGff`
//! (`0x004ebf20`), `ReadItemsFromGff` (`0x004ffda0`), evidence_log.md.
//!
//! This is the most complex GFF generic — split across 5 load functions.
//!
//! Key behavioral quirks:
//! - `SaveWill`/`SaveFortitude` are NEVER read — engine reads `willbonus`/`fortbonus`.
//! - `Invulnerable` defaults to `Plot`; `Plot` only read if `Invulnerable` absent.
//! - `Gender` clamped max 4; `Race` validated (fatal if invalid).
//! - `GoodEvil` clamped max 100.
//! - `Appearance_Head` forced 0→1.
//! - `ClassList` capped at 2; duplicate class IDs = fatal error.
//! - `Phenotype` INT→byte truncation; `AIState` INT→ushort truncation.
//! - `MovementRate` falls back to `WalkRate` (INT) if absent.
//! - Tail/Wings are zeroed by engine — NOT read from GFF.

use crate::schema::{FieldSchema, GffType};

/// Fields the K1 engine reads from UTC GFF resources.
pub static SCHEMA: &[FieldSchema] = &[
    // ===== ReadStatsFromGff scalars (57) =====
    // --- Names / identity ---
    FieldSchema {
        label: "FirstName",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "LastName",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "Description",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "IsPC",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "Conversation",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Interruptable",
        expected_type: GffType::UInt8,
        required: false,
    },
    // --- Demographics ---
    FieldSchema {
        label: "Age",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "Gender",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "StartingPackage",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Race",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Subrace",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "SubraceIndex",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Deity",
        expected_type: GffType::String,
        required: false,
    },
    // --- Ability scores ---
    FieldSchema {
        label: "Str",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Dex",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Int",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Wis",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Con",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Cha",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "NaturalAC",
        expected_type: GffType::UInt8,
        required: false,
    },
    // --- Audio / gold ---
    FieldSchema {
        label: "SoundSetFile",
        expected_type: GffType::UInt16,
        required: false,
    },
    FieldSchema {
        label: "Gold",
        expected_type: GffType::UInt32,
        required: false,
    },
    // --- Flags ---
    FieldSchema {
        label: "Invulnerable",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Plot",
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
        label: "NotReorienting",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Disarmable",
        expected_type: GffType::UInt8,
        required: false,
    },
    // --- Combat / experience ---
    FieldSchema {
        label: "Experience",
        expected_type: GffType::UInt32,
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
    // --- Alignment ---
    FieldSchema {
        label: "GoodEvil",
        expected_type: GffType::UInt8,
        required: false,
    },
    // --- Appearance ---
    FieldSchema {
        label: "Color_Skin",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Color_Hair",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Color_Tattoo1",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Color_Tattoo2",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Phenotype",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "Appearance_Type",
        expected_type: GffType::UInt16,
        required: false,
    },
    FieldSchema {
        label: "Appearance_Head",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "DuplicatingHead",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "UseBackupHead",
        expected_type: GffType::UInt8,
        required: false,
    },
    // --- Faction ---
    FieldSchema {
        label: "FactionID",
        expected_type: GffType::UInt16,
        required: false,
    },
    // --- CR / AI ---
    FieldSchema {
        label: "ChallengeRating",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "AIState",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "BodyBag",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "PerceptionRange",
        expected_type: GffType::UInt8,
        required: false,
    },
    // --- Saves (engine reads bonus, NOT SaveWill/SaveFortitude) ---
    FieldSchema {
        label: "willbonus",
        expected_type: GffType::Int16,
        required: false,
    },
    FieldSchema {
        label: "fortbonus",
        expected_type: GffType::Int16,
        required: false,
    },
    FieldSchema {
        label: "refbonus",
        expected_type: GffType::Int16,
        required: false,
    },
    // --- Hit points / force ---
    FieldSchema {
        label: "HitPoints",
        expected_type: GffType::Int16,
        required: false,
    },
    FieldSchema {
        label: "ForcePoints",
        expected_type: GffType::Int16,
        required: false,
    },
    FieldSchema {
        label: "CurrentHitPoints",
        expected_type: GffType::Int16,
        required: false,
    },
    FieldSchema {
        label: "CurrentForce",
        expected_type: GffType::Int16,
        required: false,
    },
    // --- Skill points / movement ---
    FieldSchema {
        label: "SkillPoints",
        expected_type: GffType::UInt16,
        required: false,
    },
    FieldSchema {
        label: "MovementRate",
        expected_type: GffType::UInt8,
        required: false,
    },
    // WalkRate is the fallback if MovementRate is absent:
    FieldSchema {
        label: "WalkRate",
        expected_type: GffType::Int32,
        required: false,
    },
    // ===== LoadCreature scalars (13) =====
    FieldSchema {
        label: "CreatureSize",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "IsDestroyable",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "IsRaiseable",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "DeadSelectable",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "AmbientAnimState",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Animation",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "CreatnScrptFird",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "PM_IsDisguised",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "PM_Appearance",
        expected_type: GffType::UInt16,
        required: false,
    },
    FieldSchema {
        label: "Listening",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "AreaId",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "DetectMode",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "StealthMode",
        expected_type: GffType::UInt8,
        required: false,
    },
    // ===== Scripts (14) =====
    FieldSchema {
        label: "ScriptHeartbeat",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "ScriptOnNotice",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "ScriptSpellAt",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "ScriptAttacked",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "ScriptDamaged",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "ScriptDisturbed",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "ScriptEndRound",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "ScriptDialogue",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "ScriptSpawn",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "ScriptRested",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "ScriptDeath",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "ScriptUserDefine",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "ScriptOnBlocked",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "ScriptEndDialogue",
        expected_type: GffType::ResRef,
        required: false,
    },
    // ===== Lists (6) =====
    FieldSchema {
        label: "ClassList",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "FeatList",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "SkillList",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "Equip_ItemList",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "ItemList",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "SpecAbilityList",
        expected_type: GffType::List,
        required: false,
    },
    // PC-only list:
    FieldSchema {
        label: "LvlStatList",
        expected_type: GffType::List,
        required: false,
    },
    // ===== Toolset-only / K2 / computed (17) =====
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
    // Engine reads willbonus/fortbonus; these are dead data:
    FieldSchema {
        label: "SaveWill",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "SaveFortitude",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "BodyVariation",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "TextureVar",
        expected_type: GffType::UInt8,
        required: false,
    },
    // K2-only:
    FieldSchema {
        label: "Morale",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "MoraleRecovery",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "MoraleBreakpoint",
        expected_type: GffType::UInt8,
        required: false,
    },
    // Toolset-only:
    FieldSchema {
        label: "BlindSpot",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "MultiplierSet",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "NoPermDeath",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "IgnoreCrePath",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Hologram",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "WillNotRender",
        expected_type: GffType::UInt8,
        required: false,
    },
    // NWN-only:
    FieldSchema {
        label: "LawfulChaotic",
        expected_type: GffType::UInt8,
        required: false,
    },
];

/// Fields the K1 engine reads from UTC `ClassList` entries.
///
/// Maximum 2 classes — third and beyond are silently ignored.
/// Duplicate `Class` values trigger fatal error 0x5f7.
pub static CLASS_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "Class",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "ClassLevel",
        expected_type: GffType::Int16,
        required: false,
    },
    FieldSchema {
        label: "SpellsPerDayList",
        expected_type: GffType::List,
        required: false,
    },
];

/// Fields the K1 engine reads from UTC `FeatList` entries.
pub static FEAT_LIST_SCHEMA: &[FieldSchema] = &[FieldSchema {
    label: "Feat",
    expected_type: GffType::UInt16,
    required: false,
}];

/// Fields the K1 engine reads from UTC `SkillList` entries.
///
/// Fixed 8 entries (one per skill slot).
pub static SKILL_LIST_SCHEMA: &[FieldSchema] = &[FieldSchema {
    label: "Rank",
    expected_type: GffType::UInt8,
    required: false,
}];

/// Fields the K1 engine reads from UTC `SpecAbilityList` entries.
pub static SPEC_ABILITY_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "Spell",
        expected_type: GffType::UInt16,
        required: false,
    },
    FieldSchema {
        label: "SpellFlags",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "SpellCasterLevel",
        expected_type: GffType::UInt8,
        required: false,
    },
];

/// Fields the K1 engine reads from UTC `ItemList` entries.
///
/// Same inventory item pattern as UTM/UTP: `InventoryRes` (CResRef) →
/// `LoadFromTemplate`, or direct `LoadDataFromGff`. Both read `Infinite`.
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

/// Fields the K1 engine reads from UTC `Equip_ItemList` entries.
///
/// Equipped items use the same loading path — `EquippedRes` (CResRef) →
/// `LoadFromTemplate` or direct sub-struct load.
pub static EQUIP_ITEM_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "EquippedRes",
        expected_type: GffType::ResRef,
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
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::validate_schema;
    use rakata_formats::read_gff_from_bytes;

    const TEST_UTC: &[u8] = include_bytes!("../../../../fixtures/test.utc");

    #[test]
    fn test_utc_no_type_errors() {
        let gff = read_gff_from_bytes(TEST_UTC).expect("fixture should parse");
        let diags = validate_schema(&gff.root, SCHEMA, "UTC");
        let type_errors: Vec<_> = diags
            .iter()
            .filter(|d| d.rule_id == "SCHEMA-001")
            .collect();
        assert!(
            type_errors.is_empty(),
            "test.utc should have no type mismatches: {type_errors:?}"
        );
    }

    #[test]
    fn schema_field_count() {
        // 57 stats + 13 load + 14 scripts + 7 lists + 17 toolset = 108
        assert_eq!(SCHEMA.len(), 108);
        assert_eq!(CLASS_LIST_SCHEMA.len(), 3);
        assert_eq!(FEAT_LIST_SCHEMA.len(), 1);
        assert_eq!(SKILL_LIST_SCHEMA.len(), 1);
        assert_eq!(SPEC_ABILITY_LIST_SCHEMA.len(), 3);
        assert_eq!(ITEM_LIST_SCHEMA.len(), 7);
        assert_eq!(EQUIP_ITEM_LIST_SCHEMA.len(), 3);
    }
}
