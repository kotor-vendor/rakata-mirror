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

use rakata_core::ResRef;
use rakata_formats::gff::upsert_field;
use rakata_formats::gff_label;
use rakata_formats::schema::FromGff;
use rakata_formats::schema::GffScalar;
use rakata_formats::GENERIC_FILE_TYPE;
use rakata_formats::{
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffModel,
    GffStruct, GffValue,
};
use thiserror::Error;

pub use minigame::{
    AreMiniGame, AreMiniGameBullet, AreMiniGameEnemy, AreMiniGameGunBank, AreMiniGameModel,
    AreMiniGameMouse, AreMiniGameObjectScripts, AreMiniGameObstacle, AreMiniGamePlayer,
    AreMiniGameSounds, AreMiniGameTargeting, AreMiniGameVehicle, AreMiniGameVehicleScripts,
    BANK_ID_NONE,
};

/// Typed ARE model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct Are {
    /// Legacy area id (`ID`).
    #[gff(ID, stamped)]
    pub unused_id: i32,
    /// Legacy creator id (`Creator_ID`).
    #[gff(Creator_ID, stamped)]
    pub creator_id: i32,
    /// Area format version (`Version`).
    #[gff(Version, stamped)]
    pub version: u32,
    /// Toolset/comment field (`Comments`).
    #[gff(Comments, stamped)]
    pub comment: String,
    /// Localized area name (`Name`).
    #[gff(Name, stamped)]
    pub name: GffLocalizedString,
    /// Area tag (`Tag`). Engine always lowercases this on load.
    #[gff(Tag, stamped)]
    pub tag: String,
    /// Heartbeat script resref (`OnHeartbeat`).
    #[gff(OnHeartbeat, unexamined)]
    pub on_heartbeat: ResRef,
    /// User-defined event script resref (`OnUserDefined`).
    #[gff(OnUserDefined, unexamined)]
    pub on_user_defined: ResRef,
    /// Enter script resref (`OnEnter`).
    #[gff(OnEnter, unexamined)]
    pub on_enter: ResRef,
    /// Exit script resref (`OnExit`).
    #[gff(OnExit, unexamined)]
    pub on_exit: ResRef,
    /// Area flags (`Flags`).
    #[gff(Flags, stamped)]
    pub flags: u32,
    /// Camera style ID (`CameraStyle`).
    #[gff(CameraStyle, stamped)]
    pub camera_style: i32,
    /// Default environment map resref (`DefaultEnvMap`).
    #[gff(DefaultEnvMap, stamped)]
    pub default_envmap: ResRef,
    /// Unescapable area flag (`Unescapable`).
    #[gff(Unescapable, constructed)]
    pub unescapable: bool,
    /// Restrict mode (`RestrictMode`) - triggers `UnstealthParty` on non-zero change.
    #[gff(RestrictMode, constructed, omit = audited_constant(1057))]
    pub restrict_mode: u8,
    /// Chance of rain (`ChanceRain`, K2). Engine discards if interior. Truncated to byte (0-255) at runtime.
    #[gff(ChanceRain, stamped, range_int = (0, 100))]
    pub chance_rain: i32,
    /// Chance of snow (`ChanceSnow`, K2). Engine discards if interior. Truncated to byte (0-255) at runtime.
    #[gff(ChanceSnow, stamped, range_int = (0, 100))]
    pub chance_snow: i32,
    /// Chance of lightning (`ChanceLightning`, K2). Engine discards if interior. Truncated to byte (0-255) at runtime.
    #[gff(ChanceLightning, stamped, range_int = (0, 100))]
    pub chance_lightning: i32,
    /// Wind power (`WindPower`). Engine discards if interior. Truncated to byte (0-255) at runtime.
    #[gff(WindPower, stamped, range_int = (0, 2))]
    pub wind_power: i32,
    /// Chance of fog (`ChanceFog`).
    #[gff(ChanceFog, stamped, omit = audited_constant(1057))]
    pub chance_fog: i32,
    /// Moon ambient color (`MoonAmbientColor`).
    #[gff(MoonAmbientColor, stamped)]
    pub moon_ambient_color: u32,
    /// Moon diffuse color (`MoonDiffuseColor`).
    #[gff(MoonDiffuseColor, stamped)]
    pub moon_diffuse_color: u32,
    /// Moon fog color (`MoonFogColor`).
    #[gff(MoonFogColor, stamped)]
    pub moon_fog_color: u32,
    /// Sun ambient color (`SunAmbientColor`).
    #[gff(SunAmbientColor, stamped)]
    pub sun_ambient_color: u32,
    /// Sun diffuse color (`SunDiffuseColor`).
    #[gff(SunDiffuseColor, stamped)]
    pub sun_diffuse_color: u32,
    /// Sun fog color (`SunFogColor`).
    #[gff(SunFogColor, stamped)]
    pub sun_fog_color: u32,
    /// Dynamic ambient color (`DynAmbientColor`).
    #[gff(DynAmbientColor, stamped)]
    pub dynamic_ambient_color: u32,
    /// Moon fog near distance (`MoonFogNear`). Clamped to >= 0.0 by the engine.
    ///
    /// The absent value is far enough out that fog is effectively off, which
    /// is a different outcome from the `0.0` a reader reaching for a plain
    /// zero would produce. All four `*FogNear`/`*FogFar` reads resolve to it.
    #[gff(MoonFogNear, stamped = 10000.0)]
    pub moon_fog_near: f32,
    /// Moon fog far distance (`MoonFogFar`). Clamped to >= 0.0 by the engine.
    #[gff(MoonFogFar, stamped = 10000.0)]
    pub moon_fog_far: f32,
    /// Sun fog near distance (`SunFogNear`). Clamped to >= 0.0 by the engine.
    #[gff(SunFogNear, stamped = 10000.0)]
    pub fog_near: f32,
    /// Sun fog far distance (`SunFogFar`). Clamped to >= 0.0 by the engine.
    #[gff(SunFogFar, stamped = 10000.0)]
    pub fog_far: f32,
    /// Moon fog enabled (`MoonFogOn`).
    #[gff(MoonFogOn, stamped)]
    pub moon_fog_enabled: bool,
    /// Sun fog enabled (`SunFogOn`).
    #[gff(SunFogOn, stamped)]
    pub fog_enabled: bool,
    /// Moon shadows enabled (`MoonShadows`).
    #[gff(MoonShadows, stamped)]
    pub moon_shadows: bool,
    /// Sun shadows enabled (`SunShadows`).
    #[gff(SunShadows, stamped)]
    pub shadows: bool,
    /// Day/night cycle flag (`DayNightCycle`).
    #[gff(DayNightCycle, stamped)]
    pub day_night_cycle: u8,
    /// Is-night flag (`IsNight`).
    #[gff(IsNight, stamped)]
    pub is_night: bool,
    /// Shadow opacity (`ShadowOpacity`).
    #[gff(ShadowOpacity, stamped)]
    pub shadow_opacity: u8,
    /// Lighting scheme (`LightingScheme`).
    #[gff(LightingScheme, stamped)]
    pub lighting_scheme: u8,
    /// No-rest flag (`NoRest`).
    #[gff(NoRest, constructed)]
    pub no_rest: bool,
    /// Mod spot-check modifier (`ModSpotCheck`).
    #[gff(ModSpotCheck, stamped)]
    pub mod_spot_check: i32,
    /// Mod listen-check modifier (`ModListenCheck`).
    #[gff(ModListenCheck, stamped)]
    pub mod_listen_check: i32,
    /// Grass diffuse color (`Grass_Diffuse`).
    #[gff(Grass_Diffuse, stamped)]
    pub grass_diffuse_color: u32,
    /// Grass ambient color (`Grass_Ambient`).
    #[gff(Grass_Ambient, stamped)]
    pub grass_ambient_color: u32,
    /// Grass density (`Grass_Density`).
    #[gff(Grass_Density, stamped)]
    pub grass_density: f32,
    /// Grass quad size (`Grass_QuadSize`).
    #[gff(Grass_QuadSize, stamped)]
    pub grass_size: f32,
    /// Grass texture resref (`Grass_TexName`).
    #[gff(Grass_TexName, unexamined)]
    pub grass_texture: ResRef,
    /// Grass probability lower-left (`Grass_Prob_LL`).
    #[gff(Grass_Prob_LL, stamped)]
    pub grass_prob_ll: f32,
    /// Grass probability lower-right (`Grass_Prob_LR`).
    #[gff(Grass_Prob_LR, stamped)]
    pub grass_prob_lr: f32,
    /// Grass probability upper-left (`Grass_Prob_UL`).
    #[gff(Grass_Prob_UL, stamped)]
    pub grass_prob_ul: f32,
    /// Grass probability upper-right (`Grass_Prob_UR`).
    #[gff(Grass_Prob_UR, stamped)]
    pub grass_prob_ur: f32,
    /// Alpha test threshold (`AlphaTest`).
    #[gff(AlphaTest, stamped = 0.2)]
    pub alpha_test: f32,
    /// Stealth XP max (`StealthXPMax`).
    #[gff(StealthXPMax, unexamined)]
    pub stealth_xp_max: u32,
    /// Current stealth XP counter (`StealthXPCurrent`, save-state).
    ///
    /// A chained default, not an independent one: the engine's read falls
    /// back to whatever `StealthXPMax` just resolved to. A plain zero here
    /// starts an area with no stealth budget where the engine would start it
    /// with the full one, which is why the read is this view's.
    ///
    /// Not clamped to the max afterwards, though the engine does clamp. That
    /// happens after the read and is resolution rather than the file's own
    /// content, and this view projects the file.
    #[gff(
        StealthXPCurrent,
        not_a_constant,
        from_siblings,
        manual_read,
        manual_write,
        omit = matches("StealthXPMax", 1057)
    )]
    pub stealth_xp_current: u32,
    /// Stealth XP loss (`StealthXPLoss`).
    #[gff(StealthXPLoss, constructed)]
    pub stealth_xp_loss: u32,
    /// Stealth XP enabled (`StealthXPEnabled`).
    #[gff(StealthXPEnabled, constructed)]
    pub stealth_xp: bool,
    /// Transition pending flag (`TransPending`, save-state).
    #[gff(TransPending, constructed, omit = audited_constant(1057))]
    pub trans_pending: u8,
    /// Transition pending next ID (`TransPendNextID`, save-state).
    #[gff(TransPendNextID, constructed, omit = audited_constant(1057))]
    pub trans_pend_next_id: u8,
    /// Transition pending current ID (`TransPendCurrID`, save-state).
    #[gff(TransPendCurrID, constructed, omit = audited_constant(1057))]
    pub trans_pend_curr_id: u8,
    /// Load screen ID (`LoadScreenID`).
    #[gff(LoadScreenID, stamped)]
    pub loadscreen_id: u16,
    /// Embedded room metadata (`Rooms` list).
    #[gff(Rooms, unexamined, list = AreRoom, element_id = 0)]
    pub rooms: Vec<AreRoom>,
    /// Area expansion entries (`Expansion_List` list).
    #[gff(Expansion_List, unexamined, list = AreExpansionEntry, element_id = 0)]
    pub expansion_list: Vec<AreExpansionEntry>,
    /// Embedded map metadata (`Map` struct).
    #[gff(Map, unexamined, nested = AreMap)]
    pub map: AreMap,
    /// MiniGame struct (`MiniGame`).
    #[gff(MiniGame, not_a_constant, nested = AreMiniGame, optional)]
    pub mini_game: Option<AreMiniGame>,
    /// Disable transit flag (`DisableTransit`). Toolset/K2-specific, ignored by K1 engine.
    #[gff(
        DisableTransit,
        read_only_dead = "ARE-005 records DisableTransit, NoHangBack and PlayerVsPlayer as toolset fields the K1 engine never reads",
        not_a_constant
    )]
    pub disable_transit: bool,
    /// No-hang-back flag (`NoHangBack`). Toolset/K2-specific, ignored by K1 engine.
    #[gff(
        NoHangBack,
        read_only_dead = "ARE-005 records DisableTransit, NoHangBack and PlayerVsPlayer as toolset fields the K1 engine never reads",
        not_a_constant
    )]
    pub no_hang_back: bool,
    /// Player-only flag (`PlayerOnly`). Toolset/K2-specific, ignored by K1 engine.
    #[gff(PlayerOnly, unexamined)]
    pub player_only: bool,
    /// Player-vs-player mode (`PlayerVsPlayer`). Toolset/K2-specific, ignored by K1 engine.
    #[gff(
        PlayerVsPlayer,
        read_only_dead = "ARE-005 records DisableTransit, NoHangBack and PlayerVsPlayer as toolset fields the K1 engine never reads",
        not_a_constant
    )]
    pub player_vs_player: u8,
    /// Grass emissive color (`Grass_Emissive`).
    #[gff(
        Grass_Emissive,
        read_only_dead = "Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        not_a_constant
    )]
    pub grass_emissive_color: u32,
    /// Dirty overlay color one (`DirtyARGBOne`).
    #[gff(
        DirtyARGBOne,
        read_only_dead = "Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        not_a_constant
    )]
    pub dirty_argb_one: i32,
    /// Dirty overlay size one (`DirtySizeOne`).
    #[gff(
        DirtySizeOne,
        read_only_dead = "Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        not_a_constant
    )]
    pub dirty_size_one: i32,
    /// Dirty overlay formula one (`DirtyFormulaOne`).
    #[gff(
        DirtyFormulaOne,
        read_only_dead = "Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        not_a_constant
    )]
    pub dirty_formula_one: i32,
    /// Dirty overlay func one (`DirtyFuncOne`).
    #[gff(
        DirtyFuncOne,
        read_only_dead = "Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        not_a_constant
    )]
    pub dirty_func_one: i32,
    /// Dirty overlay color two (`DirtyARGBTwo`).
    #[gff(
        DirtyARGBTwo,
        read_only_dead = "Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        not_a_constant
    )]
    pub dirty_argb_two: i32,
    /// Dirty overlay size two (`DirtySizeTwo`).
    #[gff(
        DirtySizeTwo,
        read_only_dead = "Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        not_a_constant
    )]
    pub dirty_size_two: i32,
    /// Dirty overlay formula two (`DirtyFormulaTwo`).
    #[gff(
        DirtyFormulaTwo,
        read_only_dead = "Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        not_a_constant
    )]
    pub dirty_formula_two: i32,
    /// Dirty overlay func two (`DirtyFuncTwo`).
    #[gff(
        DirtyFuncTwo,
        read_only_dead = "Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        not_a_constant
    )]
    pub dirty_func_two: i32,
    /// Dirty overlay color three (`DirtyARGBThree`).
    #[gff(
        DirtyARGBThree,
        read_only_dead = "Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        not_a_constant
    )]
    pub dirty_argb_three: i32,
    /// Dirty overlay size three (`DirtySizeThree`).
    #[gff(
        DirtySizeThree,
        read_only_dead = "Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        not_a_constant
    )]
    pub dirty_size_three: i32,
    /// Dirty overlay formula three (`DirtyFormulaThre`).
    #[gff(
        DirtyFormulaThre,
        read_only_dead = "Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        not_a_constant
    )]
    pub dirty_formula_three: i32,
    /// Dirty overlay func three (`DirtyFuncThree`).
    #[gff(
        DirtyFuncThree,
        read_only_dead = "Grass_Emissive and the entire Dirty* overlay set are confirmed dead in this K1 build rather than merely unread; none of their field-name strings exist",
        not_a_constant
    )]
    pub dirty_func_three: i32,
}

impl Are {
    /// Creates an empty ARE value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds typed ARE data from a parsed GFF container.
    ///
    /// # Errors
    ///
    /// Returns [`AreError::UnsupportedFileType`] when the container is not an
    /// `ARE ` or a bare `GFF `.
    pub fn from_gff(gff: &Gff) -> Result<Self, AreError> {
        if gff.file_type != <Are as FromGff>::MAGIC && gff.file_type != GENERIC_FILE_TYPE {
            return Err(AreError::UnsupportedFileType(gff.file_type));
        }
        let mut are = Self::read_declared(&gff.root);
        are.stealth_xp_current = gff
            .root
            .field("StealthXPCurrent")
            .and_then(<u32 as GffScalar>::from_gff_value)
            .unwrap_or(are.stealth_xp_max);
        Ok(are)
    }

    /// Serializes typed ARE data back into a GFF container.
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);
        self.write_declared(&mut root);

        // The entry declares this omission and cannot carry it out: its test
        // is a sibling's resolved value, which one entry cannot reach, so
        // `may_omit` answers no and the writer that would drop the label is
        // this one. Vanilla omits it whenever it equals the maximum, which is
        // every file in the install.
        if self.stealth_xp_current != self.stealth_xp_max {
            upsert_field(
                &mut root,
                gff_label!("StealthXPCurrent"),
                GffValue::UInt32(self.stealth_xp_current),
            );
        }
        Gff::new(*b"ARE ", root)
    }
}

/// Typed view over the ARE `Map` nested struct.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct AreMap {
    /// Horizontal map resolution (`MapResX`).
    #[gff(MapResX, stamped)]
    pub map_res_x: i32,
    /// Map north-axis selection (`NorthAxis`).
    #[gff(NorthAxis, stamped)]
    pub north_axis: i32,
    /// Map zoom level (`MapZoom`).
    #[gff(MapZoom, stamped = 1)]
    pub map_zoom: i32,
    /// UI map point 1, X component (`MapPt1X`).
    #[gff(MapPt1X, stamped = 0.0, manual_read)]
    pub map_point_1_x: f32,
    /// UI map point 1, Y component (`MapPt1Y`).
    #[gff(MapPt1Y, stamped = 0.0, manual_read)]
    pub map_point_1_y: f32,
    /// UI map point 2, X component (`MapPt2X`).
    #[gff(MapPt2X, stamped = 0.0, manual_read)]
    pub map_point_2_x: f32,
    /// UI map point 2, Y component (`MapPt2Y`).
    #[gff(MapPt2Y, stamped = 0.0, manual_read)]
    pub map_point_2_y: f32,
    /// World point 1, X component (`WorldPt1X`).
    #[gff(WorldPt1X, stamped = 0.0)]
    pub world_point_1_x: f32,
    /// World point 1, Y component (`WorldPt1Y`).
    #[gff(WorldPt1Y, stamped = 0.0)]
    pub world_point_1_y: f32,
    /// World point 2, X component (`WorldPt2X`).
    #[gff(WorldPt2X, stamped = 0.0)]
    pub world_point_2_x: f32,
    /// World point 2, Y component (`WorldPt2Y`).
    #[gff(WorldPt2Y, stamped = 0.0)]
    pub world_point_2_y: f32,
}

impl AreMap {
    /// Reads one `Map` struct.
    ///
    /// `are.md`: the four `MapPt*` reads go through a dual path that checks
    /// whether the field is formally FLOAT or INT, so an integer encoding is
    /// a value the engine takes rather than a field it fails to find. The
    /// four `WorldPt*` reads beside them are independent FLOAT reads, which
    /// is why only half the block is hand-written: one helper over all eight
    /// would grant the other four a tolerance the page does not give them.
    fn read_element(structure: &GffStruct) -> Self {
        let mut map = Self::read_declared(structure);
        map.map_point_1_x = dual_path(structure, "MapPt1X");
        map.map_point_1_y = dual_path(structure, "MapPt1Y");
        map.map_point_2_x = dual_path(structure, "MapPt2X");
        map.map_point_2_y = dual_path(structure, "MapPt2Y");
        map
    }
}

/// One `MapPt*` read, which the engine takes as FLOAT or as INT.
///
/// Absent either way resolves to `0.0`: the INT branch reads a literal zero
/// and the FLOAT branch's own zero survives the conversion the engine applies
/// after it.
fn dual_path(structure: &GffStruct, label: &str) -> f32 {
    #[allow(clippy::cast_precision_loss, clippy::as_conversions)]
    match structure.field(label) {
        Some(GffValue::Int32(value)) => *value as f32,
        Some(GffValue::UInt32(value)) => *value as f32,
        Some(GffValue::Int16(value)) => f32::from(*value),
        Some(GffValue::UInt16(value)) => f32::from(*value),
        Some(GffValue::Int8(value)) => f32::from(*value),
        Some(GffValue::UInt8(value)) => f32::from(*value),
        other => other
            .and_then(<f32 as GffScalar>::from_gff_value)
            .unwrap_or(0.0),
    }
}

/// Typed view over one ARE room entry in the `Rooms` list.
///
/// `ForceRating` and `DisableWeather` are declared and not modelled. Neither
/// field-name string exists anywhere in the executable, so no room load can
/// look either up, and a field the engine never reads at a path is not that
/// path's to model. They stay on the schema so a reader meeting one is told it
/// is dead rather than told nothing, and so this writer stops putting them on
/// rooms that carry neither.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(
    ForceRating,
    wire = i32,
    read_only_dead = "neither field-name string exists anywhere in swkotor.exe, confirmed by a binary-wide search; toolset-only in this build",
    not_a_constant
)]
#[gff_entry(
    DisableWeather,
    wire = u8,
    read_only_dead = "neither field-name string exists anywhere in swkotor.exe, confirmed by a binary-wide search; toolset-only in this build",
    not_a_constant
)]
pub struct AreRoom {
    /// Per-room part sound definitions (`PartSounds` list).
    #[gff(PartSounds, not_a_constant, list = ArePartSound, element_id = 0)]
    pub part_sounds: Vec<ArePartSound>,
    /// Room name (`RoomName`).
    #[gff(RoomName, stamped)]
    pub room_name: String,
    /// Environment audio ID (`EnvAudio`).
    #[gff(EnvAudio, stamped)]
    pub env_audio: i32,
    /// Ambient scale (`AmbientScale`).
    #[gff(AmbientScale, stamped)]
    pub ambient_scale: f32,
}

/// Typed view over one ARE expansion-list entry.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct AreExpansionEntry {
    /// Localized expansion name (`Expansion_Name`).
    #[gff(Expansion_Name, stamped)]
    pub expansion_name: GffLocalizedString,
    /// Expansion identifier (`Expansion_ID`).
    #[gff(Expansion_ID, stamped)]
    pub expansion_id: i32,
}

/// Typed view over one room part-sound entry (`Rooms[].PartSounds[]`).
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct ArePartSound {
    /// Looping flag (`Looping`).
    #[gff(Looping, unexamined)]
    pub looping: bool,
    /// Model part identifier (`ModelPart`).
    #[gff(ModelPart, unexamined)]
    pub model_part: String,
    /// Optional omen event token (`OmenEvent`).
    #[gff(OmenEvent, unexamined)]
    pub omen_event: String,
    /// Sound resref (`Sound`).
    #[gff(Sound, unexamined)]
    pub sound: ResRef,
}

/// Errors produced while reading or writing typed ARE data.
#[derive(Debug, Error)]
pub enum AreError {
    /// Source file type is not supported by this parser.
    #[error("unsupported ARE file type: {0:?}")]
    UnsupportedFileType([u8; 4]),
    /// Underlying GFF parser/writer error.
    #[error(transparent)]
    Gff(#[from] GffBinaryError),
}

/// Reads typed ARE data from a reader at the current stream position.
///
/// # Errors
///
/// [`AreError::Gff`] when the stream is not a readable GFF, and
/// [`AreError::UnsupportedFileType`] when it is a GFF of some other format,
/// carrying the fourcc that was found.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_are<R: Read>(reader: &mut R) -> Result<Are, AreError> {
    let gff = read_gff(reader)?;
    Are::from_gff(&gff)
}

/// Reads typed ARE data directly from bytes.
///
/// # Errors
///
/// [`AreError::Gff`] when `bytes` are not a readable GFF, and
/// [`AreError::UnsupportedFileType`] when they are a GFF of some other format,
/// carrying the fourcc that was found.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_are_from_bytes(bytes: &[u8]) -> Result<Are, AreError> {
    let gff = read_gff_from_bytes(bytes)?;
    Are::from_gff(&gff)
}

/// Authors the ARE file the typed view describes, into a writer.
///
/// # Errors
///
/// [`AreError::Gff`] when the writer fails or a value will not encode. The
/// typed view fixes the file type, so `UnsupportedFileType` cannot arise on
/// this side.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, are))
)]
pub fn author_are<W: Write>(writer: &mut W, are: &Are) -> Result<(), AreError> {
    let gff = are.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Authors the ARE file the typed view describes, as bytes.
///
/// # Errors
///
/// [`AreError::Gff`] when a value will not encode. Writing into a `Vec` has no
/// I/O to fail at.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(are)))]
pub fn author_are_to_vec(are: &Are) -> Result<Vec<u8>, AreError> {
    let mut cursor = Cursor::new(Vec::new());
    author_are(&mut cursor, are)?;
    Ok(cursor.into_inner())
}

#[cfg(test)]
mod tests {
    use rakata_formats::gff::upsert_field;
    use rakata_formats::gff_label;
    use rakata_formats::schema::{HasSchema, Shape};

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
        assert!(are.rooms[0].part_sounds.is_empty());
    }

    /// The two dead room labels are in the file and out of the view, and both
    /// halves are the point. Dropping a field the engine never reads is the
    /// projection doing its job; the label still being on the tree is what a
    /// lint rule reads to tell somebody it is inert.
    #[test]
    fn a_dead_room_label_is_on_the_tree_and_not_in_the_view() {
        let gff = read_gff_from_bytes(TEST_ARE).expect("fixture parses");
        let Some(GffValue::List(rooms)) = gff.root.field("Rooms") else {
            panic!("the fixture carries rooms");
        };
        assert_eq!(
            rooms[0].field("DisableWeather"),
            Some(&GffValue::UInt8(1)),
            "the fixture is the one that carries it; if it stopped, this test \
             no longer covers a label the view drops"
        );

        let written = read_are_from_bytes(TEST_ARE)
            .expect("fixture parses")
            .to_gff();
        let Some(GffValue::List(written_rooms)) = written.root.field("Rooms") else {
            panic!("rooms are written back");
        };
        assert_eq!(
            written_rooms[0].field("RoomName"),
            Some(&GffValue::String("002ebo".to_owned())),
            "a modelled label does survive, so the two below are dropped for \
             being dead rather than for the write producing nothing"
        );
        for label in ["DisableWeather", "ForceRating"] {
            assert!(
                written_rooms[0].field(label).is_none(),
                "`{label}` is read by nothing, so it is not this view's to write"
            );
        }
    }

    #[test]
    fn all_fields_survive_typed_roundtrip() {
        let are = read_are_from_bytes(TEST_ARE).expect("fixture must parse");
        let encoded = author_are_to_vec(&are).expect("encode must succeed");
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
            expansion_name: GffLocalizedString::new(rakata_core::StrRef::from_raw(321)),
            expansion_id: 42,
        });
        are.rooms[0].part_sounds.push(ArePartSound {
            looping: true,
            model_part: "ROOM_A".into(),
            omen_event: "ON_ENTER".into(),
            sound: ResRef::new("amb_rooma").expect("valid test resref"),
        });

        let encoded = author_are_to_vec(&are).expect("encode");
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
        assert_eq!((are.map.map_point_1_x, are.map.map_point_1_y), (10.0, 20.0));
        assert_eq!((are.map.map_point_2_x, are.map.map_point_2_y), (30.0, 40.0));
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
    fn a_mistyped_part_sound_field_reads_as_absent() {
        // Every other view answers a wrong-typed label the same way, and the
        // old reader answering with an error made ARE the one format where a
        // single bad byte cost the whole area.
        let mut root = GffStruct::new(-1);
        let mut room = GffStruct::new(0);
        let mut part_sound = GffStruct::new(0);
        part_sound.push_field(gff_label!("Looping"), GffValue::String("yes".into()));
        room.push_field(gff_label!("PartSounds"), GffValue::List(vec![part_sound]));
        root.push_field(gff_label!("Rooms"), GffValue::List(vec![room]));
        let gff = Gff::new(*b"ARE ", root);

        let are = Are::from_gff(&gff).expect("a mistyped field is not a read failure");

        assert!(!are.rooms[0].part_sounds[0].looping);
    }

    #[test]
    fn write_are_matches_direct_gff_writer() {
        let are = read_are_from_bytes(TEST_ARE).expect("fixture parse");
        let from_are = author_are_to_vec(&are).expect("are encode");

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
        let mut labels: Vec<&str> = Are::schema().iter().map(|f| f.label.as_str()).collect();
        labels.sort_unstable();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in ARE schema");
    }

    /// Summed across parts, because a schema is a sequence: a type that
    /// flattens a child reaches its fields through a second part rather than
    /// copying them, and a count over the first part alone would miss them.
    fn child_count(label: &str) -> usize {
        let field = Are::schema()
            .iter()
            .find(|f| f.label.as_str() == label)
            .unwrap_or_else(|| panic!("{label} must exist in the schema"));
        match field.shape {
            Shape::List { element, .. } => element.iter().map(|p| p.len()).sum(),
            Shape::Struct { fields } => fields.iter().map(|p| p.len()).sum(),
            other => panic!("{label} is a container, got {other:?}"),
        }
    }

    #[test]
    fn schema_containers_carry_their_children() {
        assert_eq!(child_count("Rooms"), 6);
        assert_eq!(child_count("Map"), 11);
        assert_eq!(child_count("Expansion_List"), 2);
        assert_eq!(child_count("MiniGame"), 15);
    }

    /// The four labels a room's part sounds carry, which the schema this
    /// replaces declared the list without.
    #[test]
    fn a_part_sound_declares_what_the_view_reads() {
        let Shape::List { element, .. } = Are::schema()
            .iter()
            .find(|f| f.label.as_str() == "Rooms")
            .expect("declared")
            .shape
        else {
            panic!("Rooms is a list");
        };
        let part_sounds = element
            .iter()
            .flat_map(|part| part.iter())
            .find(|f| f.label.as_str() == "PartSounds")
            .expect("a room declares its part sounds");
        let Shape::List { element, .. } = part_sounds.shape else {
            panic!("PartSounds is a list");
        };
        let labels: Vec<&str> = element
            .iter()
            .flat_map(|part| part.iter())
            .map(|f| f.label.as_str())
            .collect();
        assert_eq!(labels, ["Looping", "ModelPart", "OmenEvent", "Sound"]);
    }
}
