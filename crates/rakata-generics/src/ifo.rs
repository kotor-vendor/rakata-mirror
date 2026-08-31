//! IFO (`.ifo`) typed generic wrapper.
//!
//! IFO resources are GFF-backed module info files that define a module's
//! identity, entry point, time settings, scripts, and area list.
//!
//! ## Scope
//! - Typed access for module identity, entry point, time and script fields.
//! - Typed handling for the area, expansion, cutscene, player and token lists.
//!
//! ## Three containers the view models nothing behind
//!
//! `Creature List`, `SWVarTable` and `VarTable` are save-game structures this
//! view does not read into anything. They are declared so a file carrying them
//! is not reported as holding an unrecognised label.

use std::io::{Cursor, Read, Write};

use crate::shared::ObjectId;
use rakata_core::ResRef;
use rakata_formats::gff::{get_string, upsert_field};
use rakata_formats::gff_label;
use rakata_formats::schema::FromGff;
use rakata_formats::GENERIC_FILE_TYPE;
use rakata_formats::{
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffModel,
    GffStruct, GffValue,
};
use thiserror::Error;

/// The struct id every `Mod_PlayerList` element in a saved module carries.
///
/// A hand-picked marker rather than an index or a count, which is what the
/// hex says: the same family as `0x7f000000` for an invalid object and
/// `0x4567` on a saved creature's `SpellsPerDayList`. What the engine does
/// with it is unexamined.
const SAVED_ROSTER_ELEMENT_ID: i32 = 0xbead;

/// Typed IFO model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry("Creature List", container = list, live, not_a_constant)]
#[gff_entry(SWVarTable, container = nested, not_a_constant)]
#[gff_entry(VarTable, container = list, not_a_constant)]
pub struct Ifo {
    /// Module ID blob (`Mod_ID`), kept at whatever length the file carries.
    ///
    /// Vanilla `module.ifo` carries 16 bytes; every savegame `module.ifo`
    /// carries 32. The difference is an engine artefact rather than a format
    /// rule: the loader reads this into a fixed 32-byte buffer it never
    /// zeroes, and the writer always emits all 32 back, so a vanilla module
    /// widens to 32 the first time the game saves it and the upper half is
    /// whatever was in that memory.
    ///
    /// **Do not pad short values to 32 bytes to match.** That reproduces the
    /// engine's own bug, and it is the tempting move for anyone who checks
    /// only savegames, where 32 looks canonical. Reading 16 and writing 16
    /// leaves the file exactly as its author wrote it. The engine never
    /// consumes or compares this value, so neither behaviour affects play.
    #[gff(Mod_ID, unexamined)]
    pub module_id: Vec<u8>,
    /// Creator ID (`Mod_Creator_ID`).
    #[gff(Mod_Creator_ID, unexamined)]
    pub creator_id: i32,
    /// Module version (`Mod_Version`).
    #[gff(Mod_Version, unexamined)]
    pub version: u32,
    /// Localized module name (`Mod_Name`).
    #[gff(Mod_Name, unexamined)]
    pub name: GffLocalizedString,
    /// Localized module description (`Mod_Description`).
    #[gff(Mod_Description, unexamined)]
    pub description: GffLocalizedString,
    /// Module tag (`Mod_Tag`).
    #[gff(Mod_Tag, stamped)]
    pub tag: String,
    /// Whether this is a save game (`Mod_IsSaveGame`).
    #[gff(Mod_IsSaveGame, constructed)]
    pub is_save_game: bool,
    /// Whether this is an NWM file (`Mod_IsNWMFile`).
    #[gff(Mod_IsNWMFile, constructed)]
    pub is_nwm_file: bool,
    /// NWM resource name, only meaningful when `is_nwm_file` is true (`Mod_NWMResName`). If empty when flagged as NWM, execution becomes unstable.
    #[gff(Mod_NWMResName, manual_write, manual_read, constructed)]
    pub nwm_res_name: String,
    /// Introductory movie (`Mod_StartMovie`).
    #[gff(Mod_StartMovie, stamped)]
    pub start_movie: ResRef,
    /// Entry area resref (`Mod_Entry_Area`).
    #[gff(Mod_Entry_Area, unexamined)]
    pub entry_area: ResRef,
    /// Entry X coordinate (`Mod_Entry_X`).
    #[gff(Mod_Entry_X, unexamined)]
    pub entry_x: f32,
    /// Entry Y coordinate (`Mod_Entry_Y`).
    #[gff(Mod_Entry_Y, unexamined)]
    pub entry_y: f32,
    /// Entry Z coordinate (`Mod_Entry_Z`).
    #[gff(Mod_Entry_Z, unexamined)]
    pub entry_z: f32,
    /// Entry facing direction X (`Mod_Entry_Dir_X`). If X and Y are both 0.0, engine locks spawn facing east (1.0, 0.0).
    #[gff(Mod_Entry_Dir_X, not_a_constant)]
    pub entry_dir_x: f32,
    /// Entry facing direction Y (`Mod_Entry_Dir_Y`). If X and Y are both 0.0, engine locks spawn facing east (1.0, 0.0).
    #[gff(Mod_Entry_Dir_Y, not_a_constant)]
    pub entry_dir_y: f32,
    /// Minutes per game hour (`Mod_MinPerHour`). Reads `0` when absent.
    #[gff(Mod_MinPerHour, stamped)]
    pub min_per_hour: u8,
    /// Dawn hour (`Mod_DawnHour`). If equal to dusk hour, module is locked into perpetual daylight. Reads `0` when absent.
    #[gff(Mod_DawnHour, stamped)]
    pub dawn_hour: u8,
    /// Dusk hour (`Mod_DuskHour`). If equal to dawn hour, module is locked into perpetual daylight. Reads `0` when absent. Engine derives a continuous day/night state flag from `dawn_hour`, `dusk_hour`, and the current hour: `1` = Day, `2` = Night, `3` = Dawn, `4` = Dusk.
    #[gff(Mod_DuskHour, stamped)]
    pub dusk_hour: u8,
    /// XP scale multiplier (`Mod_XPScale`). Setting to 0 completely halts localized XP acquisition. If missing, defaults to 10.
    #[gff(Mod_XPScale, stamped = 10)]
    pub xp_scale: u8,
    /// Game calendar year (`Mod_StartYear`, save-only, default 1340).
    #[gff(Mod_StartYear, stamped = 1340)]
    pub start_year: u32,
    /// Calendar month (`Mod_StartMonth`, save-only, default 6).
    #[gff(Mod_StartMonth, stamped = 6)]
    pub start_month: u8,
    /// Calendar day (`Mod_StartDay`, save-only, default 1).
    #[gff(Mod_StartDay, stamped = 1)]
    pub start_day: u8,
    /// Calendar hour (`Mod_StartHour`, save-only, default 23).
    #[gff(Mod_StartHour, stamped = 23)]
    pub start_hour: u8,
    /// Transition state (`Mod_Transition`, save-only, default 0).
    #[gff(Mod_Transition, stamped)]
    pub transition: u32,
    /// Calendar minute (`Mod_StartMinute`, save-only, default 0).
    #[gff(Mod_StartMinute, stamped)]
    pub start_minute: u16,
    /// Calendar second (`Mod_StartSecond`, save-only, default 0).
    #[gff(Mod_StartSecond, stamped)]
    pub start_second: u16,
    /// Calendar millisecond (`Mod_StartMiliSec`, save-only, default 0).
    #[gff(Mod_StartMiliSec, stamped)]
    pub start_millisecond: u16,
    /// Paused time-of-day in milliseconds (`Mod_PauseTime`, save-only, default 0).
    #[gff(Mod_PauseTime, stamped)]
    pub pause_time: u32,
    /// Paused calendar day (`Mod_PauseDay`, save-only, default 0).
    #[gff(Mod_PauseDay, stamped)]
    pub pause_day: u32,
    /// Next effect ID counter (`Mod_Effect_NxtId`, save-only).
    #[gff(Mod_Effect_NxtId, stamped)]
    pub effect_next_id: u64,
    /// Next character ID low word (`Mod_NextCharId0`, save-only).
    #[gff(Mod_NextCharId0, stamped)]
    pub next_char_id_0: u32,
    /// Next character ID high word (`Mod_NextCharId1`, save-only).
    #[gff(Mod_NextCharId1, stamped)]
    pub next_char_id_1: u32,
    /// Next object ID low word (`Mod_NextObjId0`, save-only).
    #[gff(Mod_NextObjId0, stamped)]
    pub next_obj_id_0: u32,
    /// Next object ID high word (`Mod_NextObjId1`, save-only).
    #[gff(Mod_NextObjId1, stamped)]
    pub next_obj_id_1: u32,
    /// Hak pack name (`Mod_Hak`, save-only). The save routine writes this string into save-games as a leftover NWN legacy artifact, but `LoadModuleStart` completely ignores it - cannot be used to hook custom override archives.
    #[gff(Mod_Hak, manual_write, unexamined)]
    pub hak: String,
    /// On-heartbeat script (`Mod_OnHeartbeat`).
    #[gff(Mod_OnHeartbeat, stamped)]
    pub on_heartbeat: ResRef,
    /// On-user-defined script (`Mod_OnUsrDefined`).
    #[gff(Mod_OnUsrDefined, stamped)]
    pub on_user_defined: ResRef,
    /// On-module-load script (`Mod_OnModLoad`).
    #[gff(Mod_OnModLoad, stamped)]
    pub on_mod_load: ResRef,
    /// On-module-start script (`Mod_OnModStart`).
    #[gff(Mod_OnModStart, stamped)]
    pub on_mod_start: ResRef,
    /// On-client-enter script (`Mod_OnClientEntr`).
    #[gff(Mod_OnClientEntr, stamped)]
    pub on_client_enter: ResRef,
    /// On-client-leave script (`Mod_OnClientLeav`).
    #[gff(Mod_OnClientLeav, stamped)]
    pub on_client_leave: ResRef,
    /// On-activate-item script (`Mod_OnActvtItem`).
    #[gff(Mod_OnActvtItem, stamped)]
    pub on_activate_item: ResRef,
    /// On-acquire-item script (`Mod_OnAcquirItem`).
    #[gff(Mod_OnAcquirItem, stamped)]
    pub on_acquire_item: ResRef,
    /// On-unacquire-item script (`Mod_OnUnAqreItem`).
    #[gff(Mod_OnUnAqreItem, stamped)]
    pub on_unacquire_item: ResRef,
    /// On-player-death script (`Mod_OnPlrDeath`).
    #[gff(Mod_OnPlrDeath, stamped)]
    pub on_player_death: ResRef,
    /// On-player-dying script (`Mod_OnPlrDying`).
    #[gff(Mod_OnPlrDying, stamped)]
    pub on_player_dying: ResRef,
    /// On-spawn-button-down script (`Mod_OnSpawnBtnDn`).
    #[gff(Mod_OnSpawnBtnDn, stamped)]
    pub on_spawn_btn_down: ResRef,
    /// On-player-rest script (`Mod_OnPlrRest`).
    #[gff(Mod_OnPlrRest, stamped)]
    pub on_player_rest: ResRef,
    /// On-player-level-up script (`Mod_OnPlrLvlUp`).
    #[gff(Mod_OnPlrLvlUp, stamped)]
    pub on_player_level_up: ResRef,
    /// On-equip-item script (`Mod_OnEquipItem`). Asymmetric I/O: the engine loads this during `LoadModuleStart` but entirely omits it from `SaveModuleIFOStart` save-game serialization.
    #[gff(Mod_OnEquipItem, stamped, omit = audited_constant(1057))]
    pub on_equip_item: ResRef,
    /// Expansion list (`Mod_Expan_List`).
    #[gff(Mod_Expan_List, unexamined, list = IfoExpansion, element_id = 0)]
    pub expansion_list: Vec<IfoExpansion>,
    /// Cutscene list (`Mod_CutSceneList`).
    #[gff(Mod_CutSceneList, unanswered, list = IfoCutScene, element_id = 1)]
    pub cutscene_list: Vec<IfoCutScene>,
    /// Module areas (`Mod_Area_list`). An empty list will fault the engine load cycle. The format technically supports multiple entries (NWN legacy), but the KOTOR engine strictly enforces a single active area boundary per module.
    #[gff(Mod_Area_list, unanswered, list = IfoArea, element_id = 6)]
    pub areas: Vec<IfoArea>,
    /// Player list (`Mod_PlayerList`, save-only).
    ///
    /// Every element carries `0xbead`, a hand-picked marker rather than a
    /// count, an index or a slot.
    #[gff(Mod_PlayerList, manual_write, not_a_constant, list = IfoPlayer, element_id = 0xbead)]
    pub player_list: Vec<IfoPlayer>,
    /// Token list (`Mod_Tokens`).
    #[gff(Mod_Tokens, manual_write, not_a_constant, list = IfoToken, element_id = 7)]
    pub tokens: Vec<IfoToken>,
}

impl Ifo {
    /// Creates an empty IFO value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds typed IFO data from a parsed GFF container.
    ///
    /// # Errors
    ///
    /// Returns [`IfoError::UnsupportedFileType`] for a container that is
    /// neither `IFO ` nor the generic `GFF ` form.
    pub fn from_gff(gff: &Gff) -> Result<Self, IfoError> {
        if gff.file_type != <Ifo as FromGff>::MAGIC && gff.file_type != GENERIC_FILE_TYPE {
            return Err(IfoError::UnsupportedFileType(gff.file_type));
        }

        let root = &gff.root;
        let mut ifo = Self::read_declared(root);

        // Only meaningful on a module carried over from Neverwinter Nights,
        // and the flag saying so is a sibling, so the read is conditional
        // rather than a plain fallback.
        ifo.nwm_res_name = if ifo.is_nwm_file {
            get_string(root, "Mod_NWMResName").unwrap_or_default()
        } else {
            String::new()
        };

        Ok(ifo)
    }

    /// The five labels the engine's own writer emits conditionally.
    ///
    /// Four are save-game state a module file does not carry, and the fifth is
    /// an object id that only exists once the engine has allocated one. Writing
    /// them unconditionally would put labels into a module file that no vanilla
    /// one holds.
    fn write_conditional(&self, root: &mut GffStruct) {
        if self.is_nwm_file {
            upsert_field(
                root,
                gff_label!("Mod_NWMResName"),
                GffValue::String(self.nwm_res_name.clone()),
            );
        }
        if !self.hak.is_empty() {
            upsert_field(
                root,
                gff_label!("Mod_Hak"),
                GffValue::String(self.hak.clone()),
            );
        }
        if !self.player_list.is_empty() {
            upsert_field(
                root,
                gff_label!("Mod_PlayerList"),
                GffValue::List(
                    self.player_list
                        .iter()
                        .map(|player| {
                            let mut element = GffStruct::new(SAVED_ROSTER_ELEMENT_ID);
                            player.write_element(&mut element);
                            element
                        })
                        .collect(),
                ),
            );
        }
        if !self.tokens.is_empty() {
            upsert_field(
                root,
                gff_label!("Mod_Tokens"),
                GffValue::List(
                    self.tokens
                        .iter()
                        .map(|token| {
                            let mut element = GffStruct::new(7);
                            token.write_element(&mut element);
                            element
                        })
                        .collect(),
                ),
            );
        }
    }

    /// Converts this typed IFO value into a GFF container.
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);
        self.write_declared(&mut root);
        self.write_conditional(&mut root);
        Gff::new(*b"IFO ", root)
    }
}

/// Typed IFO one entry of `Mod_Area_list`.
#[derive(Debug, Clone, PartialEq, Eq, GffModel)]
pub struct IfoArea {
    /// Area resref (`Area_Name`).
    #[gff(Area_Name, stamped)]
    pub area_name: ResRef,
    /// Object ID assigned at runtime in save games (`ObjectId`).
    #[gff(ObjectId, manual_write, stamped = ObjectId::INVALID)]
    pub object_id: ObjectId,
}

impl IfoArea {
    /// Writes one `Mod_Area_list` element.
    ///
    /// The derive supplies no `write_element` for a type with a hand-written
    /// write half, so this is where a list of these picks the gate up.
    fn write_element(&self, structure: &mut GffStruct) {
        self.write_declared(structure);
        // Only a real allocated id is written. The sentinel means the engine
        // has yet to assign one, and a module file carries no ids at all.
        if self.object_id.is_valid() {
            upsert_field(
                structure,
                gff_label!("ObjectId"),
                GffValue::UInt32(self.object_id.get()),
            );
        }
    }
}

/// Typed IFO one entry of `Mod_Expan_List`.
#[derive(Debug, Clone, PartialEq, Eq, GffModel)]
pub struct IfoExpansion {
    /// Localized expansion name (`Expansion_Name`).
    #[gff(Expansion_Name, stamped)]
    pub expansion_name: GffLocalizedString,
    /// Expansion ID (`Expansion_ID`).
    #[gff(Expansion_ID, stamped)]
    pub expansion_id: i32,
}

/// Typed IFO one entry of `Mod_CutSceneList`.
#[derive(Debug, Clone, PartialEq, Eq, GffModel)]
pub struct IfoCutScene {
    /// Cutscene resref (`CutScene_Name`).
    #[gff(CutScene_Name, stamped)]
    pub cutscene_name: ResRef,
    /// Cutscene ID (`CutScene_ID`).
    #[gff(CutScene_ID, stamped)]
    pub cutscene_id: u32,
}

/// Typed IFO one entry of `Mod_PlayerList`.
#[derive(Debug, Clone, PartialEq, Eq, GffModel)]
pub struct IfoPlayer {
    /// Community name (`Mod_CommntyName`).
    #[gff(Mod_CommntyName, stamped)]
    pub community_name: String,
    /// Localized first name (`Mod_FirstName`).
    #[gff(Mod_FirstName, stamped)]
    pub first_name: GffLocalizedString,
    /// Localized last name (`Mod_LastName`).
    #[gff(Mod_LastName, stamped)]
    pub last_name: GffLocalizedString,
    /// Whether this is the primary player (`Mod_IsPrimaryPlr`).
    #[gff(Mod_IsPrimaryPlr, stamped)]
    pub is_primary_player: bool,
}

/// Typed IFO one entry of `Mod_Tokens`.
#[derive(Debug, Clone, PartialEq, Eq, GffModel)]
pub struct IfoToken {
    /// Token number (`Mod_TokensNumber`).
    #[gff(Mod_TokensNumber, stamped)]
    pub token_number: u32,
    /// Token value (`Mod_TokensValue`).
    #[gff(Mod_TokensValue, stamped)]
    pub token_value: String,
}

/// Errors produced while reading or writing typed IFO data.
#[derive(Debug, Error)]
pub enum IfoError {
    /// Source file type is not supported by this parser.
    #[error("unsupported IFO file type: {0:?}")]
    UnsupportedFileType([u8; 4]),
    /// Underlying GFF parser/writer error.
    #[error(transparent)]
    Gff(#[from] GffBinaryError),
}

/// Reads typed IFO data from a reader at the current stream position.
///
/// # Errors
///
/// [`IfoError::Gff`] when the stream is not a readable GFF, and
/// [`IfoError::UnsupportedFileType`] when it is a GFF of some other format,
/// carrying the fourcc that was found.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_ifo<R: Read>(reader: &mut R) -> Result<Ifo, IfoError> {
    let gff = read_gff(reader)?;
    Ifo::from_gff(&gff)
}

/// Reads typed IFO data directly from bytes.
///
/// # Errors
///
/// [`IfoError::Gff`] when `bytes` are not a readable GFF, and
/// [`IfoError::UnsupportedFileType`] when they are a GFF of some other format,
/// carrying the fourcc that was found.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_ifo_from_bytes(bytes: &[u8]) -> Result<Ifo, IfoError> {
    let gff = read_gff_from_bytes(bytes)?;
    Ifo::from_gff(&gff)
}

/// Authors the IFO file the typed view describes, into a writer.
///
/// # Errors
///
/// [`IfoError::Gff`] when the writer fails or a value will not encode. The
/// typed view fixes the file type, so `UnsupportedFileType` cannot arise on
/// this side.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, ifo))
)]
pub fn author_ifo<W: Write>(writer: &mut W, ifo: &Ifo) -> Result<(), IfoError> {
    let gff = ifo.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Authors the IFO file the typed view describes, as bytes.
///
/// # Errors
///
/// [`IfoError::Gff`] when a value will not encode. Writing into a `Vec` has no
/// I/O to fail at.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(ifo)))]
pub fn author_ifo_to_vec(ifo: &Ifo) -> Result<Vec<u8>, IfoError> {
    let mut cursor = Cursor::new(Vec::new());
    author_ifo(&mut cursor, ifo)?;
    Ok(cursor.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_core::StrRef;
    use rakata_formats::schema::{HasSchema, Shape};
    use rakata_formats::{gff_label, GffValue};

    /// Build a minimal IFO GFF for testing.
    fn make_test_ifo_gff() -> Gff {
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("Mod_IsSaveGame"), GffValue::UInt8(0));
        root.push_field(gff_label!("Mod_IsNWMFile"), GffValue::UInt8(0));
        root.push_field(gff_label!("Mod_ID"), GffValue::Binary(vec![0xAB; 32]));
        root.push_field(gff_label!("Mod_Creator_ID"), GffValue::Int32(42));
        root.push_field(gff_label!("Mod_Version"), GffValue::UInt32(3));
        root.push_field(gff_label!("Mod_Tag"), GffValue::String("end_m01aa".into()));
        root.push_field(
            gff_label!("Mod_Name"),
            GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(42000))),
        );
        root.push_field(
            gff_label!("Mod_Description"),
            GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(42001))),
        );
        root.push_field(
            gff_label!("Mod_StartMovie"),
            GffValue::resref_lit("leclogo"),
        );
        root.push_field(gff_label!("Mod_Entry_Area"), GffValue::resref_lit("m01aa"));
        root.push_field(gff_label!("Mod_Entry_X"), GffValue::Single(10.5));
        root.push_field(gff_label!("Mod_Entry_Y"), GffValue::Single(20.3));
        root.push_field(gff_label!("Mod_Entry_Z"), GffValue::Single(0.0));
        root.push_field(gff_label!("Mod_Entry_Dir_X"), GffValue::Single(0.0));
        root.push_field(gff_label!("Mod_Entry_Dir_Y"), GffValue::Single(1.0));
        root.push_field(gff_label!("Mod_MinPerHour"), GffValue::UInt8(2));
        root.push_field(gff_label!("Mod_DawnHour"), GffValue::UInt8(6));
        root.push_field(gff_label!("Mod_DuskHour"), GffValue::UInt8(18));
        root.push_field(gff_label!("Mod_XPScale"), GffValue::UInt8(10));

        root.push_field(
            gff_label!("Mod_OnHeartbeat"),
            GffValue::resref_lit("k_mod_hb"),
        );
        root.push_field(gff_label!("Mod_OnUsrDefined"), GffValue::resref_lit(""));
        root.push_field(
            gff_label!("Mod_OnModLoad"),
            GffValue::resref_lit("k_mod_load"),
        );
        root.push_field(
            gff_label!("Mod_OnModStart"),
            GffValue::resref_lit("k_mod_start"),
        );
        root.push_field(
            gff_label!("Mod_OnClientEntr"),
            GffValue::resref_lit("k_mod_enter"),
        );
        root.push_field(gff_label!("Mod_OnClientLeav"), GffValue::resref_lit(""));
        root.push_field(
            gff_label!("Mod_OnActvtItem"),
            GffValue::resref_lit("k_act_item"),
        );
        root.push_field(
            gff_label!("Mod_OnAcquirItem"),
            GffValue::resref_lit("k_acq_item"),
        );
        root.push_field(gff_label!("Mod_OnUnAqreItem"), GffValue::resref_lit(""));
        root.push_field(
            gff_label!("Mod_OnPlrDeath"),
            GffValue::resref_lit("k_plr_death"),
        );
        root.push_field(
            gff_label!("Mod_OnPlrDying"),
            GffValue::resref_lit("k_plr_dying"),
        );
        root.push_field(gff_label!("Mod_OnSpawnBtnDn"), GffValue::resref_lit(""));
        root.push_field(
            gff_label!("Mod_OnPlrRest"),
            GffValue::resref_lit("k_plr_rest"),
        );
        root.push_field(gff_label!("Mod_OnPlrLvlUp"), GffValue::resref_lit(""));
        root.push_field(gff_label!("Mod_OnEquipItem"), GffValue::resref_lit(""));

        // Area list with two areas.
        let mut a1 = GffStruct::new(6);
        a1.push_field(gff_label!("Area_Name"), GffValue::resref_lit("m01aa"));
        let mut a2 = GffStruct::new(6);
        a2.push_field(gff_label!("Area_Name"), GffValue::resref_lit("m01ab"));
        root.push_field(gff_label!("Mod_Area_list"), GffValue::List(vec![a1, a2]));

        // Empty expansion and cutscene lists.
        root.push_field(gff_label!("Mod_Expan_List"), GffValue::List(Vec::new()));
        root.push_field(gff_label!("Mod_CutSceneList"), GffValue::List(Vec::new()));

        Gff::new(*b"IFO ", root)
    }

    /// Build a save-game IFO GFF with all fields populated.
    fn make_save_game_ifo_gff() -> Gff {
        let mut gff = make_test_ifo_gff();
        // Flip save-game flag.
        for field in &mut gff.root.fields {
            if field.label == "Mod_IsSaveGame" {
                field.value = GffValue::UInt8(1);
            }
        }

        // Save-game calendar state.
        gff.root
            .push_field(gff_label!("Mod_StartYear"), GffValue::UInt32(1340));
        gff.root
            .push_field(gff_label!("Mod_StartMonth"), GffValue::UInt8(6));
        gff.root
            .push_field(gff_label!("Mod_StartDay"), GffValue::UInt8(1));
        gff.root
            .push_field(gff_label!("Mod_StartHour"), GffValue::UInt8(23));
        gff.root
            .push_field(gff_label!("Mod_StartMinute"), GffValue::UInt16(30));
        gff.root
            .push_field(gff_label!("Mod_StartSecond"), GffValue::UInt16(15));
        gff.root
            .push_field(gff_label!("Mod_StartMiliSec"), GffValue::UInt16(500));
        gff.root
            .push_field(gff_label!("Mod_Transition"), GffValue::UInt32(1));
        gff.root
            .push_field(gff_label!("Mod_PauseTime"), GffValue::UInt32(1000));
        gff.root
            .push_field(gff_label!("Mod_PauseDay"), GffValue::UInt32(5));

        // ID counters.
        gff.root
            .push_field(gff_label!("Mod_Effect_NxtId"), GffValue::UInt64(999));
        gff.root
            .push_field(gff_label!("Mod_NextCharId0"), GffValue::UInt32(10));
        gff.root
            .push_field(gff_label!("Mod_NextCharId1"), GffValue::UInt32(20));
        gff.root
            .push_field(gff_label!("Mod_NextObjId0"), GffValue::UInt32(100));
        gff.root
            .push_field(gff_label!("Mod_NextObjId1"), GffValue::UInt32(200));

        // Hak.
        gff.root
            .push_field(gff_label!("Mod_Hak"), GffValue::String("my_hak".into()));

        // Area with ObjectId.
        gff.root.fields.retain(|f| f.label != "Mod_Area_list");
        let mut a1 = GffStruct::new(6);
        a1.push_field(gff_label!("Area_Name"), GffValue::resref_lit("m01aa"));
        a1.push_field(gff_label!("ObjectId"), GffValue::UInt32(0x7F00_0001));
        gff.root
            .push_field(gff_label!("Mod_Area_list"), GffValue::List(vec![a1]));

        // Player list.
        let mut player = GffStruct::new(0);
        player.push_field(
            gff_label!("Mod_CommntyName"),
            GffValue::String("TestPlayer".into()),
        );
        use rakata_formats::GffLocalizedSubstring;
        let first = GffLocalizedString {
            string_ref: StrRef::invalid(),
            substrings: vec![GffLocalizedSubstring {
                string_id: 0,
                text: "Revan".into(),
            }],
        };
        player.push_field(
            gff_label!("Mod_FirstName"),
            GffValue::LocalizedString(first),
        );
        player.push_field(
            gff_label!("Mod_LastName"),
            GffValue::LocalizedString(GffLocalizedString::new(StrRef::invalid())),
        );
        player.push_field(gff_label!("Mod_IsPrimaryPlr"), GffValue::UInt8(1));
        gff.root
            .push_field(gff_label!("Mod_PlayerList"), GffValue::List(vec![player]));

        // Tokens.
        let mut token = GffStruct::new(7);
        token.push_field(gff_label!("Mod_TokensNumber"), GffValue::UInt32(0));
        token.push_field(
            gff_label!("Mod_TokensValue"),
            GffValue::String("Revan".into()),
        );
        gff.root
            .push_field(gff_label!("Mod_Tokens"), GffValue::List(vec![token]));

        // Expansion list.
        gff.root.fields.retain(|f| f.label != "Mod_Expan_List");
        let mut exp = GffStruct::new(0);
        exp.push_field(
            gff_label!("Expansion_Name"),
            GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(100))),
        );
        exp.push_field(gff_label!("Expansion_ID"), GffValue::Int32(1));
        gff.root
            .push_field(gff_label!("Mod_Expan_List"), GffValue::List(vec![exp]));

        // Cutscene list.
        gff.root.fields.retain(|f| f.label != "Mod_CutSceneList");
        let mut cs = GffStruct::new(1);
        cs.push_field(
            gff_label!("CutScene_Name"),
            GffValue::resref_lit("cs_intro"),
        );
        cs.push_field(gff_label!("CutScene_ID"), GffValue::UInt32(0));
        gff.root
            .push_field(gff_label!("Mod_CutSceneList"), GffValue::List(vec![cs]));

        gff
    }

    #[test]
    fn reads_core_ifo_fields() {
        let gff = make_test_ifo_gff();
        let ifo = Ifo::from_gff(&gff).expect("must parse");

        assert_eq!(ifo.tag, "end_m01aa");
        assert_eq!(ifo.name.string_ref.raw(), 42000);
        assert_eq!(ifo.description.string_ref.raw(), 42001);
        assert_eq!(ifo.start_movie, "leclogo");
        assert_eq!(ifo.entry_area, "m01aa");
        assert_eq!(ifo.entry_x, 10.5);
        assert_eq!(ifo.entry_y, 20.3);
        assert_eq!(ifo.entry_z, 0.0);
        assert_eq!(ifo.entry_dir_x, 0.0);
        assert_eq!(ifo.entry_dir_y, 1.0);
        assert_eq!(ifo.min_per_hour, 2);
        assert_eq!(ifo.dawn_hour, 6);
        assert_eq!(ifo.dusk_hour, 18);
        assert_eq!(ifo.xp_scale, 10);
    }

    #[test]
    fn reads_root_identity_fields() {
        let gff = make_test_ifo_gff();
        let ifo = Ifo::from_gff(&gff).expect("must parse");

        assert!(!ifo.is_save_game);
        assert!(!ifo.is_nwm_file);
        assert!(ifo.nwm_res_name.is_empty());
        assert_eq!(ifo.module_id, vec![0xAB; 32]);
        assert_eq!(ifo.creator_id, 42);
        assert_eq!(ifo.version, 3);
    }

    #[test]
    fn a_module_id_of_any_length_survives_a_round_trip() {
        // Vanilla `module.ifo` carries 16 bytes here and a savegame carries
        // 32. Requiring one length replaced the other with zeros, silently,
        // on every vanilla module in the game.
        for length in [0, 1, 15, 16, 17, 31, 32, 33, 64] {
            let mut root = GffStruct::new(-1);
            root.push_field(gff_label!("Mod_ID"), GffValue::Binary(vec![0xCD; length]));
            let ifo = Ifo::from_gff(&Gff::new(*b"IFO ", root)).expect("must parse");

            assert_eq!(
                ifo.module_id,
                vec![0xCD; length],
                "a {length}-byte Mod_ID must survive the read"
            );
            assert_eq!(
                Ifo::from_gff(&ifo.to_gff()).expect("must parse").module_id,
                vec![0xCD; length],
                "a {length}-byte Mod_ID must survive the write"
            );
        }
    }

    #[test]
    fn reads_scripts() {
        let gff = make_test_ifo_gff();
        let ifo = Ifo::from_gff(&gff).expect("must parse");

        assert_eq!(ifo.on_heartbeat, "k_mod_hb");
        assert_eq!(ifo.on_user_defined, "");
        assert_eq!(ifo.on_mod_load, "k_mod_load");
        assert_eq!(ifo.on_mod_start, "k_mod_start");
        assert_eq!(ifo.on_client_enter, "k_mod_enter");
        assert_eq!(ifo.on_client_leave, "");
        assert_eq!(ifo.on_activate_item, "k_act_item");
        assert_eq!(ifo.on_acquire_item, "k_acq_item");
        assert_eq!(ifo.on_unacquire_item, "");
        assert_eq!(ifo.on_player_death, "k_plr_death");
        assert_eq!(ifo.on_player_dying, "k_plr_dying");
        assert_eq!(ifo.on_spawn_btn_down, "");
        assert_eq!(ifo.on_player_rest, "k_plr_rest");
        assert_eq!(ifo.on_player_level_up, "");
        assert_eq!(ifo.on_equip_item, "");
    }

    #[test]
    fn reads_area_list() {
        let gff = make_test_ifo_gff();
        let ifo = Ifo::from_gff(&gff).expect("must parse");

        assert_eq!(ifo.areas.len(), 2);
        assert_eq!(ifo.areas[0].area_name, "m01aa");
        // Absent, so the placeholder rather than object zero. This test
        // asserted `0` while the reader defaulted there, which is a test and
        // an implementation sharing one mistake rather than confirming each
        // other.
        assert_eq!(ifo.areas[0].object_id, ObjectId::INVALID);
        assert_eq!(ifo.areas[1].area_name, "m01ab");
        assert_eq!(ifo.areas[1].object_id, ObjectId::INVALID);
    }

    #[test]
    fn reads_save_game_fields() {
        let gff = make_save_game_ifo_gff();
        let ifo = Ifo::from_gff(&gff).expect("must parse");

        assert!(ifo.is_save_game);
        assert_eq!(ifo.start_year, 1340);
        assert_eq!(ifo.start_month, 6);
        assert_eq!(ifo.start_day, 1);
        assert_eq!(ifo.start_hour, 23);
        assert_eq!(ifo.start_minute, 30);
        assert_eq!(ifo.start_second, 15);
        assert_eq!(ifo.start_millisecond, 500);
        assert_eq!(ifo.transition, 1);
        assert_eq!(ifo.pause_time, 1000);
        assert_eq!(ifo.pause_day, 5);
        assert_eq!(ifo.effect_next_id, 999);
        assert_eq!(ifo.next_char_id_0, 10);
        assert_eq!(ifo.next_char_id_1, 20);
        assert_eq!(ifo.next_obj_id_0, 100);
        assert_eq!(ifo.next_obj_id_1, 200);
        assert_eq!(ifo.hak, "my_hak");
    }

    #[test]
    fn reads_area_object_id() {
        let gff = make_save_game_ifo_gff();
        let ifo = Ifo::from_gff(&gff).expect("must parse");

        assert_eq!(ifo.areas.len(), 1);
        assert_eq!(ifo.areas[0].area_name, "m01aa");
        assert_eq!(ifo.areas[0].object_id, ObjectId::new(0x7F00_0001));
    }

    #[test]
    fn reads_player_list() {
        let gff = make_save_game_ifo_gff();
        let ifo = Ifo::from_gff(&gff).expect("must parse");

        assert_eq!(ifo.player_list.len(), 1);
        assert_eq!(ifo.player_list[0].community_name, "TestPlayer");
        assert!(ifo.player_list[0].is_primary_player);
        assert_eq!(ifo.player_list[0].first_name.substrings[0].text, "Revan");
    }

    #[test]
    fn reads_tokens() {
        let gff = make_save_game_ifo_gff();
        let ifo = Ifo::from_gff(&gff).expect("must parse");

        assert_eq!(ifo.tokens.len(), 1);
        assert_eq!(ifo.tokens[0].token_number, 0);
        assert_eq!(ifo.tokens[0].token_value, "Revan");
    }

    #[test]
    fn reads_expansion_list() {
        let gff = make_save_game_ifo_gff();
        let ifo = Ifo::from_gff(&gff).expect("must parse");

        assert_eq!(ifo.expansion_list.len(), 1);
        assert_eq!(ifo.expansion_list[0].expansion_name.string_ref.raw(), 100);
        assert_eq!(ifo.expansion_list[0].expansion_id, 1);
    }

    #[test]
    fn reads_cutscene_list() {
        let gff = make_save_game_ifo_gff();
        let ifo = Ifo::from_gff(&gff).expect("must parse");

        assert_eq!(ifo.cutscene_list.len(), 1);
        assert_eq!(ifo.cutscene_list[0].cutscene_name, "cs_intro");
        assert_eq!(ifo.cutscene_list[0].cutscene_id, 0);
    }

    #[test]
    fn all_fields_survive_typed_roundtrip() {
        let gff = make_save_game_ifo_gff();
        let ifo = Ifo::from_gff(&gff).expect("typed parse");
        let bytes = author_ifo_to_vec(&ifo).expect("write succeeds");
        let reparsed = read_ifo_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(ifo, reparsed);
    }

    #[test]
    fn typed_edits_roundtrip_through_gff_writer() {
        let gff = make_test_ifo_gff();
        let mut ifo = Ifo::from_gff(&gff).expect("must parse");
        ifo.tag = "end_m01ab".into();
        ifo.entry_area = ResRef::new("m01ab").expect("valid test resref");
        ifo.entry_x = 50.0;
        ifo.areas.push(IfoArea {
            area_name: ResRef::new("m01ac").expect("valid test resref"),
            object_id: ObjectId::new(0),
        });

        let bytes = author_ifo_to_vec(&ifo).expect("write succeeds");
        let reparsed = read_ifo_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(reparsed.tag, "end_m01ab");
        assert_eq!(reparsed.entry_area, "m01ab");
        assert_eq!(reparsed.entry_x, 50.0);
        assert_eq!(reparsed.areas.len(), 3);
        assert_eq!(reparsed.areas[2].area_name, "m01ac");
    }

    #[test]
    fn read_ifo_from_reader_matches_bytes_path() {
        let gff = make_test_ifo_gff();
        let bytes = {
            let mut c = Cursor::new(Vec::new());
            write_gff(&mut c, &gff).expect("test fixture must be valid");
            c.into_inner()
        };

        let mut cursor = Cursor::new(&bytes);
        let via_reader = read_ifo(&mut cursor).expect("reader parse succeeds");
        let via_bytes = read_ifo_from_bytes(&bytes).expect("bytes parse succeeds");

        assert_eq!(via_reader, via_bytes);
    }

    #[test]
    fn rejects_non_ifo_file_type() {
        let mut gff = make_test_ifo_gff();
        gff.file_type = *b"UTT ";

        let err = Ifo::from_gff(&gff).expect_err("UTT must be rejected as IFO input");
        assert!(matches!(
            err,
            IfoError::UnsupportedFileType(file_type) if file_type == *b"UTT "
        ));
    }

    #[test]
    fn write_ifo_matches_direct_gff_writer() {
        let gff = make_test_ifo_gff();
        let ifo = Ifo::from_gff(&gff).expect("must parse");

        let via_typed = author_ifo_to_vec(&ifo).expect("typed write succeeds");

        let mut direct = Cursor::new(Vec::new());
        write_gff(&mut direct, &ifo.to_gff()).expect("direct write succeeds");

        assert_eq!(via_typed, direct.into_inner());
    }

    #[test]
    fn empty_area_list_ok() {
        let mut gff = make_test_ifo_gff();
        gff.root.fields.retain(|f| f.label != "Mod_Area_list");

        let ifo = Ifo::from_gff(&gff).expect("must parse");
        assert!(ifo.areas.is_empty());
    }

    #[test]
    fn schema_field_count() {
        assert_eq!(Ifo::schema().len(), 59);
    }

    #[test]
    fn schema_no_duplicate_labels() {
        let mut labels: Vec<&str> = Ifo::schema().iter().map(|f| f.label.as_str()).collect();
        labels.sort_unstable();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in IFO schema");
    }

    #[test]
    fn schema_lists_carry_their_elements() {
        let element_count = |label: &str| {
            let field = Ifo::schema()
                .iter()
                .find(|f| f.label.as_str() == label)
                .expect("declared");
            match field.shape {
                // Summed across parts: a schema is a sequence so a shared part
                // can be referenced rather than copied.
                Shape::List { element, .. } => element.iter().map(|p| p.len()).sum::<usize>(),
                other => panic!("{label} is a list, got {other:?}"),
            }
        };
        assert_eq!(element_count("Mod_Expan_List"), 2);
        assert_eq!(element_count("Mod_CutSceneList"), 2);
        assert_eq!(element_count("Mod_Area_list"), 2);
        assert_eq!(element_count("Mod_PlayerList"), 4);
        assert_eq!(element_count("Mod_Tokens"), 2);

        // The three the view models nothing behind still have to be
        // recognised, so they are lists and structs with no child schema.
        assert_eq!(element_count("Creature List"), 0);
        assert_eq!(element_count("VarTable"), 0);
        let Shape::Struct { fields } = Ifo::schema()
            .iter()
            .find(|f| f.label.as_str() == "SWVarTable")
            .expect("declared")
            .shape
        else {
            panic!("SWVarTable is a struct");
        };
        assert!(fields.is_empty());
    }
}
