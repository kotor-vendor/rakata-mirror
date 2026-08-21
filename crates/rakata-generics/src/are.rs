//! ARE (`.are`) typed generic wrapper.
//!
//! Areas are the static environment of a module: grass rendering, sunlight and
//! fog, ambient audio scale, and interior or exterior state. The stage that a
//! [`GIT`](crate::git)'s instances are then placed onto.
//!
//! ## Scope
//! - Typed access for all engine-read area fields (identity, scripts, map, core flags,
//!   weather, lighting, grass, stealth/transition save-state, and MiniGame struct).
//! - Deterministic lossless conversion back to
//!   [`Gff`](rakata_formats::gff::Gff).
//!
//! ## Field Layout (simplified)
//! ```text
//! ARE root struct
//! +-- Tag              (CExoString)
//! +-- Name             (CExoLocString)
//! +-- Comments         (CExoString)
//! +-- AlphaTest        (FLOAT)
//! +-- CameraStyle      (INT)
//! +-- DefaultEnvMap    (CResRef)
//! +-- RestrictMode     (BYTE)
//! +-- OnEnter/Exit/... (CResRef)
//! +-- Flags            (DWORD)
//! +-- Version          (DWORD)
//! +-- LoadScreenID     (WORD)
//! +-- ChanceRain/Snow/Lightning/Fog (INT)
//! +-- StealthXPCurrent (DWORD)
//! +-- TransPending/TransPendNextID/TransPendCurrID (BYTE)
//! +-- Expansion_List   (List<Struct>)
//! |   +-- Expansion_Name (CExoLocString)
//! |   `-- Expansion_ID   (INT)
//! +-- MiniGame         (Struct -> AreMiniGame, see [`minigame`])
//! +-- Map              (Struct)
//! |   +-- NorthAxis / MapZoom / MapResX
//! |   +-- MapPt{1,2}{X,Y} / WorldPt{1,2}{X,Y}
//! +-- Rooms            (List<Struct>)
//!     +-- RoomName / AmbientScale / EnvAudio / ForceRating / DisableWeather
//!     `-- PartSounds   (List<Struct>)
//!         +-- Looping / ModelPart / OmenEvent / Sound
//! ```

pub mod minigame;

use std::io::{Cursor, Read, Write};

use rakata_core::{ResRef, StrRef};
use rakata_formats::gff::{
    get_bool, get_f32, get_i32, get_locstring, get_resref, get_string, get_u16, get_u32, get_u8,
    upsert_field,
};
use rakata_formats::gff::{upsert_unless_default, upsert_unless_matching};
use rakata_formats::gff_label;
use rakata_formats::{
    gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldConstraint, FieldLife, FieldSchema,
        GffSchema, GffType, OmitAtDefault, OmitWhen, ReaderSubstitute,
    },
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffStruct,
    GffValue,
};
use thiserror::Error;

pub use minigame::{
    AreMiniGame, AreMiniGameBullet, AreMiniGameEnemy, AreMiniGameGunBank, AreMiniGameModel,
    AreMiniGameMouse, AreMiniGameObjectScripts, AreMiniGameObstacle, AreMiniGamePlayer,
    AreMiniGameSounds, AreMiniGameTargeting, AreMiniGameVehicle, AreMiniGameVehicleScripts,
    BANK_ID_NONE,
};

/// The distance a fog range falls back to when a file omits it.
///
/// Shared by all four `*FogNear`/`*FogFar` reads and far enough out that fog
/// is effectively off, which is a different outcome from the `0.0` a reader
/// reaching for a plain zero would produce.
const FOG_RANGE_ABSENT: f32 = 10000.0;

/// Typed ARE model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq)]
pub struct Are {
    /// Legacy area id (`ID`).
    pub unused_id: i32,
    /// Legacy creator id (`Creator_ID`).
    pub creator_id: i32,
    /// Area format version (`Version`).
    pub version: u32,
    /// Area tag (`Tag`). Engine always lowercases this on load.
    pub tag: String,
    /// Localized area name (`Name`).
    pub name: GffLocalizedString,
    /// Toolset/comment field (`Comments`).
    pub comment: String,
    /// Alpha test threshold (`AlphaTest`).
    pub alpha_test: f32,
    /// Camera style ID (`CameraStyle`).
    pub camera_style: i32,
    /// Default environment map resref (`DefaultEnvMap`).
    pub default_envmap: ResRef,
    /// Restrict mode (`RestrictMode`) - triggers `UnstealthParty` on non-zero change.
    pub restrict_mode: u8,
    /// Grass texture resref (`Grass_TexName`).
    pub grass_texture: ResRef,
    /// Grass density (`Grass_Density`).
    pub grass_density: f32,
    /// Grass quad size (`Grass_QuadSize`).
    pub grass_size: f32,
    /// Grass probability lower-left (`Grass_Prob_LL`).
    pub grass_prob_ll: f32,
    /// Grass probability lower-right (`Grass_Prob_LR`).
    pub grass_prob_lr: f32,
    /// Grass probability upper-left (`Grass_Prob_UL`).
    pub grass_prob_ul: f32,
    /// Grass probability upper-right (`Grass_Prob_UR`).
    pub grass_prob_ur: f32,
    /// Sun fog enabled (`SunFogOn`).
    pub fog_enabled: bool,
    /// Sun fog near distance (`SunFogNear`). Clamped to >= 0.0 by the engine.
    pub fog_near: f32,
    /// Sun fog far distance (`SunFogFar`). Clamped to >= 0.0 by the engine.
    pub fog_far: f32,
    /// Sun shadows enabled (`SunShadows`).
    pub shadows: bool,
    /// Shadow opacity (`ShadowOpacity`).
    pub shadow_opacity: u8,
    /// Wind power (`WindPower`). Engine discards if interior. Truncated to byte (0-255) at runtime.
    pub wind_power: i32,
    /// Unescapable area flag (`Unescapable`).
    pub unescapable: bool,
    /// Disable transit flag (`DisableTransit`). Toolset/K2-specific, ignored by K1 engine.
    pub disable_transit: bool,
    /// Stealth XP enabled (`StealthXPEnabled`).
    pub stealth_xp: bool,
    /// Stealth XP loss (`StealthXPLoss`).
    pub stealth_xp_loss: u32,
    /// Stealth XP max (`StealthXPMax`).
    pub stealth_xp_max: u32,
    /// Current stealth XP counter (`StealthXPCurrent`, save-state).
    pub stealth_xp_current: u32,
    /// Enter script resref (`OnEnter`).
    pub on_enter: ResRef,
    /// Exit script resref (`OnExit`).
    pub on_exit: ResRef,
    /// Heartbeat script resref (`OnHeartbeat`).
    pub on_heartbeat: ResRef,
    /// User-defined event script resref (`OnUserDefined`).
    pub on_user_defined: ResRef,
    /// Area flags (`Flags`).
    pub flags: u32,
    /// Load screen ID (`LoadScreenID`).
    pub loadscreen_id: u16,
    /// Chance of rain (`ChanceRain`, K2). Engine discards if interior. Truncated to byte (0-255) at runtime.
    pub chance_rain: i32,
    /// Chance of snow (`ChanceSnow`, K2). Engine discards if interior. Truncated to byte (0-255) at runtime.
    pub chance_snow: i32,
    /// Chance of lightning (`ChanceLightning`, K2). Engine discards if interior. Truncated to byte (0-255) at runtime.
    pub chance_lightning: i32,
    /// Chance of fog (`ChanceFog`).
    pub chance_fog: i32,
    /// Mod spot-check modifier (`ModSpotCheck`).
    pub mod_spot_check: i32,
    /// Mod listen-check modifier (`ModListenCheck`).
    pub mod_listen_check: i32,
    /// Moon ambient color (`MoonAmbientColor`).
    pub moon_ambient_color: u32,
    /// Moon diffuse color (`MoonDiffuseColor`).
    pub moon_diffuse_color: u32,
    /// Moon fog enabled (`MoonFogOn`).
    pub moon_fog_enabled: bool,
    /// Moon fog near distance (`MoonFogNear`). Clamped to >= 0.0 by the engine.
    pub moon_fog_near: f32,
    /// Moon fog far distance (`MoonFogFar`). Clamped to >= 0.0 by the engine.
    pub moon_fog_far: f32,
    /// Moon fog color (`MoonFogColor`).
    pub moon_fog_color: u32,
    /// Moon shadows enabled (`MoonShadows`).
    pub moon_shadows: bool,
    /// Sun ambient color (`SunAmbientColor`).
    pub sun_ambient_color: u32,
    /// Sun diffuse color (`SunDiffuseColor`).
    pub sun_diffuse_color: u32,
    /// Dynamic ambient color (`DynAmbientColor`).
    pub dynamic_ambient_color: u32,
    /// Sun fog color (`SunFogColor`).
    pub sun_fog_color: u32,
    /// Grass ambient color (`Grass_Ambient`).
    pub grass_ambient_color: u32,
    /// Grass diffuse color (`Grass_Diffuse`).
    pub grass_diffuse_color: u32,
    /// Grass emissive color (`Grass_Emissive`).
    pub grass_emissive_color: u32,
    /// Dirty overlay color one (`DirtyARGBOne`).
    pub dirty_argb_one: i32,
    /// Dirty overlay size one (`DirtySizeOne`).
    pub dirty_size_one: i32,
    /// Dirty overlay formula one (`DirtyFormulaOne`).
    pub dirty_formula_one: i32,
    /// Dirty overlay func one (`DirtyFuncOne`).
    pub dirty_func_one: i32,
    /// Dirty overlay color two (`DirtyARGBTwo`).
    pub dirty_argb_two: i32,
    /// Dirty overlay size two (`DirtySizeTwo`).
    pub dirty_size_two: i32,
    /// Dirty overlay formula two (`DirtyFormulaTwo`).
    pub dirty_formula_two: i32,
    /// Dirty overlay func two (`DirtyFuncTwo`).
    pub dirty_func_two: i32,
    /// Dirty overlay color three (`DirtyARGBThree`).
    pub dirty_argb_three: i32,
    /// Dirty overlay size three (`DirtySizeThree`).
    pub dirty_size_three: i32,
    /// Dirty overlay formula three (`DirtyFormulaThre`).
    pub dirty_formula_three: i32,
    /// Dirty overlay func three (`DirtyFuncThree`).
    pub dirty_func_three: i32,
    /// Is-night flag (`IsNight`).
    pub is_night: bool,
    /// Lighting scheme (`LightingScheme`).
    pub lighting_scheme: u8,
    /// Day/night cycle flag (`DayNightCycle`).
    pub day_night_cycle: u8,
    /// No-rest flag (`NoRest`).
    pub no_rest: bool,
    /// No-hang-back flag (`NoHangBack`). Toolset/K2-specific, ignored by K1 engine.
    pub no_hang_back: bool,
    /// Player-only flag (`PlayerOnly`). Toolset/K2-specific, ignored by K1 engine.
    pub player_only: bool,
    /// Player-vs-player mode (`PlayerVsPlayer`). Toolset/K2-specific, ignored by K1 engine.
    pub player_vs_player: u8,
    /// Transition pending flag (`TransPending`, save-state).
    pub trans_pending: u8,
    /// Transition pending next ID (`TransPendNextID`, save-state).
    pub trans_pend_next_id: u8,
    /// Transition pending current ID (`TransPendCurrID`, save-state).
    pub trans_pend_curr_id: u8,
    /// Embedded map metadata (`Map` struct).
    pub map: AreMap,
    /// Embedded room metadata (`Rooms` list).
    pub rooms: Vec<AreRoom>,
    /// Area expansion entries (`Expansion_List` list).
    pub expansion_list: Vec<AreExpansionEntry>,
    /// MiniGame struct (`MiniGame`).
    pub mini_game: Option<AreMiniGame>,
}

impl Default for Are {
    fn default() -> Self {
        Self {
            unused_id: 0,
            creator_id: 0,
            version: 0,
            tag: String::new(),
            name: GffLocalizedString::new(StrRef::invalid()),
            comment: String::new(),
            alpha_test: 0.0,
            camera_style: 0,
            default_envmap: ResRef::blank(),
            restrict_mode: 0,
            grass_texture: ResRef::blank(),
            grass_density: 0.0,
            grass_size: 0.0,
            grass_prob_ll: 0.0,
            grass_prob_lr: 0.0,
            grass_prob_ul: 0.0,
            grass_prob_ur: 0.0,
            fog_enabled: false,
            fog_near: 0.0,
            fog_far: 0.0,
            shadows: false,
            shadow_opacity: 0,
            wind_power: 0,
            unescapable: false,
            disable_transit: false,
            stealth_xp: false,
            stealth_xp_loss: 0,
            stealth_xp_max: 0,
            stealth_xp_current: 0,
            on_enter: ResRef::blank(),
            on_exit: ResRef::blank(),
            on_heartbeat: ResRef::blank(),
            on_user_defined: ResRef::blank(),
            flags: 0,
            loadscreen_id: 0,
            chance_rain: 0,
            chance_snow: 0,
            chance_lightning: 0,
            chance_fog: 0,
            mod_spot_check: 0,
            mod_listen_check: 0,
            moon_ambient_color: 0,
            moon_diffuse_color: 0,
            moon_fog_enabled: false,
            moon_fog_near: 0.0,
            moon_fog_far: 0.0,
            moon_fog_color: 0,
            moon_shadows: false,
            sun_ambient_color: 0,
            sun_diffuse_color: 0,
            dynamic_ambient_color: 0,
            sun_fog_color: 0,
            grass_ambient_color: 0,
            grass_diffuse_color: 0,
            grass_emissive_color: 0,
            dirty_argb_one: 0,
            dirty_size_one: 0,
            dirty_formula_one: 0,
            dirty_func_one: 0,
            dirty_argb_two: 0,
            dirty_size_two: 0,
            dirty_formula_two: 0,
            dirty_func_two: 0,
            dirty_argb_three: 0,
            dirty_size_three: 0,
            dirty_formula_three: 0,
            dirty_func_three: 0,
            is_night: false,
            lighting_scheme: 0,
            day_night_cycle: 0,
            no_rest: false,
            no_hang_back: false,
            player_only: false,
            player_vs_player: 0,
            trans_pending: 0,
            trans_pend_next_id: 0,
            trans_pend_curr_id: 0,
            map: AreMap::default(),
            rooms: Vec::new(),
            expansion_list: Vec::new(),
            mini_game: None,
        }
    }
}

impl Are {
    /// Creates an empty ARE value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds typed ARE data from a parsed GFF container.
    pub fn from_gff(gff: &Gff) -> Result<Self, AreError> {
        if gff.file_type != *b"ARE " && gff.file_type != *b"GFF " {
            return Err(AreError::UnsupportedFileType(gff.file_type));
        }

        let root = &gff.root;

        let map = match root.field("Map") {
            Some(GffValue::Struct(map_struct)) => AreMap::from_struct(map_struct),
            _ => AreMap::default(),
        };

        let rooms = match root.field("Rooms") {
            Some(GffValue::List(room_structs)) => room_structs
                .iter()
                .map(AreRoom::from_struct)
                .collect::<Result<Vec<_>, _>>()?,
            _ => Vec::new(),
        };

        let expansion_list = match root.field("Expansion_List") {
            Some(GffValue::List(expansion_structs)) => expansion_structs
                .iter()
                .map(AreExpansionEntry::from_struct)
                .collect::<Result<Vec<_>, _>>()?,
            _ => Vec::new(),
        };

        let mini_game = match root.field("MiniGame") {
            Some(GffValue::Struct(s)) => Some(AreMiniGame::from_struct(s)?),
            _ => None,
        };

        // Resolved ahead of the struct literal because `StealthXPCurrent`
        // falls back to it rather than to its own prior value.
        let stealth_xp_max = get_u32(root, "StealthXPMax").unwrap_or(0);

        Ok(Self {
            unused_id: get_i32(root, "ID").unwrap_or(0),
            creator_id: get_i32(root, "Creator_ID").unwrap_or(0),
            version: get_u32(root, "Version").unwrap_or(0),
            tag: get_string(root, "Tag").unwrap_or_default(),
            name: get_locstring(root, "Name")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            comment: get_string(root, "Comments").unwrap_or_default(),
            alpha_test: get_f32(root, "AlphaTest").unwrap_or(0.2),
            camera_style: get_i32(root, "CameraStyle").unwrap_or(0),
            default_envmap: get_resref(root, "DefaultEnvMap").unwrap_or_default(),
            restrict_mode: get_u8(root, "RestrictMode").unwrap_or(0),
            grass_texture: get_resref(root, "Grass_TexName").unwrap_or_default(),
            grass_density: get_f32(root, "Grass_Density").unwrap_or(0.0),
            grass_size: get_f32(root, "Grass_QuadSize").unwrap_or(0.0),
            grass_prob_ll: get_f32(root, "Grass_Prob_LL").unwrap_or(0.0),
            grass_prob_lr: get_f32(root, "Grass_Prob_LR").unwrap_or(0.0),
            grass_prob_ul: get_f32(root, "Grass_Prob_UL").unwrap_or(0.0),
            grass_prob_ur: get_f32(root, "Grass_Prob_UR").unwrap_or(0.0),
            fog_enabled: get_bool(root, "SunFogOn").unwrap_or(false),
            fog_near: get_f32(root, "SunFogNear").unwrap_or(FOG_RANGE_ABSENT),
            fog_far: get_f32(root, "SunFogFar").unwrap_or(FOG_RANGE_ABSENT),
            shadows: get_bool(root, "SunShadows").unwrap_or(false),
            shadow_opacity: get_u8(root, "ShadowOpacity").unwrap_or(0),
            wind_power: get_i32(root, "WindPower").unwrap_or(0),
            unescapable: get_bool(root, "Unescapable").unwrap_or(false),
            disable_transit: get_bool(root, "DisableTransit").unwrap_or(false),
            stealth_xp: get_bool(root, "StealthXPEnabled").unwrap_or(false),
            stealth_xp_loss: get_u32(root, "StealthXPLoss").unwrap_or(0),
            stealth_xp_max,
            // A chained default, not an independent one: the engine's read
            // falls back to whatever `StealthXPMax` just resolved to. A plain
            // zero here starts an area with no stealth budget where the engine
            // would start it with the full one.
            //
            // Not clamped to the max afterward, though the engine does clamp.
            // That happens after the read and is resolution rather than the
            // file's own content, and this view projects the file.
            stealth_xp_current: get_u32(root, "StealthXPCurrent").unwrap_or(stealth_xp_max),
            on_enter: get_resref(root, "OnEnter").unwrap_or_default(),
            on_exit: get_resref(root, "OnExit").unwrap_or_default(),
            on_heartbeat: get_resref(root, "OnHeartbeat").unwrap_or_default(),
            on_user_defined: get_resref(root, "OnUserDefined").unwrap_or_default(),
            flags: get_u32(root, "Flags").unwrap_or(0),
            loadscreen_id: get_u16(root, "LoadScreenID").unwrap_or(0),
            chance_rain: get_i32(root, "ChanceRain").unwrap_or(0),
            chance_snow: get_i32(root, "ChanceSnow").unwrap_or(0),
            chance_lightning: get_i32(root, "ChanceLightning").unwrap_or(0),
            chance_fog: get_i32(root, "ChanceFog").unwrap_or(0),
            mod_spot_check: get_i32(root, "ModSpotCheck").unwrap_or(0),
            mod_listen_check: get_i32(root, "ModListenCheck").unwrap_or(0),
            moon_ambient_color: get_u32(root, "MoonAmbientColor").unwrap_or(0),
            moon_diffuse_color: get_u32(root, "MoonDiffuseColor").unwrap_or(0),
            moon_fog_enabled: get_bool(root, "MoonFogOn").unwrap_or(false),
            moon_fog_near: get_f32(root, "MoonFogNear").unwrap_or(FOG_RANGE_ABSENT),
            moon_fog_far: get_f32(root, "MoonFogFar").unwrap_or(FOG_RANGE_ABSENT),
            moon_fog_color: get_u32(root, "MoonFogColor").unwrap_or(0),
            moon_shadows: get_bool(root, "MoonShadows").unwrap_or(false),
            sun_ambient_color: get_u32(root, "SunAmbientColor").unwrap_or(0),
            sun_diffuse_color: get_u32(root, "SunDiffuseColor").unwrap_or(0),
            dynamic_ambient_color: get_u32(root, "DynAmbientColor").unwrap_or(0),
            sun_fog_color: get_u32(root, "SunFogColor").unwrap_or(0),
            grass_ambient_color: get_u32(root, "Grass_Ambient").unwrap_or(0),
            grass_diffuse_color: get_u32(root, "Grass_Diffuse").unwrap_or(0),
            grass_emissive_color: get_u32(root, "Grass_Emissive").unwrap_or(0),
            dirty_argb_one: get_i32(root, "DirtyARGBOne").unwrap_or(0),
            dirty_size_one: get_i32(root, "DirtySizeOne").unwrap_or(0),
            dirty_formula_one: get_i32(root, "DirtyFormulaOne").unwrap_or(0),
            dirty_func_one: get_i32(root, "DirtyFuncOne").unwrap_or(0),
            dirty_argb_two: get_i32(root, "DirtyARGBTwo").unwrap_or(0),
            dirty_size_two: get_i32(root, "DirtySizeTwo").unwrap_or(0),
            dirty_formula_two: get_i32(root, "DirtyFormulaTwo").unwrap_or(0),
            dirty_func_two: get_i32(root, "DirtyFuncTwo").unwrap_or(0),
            dirty_argb_three: get_i32(root, "DirtyARGBThree").unwrap_or(0),
            dirty_size_three: get_i32(root, "DirtySizeThree").unwrap_or(0),
            dirty_formula_three: get_i32(root, "DirtyFormulaThre").unwrap_or(0),
            dirty_func_three: get_i32(root, "DirtyFuncThree").unwrap_or(0),
            is_night: get_bool(root, "IsNight").unwrap_or(false),
            lighting_scheme: get_u8(root, "LightingScheme").unwrap_or(0),
            day_night_cycle: get_u8(root, "DayNightCycle").unwrap_or(0),
            no_rest: get_bool(root, "NoRest").unwrap_or(false),
            no_hang_back: get_bool(root, "NoHangBack").unwrap_or(false),
            player_only: get_bool(root, "PlayerOnly").unwrap_or(false),
            player_vs_player: get_u8(root, "PlayerVsPlayer").unwrap_or(0),
            trans_pending: get_u8(root, "TransPending").unwrap_or(0),
            trans_pend_next_id: get_u8(root, "TransPendNextID").unwrap_or(0),
            trans_pend_curr_id: get_u8(root, "TransPendCurrID").unwrap_or(0),
            map,
            rooms,
            expansion_list,
            mini_game,
        })
    }

    /// Converts this typed ARE value into a GFF container.
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);

        upsert_field(&mut root, gff_label!("ID"), GffValue::Int32(self.unused_id));
        upsert_field(
            &mut root,
            gff_label!("Creator_ID"),
            GffValue::Int32(self.creator_id),
        );
        upsert_field(
            &mut root,
            gff_label!("Version"),
            GffValue::UInt32(self.version),
        );
        upsert_field(
            &mut root,
            gff_label!("Tag"),
            GffValue::String(self.tag.clone()),
        );
        upsert_field(
            &mut root,
            gff_label!("Name"),
            GffValue::LocalizedString(self.name.clone()),
        );
        upsert_field(
            &mut root,
            gff_label!("Comments"),
            GffValue::String(self.comment.clone()),
        );
        upsert_field(
            &mut root,
            gff_label!("AlphaTest"),
            GffValue::Single(self.alpha_test),
        );
        upsert_field(
            &mut root,
            gff_label!("CameraStyle"),
            GffValue::Int32(self.camera_style),
        );
        upsert_field(
            &mut root,
            gff_label!("DefaultEnvMap"),
            GffValue::ResRef(self.default_envmap),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            gff_label!("RestrictMode"),
            GffValue::UInt8(self.restrict_mode),
        );
        upsert_field(
            &mut root,
            gff_label!("Grass_TexName"),
            GffValue::ResRef(self.grass_texture),
        );
        upsert_field(
            &mut root,
            gff_label!("Grass_Density"),
            GffValue::Single(self.grass_density),
        );
        upsert_field(
            &mut root,
            gff_label!("Grass_QuadSize"),
            GffValue::Single(self.grass_size),
        );
        upsert_field(
            &mut root,
            gff_label!("Grass_Prob_LL"),
            GffValue::Single(self.grass_prob_ll),
        );
        upsert_field(
            &mut root,
            gff_label!("Grass_Prob_LR"),
            GffValue::Single(self.grass_prob_lr),
        );
        upsert_field(
            &mut root,
            gff_label!("Grass_Prob_UL"),
            GffValue::Single(self.grass_prob_ul),
        );
        upsert_field(
            &mut root,
            gff_label!("Grass_Prob_UR"),
            GffValue::Single(self.grass_prob_ur),
        );
        upsert_field(
            &mut root,
            gff_label!("SunFogOn"),
            GffValue::UInt8(u8::from(self.fog_enabled)),
        );
        upsert_field(
            &mut root,
            gff_label!("SunFogNear"),
            GffValue::Single(self.fog_near),
        );
        upsert_field(
            &mut root,
            gff_label!("SunFogFar"),
            GffValue::Single(self.fog_far),
        );
        upsert_field(
            &mut root,
            gff_label!("SunShadows"),
            GffValue::UInt8(u8::from(self.shadows)),
        );
        upsert_field(
            &mut root,
            gff_label!("ShadowOpacity"),
            GffValue::UInt8(self.shadow_opacity),
        );
        upsert_field(
            &mut root,
            gff_label!("WindPower"),
            GffValue::Int32(self.wind_power),
        );
        upsert_field(
            &mut root,
            gff_label!("Unescapable"),
            GffValue::UInt8(u8::from(self.unescapable)),
        );
        upsert_field(
            &mut root,
            gff_label!("DisableTransit"),
            GffValue::UInt8(u8::from(self.disable_transit)),
        );
        upsert_field(
            &mut root,
            gff_label!("StealthXPEnabled"),
            GffValue::UInt8(u8::from(self.stealth_xp)),
        );
        upsert_field(
            &mut root,
            gff_label!("StealthXPLoss"),
            GffValue::UInt32(self.stealth_xp_loss),
        );
        upsert_field(
            &mut root,
            gff_label!("StealthXPMax"),
            GffValue::UInt32(self.stealth_xp_max),
        );
        upsert_unless_matching(
            &mut root,
            Self::schema(),
            gff_label!("StealthXPCurrent"),
            GffValue::UInt32(self.stealth_xp_current),
            &GffValue::UInt32(self.stealth_xp_max),
        );
        upsert_field(
            &mut root,
            gff_label!("OnEnter"),
            GffValue::ResRef(self.on_enter),
        );
        upsert_field(
            &mut root,
            gff_label!("OnExit"),
            GffValue::ResRef(self.on_exit),
        );
        upsert_field(
            &mut root,
            gff_label!("OnHeartbeat"),
            GffValue::ResRef(self.on_heartbeat),
        );
        upsert_field(
            &mut root,
            gff_label!("OnUserDefined"),
            GffValue::ResRef(self.on_user_defined),
        );
        upsert_field(&mut root, gff_label!("Flags"), GffValue::UInt32(self.flags));
        upsert_field(
            &mut root,
            gff_label!("LoadScreenID"),
            GffValue::UInt16(self.loadscreen_id),
        );
        upsert_field(
            &mut root,
            gff_label!("ChanceRain"),
            GffValue::Int32(self.chance_rain),
        );
        upsert_field(
            &mut root,
            gff_label!("ChanceSnow"),
            GffValue::Int32(self.chance_snow),
        );
        upsert_field(
            &mut root,
            gff_label!("ChanceLightning"),
            GffValue::Int32(self.chance_lightning),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            gff_label!("ChanceFog"),
            GffValue::Int32(self.chance_fog),
        );
        upsert_field(
            &mut root,
            gff_label!("ModSpotCheck"),
            GffValue::Int32(self.mod_spot_check),
        );
        upsert_field(
            &mut root,
            gff_label!("ModListenCheck"),
            GffValue::Int32(self.mod_listen_check),
        );
        upsert_field(
            &mut root,
            gff_label!("MoonAmbientColor"),
            GffValue::UInt32(self.moon_ambient_color),
        );
        upsert_field(
            &mut root,
            gff_label!("MoonDiffuseColor"),
            GffValue::UInt32(self.moon_diffuse_color),
        );
        upsert_field(
            &mut root,
            gff_label!("MoonFogOn"),
            GffValue::UInt8(u8::from(self.moon_fog_enabled)),
        );
        upsert_field(
            &mut root,
            gff_label!("MoonFogNear"),
            GffValue::Single(self.moon_fog_near),
        );
        upsert_field(
            &mut root,
            gff_label!("MoonFogFar"),
            GffValue::Single(self.moon_fog_far),
        );
        upsert_field(
            &mut root,
            gff_label!("MoonFogColor"),
            GffValue::UInt32(self.moon_fog_color),
        );
        upsert_field(
            &mut root,
            gff_label!("MoonShadows"),
            GffValue::UInt8(u8::from(self.moon_shadows)),
        );
        upsert_field(
            &mut root,
            gff_label!("SunAmbientColor"),
            GffValue::UInt32(self.sun_ambient_color),
        );
        upsert_field(
            &mut root,
            gff_label!("SunDiffuseColor"),
            GffValue::UInt32(self.sun_diffuse_color),
        );
        upsert_field(
            &mut root,
            gff_label!("DynAmbientColor"),
            GffValue::UInt32(self.dynamic_ambient_color),
        );
        upsert_field(
            &mut root,
            gff_label!("SunFogColor"),
            GffValue::UInt32(self.sun_fog_color),
        );
        upsert_field(
            &mut root,
            gff_label!("Grass_Ambient"),
            GffValue::UInt32(self.grass_ambient_color),
        );
        upsert_field(
            &mut root,
            gff_label!("Grass_Diffuse"),
            GffValue::UInt32(self.grass_diffuse_color),
        );
        upsert_field(
            &mut root,
            gff_label!("Grass_Emissive"),
            GffValue::UInt32(self.grass_emissive_color),
        );
        upsert_field(
            &mut root,
            gff_label!("DirtyARGBOne"),
            GffValue::Int32(self.dirty_argb_one),
        );
        upsert_field(
            &mut root,
            gff_label!("DirtySizeOne"),
            GffValue::Int32(self.dirty_size_one),
        );
        upsert_field(
            &mut root,
            gff_label!("DirtyFormulaOne"),
            GffValue::Int32(self.dirty_formula_one),
        );
        upsert_field(
            &mut root,
            gff_label!("DirtyFuncOne"),
            GffValue::Int32(self.dirty_func_one),
        );
        upsert_field(
            &mut root,
            gff_label!("DirtyARGBTwo"),
            GffValue::Int32(self.dirty_argb_two),
        );
        upsert_field(
            &mut root,
            gff_label!("DirtySizeTwo"),
            GffValue::Int32(self.dirty_size_two),
        );
        upsert_field(
            &mut root,
            gff_label!("DirtyFormulaTwo"),
            GffValue::Int32(self.dirty_formula_two),
        );
        upsert_field(
            &mut root,
            gff_label!("DirtyFuncTwo"),
            GffValue::Int32(self.dirty_func_two),
        );
        upsert_field(
            &mut root,
            gff_label!("DirtyARGBThree"),
            GffValue::Int32(self.dirty_argb_three),
        );
        upsert_field(
            &mut root,
            gff_label!("DirtySizeThree"),
            GffValue::Int32(self.dirty_size_three),
        );
        upsert_field(
            &mut root,
            gff_label!("DirtyFormulaThre"),
            GffValue::Int32(self.dirty_formula_three),
        );
        upsert_field(
            &mut root,
            gff_label!("DirtyFuncThree"),
            GffValue::Int32(self.dirty_func_three),
        );
        upsert_field(
            &mut root,
            gff_label!("IsNight"),
            GffValue::UInt8(u8::from(self.is_night)),
        );
        upsert_field(
            &mut root,
            gff_label!("LightingScheme"),
            GffValue::UInt8(self.lighting_scheme),
        );
        upsert_field(
            &mut root,
            gff_label!("DayNightCycle"),
            GffValue::UInt8(self.day_night_cycle),
        );
        upsert_field(
            &mut root,
            gff_label!("NoRest"),
            GffValue::UInt8(u8::from(self.no_rest)),
        );
        upsert_field(
            &mut root,
            gff_label!("NoHangBack"),
            GffValue::UInt8(u8::from(self.no_hang_back)),
        );
        upsert_field(
            &mut root,
            gff_label!("PlayerOnly"),
            GffValue::UInt8(u8::from(self.player_only)),
        );
        upsert_field(
            &mut root,
            gff_label!("PlayerVsPlayer"),
            GffValue::UInt8(self.player_vs_player),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            gff_label!("TransPending"),
            GffValue::UInt8(self.trans_pending),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            gff_label!("TransPendNextID"),
            GffValue::UInt8(self.trans_pend_next_id),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            gff_label!("TransPendCurrID"),
            GffValue::UInt8(self.trans_pend_curr_id),
        );

        let map_struct = self.map.to_struct();
        upsert_field(
            &mut root,
            gff_label!("Map"),
            GffValue::Struct(Box::new(map_struct)),
        );

        let room_structs = self
            .rooms
            .iter()
            .map(AreRoom::to_struct)
            .collect::<Vec<GffStruct>>();
        upsert_field(&mut root, gff_label!("Rooms"), GffValue::List(room_structs));
        let expansion_structs = self
            .expansion_list
            .iter()
            .map(AreExpansionEntry::to_struct)
            .collect::<Vec<GffStruct>>();
        upsert_field(
            &mut root,
            gff_label!("Expansion_List"),
            GffValue::List(expansion_structs),
        );

        if let Some(mg) = &self.mini_game {
            upsert_field(
                &mut root,
                gff_label!("MiniGame"),
                GffValue::Struct(Box::new(mg.to_struct())),
            );
        }

        Gff::new(*b"ARE ", root)
    }
}

/// Typed view over the ARE `Map` nested struct.
#[derive(Debug, Clone, PartialEq)]
pub struct AreMap {
    /// Map north-axis selection (`NorthAxis`).
    pub north_axis: i32,
    /// Map zoom level (`MapZoom`).
    pub map_zoom: i32,
    /// Horizontal map resolution (`MapResX`).
    pub map_res_x: i32,
    /// UI map point 1 (`MapPt1X`, `MapPt1Y`).
    pub map_point_1: [f32; 2],
    /// UI map point 2 (`MapPt2X`, `MapPt2Y`).
    pub map_point_2: [f32; 2],
    /// World point 1 (`WorldPt1X`, `WorldPt1Y`).
    pub world_point_1: [f32; 2],
    /// World point 2 (`WorldPt2X`, `WorldPt2Y`).
    pub world_point_2: [f32; 2],
}

impl Default for AreMap {
    fn default() -> Self {
        Self {
            north_axis: 0,
            map_zoom: 0,
            map_res_x: 0,
            map_point_1: [0.0, 0.0],
            map_point_2: [0.0, 0.0],
            world_point_1: [0.0, 0.0],
            world_point_2: [0.0, 0.0],
        }
    }
}

impl AreMap {
    fn from_struct(structure: &GffStruct) -> Self {
        Self {
            north_axis: get_i32(structure, "NorthAxis").unwrap_or(0),
            // are.md: the map evaluates a default scaling scalar of 1, not 0.
            // Never checked until the defaults guard learned to descend, since
            // this field exists only inside the Map struct.
            map_zoom: get_i32(structure, "MapZoom").unwrap_or(1),
            map_res_x: get_i32(structure, "MapResX").unwrap_or(0),
            map_point_1: [
                get_map_point_f32(structure, "MapPt1X").unwrap_or(0.0),
                get_map_point_f32(structure, "MapPt1Y").unwrap_or(0.0),
            ],
            map_point_2: [
                get_map_point_f32(structure, "MapPt2X").unwrap_or(0.0),
                get_map_point_f32(structure, "MapPt2Y").unwrap_or(0.0),
            ],
            world_point_1: [
                get_f32(structure, "WorldPt1X").unwrap_or(0.0),
                get_f32(structure, "WorldPt1Y").unwrap_or(0.0),
            ],
            world_point_2: [
                get_f32(structure, "WorldPt2X").unwrap_or(0.0),
                get_f32(structure, "WorldPt2Y").unwrap_or(0.0),
            ],
        }
    }

    fn to_struct(&self) -> GffStruct {
        let mut structure = GffStruct::new(0);
        upsert_field(
            &mut structure,
            gff_label!("NorthAxis"),
            GffValue::Int32(self.north_axis),
        );
        upsert_field(
            &mut structure,
            gff_label!("MapZoom"),
            GffValue::Int32(self.map_zoom),
        );
        upsert_field(
            &mut structure,
            gff_label!("MapResX"),
            GffValue::Int32(self.map_res_x),
        );
        upsert_field(
            &mut structure,
            gff_label!("MapPt1X"),
            GffValue::Single(self.map_point_1[0]),
        );
        upsert_field(
            &mut structure,
            gff_label!("MapPt1Y"),
            GffValue::Single(self.map_point_1[1]),
        );
        upsert_field(
            &mut structure,
            gff_label!("MapPt2X"),
            GffValue::Single(self.map_point_2[0]),
        );
        upsert_field(
            &mut structure,
            gff_label!("MapPt2Y"),
            GffValue::Single(self.map_point_2[1]),
        );
        upsert_field(
            &mut structure,
            gff_label!("WorldPt1X"),
            GffValue::Single(self.world_point_1[0]),
        );
        upsert_field(
            &mut structure,
            gff_label!("WorldPt1Y"),
            GffValue::Single(self.world_point_1[1]),
        );
        upsert_field(
            &mut structure,
            gff_label!("WorldPt2X"),
            GffValue::Single(self.world_point_2[0]),
        );
        upsert_field(
            &mut structure,
            gff_label!("WorldPt2Y"),
            GffValue::Single(self.world_point_2[1]),
        );
        structure
    }
}

/// Typed view over one ARE room entry in the `Rooms` list.
#[derive(Debug, Clone, PartialEq)]
pub struct AreRoom {
    /// Room name (`RoomName`).
    pub room_name: String,
    /// Ambient scale (`AmbientScale`).
    pub ambient_scale: f32,
    /// Environment audio ID (`EnvAudio`).
    pub env_audio: i32,
    /// Force-rating value (`ForceRating`, K2).
    pub force_rating: i32,
    /// Weather-disable flag (`DisableWeather`, K2).
    pub disable_weather: bool,
    /// Per-room part sound definitions (`PartSounds` list).
    pub part_sounds: Vec<ArePartSound>,
}

impl AreRoom {
    fn from_struct(structure: &GffStruct) -> Result<Self, AreError> {
        let part_sounds = match structure.field("PartSounds") {
            Some(GffValue::List(part_sound_structs)) => part_sound_structs
                .iter()
                .map(ArePartSound::from_struct)
                .collect::<Result<Vec<_>, _>>()?,
            _ => Vec::new(),
        };

        Ok(Self {
            room_name: get_string(structure, "RoomName").unwrap_or_default(),
            ambient_scale: get_f32(structure, "AmbientScale").unwrap_or(0.0),
            env_audio: get_i32(structure, "EnvAudio").unwrap_or(0),
            force_rating: get_i32(structure, "ForceRating").unwrap_or(0),
            disable_weather: get_bool(structure, "DisableWeather").unwrap_or(false),
            part_sounds,
        })
    }

    fn to_struct(&self) -> GffStruct {
        let mut structure = GffStruct::new(0);
        upsert_field(
            &mut structure,
            gff_label!("RoomName"),
            GffValue::String(self.room_name.clone()),
        );
        upsert_field(
            &mut structure,
            gff_label!("AmbientScale"),
            GffValue::Single(self.ambient_scale),
        );
        upsert_field(
            &mut structure,
            gff_label!("EnvAudio"),
            GffValue::Int32(self.env_audio),
        );
        upsert_field(
            &mut structure,
            gff_label!("ForceRating"),
            GffValue::Int32(self.force_rating),
        );
        upsert_field(
            &mut structure,
            gff_label!("DisableWeather"),
            GffValue::UInt8(u8::from(self.disable_weather)),
        );
        let part_sound_structs = self
            .part_sounds
            .iter()
            .map(ArePartSound::to_struct)
            .collect::<Vec<GffStruct>>();
        upsert_field(
            &mut structure,
            gff_label!("PartSounds"),
            GffValue::List(part_sound_structs),
        );
        structure
    }
}

/// Typed view over one ARE expansion-list entry.
#[derive(Debug, Clone, PartialEq)]
pub struct AreExpansionEntry {
    /// Localized expansion name (`Expansion_Name`).
    pub expansion_name: GffLocalizedString,
    /// Expansion identifier (`Expansion_ID`).
    pub expansion_id: i32,
}

impl AreExpansionEntry {
    fn from_struct(structure: &GffStruct) -> Result<Self, AreError> {
        let expansion_name = match structure.field("Expansion_Name") {
            Some(GffValue::LocalizedString(value)) => value.clone(),
            _ => GffLocalizedString::new(StrRef::invalid()),
        };

        Ok(Self {
            expansion_name,
            expansion_id: get_i32(structure, "Expansion_ID").unwrap_or(0),
        })
    }

    fn to_struct(&self) -> GffStruct {
        let mut structure = GffStruct::new(0);
        upsert_field(
            &mut structure,
            gff_label!("Expansion_Name"),
            GffValue::LocalizedString(self.expansion_name.clone()),
        );
        upsert_field(
            &mut structure,
            gff_label!("Expansion_ID"),
            GffValue::Int32(self.expansion_id),
        );
        structure
    }
}

/// Typed view over one room part-sound entry (`Rooms[].PartSounds[]`).
#[derive(Debug, Clone, PartialEq)]
pub struct ArePartSound {
    /// Looping flag (`Looping`).
    pub looping: bool,
    /// Model part identifier (`ModelPart`).
    pub model_part: String,
    /// Optional omen event token (`OmenEvent`).
    pub omen_event: String,
    /// Sound resref (`Sound`).
    pub sound: ResRef,
}

impl ArePartSound {
    fn from_struct(structure: &GffStruct) -> Result<Self, AreError> {
        let looping = match structure.field("Looping") {
            Some(GffValue::UInt8(value)) => *value != 0,
            Some(GffValue::Int8(value)) => *value != 0,
            Some(GffValue::UInt16(value)) => *value != 0,
            Some(GffValue::Int16(value)) => *value != 0,
            Some(GffValue::UInt32(value)) => *value != 0,
            Some(GffValue::Int32(value)) => *value != 0,
            Some(_) => {
                return Err(AreError::TypeMismatch {
                    field: "Rooms[].PartSounds[].Looping",
                    expected: "numeric bool",
                });
            }
            None => false,
        };

        Ok(Self {
            looping,
            model_part: get_string(structure, "ModelPart").unwrap_or_default(),
            omen_event: get_string(structure, "OmenEvent").unwrap_or_default(),
            sound: get_resref(structure, "Sound").unwrap_or_default(),
        })
    }

    fn to_struct(&self) -> GffStruct {
        let mut structure = GffStruct::new(0);
        upsert_field(
            &mut structure,
            gff_label!("Looping"),
            GffValue::UInt8(u8::from(self.looping)),
        );
        upsert_field(
            &mut structure,
            gff_label!("ModelPart"),
            GffValue::String(self.model_part.clone()),
        );
        upsert_field(
            &mut structure,
            gff_label!("OmenEvent"),
            GffValue::String(self.omen_event.clone()),
        );
        upsert_field(
            &mut structure,
            gff_label!("Sound"),
            GffValue::ResRef(self.sound),
        );
        structure
    }
}

/// Errors produced while reading or writing typed ARE data.
#[derive(Debug, Error)]
pub enum AreError {
    /// Source file type is not supported by this parser.
    #[error("unsupported ARE file type: {0:?}")]
    UnsupportedFileType([u8; 4]),
    /// A required container field had an unexpected runtime type.
    #[error("ARE field `{field}` has incompatible type (expected {expected})")]
    TypeMismatch {
        /// Field label where mismatch occurred.
        field: &'static str,
        /// Expected runtime value kind.
        expected: &'static str,
    },
    /// Underlying GFF parser/writer error.
    #[error(transparent)]
    Gff(#[from] GffBinaryError),
}

/// Reads typed ARE data from a reader at the current stream position.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_are<R: Read>(reader: &mut R) -> Result<Are, AreError> {
    let gff = read_gff(reader)?;
    Are::from_gff(&gff)
}

/// Reads typed ARE data directly from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_are_from_bytes(bytes: &[u8]) -> Result<Are, AreError> {
    let gff = read_gff_from_bytes(bytes)?;
    Are::from_gff(&gff)
}

/// Writes typed ARE data to an output writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, are))
)]
pub fn write_are<W: Write>(writer: &mut W, are: &Are) -> Result<(), AreError> {
    let gff = are.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Serializes typed ARE data into a byte vector.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(are)))]
pub fn write_are_to_vec(are: &Are) -> Result<Vec<u8>, AreError> {
    let mut cursor = Cursor::new(Vec::new());
    write_are(&mut cursor, are)?;
    Ok(cursor.into_inner())
}

fn get_map_point_f32(structure: &GffStruct, label: &str) -> Option<f32> {
    match structure.field(label) {
        Some(GffValue::Single(value)) => Some(*value),
        // Intentional precision loss: GFF fields may store coordinates as
        // Double/Int32/UInt32 but map points are always f32 in practice.
        #[allow(clippy::cast_possible_truncation, clippy::as_conversions)]
        Some(GffValue::Double(value)) => Some(*value as f32),
        #[allow(clippy::cast_precision_loss, clippy::as_conversions)]
        Some(GffValue::Int32(value)) => Some(*value as f32),
        #[allow(clippy::cast_precision_loss, clippy::as_conversions)]
        Some(GffValue::UInt32(value)) => Some(*value as f32),
        Some(GffValue::Int16(value)) => Some(f32::from(*value)),
        Some(GffValue::UInt16(value)) => Some(f32::from(*value)),
        Some(GffValue::Int8(value)) => Some(f32::from(*value)),
        Some(GffValue::UInt8(value)) => Some(f32::from(*value)),
        _ => None,
    }
}

/// ARE `Rooms` list entry child schema.
static ROOMS_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "PartSounds",
        expected_type: GffType::List,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("are.md: the PartSounds loop processes every index regardless, and each entry field is an unconditional default with no per-entry presence gate"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "RoomName",
        expected_type: GffType::String,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::Text(""),
            DocCitation::new("are.md: an unconditional literal default at the read site, no presence check"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "EnvAudio",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::Int32(0),
            DocCitation::new("are.md: an unconditional literal default at the read site, no presence check"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "AmbientScale",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::Single(0.0),
            DocCitation::new("are.md: an unconditional literal default at the read site, no presence check"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ForceRating",
        expected_type: GffType::Int32,
        life: FieldLife::ReadOnlyDead(
            "are.md: neither field-name string exists anywhere in swkotor.exe, confirmed by a binary-wide search; toolset-only in this build",
        ),
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("are.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "DisableWeather",
        expected_type: GffType::UInt8,
        life: FieldLife::ReadOnlyDead(
            "are.md: neither field-name string exists anywhere in swkotor.exe, confirmed by a binary-wide search; toolset-only in this build",
        ),
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("are.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

/// ARE `Map` struct child schema.
static MAP_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "MapResX",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("are.md: MapResX reads an unconditional literal 0, and that same 0 is then tested as a gating sentinel; if it holds, NorthAxis/MapPt*/WorldPt* are never read at all")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "NorthAxis",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "MapZoom",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Int32(1), DocCitation::new("are.md: MapZoom evaluates to a default scaling scalar of 1, not 0")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "MapPt1X",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("are.md: resolves to 0 either way the type check goes; only reached when MapResX is nonzero")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "MapPt1Y",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("are.md: resolves to 0 either way the type check goes; only reached when MapResX is nonzero")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "MapPt2X",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("are.md: resolves to 0 either way the type check goes; only reached when MapResX is nonzero")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "MapPt2Y",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("are.md: resolves to 0 either way the type check goes; only reached when MapResX is nonzero")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "WorldPt1X",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("are.md: resolves to 0 either way the type check goes; only reached when MapResX is nonzero")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "WorldPt1Y",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("are.md: resolves to 0 either way the type check goes; only reached when MapResX is nonzero")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "WorldPt2X",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("are.md: resolves to 0 either way the type check goes; only reached when MapResX is nonzero")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "WorldPt2Y",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("are.md: resolves to 0 either way the type check goes; only reached when MapResX is nonzero")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

/// ARE `Expansion_List` entry child schema.
static EXPANSION_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Expansion_Name",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::EmptyLocalizedString,
            DocCitation::new(
                "are.md: an unconditional literal default at the read site, no presence check",
            ),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Expansion_ID",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::Int32(0),
            DocCitation::new(
                "are.md: an unconditional literal default at the read site, no presence check",
            ),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

impl GffSchema for Are {
    fn schema() -> &'static [FieldSchema] {
        static SCHEMA: &[FieldSchema] = &[
            // ===== Identity =====
            FieldSchema {
                label: "ID",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Creator_ID",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Version",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Comments",
                expected_type: GffType::String,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Name",
                expected_type: GffType::LocalizedString,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::EmptyLocalizedString, DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Tag",
                expected_type: GffType::String,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("are.md: an empty-string default, then lowercased through SetTag either way")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // ===== Scripts (4) =====
            FieldSchema {
                label: "OnHeartbeat",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnUserDefined",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnEnter",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnExit",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // ===== Flags & mode =====
            FieldSchema {
                label: "Flags",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "CameraStyle",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DefaultEnvMap",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Unescapable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("are.md: one of the few Are fields that carries over a constructed value rather than stamping a fresh literal; identical to 0/false in practice since LoadAreaHeader runs once, immediately after construction")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "RestrictMode",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("are.md: RestrictMode follows the carry-over mechanism and the constructor zero-initializes it before LoadAreaHeader's single pass runs")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 1057,
            }),
            },
            // ===== Weather (5) =====
            FieldSchema {
                label: "ChanceRain",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: Some(FieldConstraint::RangeInt(0, 100)),
                omit_at_default: None,
            },
            FieldSchema {
                label: "ChanceSnow",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: Some(FieldConstraint::RangeInt(0, 100)),
                omit_at_default: None,
            },
            FieldSchema {
                label: "ChanceLightning",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: Some(FieldConstraint::RangeInt(0, 100)),
                omit_at_default: None,
            },
            FieldSchema {
                label: "WindPower",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: Some(FieldConstraint::RangeInt(0, 2)),
                omit_at_default: None,
            },
            FieldSchema {
                label: "ChanceFog",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 1057,
            }),
            },
            // ===== Lighting (20) =====
            FieldSchema {
                label: "MoonAmbientColor",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "MoonDiffuseColor",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "MoonFogColor",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "SunAmbientColor",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "SunDiffuseColor",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "SunFogColor",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DynAmbientColor",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "MoonFogNear",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Single(10000.0), DocCitation::new("are.md: fog ranges default to an immense 10000.0, clamped to >= 0.0")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "MoonFogFar",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Single(10000.0), DocCitation::new("are.md: fog ranges default to an immense 10000.0, clamped to >= 0.0")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "SunFogNear",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Single(10000.0), DocCitation::new("are.md: fog ranges default to an immense 10000.0, clamped to >= 0.0")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "SunFogFar",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Single(10000.0), DocCitation::new("are.md: fog ranges default to an immense 10000.0, clamped to >= 0.0")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "MoonFogOn",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "SunFogOn",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "MoonShadows",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "SunShadows",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DayNightCycle",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("are.md: the constructor sets 1 but the read stamps a hardcoded literal 0, so an area missing this loads with the cycle off; the constructor default is never reachable through this load path")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "IsNight",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ShadowOpacity",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "LightingScheme",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "NoRest",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("are.md: one of the few Are fields that carries over a constructed value rather than stamping a fresh literal; identical to 0/false in practice since LoadAreaHeader runs once, immediately after construction")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // ===== Skill modifiers (2) =====
            FieldSchema {
                label: "ModSpotCheck",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ModListenCheck",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // ===== Grass (10) =====
            FieldSchema {
                label: "Grass_Diffuse",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Grass_Ambient",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Grass_Density",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Grass_QuadSize",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Grass_TexName",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                // are.md gives the "grass" substitution as firing when the resolved
                // value is empty or invalid, which never consults presence, so it
                // is resolution rather than a read fallback. The read's own
                // default is not documented.
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Grass_Prob_LL",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Grass_Prob_LR",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Grass_Prob_UL",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Grass_Prob_UR",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "AlphaTest",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Single(0.2), DocCitation::new("are.md: AlphaTest defaults to 0.2, not the 0.0 older tools assume")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // ===== Stealth / transition (save-state) (7) =====
            FieldSchema {
                label: "StealthXPMax",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "StealthXPCurrent",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("are.md: StealthXPCurrent's own read chains off StealthXPMax rather than its own prior value, so no literal describes the absent case"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::Matches("StealthXPMax"),
                files: 1057,
            }),
            },
            FieldSchema {
                label: "StealthXPLoss",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt32(0), DocCitation::new("are.md: one of the few Are fields that carries over a constructed value rather than stamping a fresh literal; identical to 0/false in practice since LoadAreaHeader runs once, immediately after construction")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "StealthXPEnabled",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("are.md: one of the few Are fields that carries over a constructed value rather than stamping a fresh literal; identical to 0/false in practice since LoadAreaHeader runs once, immediately after construction")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "TransPending",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("are.md: one of the few Are fields that carries over a constructed value rather than stamping a fresh literal; identical to 0/false in practice since LoadAreaHeader runs once, immediately after construction")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 1057,
            }),
            },
            FieldSchema {
                label: "TransPendNextID",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("are.md: one of the few Are fields that carries over a constructed value rather than stamping a fresh literal; identical to 0/false in practice since LoadAreaHeader runs once, immediately after construction")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 1057,
            }),
            },
            FieldSchema {
                label: "TransPendCurrID",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("are.md: one of the few Are fields that carries over a constructed value rather than stamping a fresh literal; identical to 0/false in practice since LoadAreaHeader runs once, immediately after construction")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 1057,
            }),
            },
            // ===== Other =====
            FieldSchema {
                label: "LoadScreenID",
                expected_type: GffType::UInt16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt16(0), DocCitation::new("are.md: an unconditional literal default at the read site, no presence check")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // ===== Lists (2) + Structs (2) =====
            FieldSchema {
                label: "Rooms",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: Some(ROOMS_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Expansion_List",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: Some(EXPANSION_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Map",
                expected_type: GffType::Struct,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: Some(MAP_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "MiniGame",
                expected_type: GffType::Struct,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("minigame_deep_dive.md: the MiniGame struct configures an optional subsystem gated on its own Type field, so an omitted struct builds no minigame rather than resolving a value"), ReaderSubstitute::NotDerived),
                children: Some(minigame::MINI_GAME_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            // ===== Toolset / K2 / NWN fields =====
            FieldSchema {
                label: "DisableTransit",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
            "are.md: ARE-005 records DisableTransit, NoHangBack and PlayerVsPlayer as toolset fields the K1 engine never reads",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("are.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "NoHangBack",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
            "are.md: ARE-005 records DisableTransit, NoHangBack and PlayerVsPlayer as toolset fields the K1 engine never reads",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("are.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "PlayerOnly",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "PlayerVsPlayer",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
            "are.md: ARE-005 records DisableTransit, NoHangBack and PlayerVsPlayer as toolset fields the K1 engine never reads",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("are.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Grass_Emissive",
                expected_type: GffType::UInt32,
                life: FieldLife::ReadOnlyDead(
            "are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("are.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // ===== Dirty overlays (12) =====
            FieldSchema {
                label: "DirtyARGBOne",
                expected_type: GffType::Int32,
                life: FieldLife::ReadOnlyDead(
            "are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("are.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DirtySizeOne",
                expected_type: GffType::Int32,
                life: FieldLife::ReadOnlyDead(
            "are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("are.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DirtyFormulaOne",
                expected_type: GffType::Int32,
                life: FieldLife::ReadOnlyDead(
            "are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("are.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DirtyFuncOne",
                expected_type: GffType::Int32,
                life: FieldLife::ReadOnlyDead(
            "are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("are.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DirtyARGBTwo",
                expected_type: GffType::Int32,
                life: FieldLife::ReadOnlyDead(
            "are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("are.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DirtySizeTwo",
                expected_type: GffType::Int32,
                life: FieldLife::ReadOnlyDead(
            "are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("are.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DirtyFormulaTwo",
                expected_type: GffType::Int32,
                life: FieldLife::ReadOnlyDead(
            "are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("are.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DirtyFuncTwo",
                expected_type: GffType::Int32,
                life: FieldLife::ReadOnlyDead(
            "are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("are.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DirtyARGBThree",
                expected_type: GffType::Int32,
                life: FieldLife::ReadOnlyDead(
            "are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("are.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DirtySizeThree",
                expected_type: GffType::Int32,
                life: FieldLife::ReadOnlyDead(
            "are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("are.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DirtyFormulaThre",
                expected_type: GffType::Int32,
                life: FieldLife::ReadOnlyDead(
            "are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("are.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DirtyFuncThree",
                expected_type: GffType::Int32,
                life: FieldLife::ReadOnlyDead(
            "are.md: Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("are.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
        ];
        SCHEMA
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stealth_xp_current_resolves_across_every_presence_combination() {
        // A chained default needs every combination, not just the absent one.
        // The absent case is the whole defect and the present case is what
        // proves the chain does not overwrite a real value.
        let build = |current: Option<u32>, max: Option<u32>| {
            let mut gff = Gff::new(*b"ARE ", GffStruct::new(0));
            if let Some(v) = current {
                upsert_field(
                    &mut gff.root,
                    gff_label!("StealthXPCurrent"),
                    GffValue::UInt32(v),
                );
            }
            if let Some(v) = max {
                upsert_field(
                    &mut gff.root,
                    gff_label!("StealthXPMax"),
                    GffValue::UInt32(v),
                );
            }
            Are::from_gff(&gff).expect("an ARE with no required fields parses")
        };

        // Present wins, and the max must not leak into it.
        assert_eq!(build(Some(120), Some(500)).stealth_xp_current, 120);
        // Absent chains off whatever the max resolved to. This is the case
        // 16 of the 117 vanilla areas are in.
        assert_eq!(build(None, Some(500)).stealth_xp_current, 500);
        // Neither present lands on the constructed zero, which is where the
        // old plain-zero fallback happened to be right.
        assert_eq!(build(None, None).stealth_xp_current, 0);
        // Above the max is projected as the file holds it. The engine clamps
        // after the read; that is resolution, not the file's content.
        assert_eq!(build(Some(900), Some(500)).stealth_xp_current, 900);
        // The max itself is unaffected by any of it.
        assert_eq!(build(None, Some(500)).stealth_xp_max, 500);
    }

    const TEST_ARE: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.are"
    ));

    #[test]
    fn reads_core_are_fields_from_fixture() {
        let are = read_are_from_bytes(TEST_ARE).expect("fixture must parse");

        assert_eq!(are.unused_id, 0);
        assert_eq!(are.creator_id, 0);
        assert_eq!(are.tag, "Untitled");
        assert_eq!(are.name.string_ref.raw(), 75_101);
        assert_eq!(are.comment, "comments");
        assert_eq!(are.version, 88);
        assert_eq!(are.flags, 0);
        assert_eq!(are.mod_spot_check, 0);
        assert_eq!(are.mod_listen_check, 0);
        assert_eq!(are.camera_style, 1);
        assert_eq!(are.default_envmap, "defaultenvmap");
        assert_eq!(are.grass_texture, "grasstexture");
        assert!((are.grass_density - 1.0).abs() < f32::EPSILON);
        assert!((are.grass_size - 1.0).abs() < f32::EPSILON);
        assert!((are.grass_prob_ll - 0.25).abs() < f32::EPSILON);
        assert!((are.grass_prob_lr - 0.25).abs() < f32::EPSILON);
        assert!((are.grass_prob_ul - 0.25).abs() < f32::EPSILON);
        assert!((are.grass_prob_ur - 0.25).abs() < f32::EPSILON);
        assert_eq!(are.sun_ambient_color, 16_777_215);
        assert_eq!(are.sun_diffuse_color, 16_777_215);
        assert_eq!(are.dynamic_ambient_color, 16_777_215);
        assert_eq!(are.sun_fog_color, 16_777_215);
        assert_eq!(are.grass_ambient_color, 16_777_215);
        assert_eq!(are.grass_diffuse_color, 16_777_215);
        assert_eq!(are.grass_emissive_color, 16_777_215);
        assert!(are.fog_enabled);
        assert!((are.fog_near - 99.0).abs() < f32::EPSILON);
        assert!((are.fog_far - 100.0).abs() < f32::EPSILON);
        assert!(are.shadows);
        assert_eq!(are.shadow_opacity, 205);
        assert_eq!(are.wind_power, 1);
        assert!(are.unescapable);
        assert!(are.disable_transit);
        assert!(are.stealth_xp);
        assert_eq!(are.stealth_xp_loss, 25);
        assert_eq!(are.stealth_xp_max, 25);
        assert_eq!(are.on_enter, "k_on_enter");
        assert_eq!(are.on_exit, "onexit");
        assert_eq!(are.on_heartbeat, "onheartbeat");
        assert_eq!(are.on_user_defined, "onuserdefined");
        assert!((are.alpha_test - 0.2).abs() < f32::EPSILON);
        assert_eq!(are.chance_rain, 99);
        assert_eq!(are.chance_snow, 99);
        assert_eq!(are.chance_lightning, 99);
        assert_eq!(are.moon_ambient_color, 0);
        assert_eq!(are.moon_diffuse_color, 0);
        assert!(!are.moon_fog_enabled);
        assert!((are.moon_fog_near - 99.0).abs() < f32::EPSILON);
        assert!((are.moon_fog_far - 100.0).abs() < f32::EPSILON);
        assert_eq!(are.moon_fog_color, 0);
        assert!(!are.moon_shadows);
        assert_eq!(are.dirty_argb_one, 123);
        assert_eq!(are.dirty_size_one, 1);
        assert_eq!(are.dirty_formula_one, 1);
        assert_eq!(are.dirty_func_one, 1);
        assert_eq!(are.dirty_argb_two, 1234);
        assert_eq!(are.dirty_size_two, 1);
        assert_eq!(are.dirty_formula_two, 1);
        assert_eq!(are.dirty_func_two, 1);
        assert_eq!(are.dirty_argb_three, 12_345);
        assert_eq!(are.dirty_size_three, 1);
        assert_eq!(are.dirty_formula_three, 1);
        assert_eq!(are.dirty_func_three, 1);
        assert!(!are.is_night);
        assert_eq!(are.lighting_scheme, 0);
        assert_eq!(are.day_night_cycle, 0);
        assert!(!are.no_rest);
        assert!(!are.no_hang_back);
        assert!(!are.player_only);
        assert_eq!(are.player_vs_player, 3);
        assert_eq!(are.map.map_zoom, 1);
        assert_eq!(are.map.map_res_x, 18);
        assert_eq!(are.rooms.len(), 2);
        assert!(are.expansion_list.is_empty());
        assert_eq!(are.rooms[0].room_name, "002ebo");
        assert!(are.rooms[0].disable_weather);
        assert!(are.rooms[0].part_sounds.is_empty());
    }

    #[test]
    fn all_fields_survive_typed_roundtrip() {
        let are = read_are_from_bytes(TEST_ARE).expect("fixture must parse");
        let encoded = write_are_to_vec(&are).expect("encode must succeed");
        let reparsed = read_are_from_bytes(&encoded).expect("decode must succeed");
        assert_eq!(are, reparsed);
    }

    #[test]
    fn typed_edits_roundtrip_through_gff_writer() {
        let mut are = read_are_from_bytes(TEST_ARE).expect("fixture must parse");
        are.tag = "m01aa".into();
        are.on_enter = ResRef::new("k_on_newenter").expect("valid test resref");
        are.grass_texture = ResRef::new("new_grass").expect("valid test resref");
        are.fog_enabled = false;
        are.fog_near = 50.0;
        are.shadow_opacity = 180;
        are.stealth_xp_loss = 33;
        are.dirty_formula_three = 9;
        are.player_vs_player = 2;
        are.restrict_mode = 1;
        are.chance_fog = 42;
        are.stealth_xp_current = 10;
        are.trans_pending = 1;
        are.trans_pend_next_id = 3;
        are.trans_pend_curr_id = 2;
        are.map.map_zoom = 7;
        are.rooms[0].ambient_scale = 0.5;
        are.expansion_list.push(AreExpansionEntry {
            expansion_name: GffLocalizedString::new(StrRef::from_raw(321)),
            expansion_id: 42,
        });
        are.rooms[0].part_sounds.push(ArePartSound {
            looping: true,
            model_part: "ROOM_A".into(),
            omen_event: "ON_ENTER".into(),
            sound: ResRef::new("amb_rooma").expect("valid test resref"),
        });

        let encoded = write_are_to_vec(&are).expect("encode");
        let reparsed = read_are_from_bytes(&encoded).expect("decode");

        assert_eq!(reparsed.tag, "m01aa");
        assert_eq!(reparsed.on_enter, "k_on_newenter");
        assert_eq!(reparsed.grass_texture, "new_grass");
        assert!(!reparsed.fog_enabled);
        assert!((reparsed.fog_near - 50.0).abs() < f32::EPSILON);
        assert_eq!(reparsed.shadow_opacity, 180);
        assert_eq!(reparsed.stealth_xp_loss, 33);
        assert_eq!(reparsed.dirty_formula_three, 9);
        assert_eq!(reparsed.player_vs_player, 2);
        assert_eq!(reparsed.restrict_mode, 1);
        assert_eq!(reparsed.chance_fog, 42);
        assert_eq!(reparsed.stealth_xp_current, 10);
        assert_eq!(reparsed.trans_pending, 1);
        assert_eq!(reparsed.trans_pend_next_id, 3);
        assert_eq!(reparsed.trans_pend_curr_id, 2);
        assert_eq!(reparsed.map.map_zoom, 7);
        assert_eq!(reparsed.rooms[0].ambient_scale, 0.5);
        assert_eq!(reparsed.expansion_list.len(), 1);
        assert_eq!(reparsed.expansion_list[0].expansion_id, 42);
        assert_eq!(
            reparsed.expansion_list[0].expansion_name.string_ref.raw(),
            321
        );
        assert_eq!(reparsed.rooms[0].part_sounds.len(), 1);
        assert!(reparsed.rooms[0].part_sounds[0].looping);
        assert_eq!(reparsed.rooms[0].part_sounds[0].model_part, "ROOM_A");
        assert_eq!(reparsed.rooms[0].part_sounds[0].omen_event, "ON_ENTER");
        assert_eq!(reparsed.rooms[0].part_sounds[0].sound, "amb_rooma");
        assert_eq!(reparsed.rooms.len(), 2);
    }

    #[test]
    fn rejects_non_are_file_type() {
        let gff = Gff::new(*b"DLG ", GffStruct::new(-1));
        let err = Are::from_gff(&gff).expect_err("must fail");
        assert!(matches!(err, AreError::UnsupportedFileType(file_type) if file_type == *b"DLG "));
    }

    #[test]
    fn read_are_from_reader_matches_bytes_path() {
        let mut cursor = Cursor::new(TEST_ARE);
        let via_reader = read_are(&mut cursor).expect("reader parse");
        let via_bytes = read_are_from_bytes(TEST_ARE).expect("bytes parse");
        assert_eq!(via_reader.tag, via_bytes.tag);
        assert_eq!(via_reader.rooms.len(), via_bytes.rooms.len());
    }

    #[test]
    fn a_mistyped_rooms_list_reads_as_empty() {
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("Rooms"), GffValue::UInt32(7));
        let gff = Gff::new(*b"ARE ", root);

        let are = Are::from_gff(&gff).expect("a mistyped list is not a read failure");

        assert!(are.rooms.is_empty());
    }

    #[test]
    fn map_points_accept_int_encoding_for_k1_parity() {
        let mut root = GffStruct::new(-1);
        let mut map = GffStruct::new(0);
        map.push_field(gff_label!("MapPt1X"), GffValue::Int32(10));
        map.push_field(gff_label!("MapPt1Y"), GffValue::Int32(20));
        map.push_field(gff_label!("MapPt2X"), GffValue::UInt16(30));
        map.push_field(gff_label!("MapPt2Y"), GffValue::UInt8(40));
        root.push_field(gff_label!("Map"), GffValue::Struct(Box::new(map)));
        let gff = Gff::new(*b"ARE ", root);

        let are = Are::from_gff(&gff).expect("must parse");
        assert_eq!(are.map.map_point_1, [10.0, 20.0]);
        assert_eq!(are.map.map_point_2, [30.0, 40.0]);
    }

    #[test]
    fn a_mistyped_expansion_list_reads_as_empty() {
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("Expansion_List"), GffValue::UInt32(7));
        let gff = Gff::new(*b"ARE ", root);

        let are = Are::from_gff(&gff).expect("a mistyped list is not a read failure");

        assert!(are.expansion_list.is_empty());
    }

    #[test]
    fn a_mistyped_part_sounds_list_reads_as_empty() {
        let mut root = GffStruct::new(-1);
        let mut room = GffStruct::new(0);
        room.push_field(gff_label!("PartSounds"), GffValue::UInt32(7));
        root.push_field(gff_label!("Rooms"), GffValue::List(vec![room]));
        let gff = Gff::new(*b"ARE ", root);

        let are = Are::from_gff(&gff).expect("a mistyped list is not a read failure");

        assert!(are.rooms[0].part_sounds.is_empty());
    }

    #[test]
    fn type_mismatch_on_part_sound_looping_field_is_error() {
        let mut root = GffStruct::new(-1);
        let mut room = GffStruct::new(0);
        let mut part_sound = GffStruct::new(0);
        part_sound.push_field(gff_label!("Looping"), GffValue::String("yes".into()));
        room.push_field(gff_label!("PartSounds"), GffValue::List(vec![part_sound]));
        root.push_field(gff_label!("Rooms"), GffValue::List(vec![room]));
        let gff = Gff::new(*b"ARE ", root);
        let err = Are::from_gff(&gff).expect_err("must fail");
        assert!(matches!(
            err,
            AreError::TypeMismatch {
                field: "Rooms[].PartSounds[].Looping",
                expected: "numeric bool"
            }
        ));
    }

    #[test]
    fn write_are_matches_direct_gff_writer() {
        let are = read_are_from_bytes(TEST_ARE).expect("fixture parse");
        let from_are = write_are_to_vec(&are).expect("are encode");

        let gff = are.to_gff();
        let from_gff = rakata_formats::write_gff_to_vec(&gff).expect("gff encode");
        assert_eq!(from_are, from_gff);
    }

    #[test]
    fn schema_field_count() {
        assert_eq!(Are::schema().len(), 81);
    }

    #[test]
    fn schema_no_duplicate_labels() {
        let schema = Are::schema();
        let mut labels: Vec<&str> = schema.iter().map(|f| f.label).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in ARE schema");
    }

    #[test]
    fn schema_rooms_has_children() {
        let rooms = Are::schema()
            .iter()
            .find(|f| f.label == "Rooms")
            .expect("Rooms field must exist in schema");
        assert!(rooms.children.is_some());
        assert_eq!(
            rooms
                .children
                .expect("Rooms children must be present")
                .len(),
            6
        );
    }

    #[test]
    fn schema_map_has_children() {
        let map = Are::schema()
            .iter()
            .find(|f| f.label == "Map")
            .expect("Map field must exist in schema");
        assert!(map.children.is_some());
        assert_eq!(
            map.children.expect("Map children must be present").len(),
            11
        );
    }
}
