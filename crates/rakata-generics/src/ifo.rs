//! IFO (`.ifo`) typed generic wrapper.
//!
//! IFO resources are GFF-backed module info files that define a module's
//! identity, entry point, time settings, scripts, and area list.
//!
//! ## Scope
//! - Typed access for module identity, entry point, time/day-night, XP scale.
//! - Typed area list (`Mod_Area_list`) with per-entry area name.
//! - Typed script hooks (15 module-level event scripts).
//! - Loss-aware conversion via `source_root` preserves save-game-only fields
//!   (calendar state, ID counters, player list, tokens, variable tables).
//!
//! ## Field Layout (simplified)
//! ```text
//! IFO root struct
//! +-- Mod_Tag / Mod_Name / Mod_Description
//! +-- Mod_Entry_Area / Mod_Entry_X / Mod_Entry_Y / Mod_Entry_Z
//! +-- Mod_Entry_Dir_X / Mod_Entry_Dir_Y / Mod_StartMovie
//! +-- Mod_MinPerHour / Mod_DawnHour / Mod_DuskHour / Mod_XPScale
//! +-- Mod_On* (15 script hooks)
//! +-- Mod_Area_list[]
//! |   +-- Area_Name
//! `-- additional fields preserved via source template
//! ```

use std::io::{Cursor, Read, Write};

use crate::gff_helpers::{get_f32, get_locstring, get_resref, get_string, get_u8, upsert_field};
use rakata_core::StrRef;
use rakata_formats::{
    gff_schema::{FieldSchema, GffSchema, GffType},
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffStruct,
    GffValue,
};
use thiserror::Error;

/// Typed IFO model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq)]
pub struct Ifo {
    // --- Identity ---
    /// Module tag (`Mod_Tag`).
    pub tag: String,
    /// Localized module name (`Mod_Name`).
    pub name: GffLocalizedString,
    /// Localized module description (`Mod_Description`).
    pub description: GffLocalizedString,

    // --- Entry point ---
    /// Introductory movie (`Mod_StartMovie`).
    pub start_movie: String,
    /// Entry area resref (`Mod_Entry_Area`).
    pub entry_area: String,
    /// Entry X coordinate (`Mod_Entry_X`).
    pub entry_x: f32,
    /// Entry Y coordinate (`Mod_Entry_Y`).
    pub entry_y: f32,
    /// Entry Z coordinate (`Mod_Entry_Z`).
    pub entry_z: f32,
    /// Entry facing direction X (`Mod_Entry_Dir_X`).
    pub entry_dir_x: f32,
    /// Entry facing direction Y (`Mod_Entry_Dir_Y`).
    pub entry_dir_y: f32,

    // --- Time / day-night ---
    /// Minutes per game hour (`Mod_MinPerHour`).
    pub min_per_hour: u8,
    /// Dawn hour (`Mod_DawnHour`).
    pub dawn_hour: u8,
    /// Dusk hour (`Mod_DuskHour`).
    pub dusk_hour: u8,
    /// XP scale multiplier (`Mod_XPScale`).
    pub xp_scale: u8,

    // --- Scripts (15) ---
    /// On-heartbeat script (`Mod_OnHeartbeat`).
    pub on_heartbeat: String,
    /// On-user-defined script (`Mod_OnUsrDefined`).
    pub on_user_defined: String,
    /// On-module-load script (`Mod_OnModLoad`).
    pub on_mod_load: String,
    /// On-module-start script (`Mod_OnModStart`).
    pub on_mod_start: String,
    /// On-client-enter script (`Mod_OnClientEntr`).
    pub on_client_enter: String,
    /// On-client-leave script (`Mod_OnClientLeav`).
    pub on_client_leave: String,
    /// On-activate-item script (`Mod_OnActvtItem`).
    pub on_activate_item: String,
    /// On-acquire-item script (`Mod_OnAcquirItem`).
    pub on_acquire_item: String,
    /// On-unacquire-item script (`Mod_OnUnAqreItem`).
    pub on_unacquire_item: String,
    /// On-player-death script (`Mod_OnPlrDeath`).
    pub on_player_death: String,
    /// On-player-dying script (`Mod_OnPlrDying`).
    pub on_player_dying: String,
    /// On-spawn-button-down script (`Mod_OnSpawnBtnDn`).
    pub on_spawn_btn_down: String,
    /// On-player-rest script (`Mod_OnPlrRest`).
    pub on_player_rest: String,
    /// On-player-level-up script (`Mod_OnPlrLvlUp`).
    pub on_player_level_up: String,
    /// On-equip-item script (`Mod_OnEquipItem`).
    pub on_equip_item: String,

    // --- Area list ---
    /// Module areas (`Mod_Area_list`). Each entry is an area resref.
    pub areas: Vec<String>,

    source_root: Option<GffStruct>,
}

impl Default for Ifo {
    fn default() -> Self {
        Self {
            tag: String::new(),
            name: GffLocalizedString::new(StrRef::invalid()),
            description: GffLocalizedString::new(StrRef::invalid()),
            start_movie: String::new(),
            entry_area: String::new(),
            entry_x: 0.0,
            entry_y: 0.0,
            entry_z: 0.0,
            entry_dir_x: 0.0,
            entry_dir_y: 0.0,
            min_per_hour: 2,
            dawn_hour: 6,
            dusk_hour: 18,
            xp_scale: 10,
            on_heartbeat: String::new(),
            on_user_defined: String::new(),
            on_mod_load: String::new(),
            on_mod_start: String::new(),
            on_client_enter: String::new(),
            on_client_leave: String::new(),
            on_activate_item: String::new(),
            on_acquire_item: String::new(),
            on_unacquire_item: String::new(),
            on_player_death: String::new(),
            on_player_dying: String::new(),
            on_spawn_btn_down: String::new(),
            on_player_rest: String::new(),
            on_player_level_up: String::new(),
            on_equip_item: String::new(),
            areas: Vec::new(),
            source_root: None,
        }
    }
}

impl Ifo {
    /// Creates an empty IFO value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds typed IFO data from a parsed GFF container.
    pub fn from_gff(gff: &Gff) -> Result<Self, IfoError> {
        if gff.file_type != *b"IFO " && gff.file_type != *b"GFF " {
            return Err(IfoError::UnsupportedFileType(gff.file_type));
        }

        let root = &gff.root;

        let areas = match root.field("Mod_Area_list") {
            Some(GffValue::List(elements)) => elements
                .iter()
                .filter_map(|s| get_resref(s, "Area_Name"))
                .collect(),
            _ => Vec::new(),
        };

        Ok(Self {
            tag: get_string(root, "Mod_Tag").unwrap_or_default(),
            name: get_locstring(root, "Mod_Name")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            description: get_locstring(root, "Mod_Description")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            start_movie: get_resref(root, "Mod_StartMovie").unwrap_or_default(),
            entry_area: get_resref(root, "Mod_Entry_Area").unwrap_or_default(),
            entry_x: get_f32(root, "Mod_Entry_X").unwrap_or(0.0),
            entry_y: get_f32(root, "Mod_Entry_Y").unwrap_or(0.0),
            entry_z: get_f32(root, "Mod_Entry_Z").unwrap_or(0.0),
            entry_dir_x: get_f32(root, "Mod_Entry_Dir_X").unwrap_or(0.0),
            entry_dir_y: get_f32(root, "Mod_Entry_Dir_Y").unwrap_or(0.0),
            min_per_hour: get_u8(root, "Mod_MinPerHour").unwrap_or(2),
            dawn_hour: get_u8(root, "Mod_DawnHour").unwrap_or(6),
            dusk_hour: get_u8(root, "Mod_DuskHour").unwrap_or(18),
            xp_scale: get_u8(root, "Mod_XPScale").unwrap_or(10),
            on_heartbeat: get_resref(root, "Mod_OnHeartbeat").unwrap_or_default(),
            on_user_defined: get_resref(root, "Mod_OnUsrDefined").unwrap_or_default(),
            on_mod_load: get_resref(root, "Mod_OnModLoad").unwrap_or_default(),
            on_mod_start: get_resref(root, "Mod_OnModStart").unwrap_or_default(),
            on_client_enter: get_resref(root, "Mod_OnClientEntr").unwrap_or_default(),
            on_client_leave: get_resref(root, "Mod_OnClientLeav").unwrap_or_default(),
            on_activate_item: get_resref(root, "Mod_OnActvtItem").unwrap_or_default(),
            on_acquire_item: get_resref(root, "Mod_OnAcquirItem").unwrap_or_default(),
            on_unacquire_item: get_resref(root, "Mod_OnUnAqreItem").unwrap_or_default(),
            on_player_death: get_resref(root, "Mod_OnPlrDeath").unwrap_or_default(),
            on_player_dying: get_resref(root, "Mod_OnPlrDying").unwrap_or_default(),
            on_spawn_btn_down: get_resref(root, "Mod_OnSpawnBtnDn").unwrap_or_default(),
            on_player_rest: get_resref(root, "Mod_OnPlrRest").unwrap_or_default(),
            on_player_level_up: get_resref(root, "Mod_OnPlrLvlUp").unwrap_or_default(),
            on_equip_item: get_resref(root, "Mod_OnEquipItem").unwrap_or_default(),
            areas,
            source_root: Some(root.clone()),
        })
    }

    /// Converts this typed IFO value into a GFF container.
    ///
    /// If this value originated from [`Self::from_gff`], unmodeled fields are
    /// preserved by mutating a cloned source template.
    pub fn to_gff(&self) -> Gff {
        let mut root = self
            .source_root
            .clone()
            .unwrap_or_else(|| GffStruct::new(-1));

        upsert_field(&mut root, "Mod_Tag", GffValue::String(self.tag.clone()));
        upsert_field(
            &mut root,
            "Mod_Name",
            GffValue::LocalizedString(self.name.clone()),
        );
        upsert_field(
            &mut root,
            "Mod_Description",
            GffValue::LocalizedString(self.description.clone()),
        );
        upsert_field(
            &mut root,
            "Mod_StartMovie",
            GffValue::ResRef(self.start_movie.clone()),
        );
        upsert_field(
            &mut root,
            "Mod_Entry_Area",
            GffValue::ResRef(self.entry_area.clone()),
        );
        upsert_field(&mut root, "Mod_Entry_X", GffValue::Single(self.entry_x));
        upsert_field(&mut root, "Mod_Entry_Y", GffValue::Single(self.entry_y));
        upsert_field(&mut root, "Mod_Entry_Z", GffValue::Single(self.entry_z));
        upsert_field(
            &mut root,
            "Mod_Entry_Dir_X",
            GffValue::Single(self.entry_dir_x),
        );
        upsert_field(
            &mut root,
            "Mod_Entry_Dir_Y",
            GffValue::Single(self.entry_dir_y),
        );
        upsert_field(
            &mut root,
            "Mod_MinPerHour",
            GffValue::UInt8(self.min_per_hour),
        );
        upsert_field(&mut root, "Mod_DawnHour", GffValue::UInt8(self.dawn_hour));
        upsert_field(&mut root, "Mod_DuskHour", GffValue::UInt8(self.dusk_hour));
        upsert_field(&mut root, "Mod_XPScale", GffValue::UInt8(self.xp_scale));

        // Scripts
        upsert_field(
            &mut root,
            "Mod_OnHeartbeat",
            GffValue::ResRef(self.on_heartbeat.clone()),
        );
        upsert_field(
            &mut root,
            "Mod_OnUsrDefined",
            GffValue::ResRef(self.on_user_defined.clone()),
        );
        upsert_field(
            &mut root,
            "Mod_OnModLoad",
            GffValue::ResRef(self.on_mod_load.clone()),
        );
        upsert_field(
            &mut root,
            "Mod_OnModStart",
            GffValue::ResRef(self.on_mod_start.clone()),
        );
        upsert_field(
            &mut root,
            "Mod_OnClientEntr",
            GffValue::ResRef(self.on_client_enter.clone()),
        );
        upsert_field(
            &mut root,
            "Mod_OnClientLeav",
            GffValue::ResRef(self.on_client_leave.clone()),
        );
        upsert_field(
            &mut root,
            "Mod_OnActvtItem",
            GffValue::ResRef(self.on_activate_item.clone()),
        );
        upsert_field(
            &mut root,
            "Mod_OnAcquirItem",
            GffValue::ResRef(self.on_acquire_item.clone()),
        );
        upsert_field(
            &mut root,
            "Mod_OnUnAqreItem",
            GffValue::ResRef(self.on_unacquire_item.clone()),
        );
        upsert_field(
            &mut root,
            "Mod_OnPlrDeath",
            GffValue::ResRef(self.on_player_death.clone()),
        );
        upsert_field(
            &mut root,
            "Mod_OnPlrDying",
            GffValue::ResRef(self.on_player_dying.clone()),
        );
        upsert_field(
            &mut root,
            "Mod_OnSpawnBtnDn",
            GffValue::ResRef(self.on_spawn_btn_down.clone()),
        );
        upsert_field(
            &mut root,
            "Mod_OnPlrRest",
            GffValue::ResRef(self.on_player_rest.clone()),
        );
        upsert_field(
            &mut root,
            "Mod_OnPlrLvlUp",
            GffValue::ResRef(self.on_player_level_up.clone()),
        );
        upsert_field(
            &mut root,
            "Mod_OnEquipItem",
            GffValue::ResRef(self.on_equip_item.clone()),
        );

        // Area list — rebuild from typed data. We only model the area name;
        // ObjectId is save-game-only and not present in template IFO files.
        let area_structs: Vec<GffStruct> = self
            .areas
            .iter()
            .map(|name| {
                let mut s = GffStruct::new(6);
                s.push_field("Area_Name", GffValue::ResRef(name.clone()));
                s
            })
            .collect();
        upsert_field(&mut root, "Mod_Area_list", GffValue::List(area_structs));

        Gff::new(*b"IFO ", root)
    }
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
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_ifo<R: Read>(reader: &mut R) -> Result<Ifo, IfoError> {
    let gff = read_gff(reader)?;
    Ifo::from_gff(&gff)
}

/// Reads typed IFO data directly from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_ifo_from_bytes(bytes: &[u8]) -> Result<Ifo, IfoError> {
    let gff = read_gff_from_bytes(bytes)?;
    Ifo::from_gff(&gff)
}

/// Writes typed IFO data to an output writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, ifo))
)]
pub fn write_ifo<W: Write>(writer: &mut W, ifo: &Ifo) -> Result<(), IfoError> {
    let gff = ifo.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Serializes typed IFO data into a byte vector.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(ifo)))]
pub fn write_ifo_to_vec(ifo: &Ifo) -> Result<Vec<u8>, IfoError> {
    let mut cursor = Cursor::new(Vec::new());
    write_ifo(&mut cursor, ifo)?;
    Ok(cursor.into_inner())
}

/// IFO `Mod_Expan_List` list entry child schema.
static EXPANSION_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Expansion_Name",
        expected_type: GffType::LocalizedString,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Expansion_ID",
        expected_type: GffType::Int32,
        required: false,
        children: None,
    },
];

/// IFO `Mod_CutSceneList` list entry child schema.
static CUTSCENE_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "CutScene_Name",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "CutScene_ID",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
];

/// IFO `Mod_Area_list` list entry child schema.
static AREA_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Area_Name",
        expected_type: GffType::ResRef,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
];

/// IFO `Mod_PlayerList` list entry child schema.
static PLAYER_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Mod_CommntyName",
        expected_type: GffType::String,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Mod_FirstName",
        expected_type: GffType::LocalizedString,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Mod_LastName",
        expected_type: GffType::LocalizedString,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Mod_IsPrimaryPlr",
        expected_type: GffType::UInt8,
        required: false,
        children: None,
    },
];

/// IFO `Mod_Tokens` list entry child schema.
static TOKENS_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Mod_TokensNumber",
        expected_type: GffType::UInt32,
        required: false,
        children: None,
    },
    FieldSchema {
        label: "Mod_TokensValue",
        expected_type: GffType::String,
        required: false,
        children: None,
    },
];

impl GffSchema for Ifo {
    fn schema() -> &'static [FieldSchema] {
        static SCHEMA: &[FieldSchema] = &[
            // --- Module identity ---
            FieldSchema {
                label: "Mod_ID",
                expected_type: GffType::Binary,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Creator_ID",
                expected_type: GffType::Int32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Version",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Name",
                expected_type: GffType::LocalizedString,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Description",
                expected_type: GffType::LocalizedString,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Tag",
                expected_type: GffType::String,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_IsSaveGame",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_IsNWMFile",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_NWMResName",
                expected_type: GffType::String,
                required: false,
                children: None,
            },
            // --- Entry point ---
            FieldSchema {
                label: "Mod_StartMovie",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Entry_Area",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Entry_X",
                expected_type: GffType::Single,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Entry_Y",
                expected_type: GffType::Single,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Entry_Z",
                expected_type: GffType::Single,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Entry_Dir_X",
                expected_type: GffType::Single,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Entry_Dir_Y",
                expected_type: GffType::Single,
                required: false,
                children: None,
            },
            // --- Time / day-night ---
            FieldSchema {
                label: "Mod_MinPerHour",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_DawnHour",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_DuskHour",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_XPScale",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            // --- Save-game-only: calendar state ---
            FieldSchema {
                label: "Mod_StartYear",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_StartMonth",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_StartDay",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_StartHour",
                expected_type: GffType::UInt8,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_Transition",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_StartMinute",
                expected_type: GffType::UInt16,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_StartSecond",
                expected_type: GffType::UInt16,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_StartMiliSec",
                expected_type: GffType::UInt16,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_PauseTime",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_PauseDay",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            // --- Save-game-only: ID counters ---
            FieldSchema {
                label: "Mod_Effect_NxtId",
                expected_type: GffType::UInt64,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_NextCharId0",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_NextCharId1",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_NextObjId0",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_NextObjId1",
                expected_type: GffType::UInt32,
                required: false,
                children: None,
            },
            // --- Save-game-only: Mod_Hak ---
            FieldSchema {
                label: "Mod_Hak",
                expected_type: GffType::String,
                required: false,
                children: None,
            },
            // --- Scripts (15 total, all ResRef) ---
            FieldSchema {
                label: "Mod_OnHeartbeat",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnUsrDefined",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnModLoad",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnModStart",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnClientEntr",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnClientLeav",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnActvtItem",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnAcquirItem",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnUnAqreItem",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnPlrDeath",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnPlrDying",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnSpawnBtnDn",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnPlrRest",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnPlrLvlUp",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "Mod_OnEquipItem",
                expected_type: GffType::ResRef,
                required: false,
                children: None,
            },
            // --- Lists ---
            FieldSchema {
                label: "Mod_Expan_List",
                expected_type: GffType::List,
                required: false,
                children: Some(EXPANSION_LIST_CHILDREN),
            },
            FieldSchema {
                label: "Mod_CutSceneList",
                expected_type: GffType::List,
                required: false,
                children: Some(CUTSCENE_LIST_CHILDREN),
            },
            FieldSchema {
                label: "Mod_Area_list",
                expected_type: GffType::List,
                required: false,
                children: Some(AREA_LIST_CHILDREN),
            },
            FieldSchema {
                label: "Mod_PlayerList",
                expected_type: GffType::List,
                required: false,
                children: Some(PLAYER_LIST_CHILDREN),
            },
            FieldSchema {
                label: "Mod_Tokens",
                expected_type: GffType::List,
                required: false,
                children: Some(TOKENS_LIST_CHILDREN),
            },
            // --- Variable tables (save-game-only, standard pattern) ---
            FieldSchema {
                label: "SWVarTable",
                expected_type: GffType::Struct,
                required: false,
                children: None,
            },
            FieldSchema {
                label: "VarTable",
                expected_type: GffType::List,
                required: false,
                children: None,
            },
        ];
        SCHEMA
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a minimal IFO GFF for testing.
    fn make_test_ifo_gff() -> Gff {
        let mut root = GffStruct::new(-1);
        root.push_field("Mod_Tag", GffValue::String("end_m01aa".into()));
        root.push_field(
            "Mod_Name",
            GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(42000))),
        );
        root.push_field(
            "Mod_Description",
            GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(42001))),
        );
        root.push_field("Mod_StartMovie", GffValue::ResRef("leclogo".into()));
        root.push_field("Mod_Entry_Area", GffValue::ResRef("m01aa".into()));
        root.push_field("Mod_Entry_X", GffValue::Single(10.5));
        root.push_field("Mod_Entry_Y", GffValue::Single(20.3));
        root.push_field("Mod_Entry_Z", GffValue::Single(0.0));
        root.push_field("Mod_Entry_Dir_X", GffValue::Single(0.0));
        root.push_field("Mod_Entry_Dir_Y", GffValue::Single(1.0));
        root.push_field("Mod_MinPerHour", GffValue::UInt8(2));
        root.push_field("Mod_DawnHour", GffValue::UInt8(6));
        root.push_field("Mod_DuskHour", GffValue::UInt8(18));
        root.push_field("Mod_XPScale", GffValue::UInt8(10));

        root.push_field("Mod_OnHeartbeat", GffValue::ResRef("k_mod_hb".into()));
        root.push_field("Mod_OnUsrDefined", GffValue::ResRef("".into()));
        root.push_field("Mod_OnModLoad", GffValue::ResRef("k_mod_load".into()));
        root.push_field("Mod_OnModStart", GffValue::ResRef("k_mod_start".into()));
        root.push_field("Mod_OnClientEntr", GffValue::ResRef("k_mod_enter".into()));
        root.push_field("Mod_OnClientLeav", GffValue::ResRef("".into()));
        root.push_field("Mod_OnActvtItem", GffValue::ResRef("k_act_item".into()));
        root.push_field("Mod_OnAcquirItem", GffValue::ResRef("k_acq_item".into()));
        root.push_field("Mod_OnUnAqreItem", GffValue::ResRef("".into()));
        root.push_field("Mod_OnPlrDeath", GffValue::ResRef("k_plr_death".into()));
        root.push_field("Mod_OnPlrDying", GffValue::ResRef("k_plr_dying".into()));
        root.push_field("Mod_OnSpawnBtnDn", GffValue::ResRef("".into()));
        root.push_field("Mod_OnPlrRest", GffValue::ResRef("k_plr_rest".into()));
        root.push_field("Mod_OnPlrLvlUp", GffValue::ResRef("".into()));
        root.push_field("Mod_OnEquipItem", GffValue::ResRef("".into()));

        // Area list with two areas.
        let mut a1 = GffStruct::new(6);
        a1.push_field("Area_Name", GffValue::ResRef("m01aa".into()));
        let mut a2 = GffStruct::new(6);
        a2.push_field("Area_Name", GffValue::ResRef("m01ab".into()));
        root.push_field("Mod_Area_list", GffValue::List(vec![a1, a2]));

        Gff::new(*b"IFO ", root)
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

        assert_eq!(ifo.areas, vec!["m01aa", "m01ab"]);
    }

    #[test]
    fn preserves_unmodeled_fields_when_rebuilding_gff() {
        let mut gff = make_test_ifo_gff();
        gff.root.push_field("Mod_StartYear", GffValue::UInt32(2003));
        gff.root
            .push_field("RustUnmodeledField", GffValue::UInt32(555_444));

        let ifo = Ifo::from_gff(&gff).expect("typed parse");
        let rebuilt = ifo.to_gff();

        let year = rebuilt
            .root
            .field("Mod_StartYear")
            .expect("save-game field must remain");
        assert_eq!(year, &GffValue::UInt32(2003));

        let extra = rebuilt
            .root
            .field("RustUnmodeledField")
            .expect("unmodeled field must remain");
        assert_eq!(extra, &GffValue::UInt32(555_444));
    }

    #[test]
    fn typed_edits_roundtrip_through_gff_writer() {
        let gff = make_test_ifo_gff();
        let mut ifo = Ifo::from_gff(&gff).expect("must parse");
        ifo.tag = "end_m01ab".to_string();
        ifo.entry_area = "m01ab".to_string();
        ifo.entry_x = 50.0;
        ifo.areas.push("m01ac".to_string());

        let bytes = write_ifo_to_vec(&ifo).expect("write succeeds");
        let reparsed = read_ifo_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(reparsed.tag, "end_m01ab");
        assert_eq!(reparsed.entry_area, "m01ab");
        assert_eq!(reparsed.entry_x, 50.0);
        assert_eq!(reparsed.areas, vec!["m01aa", "m01ab", "m01ac"]);
    }

    #[test]
    fn read_ifo_from_reader_matches_bytes_path() {
        let gff = make_test_ifo_gff();
        let bytes = {
            let mut c = Cursor::new(Vec::new());
            write_gff(&mut c, &gff).unwrap();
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

        let via_typed = write_ifo_to_vec(&ifo).expect("typed write succeeds");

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
        assert_eq!(Ifo::schema().len(), 58);
    }

    #[test]
    fn schema_no_duplicate_labels() {
        let schema = Ifo::schema();
        let mut labels: Vec<&str> = schema.iter().map(|f| f.label).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in IFO schema");
    }

    #[test]
    fn schema_lists_have_children() {
        let schema = Ifo::schema();
        let expan = schema.iter().find(|f| f.label == "Mod_Expan_List").unwrap();
        assert_eq!(expan.children.unwrap().len(), 2);
        let cutscene = schema
            .iter()
            .find(|f| f.label == "Mod_CutSceneList")
            .unwrap();
        assert_eq!(cutscene.children.unwrap().len(), 2);
        let area = schema.iter().find(|f| f.label == "Mod_Area_list").unwrap();
        assert_eq!(area.children.unwrap().len(), 2);
        let player = schema.iter().find(|f| f.label == "Mod_PlayerList").unwrap();
        assert_eq!(player.children.unwrap().len(), 4);
        let tokens = schema.iter().find(|f| f.label == "Mod_Tokens").unwrap();
        assert_eq!(tokens.children.unwrap().len(), 2);
    }
}
