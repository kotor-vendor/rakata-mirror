//! UTT (`.utt`) typed generic wrapper.
//!
//! Triggers are invisible zones that act as tripwires, firing scripts, serving
//! as loading zones into another area, or springing traps when a character
//! crosses them.
//!
//! ## Field Layout (simplified)
//! ```text
//! UTT root struct
//! +-- TemplateResRef / Tag / LocalizedName / Comment
//! +-- Cursor / Type / Faction / HighlightHeight
//! +-- AutoRemoveKey / KeyName
//! +-- TrapDetectable / TrapDetectDC / TrapDisarmable / DisarmDC / TrapFlag / TrapOneShot / TrapType
//! +-- Script hooks (OnDisarm/OnTrapTriggered/OnClick/ScriptHeartbeat/ScriptOnEnter/ScriptOnExit/ScriptUserDefine)
//! +-- LinkedTo / LinkedToFlags / LinkedToModule / PartyRequired / SetByPlayerParty
//! +-- TransitionDestin (localized destination text)
//! +-- PortraitId / Portrait / LoadScreenID / PaletteID
//! ```

use std::io::{Cursor, Read, Write};

use crate::shared::{
    GitTriggerPoint, TrapCore, TrapDefaults, TrapSettings, PORTRAIT_ID_USE_RESREF,
    SCRIPT_SLOT_SEED, TRAP_TYPE_ABSENT,
};
use rakata_core::{ResRef, StrRef};
use rakata_formats::gff::{
    get_bool, get_f32, get_i32, get_locstring, get_resref, get_string, get_u16, get_u32, get_u8,
    upsert_field,
};
use rakata_formats::gff::{upsert_unless_default, upsert_unless_empty};
use rakata_formats::gff_label;
use rakata_formats::{
    gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffSchema, GffType,
        OmitAtDefault, OmitWhen, ReaderSubstitute,
    },
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffStruct,
    GffValue,
};
use thiserror::Error;

/// Typed UTT model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq)]
pub struct Utt {
    /// Trigger template resref (`TemplateResRef`).
    pub template_resref: ResRef,
    /// Trigger tag (`Tag`).
    pub tag: String,
    /// Localized trigger name (`LocalizedName`).
    pub name: GffLocalizedString,
    /// Toolset comment (`Comment`).
    pub comment: String,
    /// Auto-remove-key flag (`AutoRemoveKey`).
    pub auto_remove_key: bool,
    /// Faction identifier (`Faction`).
    pub faction_id: u32,
    /// Cursor identifier (`Cursor`).
    pub cursor_id: u8,
    /// Highlight height (`HighlightHeight`). Values <= 0.0 are ignored and default to 0.1.
    pub highlight_height: f32,
    /// Key name (`KeyName`).
    pub key_name: String,
    /// Trigger type id (`Type`). Type 1 (Transition) requires a linked destination. Type 2 (Trap) is required for trap flags to function.
    pub type_id: i32,
    /// Trap-detectable flag (`TrapDetectable`).
    pub trap_detectable: bool,
    /// Trap detect DC (`TrapDetectDC`). Ignored by the engine; trap DCs are derived dynamically from traps.2da.
    pub trap_detect_dc: u8,
    /// Trap-disarmable flag (`TrapDisarmable`).
    pub trap_disarmable: bool,
    /// Trap disarm DC (`DisarmDC`). Ignored by the engine; trap DCs are derived dynamically from traps.2da.
    pub trap_disarm_dc: u8,
    /// Trap enabled flag (`TrapFlag`). Engine ignores this if `type_id` is not 2 (Trap).
    pub is_trap: bool,
    /// Trap one-shot flag (`TrapOneShot`).
    pub trap_one_shot: bool,
    /// Trap type (`TrapType`).
    pub trap_type: u8,
    /// On-disarm script (`OnDisarm`).
    pub on_disarm: ResRef,
    /// On-trap-triggered script (`OnTrapTriggered`).
    pub on_trap_triggered: ResRef,
    /// On-click script (`OnClick`). Only fires for Transition triggers (Type 1). Ignored on Generic triggers.
    pub on_click: ResRef,
    /// On-heartbeat script (`ScriptHeartbeat`).
    pub on_heartbeat: ResRef,
    /// On-enter script (`ScriptOnEnter`).
    pub on_enter: ResRef,
    /// On-exit script (`ScriptOnExit`).
    pub on_exit: ResRef,
    /// On-user-defined script (`ScriptUserDefine`).
    pub on_user_defined: ResRef,
    /// Linked target tag (`LinkedTo`).
    pub linked_to: String,
    /// Linked target flags (`LinkedToFlags`).
    pub linked_to_flags: u8,
    /// Linked target module resref (`LinkedToModule`).
    pub linked_to_module: ResRef,
    /// Localized transition destination text (`TransitionDestin`).
    pub transition_destination: GffLocalizedString,
    /// Party-required flag (`PartyRequired`). Legacy NWN data never read by the K1 engine.
    pub party_required: bool,
    /// Set-by-player-party flag (`SetByPlayerParty`).
    pub set_by_player_party: bool,
    /// Portrait ID (`PortraitId`). If `< 0xFFFE`, the engine completely shadows and ignores the string `Portrait` resref field.
    pub portrait_id: u16,
    /// Portrait resref (`Portrait`). Ignored by the engine if `portrait_id` is `< 0xFFFE`.
    pub portrait: ResRef,
    /// Loadscreen ID (`LoadScreenID`).
    pub loadscreen_id: u16,
    /// Palette ID (`PaletteID`).
    pub palette_id: u8,
    /// Geometry polygon vertices (`Geometry`). Engine requires at least 3 vertices to form a valid polygon.
    pub geometry: Vec<GitTriggerPoint>,
}

impl Default for Utt {
    fn default() -> Self {
        Self {
            template_resref: ResRef::blank(),
            tag: String::new(),
            name: GffLocalizedString::new(StrRef::invalid()),
            comment: String::new(),
            auto_remove_key: false,
            faction_id: 0,
            cursor_id: 0,
            highlight_height: 0.0,
            key_name: String::new(),
            type_id: 0,
            trap_detectable: false,
            trap_detect_dc: 0,
            trap_disarmable: false,
            trap_disarm_dc: 0,
            is_trap: false,
            trap_one_shot: true,
            trap_type: TRAP_TYPE_ABSENT,
            on_disarm: SCRIPT_SLOT_SEED,
            on_trap_triggered: SCRIPT_SLOT_SEED,
            on_click: SCRIPT_SLOT_SEED,
            on_heartbeat: SCRIPT_SLOT_SEED,
            on_enter: SCRIPT_SLOT_SEED,
            on_exit: SCRIPT_SLOT_SEED,
            on_user_defined: SCRIPT_SLOT_SEED,
            linked_to: String::new(),
            linked_to_flags: 0,
            linked_to_module: ResRef::blank(),
            transition_destination: GffLocalizedString::new(StrRef::invalid()),
            party_required: false,
            set_by_player_party: false,
            portrait_id: PORTRAIT_ID_USE_RESREF,
            portrait: ResRef::blank(),
            loadscreen_id: 0,
            palette_id: 0,
            geometry: Vec::new(),
        }
    }
}

impl Utt {
    /// Creates an empty UTT value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns trap-related settings as a shared typed block.
    pub fn trap_settings(&self) -> TrapSettings {
        TrapSettings {
            core: TrapCore {
                detectable: self.trap_detectable,
                disarmable: self.trap_disarmable,
                one_shot: self.trap_one_shot,
                trap_type: self.trap_type,
            },
            detect_dc: self.trap_detect_dc,
            disarm_dc: self.trap_disarm_dc,
            flag: u8::from(self.is_trap),
        }
    }

    /// Applies trap-related settings from a shared typed block.
    pub fn set_trap_settings(&mut self, trap: TrapSettings) {
        self.trap_detectable = trap.core.detectable;
        self.trap_detect_dc = trap.detect_dc;
        self.trap_disarmable = trap.core.disarmable;
        self.trap_disarm_dc = trap.disarm_dc;
        self.is_trap = trap.flag != 0;
        self.trap_one_shot = trap.core.one_shot;
        self.trap_type = trap.core.trap_type;
    }

    /// Builds typed UTT data from a parsed GFF container.
    pub fn from_gff(gff: &Gff) -> Result<Self, UttError> {
        if gff.file_type != *b"UTT " && gff.file_type != *b"GFF " {
            return Err(UttError::UnsupportedFileType(gff.file_type));
        }

        let root = &gff.root;
        let trap = TrapSettings::read(
            TrapDefaults::TRIGGER,
            |label| get_bool(root, label),
            |label| get_u8(root, label),
        );

        let geometry = match root.field("Geometry") {
            Some(GffValue::List(elements)) => elements
                .iter()
                .map(GitTriggerPoint::from_gff_struct)
                .collect(),
            _ => Vec::new(),
        };

        Ok(Self {
            template_resref: get_resref(root, "TemplateResRef").unwrap_or_default(),
            tag: get_string(root, "Tag").unwrap_or_default(),
            name: get_locstring(root, "LocalizedName")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            comment: get_string(root, "Comment").unwrap_or_default(),
            auto_remove_key: get_bool(root, "AutoRemoveKey").unwrap_or(false),
            faction_id: get_u32(root, "Faction").unwrap_or(0),
            cursor_id: get_u8(root, "Cursor").unwrap_or(0),
            highlight_height: get_f32(root, "HighlightHeight").unwrap_or(0.0),
            key_name: get_string(root, "KeyName").unwrap_or_default(),
            type_id: get_i32(root, "Type").unwrap_or(0),
            trap_detectable: trap.core.detectable,
            trap_detect_dc: trap.detect_dc,
            trap_disarmable: trap.core.disarmable,
            trap_disarm_dc: trap.disarm_dc,
            is_trap: trap.flag != 0,
            trap_one_shot: trap.core.one_shot,
            trap_type: trap.core.trap_type,
            on_disarm: get_resref(root, "OnDisarm").unwrap_or(SCRIPT_SLOT_SEED),
            on_trap_triggered: get_resref(root, "OnTrapTriggered").unwrap_or(SCRIPT_SLOT_SEED),
            on_click: get_resref(root, "OnClick").unwrap_or(SCRIPT_SLOT_SEED),
            on_heartbeat: get_resref(root, "ScriptHeartbeat").unwrap_or(SCRIPT_SLOT_SEED),
            on_enter: get_resref(root, "ScriptOnEnter").unwrap_or(SCRIPT_SLOT_SEED),
            on_exit: get_resref(root, "ScriptOnExit").unwrap_or(SCRIPT_SLOT_SEED),
            on_user_defined: get_resref(root, "ScriptUserDefine").unwrap_or(SCRIPT_SLOT_SEED),
            linked_to: get_string(root, "LinkedTo").unwrap_or_default(),
            linked_to_flags: get_u8(root, "LinkedToFlags").unwrap_or(0),
            linked_to_module: get_resref(root, "LinkedToModule").unwrap_or_default(),
            transition_destination: get_locstring(root, "TransitionDestin")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            party_required: get_bool(root, "PartyRequired").unwrap_or(false),
            set_by_player_party: get_bool(root, "SetByPlayerParty").unwrap_or(false),
            portrait_id: get_u16(root, "PortraitId").unwrap_or(PORTRAIT_ID_USE_RESREF),
            portrait: get_resref(root, "Portrait").unwrap_or_default(),
            loadscreen_id: get_u16(root, "LoadScreenID").unwrap_or(0),
            palette_id: get_u8(root, "PaletteID").unwrap_or(0),
            geometry,
        })
    }

    /// Converts this typed UTT value into a GFF container.
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);

        upsert_field(
            &mut root,
            gff_label!("TemplateResRef"),
            GffValue::ResRef(self.template_resref),
        );
        upsert_field(
            &mut root,
            gff_label!("Tag"),
            GffValue::String(self.tag.clone()),
        );
        upsert_field(
            &mut root,
            gff_label!("LocalizedName"),
            GffValue::LocalizedString(self.name.clone()),
        );
        upsert_field(
            &mut root,
            gff_label!("Comment"),
            GffValue::String(self.comment.clone()),
        );
        upsert_field(
            &mut root,
            gff_label!("AutoRemoveKey"),
            GffValue::UInt8(u8::from(self.auto_remove_key)),
        );
        upsert_field(
            &mut root,
            gff_label!("Faction"),
            GffValue::UInt32(self.faction_id),
        );
        upsert_field(
            &mut root,
            gff_label!("Cursor"),
            GffValue::UInt8(self.cursor_id),
        );
        upsert_field(
            &mut root,
            gff_label!("HighlightHeight"),
            GffValue::Single(self.highlight_height),
        );
        upsert_field(
            &mut root,
            gff_label!("KeyName"),
            GffValue::String(self.key_name.clone()),
        );
        upsert_field(&mut root, gff_label!("Type"), GffValue::Int32(self.type_id));

        self.trap_settings()
            .write(|label, value| upsert_field(&mut root, label, value));
        upsert_field(
            &mut root,
            gff_label!("OnDisarm"),
            GffValue::ResRef(self.on_disarm),
        );
        upsert_field(
            &mut root,
            gff_label!("OnTrapTriggered"),
            GffValue::ResRef(self.on_trap_triggered),
        );
        upsert_field(
            &mut root,
            gff_label!("OnClick"),
            GffValue::ResRef(self.on_click),
        );
        upsert_field(
            &mut root,
            gff_label!("ScriptHeartbeat"),
            GffValue::ResRef(self.on_heartbeat),
        );
        upsert_field(
            &mut root,
            gff_label!("ScriptOnEnter"),
            GffValue::ResRef(self.on_enter),
        );
        upsert_field(
            &mut root,
            gff_label!("ScriptOnExit"),
            GffValue::ResRef(self.on_exit),
        );
        upsert_field(
            &mut root,
            gff_label!("ScriptUserDefine"),
            GffValue::ResRef(self.on_user_defined),
        );

        upsert_field(
            &mut root,
            gff_label!("LinkedTo"),
            GffValue::String(self.linked_to.clone()),
        );
        upsert_field(
            &mut root,
            gff_label!("LinkedToFlags"),
            GffValue::UInt8(self.linked_to_flags),
        );
        upsert_field(
            &mut root,
            gff_label!("LinkedToModule"),
            GffValue::ResRef(self.linked_to_module),
        );
        upsert_field(
            &mut root,
            gff_label!("TransitionDestin"),
            GffValue::LocalizedString(self.transition_destination.clone()),
        );
        upsert_field(
            &mut root,
            gff_label!("PartyRequired"),
            GffValue::UInt8(u8::from(self.party_required)),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            gff_label!("SetByPlayerParty"),
            GffValue::UInt8(u8::from(self.set_by_player_party)),
        );
        upsert_field(
            &mut root,
            gff_label!("PortraitId"),
            GffValue::UInt16(self.portrait_id),
        );
        upsert_field(
            &mut root,
            gff_label!("Portrait"),
            GffValue::ResRef(self.portrait),
        );
        upsert_field(
            &mut root,
            gff_label!("LoadScreenID"),
            GffValue::UInt16(self.loadscreen_id),
        );
        upsert_field(
            &mut root,
            gff_label!("PaletteID"),
            GffValue::UInt8(self.palette_id),
        );

        let geometry_list: Vec<rakata_formats::GffStruct> =
            self.geometry.iter().map(|p| p.to_gff_struct()).collect();
        upsert_unless_empty(
            &mut root,
            Self::schema(),
            gff_label!("Geometry"),
            geometry_list,
        );

        Gff::new(*b"UTT ", root)
    }
}

/// Errors produced while reading or writing typed UTT data.
#[derive(Debug, Error)]
pub enum UttError {
    /// Source file type is not supported by this parser.
    #[error("unsupported UTT file type: {0:?}")]
    UnsupportedFileType([u8; 4]),
    /// Underlying GFF parser/writer error.
    #[error(transparent)]
    Gff(#[from] GffBinaryError),
}

/// Reads typed UTT data from a reader at the current stream position.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_utt<R: Read>(reader: &mut R) -> Result<Utt, UttError> {
    let gff = read_gff(reader)?;
    Utt::from_gff(&gff)
}

/// Reads typed UTT data directly from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_utt_from_bytes(bytes: &[u8]) -> Result<Utt, UttError> {
    let gff = read_gff_from_bytes(bytes)?;
    Utt::from_gff(&gff)
}

/// Writes typed UTT data to an output writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, utt))
)]
pub fn write_utt<W: Write>(writer: &mut W, utt: &Utt) -> Result<(), UttError> {
    let gff = utt.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Serializes typed UTT data into a byte vector.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(utt)))]
pub fn write_utt_to_vec(utt: &Utt) -> Result<Vec<u8>, UttError> {
    let mut cursor = Cursor::new(Vec::new());
    write_utt(&mut cursor, utt)?;
    Ok(cursor.into_inner())
}

/// UTT `Geometry` list entry child schema.
static GEOMETRY_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "PointX",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "PointY",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "PointZ",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

impl GffSchema for Utt {
    fn schema() -> &'static [FieldSchema] {
        static SCHEMA: &[FieldSchema] = &[
            // --- Identity / interaction ---
            FieldSchema {
                label: "Tag",
                expected_type: GffType::String,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text(""), DocCitation::new("utt.md: the remaining fields are unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "LocalizedName",
                expected_type: GffType::LocalizedString,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::EmptyLocalizedString, DocCitation::new("utt.md: the remaining fields are unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Faction",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt32(0), DocCitation::new("utt.md: a found-flag leaves the prior value in place when the label is absent")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Cursor",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utt.md: the remaining fields are unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "KeyName",
                expected_type: GffType::String,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utt.md: the remaining fields are unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "PortraitId",
                expected_type: GffType::UInt16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt16(65535), DocCitation::new("utt.md: an absent PortraitId stamps 0xFFFF, inside the range that defers to the Portrait resref")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Portrait",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utt.md: an absent PortraitId stamps 0xFFFF, inside the range that defers to the Portrait resref")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Scripts (7) ---
            FieldSchema {
                label: "ScriptHeartbeat",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utt.md: the trigger constructor seeds all seven script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ScriptOnEnter",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utt.md: the trigger constructor seeds all seven script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ScriptOnExit",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utt.md: the trigger constructor seeds all seven script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ScriptUserDefine",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utt.md: the trigger constructor seeds all seven script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnTrapTriggered",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utt.md: the trigger constructor seeds all seven script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnDisarm",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utt.md: the trigger constructor seeds all seven script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnClick",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utt.md: the trigger constructor seeds all seven script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Trap (engine-read subset) ---
            FieldSchema {
                label: "TrapType",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(255), DocCitation::new("utt.md: TrapType's absent default is the sentinel 0xFF")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "TrapOneShot",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(1), DocCitation::new("utt.md: TrapOneShot is the one trap flag that genuinely carries its constructed 1")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "TrapDisarmable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utt.md: TrapDetectable and TrapDisarmable are constructed 1 and stamped 0 by their own reads")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "TrapDetectable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utt.md: TrapDetectable and TrapDisarmable are constructed 1 and stamped 0 by their own reads")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Transition ---
            FieldSchema {
                label: "LinkedTo",
                expected_type: GffType::String,
                life: FieldLife::ReadOnlyDead(
                    "utt.md: LoadTriggers re-reads this straight off the .git instance \
                     struct after the template load, with no found-flag check at the \
                     overlay site unlike Geometry beside it, and a .utt blueprint only \
                     ever reaches LoadTrigger through that branch",
                ),
                required: false,
                // No absent-value to record. The overlay above replaces whatever
                // this read produced, so a consumer never sees the read's own
                // answer and the axis has nothing to say about it.
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "LinkedToFlags",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "utt.md: LoadTriggers re-reads this straight off the .git instance \
                     struct after the template load, with no found-flag check at the \
                     overlay site unlike Geometry beside it, and a .utt blueprint only \
                     ever reaches LoadTrigger through that branch",
                ),
                required: false,
                // No absent-value to record. The overlay above replaces whatever
                // this read produced, so a consumer never sees the read's own
                // answer and the axis has nothing to say about it.
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "LinkedToModule",
                expected_type: GffType::ResRef,
                life: FieldLife::ReadOnlyDead(
                    "utt.md: LoadTriggers re-reads this straight off the .git instance \
                     struct after the template load, with no found-flag check at the \
                     overlay site unlike Geometry beside it, and a .utt blueprint only \
                     ever reaches LoadTrigger through that branch",
                ),
                required: false,
                // No absent-value to record. The overlay above replaces whatever
                // this read produced, so a consumer never sees the read's own
                // answer and the axis has nothing to say about it.
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "AutoRemoveKey",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utt.md: a found-flag leaves the prior value in place when the label is absent")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "TransitionDestin",
                expected_type: GffType::LocalizedString,
                life: FieldLife::ReadOnlyDead(
                    "utt.md: LoadTriggers re-reads this straight off the .git instance \
                     struct after the template load, with no found-flag check at the \
                     overlay site unlike Geometry beside it, and a .utt blueprint only \
                     ever reaches LoadTrigger through that branch",
                ),
                required: false,
                // No absent-value to record. The overlay above replaces whatever
                // this read produced, so a consumer never sees the read's own
                // answer and the axis has nothing to say about it.
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Other engine-read ---
            FieldSchema {
                label: "Type",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("utt.md: the remaining fields are unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "HighlightHeight",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "LoadScreenID",
                expected_type: GffType::UInt16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt16(0), DocCitation::new("utt.md: the remaining fields are unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "SetByPlayerParty",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utt.md: the remaining fields are unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 1121,
            }),
            },
            FieldSchema {
                label: "CreatorId",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt32(0x7F00_0000), DocCitation::new("utt.md: CSWSTrigger's constructor sets 0x7F000000 independently of the read, so the value is the same however a trigger comes into existence")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Position / orientation (from GIT) ---
            FieldSchema {
                label: "XPosition",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utt.md: SetPosition and SetOrientation are only applied if the corresponding fields were present in the file at all, so an absent component leaves the object where construction put it rather than resolving a literal"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "YPosition",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utt.md: SetPosition and SetOrientation are only applied if the corresponding fields were present in the file at all, so an absent component leaves the object where construction put it rather than resolving a literal"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ZPosition",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utt.md: SetPosition and SetOrientation are only applied if the corresponding fields were present in the file at all, so an absent component leaves the object where construction put it rather than resolving a literal"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "XOrientation",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utt.md: SetPosition and SetOrientation are only applied if the corresponding fields were present in the file at all, so an absent component leaves the object where construction put it rather than resolving a literal"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "YOrientation",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utt.md: SetPosition and SetOrientation are only applied if the corresponding fields were present in the file at all, so an absent component leaves the object where construction put it rather than resolving a literal"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ZOrientation",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utt.md: SetPosition and SetOrientation are only applied if the corresponding fields were present in the file at all, so an absent component leaves the object where construction put it rather than resolving a literal"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Engine-read list ---
            FieldSchema {
                label: "Geometry",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utt.md: the Geometry read is gated only on whether the struct it was handed contains a Geometry list at all, unlike the found-flag family beside it"), ReaderSubstitute::NotDerived),
                children: Some(GEOMETRY_CHILDREN),
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::Empty,
                files: 1121,
            }),
            },
            // --- Toolset-only fields (not engine-read, but common in files) ---
            FieldSchema {
                label: "TemplateResRef",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Comment",
                expected_type: GffType::String,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "PaletteID",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // Toolset-only trap fields (engine derives from 2DA, not GFF):
            FieldSchema {
                label: "TrapDetectDC",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utt.md: the remaining fields are unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DisarmDC",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utt.md: the remaining fields are unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "TrapFlag",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utt.md: the remaining fields are unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // PartyRequired is never read by K1 engine:
            FieldSchema {
                label: "PartyRequired",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "utt.md: read by nothing on the trigger path",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utt.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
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

    const TEST_UTT: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.utt"
    ));
    const NEWTRANSITION_UTT: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/newtransition9.utt"
    ));

    #[test]
    fn reads_core_utt_fields_from_fixture() {
        let utt = read_utt_from_bytes(TEST_UTT).expect("fixture must parse");

        assert_eq!(utt.tag, "GenericTrigger001");
        assert_eq!(utt.template_resref, "generictrigge001");
        assert_eq!(utt.name.string_ref.raw(), 42_968);
        assert_eq!(utt.comment, "comment");
        assert!(utt.auto_remove_key);
        assert_eq!(utt.faction_id, 1);
        assert_eq!(utt.cursor_id, 1);
        assert_eq!(utt.highlight_height, 3.0);
        assert_eq!(utt.key_name, "somekey");
        assert_eq!(utt.type_id, 1);
        assert!(utt.trap_detectable);
        assert_eq!(utt.trap_detect_dc, 10);
        assert!(utt.trap_disarmable);
        assert_eq!(utt.trap_disarm_dc, 10);
        assert!(utt.is_trap);
        assert!(utt.trap_one_shot);
        assert_eq!(utt.trap_type, 1);
        assert_eq!(utt.on_disarm, "ondisarm");
        assert_eq!(utt.on_trap_triggered, "ontraptriggered");
        assert_eq!(utt.on_click, "onclick");
        assert_eq!(utt.on_heartbeat, "onheartbeat");
        assert_eq!(utt.on_enter, "onenter");
        assert_eq!(utt.on_exit, "onexit");
        assert_eq!(utt.on_user_defined, "onuserdefined");
        assert_eq!(utt.palette_id, 6);
        assert_eq!(utt.portrait_id, 0);
        assert_eq!(utt.loadscreen_id, 0);
    }

    #[test]
    fn reads_transition_fixture_variant() {
        let utt = read_utt_from_bytes(NEWTRANSITION_UTT).expect("fixture must parse");

        assert_eq!(utt.tag, "AreaTransition");
        assert_eq!(utt.template_resref, "newtransition9");
        assert_eq!(utt.name.string_ref.raw(), -1);
        assert_eq!(utt.cursor_id, 1);
        assert_eq!(utt.faction_id, 1);
        assert_eq!(utt.type_id, 1);
        assert!(!utt.auto_remove_key);
        assert!(!utt.is_trap);
        assert_eq!(utt.on_enter, "ebon_11");
        assert_eq!(utt.palette_id, 5);
        assert_eq!(utt.linked_to, "");
        assert_eq!(utt.linked_to_flags, 0);
        assert!(!utt.party_required);
    }

    #[test]
    fn all_fields_survive_typed_roundtrip() {
        let utt = read_utt_from_bytes(TEST_UTT).expect("fixture must parse");
        let bytes = write_utt_to_vec(&utt).expect("write succeeds");
        let reparsed = read_utt_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(reparsed, utt);
    }

    #[test]
    fn typed_edits_roundtrip_through_gff_writer() {
        let mut utt = read_utt_from_bytes(TEST_UTT).expect("fixture must parse");
        utt.tag = "GenericTrigger001_Rust".into();
        utt.on_enter = ResRef::new("rust_on_enter").expect("valid test resref");
        utt.is_trap = false;

        let bytes = write_utt_to_vec(&utt).expect("write succeeds");
        let reparsed = read_utt_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(reparsed.tag, "GenericTrigger001_Rust");
        assert_eq!(reparsed.on_enter, "rust_on_enter");
        assert!(!reparsed.is_trap);
    }

    #[test]
    fn read_utt_from_reader_matches_bytes_path() {
        let mut cursor = Cursor::new(TEST_UTT);
        let via_reader = read_utt(&mut cursor).expect("reader parse succeeds");
        let via_bytes = read_utt_from_bytes(TEST_UTT).expect("bytes parse succeeds");

        assert_eq!(via_reader, via_bytes);
    }

    #[test]
    fn rejects_non_utt_file_type() {
        let mut gff = read_gff_from_bytes(TEST_UTT).expect("fixture must parse");
        gff.file_type = *b"UTD ";

        let err = Utt::from_gff(&gff).expect_err("UTD must be rejected as UTT input");
        assert!(matches!(
            err,
            UttError::UnsupportedFileType(file_type) if file_type == *b"UTD "
        ));
    }

    #[test]
    fn a_mistyped_localized_name_reads_as_absent() {
        let mut gff = read_gff_from_bytes(TEST_UTT).expect("fixture must parse");
        gff.root
            .fields
            .retain(|field| field.label != "LocalizedName");
        gff.root
            .push_field(gff_label!("LocalizedName"), GffValue::UInt32(5));

        let utt = Utt::from_gff(&gff).expect("a mistyped field is not a read failure");

        assert_eq!(utt.name, GffLocalizedString::default());
    }

    #[test]
    fn write_utt_matches_direct_gff_writer() {
        let utt = read_utt_from_bytes(TEST_UTT).expect("fixture must parse");

        let via_typed = write_utt_to_vec(&utt).expect("typed write succeeds");

        let mut direct = Cursor::new(Vec::new());
        write_gff(&mut direct, &utt.to_gff()).expect("direct write succeeds");

        assert_eq!(via_typed, direct.into_inner());
    }

    #[test]
    fn schema_field_count() {
        assert_eq!(Utt::schema().len(), 42);
    }

    #[test]
    fn schema_no_duplicate_labels() {
        let schema = Utt::schema();
        let mut labels: Vec<&str> = schema.iter().map(|f| f.label).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in UTT schema");
    }

    #[test]
    fn schema_geometry_has_children() {
        let geometry = Utt::schema()
            .iter()
            .find(|f| f.label == "Geometry")
            .expect("test fixture must be valid");
        assert!(geometry.children.is_some());
        assert_eq!(
            geometry.children.expect("test fixture must be valid").len(),
            3
        );
    }
}
