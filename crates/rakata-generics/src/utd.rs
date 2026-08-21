//! UTD (`.utd`) typed generic wrapper.
//!
//! Doors are interactive pathways. Beyond acting as barriers and transitions
//! between areas, they carry lock mechanics, trap configuration, script hooks
//! and visual state (open, destroyed, jammed).
//!
//! ## Scope of this slice
//! - Typed access for all door identity/state/script/link fields.
//! - K1-aligned read defaults for door booleans observed in `LoadDoor`.
//! - Superset-correct: all fields are modeled, no passthrough needed.
//!
//! ## Field Layout (simplified)
//! ```text
//! UTD root struct
//! +-- TemplateResRef / Tag / LocName / Description
//! +-- GenericType / Appearance / OpenState
//! +-- Lock + trap + durability fields
//! +-- Script hooks (OnClosed/OnDamaged/...)
//! +-- Transition fields (LinkedTo/LinkedToFlags/LinkedToModule/TransitionDestin)
//! ```

use std::io::{Cursor, Read, Write};

use crate::shared::{
    CommonTrapScripts, LockState, SavingThrows, TrapCore, TrapDefaults, TrapSettings,
    PORTRAIT_ID_USE_RESREF, SCRIPT_SLOT_SEED, TRAP_TYPE_ABSENT,
};
use rakata_core::{ResRef, StrRef};
use rakata_formats::gff::upsert_unless_default;
use rakata_formats::gff::{
    get_bool, get_f32, get_i16, get_i8, get_locstring, get_resref, get_string, get_u16, get_u32,
    get_u8, upsert_field,
};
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

/// Typed UTD model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq)]
pub struct Utd {
    /// Door template resref (`TemplateResRef`).
    pub template_resref: ResRef,
    /// Door tag (`Tag`).
    pub tag: String,
    /// Localized door name (`LocName`).
    pub name: GffLocalizedString,
    /// Localized door description (`Description`).
    pub description: GffLocalizedString,
    /// Toolset comment (`Comment`). Legacy Odyssey Engine artifact never natively evaluated by the KOTOR engine.
    pub comment: String,
    /// Conversation resref (`Conversation`).
    pub conversation: ResRef,
    /// Faction identifier (`Faction`).
    pub faction_id: u32,
    /// Generic door type id (`GenericType`).
    pub appearance_id: u8,
    /// Optional appearance table index (`Appearance`). Engine truncates to a single byte; values above 255 wrap to 0 and break door model rendering.
    pub unused_appearance_id: u32,
    /// Open state (`OpenState`).
    pub open_state: u8,
    /// Animation state (`AnimationState`). Legacy Odyssey Engine artifact never natively evaluated by the KOTOR engine.
    pub animation_state: u8,
    /// Door bearing in radians (`Bearing`).
    pub bearing: f32,
    /// Lock state (`Lockable`, `Locked`, `KeyName`, ...).
    pub lock: LockState,
    /// Secret door detect DC (`SecretDoorDC`).
    pub secret_door_dc: u8,
    /// Open lock difficulty (`OpenLockDiff`, K2-oriented field).
    pub open_lock_diff: u8,
    /// Open lock difficulty modifier (`OpenLockDiffMod`, K2-oriented field).
    pub open_lock_diff_mod: i8,
    /// Current hit points (`CurrentHP`). Engine clamps this to `maximum_hp` on template load.
    pub current_hp: i16,
    /// Maximum hit points (`HP`).
    pub maximum_hp: i16,
    /// Hardness (`Hardness`).
    pub hardness: u8,
    /// Saving throws (`Fort`, `Ref`, `Will`).
    pub saves: SavingThrows,
    /// Plot flag (`Plot`). If `is_static` is true, the engine will force this to true at runtime.
    pub plot: bool,
    /// Invulnerable flag (`Invulnerable`).
    pub invulnerable: bool,
    /// Min-1HP flag (`Min1HP`).
    pub min1_hp: bool,
    /// Static flag (`Static`).
    pub is_static: bool,
    /// Not-blastable flag (`NotBlastable`, K2-oriented field).
    pub not_blastable: bool,
    /// Interruptable flag (`Interruptable`). Legacy Odyssey Engine artifact never natively evaluated by the KOTOR engine.
    pub interruptable: bool,
    /// Portrait ID (`PortraitId`). If `< 0xFFFE`, the engine completely shadows and ignores the string `Portrait` resref field. If `0`, the engine hardcodes the lookup to portrait id `0x22E`.
    pub portrait_id: u16,
    /// Portrait resref (`Portrait`). Ignored by the engine if `portrait_id` is `< 0xFFFE`.
    pub portrait: ResRef,
    /// Palette ID (`PaletteID`). Legacy Odyssey Engine artifact never natively evaluated by the KOTOR engine.
    pub palette_id: u8,
    /// Trap-detectable flag (`TrapDetectable`).
    pub trap_detectable: bool,
    /// Trap detect DC (`TrapDetectDC`).
    pub trap_detect_dc: u8,
    /// Trap-disarmable flag (`TrapDisarmable`).
    pub trap_disarmable: bool,
    /// Trap disarm DC (`DisarmDC`).
    pub trap_disarm_dc: u8,
    /// Trap flag (`TrapFlag`).
    pub trap_flag: u8,
    /// Trap one-shot flag (`TrapOneShot`).
    pub trap_one_shot: bool,
    /// Trap type (`TrapType`).
    pub trap_type: u8,
    /// On-closed script (`OnClosed`).
    pub on_closed: ResRef,
    /// On-damaged script (`OnDamaged`).
    pub on_damaged: ResRef,
    /// On-death script (`OnDeath`).
    pub on_death: ResRef,
    /// On-disarm script (`OnDisarm`).
    pub on_disarm: ResRef,
    /// On-heartbeat script (`OnHeartbeat`).
    pub on_heartbeat: ResRef,
    /// On-lock script (`OnLock`).
    pub on_lock: ResRef,
    /// On-melee-attacked script (`OnMeleeAttacked`).
    pub on_melee_attacked: ResRef,
    /// On-open script (`OnOpen`).
    pub on_open: ResRef,
    /// On-spell-cast-at script (`OnSpellCastAt`).
    pub on_spell_cast_at: ResRef,
    /// On-trap-triggered script (`OnTrapTriggered`). If empty, null, or literally named `"default"`, the engine pulls the standard script from `traps.2da` keyed by `trap_type`.
    pub on_trap_triggered: ResRef,
    /// On-unlock script (`OnUnlock`).
    pub on_unlock: ResRef,
    /// On-user-defined script (`OnUserDefined`).
    pub on_user_defined: ResRef,
    /// On-click script (`OnClick`).
    pub on_click: ResRef,
    /// On-open-failed script (`OnFailToOpen`).
    pub on_fail_to_open: ResRef,
    /// On-dialog script (`OnDialog`, K2-oriented field).
    pub on_dialog: ResRef,
    /// Linked target flags (`LinkedToFlags`).
    pub linked_to_flags: u8,
    /// Linked target tag (`LinkedTo`).
    pub linked_to: String,
    /// Linked target module (`LinkedToModule`).
    pub linked_to_module: ResRef,
    /// Localized transition destination (`TransitionDestin`).
    ///
    /// The engine truncates the name to the 16-byte GFF label limit. Vanilla
    /// `.utd` blueprints do not carry this field at all; it shows up on the
    /// door and trigger instances inside a module `GIT`.
    pub transition_destination: GffLocalizedString,
    /// Load screen id (`LoadScreenID`).
    pub loadscreen_id: u16,
}

impl Default for Utd {
    fn default() -> Self {
        Self {
            template_resref: ResRef::blank(),
            tag: String::new(),
            name: GffLocalizedString::new(StrRef::invalid()),
            description: GffLocalizedString::new(StrRef::invalid()),
            comment: String::new(),
            conversation: ResRef::blank(),
            faction_id: 0,
            appearance_id: 0,
            unused_appearance_id: 0,
            open_state: 0,
            animation_state: 0,
            bearing: 0.0,
            lock: LockState::default(),
            secret_door_dc: 0,
            open_lock_diff: 0,
            open_lock_diff_mod: 0,
            current_hp: 0,
            maximum_hp: 1,
            hardness: 0,
            saves: SavingThrows::default(),
            plot: false,
            invulnerable: false,
            min1_hp: false,
            is_static: false,
            not_blastable: false,
            interruptable: false,
            portrait_id: 0,
            portrait: ResRef::blank(),
            palette_id: 0,
            trap_detectable: true,
            trap_detect_dc: 0,
            trap_disarmable: true,
            trap_disarm_dc: 0,
            trap_flag: 0,
            trap_one_shot: true,
            trap_type: TRAP_TYPE_ABSENT,
            on_closed: SCRIPT_SLOT_SEED,
            on_damaged: SCRIPT_SLOT_SEED,
            on_death: SCRIPT_SLOT_SEED,
            on_disarm: SCRIPT_SLOT_SEED,
            on_heartbeat: SCRIPT_SLOT_SEED,
            on_lock: SCRIPT_SLOT_SEED,
            on_melee_attacked: SCRIPT_SLOT_SEED,
            on_open: SCRIPT_SLOT_SEED,
            on_spell_cast_at: SCRIPT_SLOT_SEED,
            on_trap_triggered: SCRIPT_SLOT_SEED,
            on_unlock: SCRIPT_SLOT_SEED,
            on_user_defined: SCRIPT_SLOT_SEED,
            on_click: SCRIPT_SLOT_SEED,
            on_fail_to_open: SCRIPT_SLOT_SEED,
            on_dialog: SCRIPT_SLOT_SEED,
            linked_to_flags: 0,
            linked_to: String::new(),
            linked_to_module: ResRef::blank(),
            transition_destination: GffLocalizedString::new(StrRef::invalid()),
            loadscreen_id: 0,
        }
    }
}

impl Utd {
    /// Creates an empty UTD value.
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
            flag: self.trap_flag,
        }
    }

    /// Applies trap-related settings from a shared typed block.
    pub fn set_trap_settings(&mut self, trap: TrapSettings) {
        self.trap_detectable = trap.core.detectable;
        self.trap_detect_dc = trap.detect_dc;
        self.trap_disarmable = trap.core.disarmable;
        self.trap_disarm_dc = trap.disarm_dc;
        self.trap_flag = trap.flag;
        self.trap_one_shot = trap.core.one_shot;
        self.trap_type = trap.core.trap_type;
    }

    /// Returns the common trap-script hooks as a shared typed bundle.
    pub fn common_trap_scripts(&self) -> CommonTrapScripts {
        CommonTrapScripts {
            on_closed: self.on_closed,
            on_damaged: self.on_damaged,
            on_death: self.on_death,
            on_disarm: self.on_disarm,
            on_heartbeat: self.on_heartbeat,
            on_lock: self.on_lock,
            on_melee_attacked: self.on_melee_attacked,
            on_open: self.on_open,
            on_spell_cast_at: self.on_spell_cast_at,
            on_trap_triggered: self.on_trap_triggered,
            on_unlock: self.on_unlock,
            on_user_defined: self.on_user_defined,
        }
    }

    /// Applies the common trap-script hooks from a shared typed bundle.
    pub fn set_common_trap_scripts(&mut self, scripts: CommonTrapScripts) {
        self.on_closed = scripts.on_closed;
        self.on_damaged = scripts.on_damaged;
        self.on_death = scripts.on_death;
        self.on_disarm = scripts.on_disarm;
        self.on_heartbeat = scripts.on_heartbeat;
        self.on_lock = scripts.on_lock;
        self.on_melee_attacked = scripts.on_melee_attacked;
        self.on_open = scripts.on_open;
        self.on_spell_cast_at = scripts.on_spell_cast_at;
        self.on_trap_triggered = scripts.on_trap_triggered;
        self.on_unlock = scripts.on_unlock;
        self.on_user_defined = scripts.on_user_defined;
    }

    /// Builds typed UTD data from a parsed GFF container.
    pub fn from_gff(gff: &Gff) -> Result<Self, UtdError> {
        if gff.file_type != *b"UTD " && gff.file_type != *b"GFF " {
            return Err(UtdError::UnsupportedFileType(gff.file_type));
        }

        let root = &gff.root;

        let plot = get_bool(root, "Plot").unwrap_or(false);
        // `LoadDoor` reads `Invulnerable` before it reads `Plot`, and its
        // fallback is the object's own plot member, which at that point still
        // holds the constructor's `0`. So an absent `Invulnerable` resolves to
        // false rather than to whatever the file's `Plot` says: the engine has
        // not looked at `Plot` yet. Falling back to the parsed `plot` here read
        // a value that does not exist at that point in the load sequence.
        let invulnerable = get_bool(root, "Invulnerable").unwrap_or(false);

        let trap = TrapSettings::read(
            TrapDefaults::DOOR,
            |label| get_bool(root, label),
            |label| get_u8(root, label),
        );
        let common_scripts =
            CommonTrapScripts::read(SCRIPT_SLOT_SEED, |label| get_resref(root, label));

        Ok(Self {
            template_resref: get_resref(root, "TemplateResRef").unwrap_or_default(),
            tag: get_string(root, "Tag").unwrap_or_default(),
            name: get_locstring(root, "LocName")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            description: get_locstring(root, "Description")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            comment: get_string(root, "Comment").unwrap_or_default(),
            conversation: get_resref(root, "Conversation").unwrap_or_default(),
            faction_id: get_u32(root, "Faction").unwrap_or(0),
            appearance_id: get_u8(root, "GenericType").unwrap_or(0),
            unused_appearance_id: get_u32(root, "Appearance").unwrap_or(0),
            open_state: get_u8(root, "OpenState").unwrap_or(0),
            animation_state: get_u8(root, "AnimationState").unwrap_or(0),
            bearing: get_f32(root, "Bearing").unwrap_or(0.0),
            lock: LockState::read(
                |label| get_bool(root, label),
                |label| get_string(root, label),
                |label| get_u8(root, label),
            ),
            secret_door_dc: get_u8(root, "SecretDoorDC").unwrap_or(0),
            open_lock_diff: get_u8(root, "OpenLockDiff").unwrap_or(0),
            open_lock_diff_mod: get_i8(root, "OpenLockDiffMod").unwrap_or(0),
            current_hp: get_i16(root, "CurrentHP").unwrap_or(0),
            maximum_hp: get_i16(root, "HP").unwrap_or(1),
            hardness: get_u8(root, "Hardness").unwrap_or(0),
            saves: SavingThrows::read(|label| get_u8(root, label)),
            plot,
            invulnerable,
            min1_hp: get_bool(root, "Min1HP").unwrap_or(false),
            is_static: get_bool(root, "Static").unwrap_or(false),
            not_blastable: get_bool(root, "NotBlastable").unwrap_or(false),
            interruptable: get_bool(root, "Interruptable").unwrap_or(false),
            portrait_id: get_u16(root, "PortraitId").unwrap_or(PORTRAIT_ID_USE_RESREF),
            portrait: get_resref(root, "Portrait").unwrap_or_default(),
            palette_id: get_u8(root, "PaletteID").unwrap_or(0),
            trap_detectable: trap.core.detectable,
            trap_detect_dc: trap.detect_dc,
            trap_disarmable: trap.core.disarmable,
            trap_disarm_dc: trap.disarm_dc,
            trap_flag: trap.flag,
            trap_one_shot: trap.core.one_shot,
            trap_type: trap.core.trap_type,
            on_closed: common_scripts.on_closed,
            on_damaged: common_scripts.on_damaged,
            on_death: common_scripts.on_death,
            on_disarm: common_scripts.on_disarm,
            on_heartbeat: common_scripts.on_heartbeat,
            on_lock: common_scripts.on_lock,
            on_melee_attacked: common_scripts.on_melee_attacked,
            on_open: common_scripts.on_open,
            on_spell_cast_at: common_scripts.on_spell_cast_at,
            on_trap_triggered: common_scripts.on_trap_triggered,
            on_unlock: common_scripts.on_unlock,
            on_user_defined: common_scripts.on_user_defined,
            on_click: get_resref(root, "OnClick").unwrap_or(SCRIPT_SLOT_SEED),
            on_fail_to_open: get_resref(root, "OnFailToOpen").unwrap_or(SCRIPT_SLOT_SEED),
            on_dialog: get_resref(root, "OnDialog").unwrap_or(SCRIPT_SLOT_SEED),
            linked_to_flags: get_u8(root, "LinkedToFlags").unwrap_or(0),
            linked_to: get_string(root, "LinkedTo").unwrap_or_default(),
            linked_to_module: get_resref(root, "LinkedToModule").unwrap_or_default(),
            transition_destination: get_locstring(root, "TransitionDestin")
                // Tolerated spellings from non-binary sources, which are not
                // bound by the 16-byte label limit.
                .or_else(|| get_locstring(root, "TransitionDestination"))
                .or_else(|| get_locstring(root, "TransDest"))
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            loadscreen_id: get_u16(root, "LoadScreenID").unwrap_or(0),
        })
    }

    /// Converts this typed UTD value into a GFF container.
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
            gff_label!("LocName"),
            GffValue::LocalizedString(self.name.clone()),
        );
        upsert_field(
            &mut root,
            gff_label!("Description"),
            GffValue::LocalizedString(self.description.clone()),
        );
        upsert_field(
            &mut root,
            gff_label!("Comment"),
            GffValue::String(self.comment.clone()),
        );
        upsert_field(
            &mut root,
            gff_label!("Conversation"),
            GffValue::ResRef(self.conversation),
        );

        upsert_field(
            &mut root,
            gff_label!("Faction"),
            GffValue::UInt32(self.faction_id),
        );
        upsert_field(
            &mut root,
            gff_label!("GenericType"),
            GffValue::UInt8(self.appearance_id),
        );
        upsert_field(
            &mut root,
            gff_label!("Appearance"),
            GffValue::UInt32(self.unused_appearance_id),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            gff_label!("OpenState"),
            GffValue::UInt8(self.open_state),
        );
        upsert_field(
            &mut root,
            gff_label!("AnimationState"),
            GffValue::UInt8(self.animation_state),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            gff_label!("Bearing"),
            GffValue::Single(self.bearing),
        );

        self.lock
            .write(|label, value| upsert_field(&mut root, label, value));
        upsert_unless_default(
            &mut root,
            Self::schema(),
            gff_label!("SecretDoorDC"),
            GffValue::UInt8(self.secret_door_dc),
        );
        upsert_field(
            &mut root,
            gff_label!("OpenLockDiff"),
            GffValue::UInt8(self.open_lock_diff),
        );
        upsert_field(
            &mut root,
            gff_label!("OpenLockDiffMod"),
            GffValue::Int8(self.open_lock_diff_mod),
        );

        upsert_field(
            &mut root,
            gff_label!("CurrentHP"),
            GffValue::Int16(self.current_hp),
        );
        upsert_field(
            &mut root,
            gff_label!("HP"),
            GffValue::Int16(self.maximum_hp),
        );
        upsert_field(
            &mut root,
            gff_label!("Hardness"),
            GffValue::UInt8(self.hardness),
        );
        self.saves
            .write(|label, value| upsert_field(&mut root, label, value));

        upsert_field(
            &mut root,
            gff_label!("Plot"),
            GffValue::UInt8(u8::from(self.plot)),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            gff_label!("Invulnerable"),
            GffValue::UInt8(u8::from(self.invulnerable)),
        );
        upsert_field(
            &mut root,
            gff_label!("Min1HP"),
            GffValue::UInt8(u8::from(self.min1_hp)),
        );
        upsert_field(
            &mut root,
            gff_label!("Static"),
            GffValue::UInt8(u8::from(self.is_static)),
        );
        upsert_field(
            &mut root,
            gff_label!("NotBlastable"),
            GffValue::UInt8(u8::from(self.not_blastable)),
        );
        upsert_field(
            &mut root,
            gff_label!("Interruptable"),
            GffValue::UInt8(u8::from(self.interruptable)),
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
            gff_label!("PaletteID"),
            GffValue::UInt8(self.palette_id),
        );

        self.trap_settings()
            .write(|label, value| upsert_field(&mut root, label, value));
        self.common_trap_scripts()
            .write(|label, value| upsert_field(&mut root, label, value));
        upsert_field(
            &mut root,
            gff_label!("OnClick"),
            GffValue::ResRef(self.on_click),
        );
        upsert_field(
            &mut root,
            gff_label!("OnFailToOpen"),
            GffValue::ResRef(self.on_fail_to_open),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            gff_label!("OnDialog"),
            GffValue::ResRef(self.on_dialog),
        );

        upsert_field(
            &mut root,
            gff_label!("LinkedToFlags"),
            GffValue::UInt8(self.linked_to_flags),
        );
        upsert_field(
            &mut root,
            gff_label!("LinkedTo"),
            GffValue::String(self.linked_to.clone()),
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
            gff_label!("LoadScreenID"),
            GffValue::UInt16(self.loadscreen_id),
        );

        Gff::new(*b"UTD ", root)
    }
}

/// Errors produced while reading or writing typed UTD data.
#[derive(Debug, Error)]
pub enum UtdError {
    /// Source file type is not supported by this parser.
    #[error("unsupported UTD file type: {0:?}")]
    UnsupportedFileType([u8; 4]),
    /// Underlying GFF parser/writer error.
    #[error(transparent)]
    Gff(#[from] GffBinaryError),
}

/// Reads typed UTD data from a reader at the current stream position.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_utd<R: Read>(reader: &mut R) -> Result<Utd, UtdError> {
    let gff = read_gff(reader)?;
    Utd::from_gff(&gff)
}

/// Reads typed UTD data directly from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_utd_from_bytes(bytes: &[u8]) -> Result<Utd, UtdError> {
    let gff = read_gff_from_bytes(bytes)?;
    Utd::from_gff(&gff)
}

/// Writes typed UTD data to an output writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, utd))
)]
pub fn write_utd<W: Write>(writer: &mut W, utd: &Utd) -> Result<(), UtdError> {
    let gff = utd.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Serializes typed UTD data into a byte vector.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(utd)))]
pub fn write_utd_to_vec(utd: &Utd) -> Result<Vec<u8>, UtdError> {
    let mut cursor = Cursor::new(Vec::new());
    write_utd(&mut cursor, utd)?;
    Ok(cursor.into_inner())
}

impl GffSchema for Utd {
    fn schema() -> &'static [FieldSchema] {
        static SCHEMA: &[FieldSchema] = &[
            // --- Identity ---
            FieldSchema {
                label: "Tag",
                expected_type: GffType::String,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text(""), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "LocName",
                expected_type: GffType::LocalizedString,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::EmptyLocalizedString, DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Description",
                expected_type: GffType::LocalizedString,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::EmptyLocalizedString, DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Conversation",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Faction",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt32(0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Appearance ---
            FieldSchema {
                label: "Appearance",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: Some(FieldConstraint::RangeInt(0, 255)),
                omit_at_default: None,
            },
            FieldSchema {
                label: "GenericType",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OpenState",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 575,
            }),
            },
            // --- Combat / durability ---
            FieldSchema {
                label: "HP",
                expected_type: GffType::Int16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Int16(1), DocCitation::new("utd.md: a door nominally starts alive, so HP carries a constructed 1")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "CurrentHP",
                expected_type: GffType::Int16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Hardness",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Fort",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Ref",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Will",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Flags ---
            FieldSchema {
                label: "Plot",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Static",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utd.md: Hardness, Static and LoadScreenID use a fresh literal 0 rather than carry-over")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Invulnerable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 575,
            }),
            },
            FieldSchema {
                label: "Min1HP",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Lock / key ---
            FieldSchema {
                label: "Locked",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Lockable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OpenLockDC",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "CloseLockDC",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "SecretDoorDC",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 575,
            }),
            },
            FieldSchema {
                label: "KeyName",
                expected_type: GffType::String,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "KeyRequired",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "AutoRemoveKey",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Bearing ---
            FieldSchema {
                label: "Bearing",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Single(0.0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 575,
            }),
            },
            // --- Portrait ---
            FieldSchema {
                label: "PortraitId",
                expected_type: GffType::UInt16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt16(PORTRAIT_ID_USE_RESREF), DocCitation::new("utd.md: an absent PortraitId defaults to the literal sentinel 0xFFFF, which fails the < 0xFFFE check and routes to the string Portrait branch")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Portrait",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utd.md: Portrait itself defaults to an empty resref when absent")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Transition ---
            FieldSchema {
                label: "LinkedToFlags",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "utd.md: LoadDoorExternal overlays this from the save instance \
                     immediately after LoadDoor returns, unconditionally whenever the \
                     template branch is taken, and a .utd blueprint only ever reaches \
                     LoadDoor through that branch",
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
                label: "LinkedTo",
                expected_type: GffType::String,
                life: FieldLife::ReadOnlyDead(
                    "utd.md: LoadDoorExternal overlays this from the save instance \
                     immediately after LoadDoor returns, unconditionally whenever the \
                     template branch is taken, and a .utd blueprint only ever reaches \
                     LoadDoor through that branch",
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
                    "utd.md: LoadDoorExternal overlays this from the save instance \
                     immediately after LoadDoor returns, unconditionally whenever the \
                     template branch is taken, and a .utd blueprint only ever reaches \
                     LoadDoor through that branch",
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
                label: "TransitionDestin",
                expected_type: GffType::LocalizedString,
                life: FieldLife::ReadOnlyDead(
                    "utd.md: LoadDoorExternal overlays this from the save instance \
                     immediately after LoadDoor returns, unconditionally whenever the \
                     template branch is taken, and a .utd blueprint only ever reaches \
                     LoadDoor through that branch",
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
                label: "LoadScreenID",
                expected_type: GffType::UInt16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt16(0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Trap fields (7) ---
            FieldSchema {
                label: "TrapType",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(255), DocCitation::new("utd.md: TrapType's absent default is the sentinel 0xFF, not a traps.2da row")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "TrapDisarmable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(1), DocCitation::new("utd.md: TrapDetectable/TrapDisarmable/TrapOneShot carry over a constructor that arms all three")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "TrapDetectable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(1), DocCitation::new("utd.md: TrapDetectable/TrapDisarmable/TrapOneShot carry over a constructor that arms all three")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DisarmDC",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "TrapDetectDC",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "TrapFlag",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utd.md: the remaining fields follow the ordinary carry-over pattern with unremarkable constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "TrapOneShot",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(1), DocCitation::new("utd.md: TrapDetectable/TrapDisarmable/TrapOneShot carry over a constructor that arms all three")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Scripts (15) ---
            FieldSchema {
                label: "OnClosed",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: the door constructor seeds all fifteen script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnDamaged",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: the door constructor seeds all fifteen script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnDeath",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: the door constructor seeds all fifteen script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnDisarm",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: the door constructor seeds all fifteen script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnHeartbeat",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: the door constructor seeds all fifteen script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnLock",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: the door constructor seeds all fifteen script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnMeleeAttacked",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: the door constructor seeds all fifteen script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnOpen",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: the door constructor seeds all fifteen script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnSpellCastAt",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: the door constructor seeds all fifteen script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnTrapTriggered",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: the door constructor seeds all fifteen script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnUnlock",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: the door constructor seeds all fifteen script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnUserDefined",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: the door constructor seeds all fifteen script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnClick",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: the door constructor seeds all fifteen script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnFailToOpen",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: the door constructor seeds all fifteen script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnDialog",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utd.md: the door constructor seeds all fifteen script slots with the literal `default`")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 575,
            }),
            },
            // --- Toolset-only fields ---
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
            FieldSchema {
                label: "AnimationState",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OpenLockDiff",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
            "utd.md: a full-text search of LoadDoor's decompiled body lists exactly seven fields never read anywhere in the function, and this is one of them",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("utd.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OpenLockDiffMod",
                expected_type: GffType::Int8,
                life: FieldLife::ReadOnlyDead(
            "utd.md: a full-text search of LoadDoor's decompiled body lists exactly seven fields never read anywhere in the function, and this is one of them",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("utd.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "NotBlastable",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
            "utd.md: a full-text search of LoadDoor's decompiled body lists exactly seven fields never read anywhere in the function, and this is one of them",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("utd.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Interruptable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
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
    #[test]
    fn a_transition_destination_survives_a_round_trip() {
        // Both halves of this were previously dead: the reader only tried
        // `TransitionDestination`, which exceeds the 16-byte GFF label limit
        // and so can never appear, and the writer's condition tested the
        // freshly-built output struct rather than any source, so it never
        // fired. A door's transition text was dropped on read and on write.
        let mut root = GffStruct::new(-1);
        root.push_field(
            gff_label!("TransitionDestin"),
            GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(1234))),
        );

        let utd = Utd::from_gff(&Gff::new(*b"UTD ", root)).expect("parses");
        assert_eq!(
            utd.transition_destination.string_ref,
            StrRef::from_raw(1234)
        );

        let written = utd.to_gff();
        assert!(written.root.field("TransitionDestin").is_some());

        let reparsed = Utd::from_gff(&written).expect("reparses");
        assert_eq!(reparsed.transition_destination, utd.transition_destination);
    }

    use super::*;

    const TEST_UTD: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.utd"
    ));

    #[test]
    fn reads_core_utd_fields_from_fixture() {
        let utd = read_utd_from_bytes(TEST_UTD).expect("fixture must parse");

        assert_eq!(utd.tag, "TelosDoor13");
        assert_eq!(utd.template_resref, "door_tel014");
        assert_eq!(utd.name.string_ref.raw(), 123_731);
        assert_eq!(utd.description.string_ref.raw(), -1);
        assert!(utd.lock.auto_remove_key);
        assert_eq!(utd.lock.close_lock_dc, 0);
        assert_eq!(utd.conversation, "convoresref");
        assert!(utd.interruptable);
        assert_eq!(utd.faction_id, 1);
        assert!(utd.plot);
        assert!(utd.not_blastable);
        assert!(utd.min1_hp);
        assert!(utd.lock.key_required);
        assert!(utd.lock.lockable);
        assert!(utd.lock.locked);
        assert_eq!(utd.lock.open_lock_dc, 28);
        assert_eq!(utd.open_lock_diff, 1);
        assert_eq!(utd.open_lock_diff_mod, 1);
        assert_eq!(utd.portrait_id, 0);
        assert!(utd.trap_detectable);
        assert_eq!(utd.trap_detect_dc, 0);
        assert!(utd.trap_disarmable);
        assert_eq!(utd.trap_disarm_dc, 28);
        assert_eq!(utd.trap_flag, 0);
        assert!(utd.trap_one_shot);
        assert_eq!(utd.trap_type, 2);
        assert_eq!(utd.lock.key_name, "keyname");
        assert_eq!(utd.animation_state, 1);
        assert_eq!(utd.unused_appearance_id, 1);
        assert_eq!(utd.maximum_hp, 20);
        assert_eq!(utd.current_hp, 60);
        assert_eq!(utd.hardness, 5);
        assert_eq!(utd.saves.fortitude, 28);
        assert_eq!(utd.saves.reflex, 0);
        assert_eq!(utd.saves.will, 0);
        assert_eq!(utd.on_closed, "onclosed");
        assert_eq!(utd.on_damaged, "ondamaged");
        assert_eq!(utd.on_death, "ondeath");
        assert_eq!(utd.on_disarm, "ondisarm");
        assert_eq!(utd.on_heartbeat, "onheartbeat");
        assert_eq!(utd.on_lock, "onlock");
        assert_eq!(utd.on_melee_attacked, "onmeleeattacked");
        assert_eq!(utd.on_open, "onopen");
        assert_eq!(utd.on_spell_cast_at, "onspellcastat");
        assert_eq!(utd.on_trap_triggered, "ontraptriggered");
        assert_eq!(utd.on_unlock, "onunlock");
        assert_eq!(utd.on_user_defined, "onuserdefined");
        assert_eq!(utd.loadscreen_id, 0);
        assert_eq!(utd.appearance_id, 110);
        assert!(utd.is_static);
        assert_eq!(utd.open_state, 1);
        assert_eq!(utd.on_click, "onclick");
        assert_eq!(utd.on_fail_to_open, "onfailtoopen");
        assert_eq!(utd.comment, "abcdefg");
        assert_eq!(utd.palette_id, 1);
    }

    #[test]
    fn all_fields_survive_typed_roundtrip() {
        let utd = read_utd_from_bytes(TEST_UTD).expect("fixture must parse");
        let bytes = write_utd_to_vec(&utd).expect("write succeeds");
        let reparsed = read_utd_from_bytes(&bytes).expect("reparse succeeds");
        assert_eq!(reparsed, utd);
    }

    #[test]
    fn typed_edits_roundtrip_through_gff_writer() {
        let mut utd = read_utd_from_bytes(TEST_UTD).expect("fixture must parse");
        utd.tag = "TelosDoor13_Rust".into();
        utd.open_state = 2;
        utd.on_open = ResRef::new("rust_on_open").expect("valid resref literal");

        let bytes = write_utd_to_vec(&utd).expect("write succeeds");
        let reparsed = read_utd_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(reparsed.tag, "TelosDoor13_Rust");
        assert_eq!(reparsed.open_state, 2);
        assert_eq!(reparsed.on_open, "rust_on_open");
    }

    #[test]
    fn read_utd_from_reader_matches_bytes_path() {
        let mut cursor = Cursor::new(TEST_UTD);
        let from_reader = read_utd(&mut cursor).expect("reader parse succeeds");
        let from_bytes = read_utd_from_bytes(TEST_UTD).expect("bytes parse succeeds");

        assert_eq!(from_reader, from_bytes);
    }

    #[test]
    fn rejects_non_utd_file_type() {
        let mut gff = read_gff_from_bytes(TEST_UTD).expect("fixture must parse");
        gff.file_type = *b"UTC ";

        let err = Utd::from_gff(&gff).expect_err("UTC must be rejected as UTD input");
        assert!(matches!(
            err,
            UtdError::UnsupportedFileType(file_type) if file_type == *b"UTC "
        ));
    }

    #[test]
    fn a_mistyped_transition_destination_reads_as_absent() {
        let mut gff = read_gff_from_bytes(TEST_UTD).expect("fixture must parse");
        gff.root.fields.retain(|field| field.label != "TransDest");
        gff.root
            .push_field(gff_label!("TransDest"), GffValue::UInt32(99));

        let utd = Utd::from_gff(&gff).expect("a mistyped field is not a read failure");

        assert_eq!(utd.transition_destination, GffLocalizedString::default());
    }

    #[test]
    fn write_utd_matches_direct_gff_writer() {
        let utd = read_utd_from_bytes(TEST_UTD).expect("fixture must parse");

        let via_typed = write_utd_to_vec(&utd).expect("typed write succeeds");

        let mut direct = Cursor::new(Vec::new());
        write_gff(&mut direct, &utd.to_gff()).expect("direct write succeeds");

        assert_eq!(via_typed, direct.into_inner());
    }

    #[test]
    fn schema_field_count() {
        assert_eq!(Utd::schema().len(), 64); // 34 core + 7 trap + 15 scripts + 8 toolset
    }

    #[test]
    fn schema_no_duplicate_labels() {
        let schema = Utd::schema();
        let mut labels: Vec<&str> = schema.iter().map(|f| f.label).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in UTD schema");
    }
}
