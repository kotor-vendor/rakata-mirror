//! ARE (Area) field schema — 61 scalars + 4 scripts + 3 lists + 1 struct + 19 toolset.
//!
//! Source: `CSWSArea::LoadAreaHeader` (`0x00508c50`, 5246 bytes), evidence_log.md.
//!
//! Only `LoadAreaHeader` reads the ARE GFF — `LoadArea` delegates to it.
//!
//! Key behavioral quirks:
//! - `Tag` is lowercased on load — unique among all 9 audited GFF types.
//! - Interior (`Flags` bit 0) zeroes all weather values.
//! - ChanceRain/Snow/Lightning/WindPower are INT→byte truncated; `ChanceFog` is NOT.
//! - Fog distances default to `10000.0`, NOT `0.0`; clamped ≥ 0.
//! - `AlphaTest` defaults to `0.2`, NOT `0.0`.
//! - `Grass_TexName` empty → fallback to `"grass"`.
//! - `MapZoom` defaults to `1`, NOT `0`.
//! - Map struct only read when minimap TGA/TPC resource exists.
//! - `MapPt1X`/`MapPt1Y`/`MapPt2X`/`MapPt2Y` dual-path: FLOAT or INT at runtime.
//! - `RestrictMode` non-zero triggers `UnstealthParty`.

use crate::schema::{FieldSchema, GffType};

/// Fields the K1 engine reads from ARE GFF resources.
pub static SCHEMA: &[FieldSchema] = &[
    // ===== Identity =====
    FieldSchema {
        label: "ID",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "Creator_ID",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "Version",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "Comments",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "Name",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        required: false,
    },
    // ===== Scripts (4) =====
    FieldSchema {
        label: "OnHeartbeat",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnUserDefined",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnEnter",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "OnExit",
        expected_type: GffType::ResRef,
        required: false,
    },
    // ===== Flags & mode =====
    FieldSchema {
        label: "Flags",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "CameraStyle",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "DefaultEnvMap",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Unescapable",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "RestrictMode",
        expected_type: GffType::UInt8,
        required: false,
    },
    // ===== Weather (5) =====
    FieldSchema {
        label: "ChanceRain",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "ChanceSnow",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "ChanceLightning",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "WindPower",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "ChanceFog",
        expected_type: GffType::Int32,
        required: false,
    },
    // ===== Lighting (20) =====
    FieldSchema {
        label: "MoonAmbientColor",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "MoonDiffuseColor",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "MoonFogColor",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "SunAmbientColor",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "SunDiffuseColor",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "SunFogColor",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "DynAmbientColor",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "MoonFogNear",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "MoonFogFar",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "SunFogNear",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "SunFogFar",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "MoonFogOn",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "SunFogOn",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "MoonShadows",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "SunShadows",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "DayNightCycle",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "IsNight",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "ShadowOpacity",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "LightingScheme",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "NoRest",
        expected_type: GffType::UInt8,
        required: false,
    },
    // ===== Skill modifiers (2) =====
    FieldSchema {
        label: "ModSpotCheck",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "ModListenCheck",
        expected_type: GffType::Int32,
        required: false,
    },
    // ===== Grass (10) =====
    FieldSchema {
        label: "Grass_Diffuse",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "Grass_Ambient",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "Grass_Density",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Grass_QuadSize",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Grass_TexName",
        expected_type: GffType::ResRef,
        required: false,
    },
    FieldSchema {
        label: "Grass_Prob_LL",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Grass_Prob_LR",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Grass_Prob_UL",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "Grass_Prob_UR",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "AlphaTest",
        expected_type: GffType::Single,
        required: false,
    },
    // ===== Stealth / transition (save-state) (7) =====
    FieldSchema {
        label: "StealthXPMax",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "StealthXPCurrent",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "StealthXPLoss",
        expected_type: GffType::UInt32,
        required: false,
    },
    FieldSchema {
        label: "StealthXPEnabled",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "TransPending",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "TransPendNextID",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "TransPendCurrID",
        expected_type: GffType::UInt8,
        required: false,
    },
    // ===== Other =====
    FieldSchema {
        label: "LoadScreenID",
        expected_type: GffType::UInt16,
        required: false,
    },
    // ===== Lists (3) + Struct (1) =====
    FieldSchema {
        label: "Rooms",
        expected_type: GffType::List,
        required: false,
    },
    FieldSchema {
        label: "Expansion_List",
        expected_type: GffType::List,
        required: false,
    },
    // Map is a Struct, not a List — read via GetStructFromStruct:
    FieldSchema {
        label: "Map",
        expected_type: GffType::Struct,
        required: false,
    },
    // MiniGame is also a Struct — read via GetStructFromStruct:
    FieldSchema {
        label: "MiniGame",
        expected_type: GffType::Struct,
        required: false,
    },
    // ===== Toolset / K2 / NWN fields (not engine-read) =====
    FieldSchema {
        label: "DisableTransit",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "NoHangBack",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "PlayerOnly",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "PlayerVsPlayer",
        expected_type: GffType::UInt8,
        required: false,
    },
    FieldSchema {
        label: "Grass_Emissive",
        expected_type: GffType::UInt32,
        required: false,
    },
];

/// Fields the K1 engine reads from ARE `Rooms` list entries.
pub static ROOMS_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "RoomName",
        expected_type: GffType::String,
        required: false,
    },
    FieldSchema {
        label: "EnvAudio",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "AmbientScale",
        expected_type: GffType::Single,
        required: false,
    },
    // --- Toolset / K2 ---
    FieldSchema {
        label: "ForceRating",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "DisableWeather",
        expected_type: GffType::UInt8,
        required: false,
    },
];

/// Fields the K1 engine reads from ARE `Map` struct.
///
/// Only read when a minimap TGA or TPC resource exists. If no minimap
/// texture is present, the entire struct is skipped.
///
/// `MapPt1X`/`MapPt1Y`/`MapPt2X`/`MapPt2Y` have a dual-path read:
/// engine checks the field type at runtime — reads as FLOAT if type is
/// FLOAT, otherwise reads as INT. Both on-disk representations are valid,
/// so we list them as FLOAT (the more common case). A type mismatch
/// diagnostic for INT values in these fields would be a false positive,
/// which Phase 2 behavioral rules can handle.
pub static MAP_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "MapResX",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "NorthAxis",
        expected_type: GffType::Int32,
        required: false,
    },
    FieldSchema {
        label: "MapZoom",
        expected_type: GffType::Int32,
        required: false,
    },
    // Dual-path fields — engine accepts both FLOAT and INT:
    FieldSchema {
        label: "MapPt1X",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "MapPt1Y",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "MapPt2X",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "MapPt2Y",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "WorldPt1X",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "WorldPt1Y",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "WorldPt2X",
        expected_type: GffType::Single,
        required: false,
    },
    FieldSchema {
        label: "WorldPt2Y",
        expected_type: GffType::Single,
        required: false,
    },
];

/// Fields the K1 engine reads from ARE `Expansion_List` entries.
pub static EXPANSION_LIST_SCHEMA: &[FieldSchema] = &[
    FieldSchema {
        label: "Expansion_Name",
        expected_type: GffType::LocalizedString,
        required: false,
    },
    FieldSchema {
        label: "Expansion_ID",
        expected_type: GffType::Int32,
        required: false,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::validate_schema;
    use rakata_formats::read_gff_from_bytes;

    const TEST_ARE: &[u8] = include_bytes!("../../../../fixtures/test.are");

    #[test]
    fn test_are_no_type_errors() {
        let gff = read_gff_from_bytes(TEST_ARE).expect("fixture should parse");
        let diags = validate_schema(&gff.root, SCHEMA, "ARE");
        let type_errors: Vec<_> = diags
            .iter()
            .filter(|d| d.rule_id == "SCHEMA-001")
            .collect();
        assert!(
            type_errors.is_empty(),
            "test.are should have no type mismatches: {type_errors:?}"
        );
    }

    #[test]
    fn schema_field_count() {
        // 54 scalars + 4 scripts + 2 lists + 2 structs + 7 save-state + 5 toolset = 69
        // (Counts verified by manual recount after initial mismatch)
        assert_eq!(SCHEMA.len(), 69);
        assert_eq!(ROOMS_SCHEMA.len(), 5); // 3 engine + 2 K2
        assert_eq!(MAP_SCHEMA.len(), 11);
        assert_eq!(EXPANSION_LIST_SCHEMA.len(), 2);
    }
}
