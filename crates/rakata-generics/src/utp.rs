//! UTP (`.utp`) typed generic wrapper.
//!
//! Placeables are interactive scenery and containers, from footlockers to
//! command consoles to destructible barricades. They mix static physical
//! properties such as structural HP and lock difficulty with script bindings.
//!
//! ## Field Layout (simplified)
//! ```text
//! UTP root struct
//! +-- TemplateResRef / Tag / LocName / Description
//! +-- Appearance / Faction / Plot / Invulnerable / Min1HP
//! +-- Lockable / Locked / KeyRequired / OpenLockDC / CloseLockDC / KeyName
//! +-- Useable / Static / PartyInteract
//! +-- HP / CurrentHP / Hardness / Fort / Ref / Will
//! +-- Script hooks (OnClosed/OnDamaged/...)
//! +-- ItemList                         (List<Struct>)
//! |   +-- InventoryRes / Dropable
//! |   `-- Repos_PosX / Repos_PosY
//! ```

use std::io::{Cursor, Read, Write};

use crate::shared::{
    CommonTrapScripts, InventoryGridPosition, LockState, SavingThrows, TrapCore, TrapDefaults,
    TrapSettings, PORTRAIT_ID_USE_RESREF, REPOS_UNPLACED, REPOS_UNPLACED_WORD, TRAP_TYPE_ABSENT,
};
use rakata_core::{ResRef, StrRef};
use rakata_formats::gff::upsert_unless_default;
use rakata_formats::gff::{
    get_bool, get_i16, get_i32, get_i8, get_locstring, get_resref, get_string, get_u16, get_u32,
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

/// Typed UTP model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq)]
pub struct Utp {
    /// Placeable template resref (`TemplateResRef`).
    pub template_resref: ResRef,
    /// Placeable tag (`Tag`).
    pub tag: String,
    /// Localized placeable name (`LocName`).
    pub name: GffLocalizedString,
    /// Localized description (`Description`).
    pub description: GffLocalizedString,
    /// Toolset comment (`Comment`). Legacy Odyssey Engine artifact never natively evaluated by the KOTOR engine.
    pub comment: String,
    /// Conversation resref (`Conversation`).
    pub conversation: ResRef,
    /// Faction identifier (`Faction`).
    pub faction_id: u32,
    /// Appearance identifier (`Appearance`). Engine truncates to a single byte; values above 255 wrap to 0 and break placeable model rendering.
    pub appearance_id: u32,
    /// Animation state (`AnimationState`).
    pub animation_state: u8,
    /// Animation id (`Animation`).
    pub animation: i32,
    /// Open-state flag (`Open`).
    pub open: bool,
    /// Lock state (`Lockable`, `Locked`, `KeyName`, ...).
    pub lock: LockState,
    /// Open-lock diff (`OpenLockDiff`, K2-oriented field).
    pub open_lock_diff: u8,
    /// Open-lock diff modifier (`OpenLockDiffMod`, K2-oriented field).
    pub open_lock_diff_mod: i8,
    /// Current hit points (`CurrentHP`). Engine clamps this value to `maximum_hp` on template load.
    pub current_hp: i16,
    /// Maximum hit points (`HP`).
    pub maximum_hp: i16,
    /// Hardness (`Hardness`).
    pub hardness: u8,
    /// Saving throws (`Fort`, `Ref`, `Will`).
    pub saves: SavingThrows,
    /// Plot flag (`Plot`). Forced to `true` at runtime if `is_static` is true.
    pub plot: bool,
    /// Invulnerable flag (`Invulnerable`).
    pub invulnerable: bool,
    /// Min-1HP flag (`Min1HP`).
    pub min1_hp: bool,
    /// Not-blastable flag (`NotBlastable`, K2-oriented field).
    pub not_blastable: bool,
    /// Static flag (`Static`). If missing from the binary, the engine derives this as the inverse of `useable`.
    pub is_static: bool,
    /// Useable flag (`Useable`).
    pub useable: bool,
    /// Party-interact flag (`PartyInteract`).
    pub party_interact: bool,
    /// Has-inventory flag (`HasInventory`).
    pub has_inventory: bool,
    /// Die-when-empty flag (`DieWhenEmpty`).
    pub die_when_empty: bool,
    /// Ground-pile flag (`GroundPile`). The engine reads this value but immediately overwrites it with `true` at runtime.
    pub ground_pile: bool,
    /// Light-state flag (`LightState`).
    pub light_state: bool,
    /// Interruptable flag (`Interruptable`). Legacy Odyssey Engine artifact never natively evaluated by the KOTOR engine.
    pub interruptable: bool,
    /// Portrait ID (`PortraitId`). If `< 0xFFFE`, the engine completely shadows and ignores the string `Portrait` resref field.
    pub portrait_id: u16,
    /// Portrait resref (`Portrait`). Ignored by the engine if `portrait_id` is `< 0xFFFE`.
    pub portrait: ResRef,
    /// Palette ID (`PaletteID`). Legacy Odyssey Engine artifact never natively evaluated by the KOTOR engine.
    pub palette_id: u8,
    /// Body-bag type (`BodyBag`).
    pub bodybag_id: u8,
    /// Type ID (`Type`). Legacy Odyssey Engine artifact never natively evaluated by the KOTOR engine.
    pub type_id: u8,
    /// Is-body-bag flag (`IsBodyBag`).
    pub is_body_bag: bool,
    /// Is-corpse flag (`IsCorpse`).
    pub is_corpse: bool,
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
    /// On-inventory-disturbed script (`OnInvDisturbed`).
    pub on_inventory: ResRef,
    /// On-lock script (`OnLock`).
    pub on_lock: ResRef,
    /// On-melee-attacked script (`OnMeleeAttacked`).
    pub on_melee_attacked: ResRef,
    /// On-open script (`OnOpen`).
    pub on_open: ResRef,
    /// On-spell-cast-at script (`OnSpellCastAt`).
    pub on_spell_cast_at: ResRef,
    /// On-unlock script (`OnUnlock`).
    pub on_unlock: ResRef,
    /// On-used script (`OnUsed`).
    pub on_used: ResRef,
    /// On-user-defined script (`OnUserDefined`).
    pub on_user_defined: ResRef,
    /// On-dialog script (`OnDialog`).
    pub on_dialog: ResRef,
    /// On-end-dialogue script (`OnEndDialogue`).
    pub on_end_dialogue: ResRef,
    /// On-trap-triggered script (`OnTrapTriggered`). If empty, the engine falls back to the default script in `traps.2da` keyed by `trap_type`.
    pub on_trap_triggered: ResRef,
    /// Inventory entries (`ItemList`).
    pub inventory: Vec<UtpInventoryItem>,
}

impl Default for Utp {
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
            animation_state: 0,
            animation: 0,
            open: false,
            lock: LockState::default(),
            open_lock_diff: 0,
            open_lock_diff_mod: 0,
            current_hp: 0,
            maximum_hp: 0,
            hardness: 0,
            saves: SavingThrows::default(),
            plot: false,
            invulnerable: false,
            min1_hp: false,
            not_blastable: false,
            is_static: false,
            useable: false,
            party_interact: false,
            has_inventory: false,
            die_when_empty: false,
            ground_pile: true,
            light_state: false,
            interruptable: false,
            portrait_id: 0xffff,
            portrait: ResRef::blank(),
            palette_id: 0,
            bodybag_id: 0,
            type_id: 0,
            is_body_bag: false,
            is_corpse: false,
            trap_detectable: false,
            trap_detect_dc: 0,
            trap_disarmable: false,
            trap_disarm_dc: 0,
            trap_flag: false.into(),
            trap_one_shot: false,
            trap_type: TRAP_TYPE_ABSENT,
            on_closed: ResRef::blank(),
            on_damaged: ResRef::blank(),
            on_death: ResRef::blank(),
            on_disarm: ResRef::blank(),
            on_heartbeat: ResRef::blank(),
            on_inventory: ResRef::blank(),
            on_lock: ResRef::blank(),
            on_melee_attacked: ResRef::blank(),
            on_open: ResRef::blank(),
            on_spell_cast_at: ResRef::blank(),
            on_unlock: ResRef::blank(),
            on_used: ResRef::blank(),
            on_user_defined: ResRef::blank(),
            on_dialog: ResRef::blank(),
            on_end_dialogue: ResRef::blank(),
            on_trap_triggered: ResRef::blank(),
            inventory: Vec::new(),
        }
    }
}

impl Utp {
    /// Creates an empty UTP value.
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

    /// Builds typed UTP data from a parsed GFF container.
    pub fn from_gff(gff: &Gff) -> Result<Self, UtpError> {
        if gff.file_type != *b"UTP " && gff.file_type != *b"GFF " {
            return Err(UtpError::UnsupportedFileType(gff.file_type));
        }

        let root = &gff.root;

        let inventory = match root.field("ItemList") {
            Some(GffValue::List(item_structs)) => item_structs
                .iter()
                .map(UtpInventoryItem::from_struct)
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        };

        let useable = get_bool(root, "Useable").unwrap_or(false);
        let plot = get_bool(root, "Plot").unwrap_or(false);

        // K1 loader fallback: when `Static` is missing, runtime defaults to
        // `!Useable` for template-driven loads.
        let is_static = match root.field("Static") {
            Some(_) => get_bool(root, "Static").unwrap_or(false),
            None => !useable,
        };

        // `LoadPlaceable` tries `Invulnerable` before it reads `Plot`, and its
        // fallback is the object's own plot member, which at that point still
        // holds the constructor's `0`. So an absent `Invulnerable` is false
        // rather than whatever the file's `Plot` says; the engine has not
        // looked at `Plot` yet. Both labels feed one member there, and which
        // wins is a presence check, but that collapse is resolution and the
        // typed view keeps the two fields the file actually carries.
        let invulnerable = get_bool(root, "Invulnerable").unwrap_or(false);

        // TODO(rakata-generics/utp): extend typed parity for remaining runtime
        // state derivations (`PostProcess` side effects and inventory acquire
        // semantics) once fixture+evidence requirements are defined.
        let trap = TrapSettings::read(
            TrapDefaults::PLACEABLE,
            |label| get_bool(root, label),
            |label| get_u8(root, label),
        );
        let common_scripts =
            CommonTrapScripts::read(ResRef::blank(), |label| get_resref(root, label));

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
            appearance_id: get_u32(root, "Appearance").unwrap_or(0),
            animation_state: get_u8(root, "AnimationState").unwrap_or(0),
            animation: get_i32(root, "Animation").unwrap_or(0),
            open: get_bool(root, "Open").unwrap_or(false),
            lock: LockState::read(
                |label| get_bool(root, label),
                |label| get_string(root, label),
                |label| get_u8(root, label),
            ),
            open_lock_diff: get_u8(root, "OpenLockDiff").unwrap_or(0),
            open_lock_diff_mod: get_i8(root, "OpenLockDiffMod").unwrap_or(0),
            current_hp: get_i16(root, "CurrentHP").unwrap_or(0),
            maximum_hp: get_i16(root, "HP").unwrap_or(0),
            hardness: get_u8(root, "Hardness").unwrap_or(0),
            saves: SavingThrows::read(|label| get_u8(root, label)),
            plot,
            invulnerable,
            min1_hp: get_bool(root, "Min1HP").unwrap_or(false),
            not_blastable: get_bool(root, "NotBlastable").unwrap_or(false),
            is_static,
            useable,
            party_interact: get_bool(root, "PartyInteract").unwrap_or(false),
            has_inventory: get_bool(root, "HasInventory").unwrap_or(false),
            die_when_empty: get_bool(root, "DieWhenEmpty").unwrap_or(false),
            ground_pile: get_bool(root, "GroundPile").unwrap_or(true),
            light_state: get_bool(root, "LightState").unwrap_or(false),
            interruptable: get_bool(root, "Interruptable").unwrap_or(false),
            portrait_id: get_u16(root, "PortraitId").unwrap_or(PORTRAIT_ID_USE_RESREF),
            portrait: get_resref(root, "Portrait").unwrap_or_default(),
            palette_id: get_u8(root, "PaletteID").unwrap_or(0),
            bodybag_id: get_u8(root, "BodyBag").unwrap_or(0),
            type_id: get_u8(root, "Type").unwrap_or(0),
            is_body_bag: get_bool(root, "IsBodyBag").unwrap_or(false),
            is_corpse: get_bool(root, "IsCorpse").unwrap_or(false),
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
            on_inventory: get_resref(root, "OnInvDisturbed").unwrap_or_default(),
            on_lock: common_scripts.on_lock,
            on_melee_attacked: common_scripts.on_melee_attacked,
            on_open: common_scripts.on_open,
            on_spell_cast_at: common_scripts.on_spell_cast_at,
            on_unlock: common_scripts.on_unlock,
            on_used: get_resref(root, "OnUsed").unwrap_or_default(),
            on_user_defined: common_scripts.on_user_defined,
            on_dialog: get_resref(root, "OnDialog").unwrap_or_default(),
            on_end_dialogue: get_resref(root, "OnEndDialogue").unwrap_or_default(),
            on_trap_triggered: common_scripts.on_trap_triggered,
            inventory,
        })
    }

    /// Converts this typed UTP value into a GFF container.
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
            gff_label!("Appearance"),
            GffValue::UInt32(self.appearance_id),
        );
        upsert_field(
            &mut root,
            gff_label!("AnimationState"),
            GffValue::UInt8(self.animation_state),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            gff_label!("Animation"),
            GffValue::Int32(self.animation),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            gff_label!("Open"),
            GffValue::UInt8(u8::from(self.open)),
        );

        self.lock
            .write(|label, value| upsert_field(&mut root, label, value));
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
            gff_label!("NotBlastable"),
            GffValue::UInt8(u8::from(self.not_blastable)),
        );
        upsert_field(
            &mut root,
            gff_label!("Static"),
            GffValue::UInt8(u8::from(self.is_static)),
        );
        upsert_field(
            &mut root,
            gff_label!("Useable"),
            GffValue::UInt8(u8::from(self.useable)),
        );
        upsert_field(
            &mut root,
            gff_label!("PartyInteract"),
            GffValue::UInt8(u8::from(self.party_interact)),
        );
        upsert_field(
            &mut root,
            gff_label!("HasInventory"),
            GffValue::UInt8(u8::from(self.has_inventory)),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            gff_label!("DieWhenEmpty"),
            GffValue::UInt8(u8::from(self.die_when_empty)),
        );
        upsert_field(
            &mut root,
            gff_label!("GroundPile"),
            GffValue::UInt8(u8::from(self.ground_pile)),
        );
        upsert_field(
            &mut root,
            // Written unconditionally, unlike the placeable's other invented
            // labels. Its absent-value is a `placeables.2da` LightColor lookup
            // keyed by the already-resolved `Appearance`, so deciding whether
            // to omit it would mean handing the writer a resource context to
            // evaluate against. That is not a trade worth making for one
            // field, and the answer will not change on its own.
            gff_label!("LightState"),
            GffValue::UInt8(u8::from(self.light_state)),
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
        upsert_field(
            &mut root,
            gff_label!("BodyBag"),
            GffValue::UInt8(self.bodybag_id),
        );
        upsert_field(&mut root, gff_label!("Type"), GffValue::UInt8(self.type_id));
        upsert_unless_default(
            &mut root,
            Self::schema(),
            gff_label!("IsBodyBag"),
            GffValue::UInt8(u8::from(self.is_body_bag)),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            gff_label!("IsCorpse"),
            GffValue::UInt8(u8::from(self.is_corpse)),
        );

        self.trap_settings()
            .write(|label, value| upsert_field(&mut root, label, value));
        self.common_trap_scripts()
            .write(|label, value| upsert_field(&mut root, label, value));
        upsert_field(
            &mut root,
            gff_label!("OnInvDisturbed"),
            GffValue::ResRef(self.on_inventory),
        );
        upsert_field(
            &mut root,
            gff_label!("OnUsed"),
            GffValue::ResRef(self.on_used),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            gff_label!("OnDialog"),
            GffValue::ResRef(self.on_dialog),
        );
        upsert_field(
            &mut root,
            gff_label!("OnEndDialogue"),
            GffValue::ResRef(self.on_end_dialogue),
        );
        let item_structs = self
            .inventory
            .iter()
            .map(UtpInventoryItem::to_struct)
            .collect::<Vec<GffStruct>>();
        upsert_field(
            &mut root,
            gff_label!("ItemList"),
            GffValue::List(item_structs),
        );

        Gff::new(*b"UTP ", root)
    }
}

/// One UTP inventory item entry from the `ItemList` field.
#[derive(Debug, Clone, PartialEq)]
pub struct UtpInventoryItem {
    /// Inventory item resref (`InventoryRes`).
    pub inventory_res: ResRef,
    /// Droppable flag (`Dropable`).
    pub droppable: bool,
    /// Repository position X (`Repos_PosX`).
    pub repos_pos_x: u16,
    /// Repository position Y (`Repos_PosY` or legacy `Repos_Posy`).
    pub repos_pos_y: u16,
}

impl UtpInventoryItem {
    fn from_struct(structure: &GffStruct) -> Self {
        Self {
            inventory_res: get_resref(structure, "InventoryRes").unwrap_or_default(),
            droppable: get_bool(structure, "Dropable").unwrap_or(false),
            repos_pos_x: get_u16(structure, "Repos_PosX").unwrap_or(REPOS_UNPLACED.into()),
            // Only the lowercase spelling: `Repos_PosY` exists as no string
            // in the executable, so consulting it would surface a value the
            // engine cannot see. Tolerance is for spellings the engine
            // accepts.
            repos_pos_y: get_u16(structure, "Repos_Posy").unwrap_or(REPOS_UNPLACED.into()),
        }
    }

    fn to_struct(&self) -> GffStruct {
        let mut structure = GffStruct::new(0);

        upsert_field(
            &mut structure,
            gff_label!("InventoryRes"),
            GffValue::ResRef(self.inventory_res),
        );
        upsert_field(
            &mut structure,
            gff_label!("Dropable"),
            GffValue::UInt8(u8::from(self.droppable)),
        );
        upsert_field(
            &mut structure,
            gff_label!("Repos_PosX"),
            GffValue::UInt16(self.repos_pos_x),
        );
        upsert_field(
            &mut structure,
            gff_label!("Repos_Posy"),
            GffValue::UInt16(self.repos_pos_y),
        );

        structure
    }

    /// Returns this item's repository/grid position as a shared typed value.
    pub fn position(&self) -> InventoryGridPosition {
        InventoryGridPosition {
            x: self.repos_pos_x,
            y: self.repos_pos_y,
        }
    }

    /// Applies repository/grid position from a shared typed value.
    pub fn set_position(&mut self, position: InventoryGridPosition) {
        self.repos_pos_x = position.x;
        self.repos_pos_y = position.y;
    }
}

/// Errors produced while reading or writing typed UTP data.
#[derive(Debug, Error)]
pub enum UtpError {
    /// Source file type is not supported by this parser.
    #[error("unsupported UTP file type: {0:?}")]
    UnsupportedFileType([u8; 4]),
    /// Underlying GFF parser/writer error.
    #[error(transparent)]
    Gff(#[from] GffBinaryError),
}

/// Reads typed UTP data from a reader at the current stream position.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_utp<R: Read>(reader: &mut R) -> Result<Utp, UtpError> {
    let gff = read_gff(reader)?;
    Utp::from_gff(&gff)
}

/// Reads typed UTP data directly from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_utp_from_bytes(bytes: &[u8]) -> Result<Utp, UtpError> {
    let gff = read_gff_from_bytes(bytes)?;
    Utp::from_gff(&gff)
}

/// Writes typed UTP data to an output writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, utp))
)]
pub fn write_utp<W: Write>(writer: &mut W, utp: &Utp) -> Result<(), UtpError> {
    let gff = utp.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Serializes typed UTP data into a byte vector.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(utp)))]
pub fn write_utp_to_vec(utp: &Utp) -> Result<Vec<u8>, UtpError> {
    let mut cursor = Cursor::new(Vec::new());
    write_utp(&mut cursor, utp)?;
    Ok(cursor.into_inner())
}

/// UTP `ItemList` entry child schema.
static ITEM_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "InventoryRes",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Infinite",
        expected_type: GffType::UInt8,
        life: FieldLife::ReadOnlyDead(
            "utp.md: the Infinite label has exactly two cross-references in the binary, both inside CSWSStore::LoadStore and SaveStore, so no function in this type's item-loading call graph reads it",
        ),
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("utp.md: nothing reads this on this path, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0x7F00_0000), DocCitation::new("utp.md: LoadPlaceable's own ItemList loop reads exactly one field per entry, ObjectId, defaulting to the object-reference sentinel rather than a plain zero")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Dropable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: a container-nested item resolves Dropable through the shared LoadItem path, where every reachable branch lands on false")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Repos_PosX",
        expected_type: GffType::UInt16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt16(REPOS_UNPLACED_WORD),
            DocCitation::new("utp.md: the engine's read takes a BYTE defaulting to the sentinel 0xFF rather than a plain zero; every vanilla file declares the field as WORD, so the width the file carries and the width the read asks for disagree"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Repos_PosY",
        expected_type: GffType::UInt16,
        life: FieldLife::ReadOnlyDead(
            "utp.md: no Repos_PosY string exists in swkotor.exe on any object type; the engine reads Repos_PosX and lowercase Repos_Posy only",
        ),
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("utp.md: no such label exists in the binary, so nothing reads it"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Repos_Posy",
        expected_type: GffType::UInt16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt16(REPOS_UNPLACED_WORD),
            DocCitation::new("utp.md: the engine's read takes a BYTE defaulting to the sentinel 0xFF rather than a plain zero; every vanilla file declares the field as WORD, so the width the file carries and the width the read asks for disagree"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

impl GffSchema for Utp {
    fn schema() -> &'static [FieldSchema] {
        static SCHEMA: &[FieldSchema] = &[
            FieldSchema {
                label: "Animation",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Int32(0), DocCitation::new("utp.md: Open, Animation and AnimationState are each ordinary unconditional literal reads; the gating between them is a chain, not a default")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 1784,
            }),
            },
            // Door-only hook; a placeable never reads it. See the field doc.
            FieldSchema {
                label: "OnFailToOpen",
                expected_type: GffType::ResRef,
                life: FieldLife::ReadOnlyDead(
                    "this hook belongs to doors; a placeable never reads it",
                ),
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Identity ---
            FieldSchema {
                label: "Tag",
                expected_type: GffType::String,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "LocName",
                expected_type: GffType::LocalizedString,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::EmptyLocalizedString, DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Description",
                expected_type: GffType::LocalizedString,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::EmptyLocalizedString, DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Conversation",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Faction",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Appearance / state ---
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
                label: "AnimationState",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: Open, Animation and AnimationState are each ordinary unconditional literal reads; the gating between them is a chain, not a default")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Open",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: Open, Animation and AnimationState are each ordinary unconditional literal reads; the gating between them is a chain, not a default")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 1784,
            }),
            },
            // --- Combat / durability ---
            FieldSchema {
                label: "HP",
                expected_type: GffType::Int16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Int16(0), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "CurrentHP",
                expected_type: GffType::Int16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Int16(0), DocCitation::new("utp.md: the constructor arms HP, CurrentHP and all three trap flags, and each read stamps a hardcoded 0 over it")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Hardness",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Fort",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Ref",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Will",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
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
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utp.md: Invulnerable and Plot feed one member and the loader tries Invulnerable first, both carrying over the constructed 0")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Useable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Static",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utp.md: an absent Static is derived from the placeable being usable rather than from a constant"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Invulnerable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utp.md: Invulnerable and Plot feed one member and the loader tries Invulnerable first, both carrying over the constructed 0")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 1784,
            }),
            },
            FieldSchema {
                label: "Min1HP",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "PartyInteract",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "HasInventory",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: HasInventory and DieWhenEmpty are both ordinary unconditional byte reads with a literal 0 default; the surprise is the label-to-member wiring, not the default")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DieWhenEmpty",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: HasInventory and DieWhenEmpty are both ordinary unconditional byte reads with a literal 0 default; the surprise is the label-to-member wiring, not the default")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 1784,
            }),
            },
            FieldSchema {
                label: "GroundPile",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "the loader reads this and throws the result away, then forces the \
                     placeable to a ground pile regardless",
                ),
                required: false,
                // No absent-value to record. The read happens and its result is
                // discarded, so what the loader ends up holding is the same
                // whether or not the file carried the field, and the read's own
                // fallback is both undocumented and unobservable.
                absent: AbsentDefault::Unexamined(ReaderSubstitute::Invented(DefaultValue::UInt8(1))),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "BodyBag",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "LightState",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utp.md: LightState defaults to a placeables.2da LightColor lookup keyed by the already-resolved Appearance, so the value comes from a sibling through table data"), ReaderSubstitute::NotDerived),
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
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Lockable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OpenLockDC",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "CloseLockDC",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "KeyName",
                expected_type: GffType::String,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "KeyRequired",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "AutoRemoveKey",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Portrait ---
            FieldSchema {
                label: "PortraitId",
                expected_type: GffType::UInt16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt16(PORTRAIT_ID_USE_RESREF), DocCitation::new("utp.md: an absent PortraitId defaults to the literal sentinel 0xFFFF, which fails the < 0xFFFE check and routes to the string Portrait branch")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Portrait",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: Portrait itself defaults to an empty resref when absent")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Misc ---
            FieldSchema {
                label: "LoadScreenID",
                expected_type: GffType::UInt16,
                life: FieldLife::ReadOnlyDead(
                    "utp.md never names the field, and the engine reads it on doors, triggers and areas rather than placeables",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utp.md: nothing reads this on the placeable path, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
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
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(255), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "TrapDisarmable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: the constructor arms HP, CurrentHP and all three trap flags, and each read stamps a hardcoded 0 over it")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "TrapDetectable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: the constructor arms HP, CurrentHP and all three trap flags, and each read stamps a hardcoded 0 over it")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DisarmDC",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "TrapDetectDC",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "TrapFlag",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "TrapOneShot",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utp.md: the constructor arms HP, CurrentHP and all three trap flags, and each read stamps a hardcoded 0 over it")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Scripts (16) ---
            FieldSchema {
                label: "OnClosed",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnDamaged",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnDeath",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnDisarm",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnHeartbeat",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnInvDisturbed",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnLock",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnMeleeAttacked",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnOpen",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnSpellCastAt",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnTrapTriggered",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnUnlock",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnUsed",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnUserDefined",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OnDialog",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 1784,
            }),
            },
            FieldSchema {
                label: "OnEndDialogue",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Engine-read list ---
            FieldSchema {
                label: "ItemList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utp.md: an entirely absent ItemList is a pure skip in both readers, LoadPlaceable's own loop and ReadContainerItemsFromGff, neither of which clears the existing inventory first"), ReaderSubstitute::NotDerived),
                children: Some(ITEM_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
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
                life: FieldLife::ReadOnlyDead(
            "utp.md: legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("utp.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "PaletteID",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
            "utp.md: legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("utp.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OpenLockDiff",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
            "utp.md: legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("utp.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "OpenLockDiffMod",
                expected_type: GffType::Int8,
                life: FieldLife::ReadOnlyDead(
            "utp.md: legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads",
        ),
                required: false,
                absent: AbsentDefault::NotAConstant(
            DocCitation::new("utp.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "NotBlastable",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "utp.md: read by nothing on the placeable path",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utp.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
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
            FieldSchema {
                label: "Type",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "IsBodyBag",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utp.md: the rest are unremarkable unconditional literals")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 1784,
            }),
            },
            FieldSchema {
                label: "IsCorpse",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utp.md: Min1HP, BodyBag, IsBodyBag and IsCorpse carry over the object's constructed value")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 1784,
            }),
            },
        ];
        SCHEMA
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_UTP: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.utp"
    ));

    #[test]
    fn reads_core_utp_fields_from_fixture() {
        let utp = read_utp_from_bytes(TEST_UTP).expect("fixture must parse");

        assert_eq!(utp.tag, "SecLoc");
        assert_eq!(utp.template_resref, "lockerlg002");
        assert_eq!(utp.name.string_ref.raw(), 74_450);
        assert_eq!(utp.description.string_ref.raw(), -1);
        assert!(utp.lock.auto_remove_key);
        assert_eq!(utp.lock.close_lock_dc, 13);
        assert_eq!(utp.conversation, "conversation");
        assert_eq!(utp.faction_id, 1);
        assert!(utp.plot);
        assert!(utp.not_blastable);
        assert!(utp.min1_hp);
        assert!(utp.lock.key_required);
        assert!(!utp.lock.lockable);
        assert!(utp.lock.locked);
        assert_eq!(utp.lock.open_lock_dc, 28);
        assert_eq!(utp.open_lock_diff, 1);
        assert_eq!(utp.open_lock_diff_mod, 1);
        assert_eq!(utp.lock.key_name, "somekey");
        assert_eq!(utp.animation_state, 2);
        assert_eq!(utp.appearance_id, 67);
        assert_eq!(utp.maximum_hp, 15);
        assert_eq!(utp.current_hp, 15);
        assert_eq!(utp.hardness, 5);
        assert_eq!(utp.saves.fortitude, 16);
        assert_eq!(utp.saves.reflex, 0);
        assert_eq!(utp.saves.will, 0);
        assert_eq!(utp.on_closed, "onclosed");
        assert_eq!(utp.on_damaged, "ondamaged");
        assert_eq!(utp.on_death, "ondeath");
        assert_eq!(utp.on_disarm, "ondisarm");
        assert_eq!(utp.on_heartbeat, "onheartbeat");
        assert_eq!(utp.on_inventory, "oninvdisturbed");
        assert_eq!(utp.on_lock, "onlock");
        assert_eq!(utp.on_melee_attacked, "onmeleeattacked");
        assert_eq!(utp.on_open, "onopen");
        assert_eq!(utp.on_spell_cast_at, "onspellcastat");
        assert_eq!(utp.on_unlock, "onunlock");
        assert_eq!(utp.on_used, "onused");
        assert_eq!(utp.on_user_defined, "onuserdefined");
        assert_eq!(utp.on_end_dialogue, "onenddialogue");
        assert!(utp.has_inventory);
        assert!(utp.party_interact);
        assert!(utp.is_static);
        assert!(utp.useable);
        assert_eq!(utp.comment, "Large standup locker");
        assert!(utp.interruptable);
        assert_eq!(utp.portrait_id, 0);
        assert!(utp.trap_detectable);
        assert_eq!(utp.trap_detect_dc, 0);
        assert!(utp.trap_disarmable);
        assert_eq!(utp.trap_disarm_dc, 15);
        assert_eq!(utp.trap_flag, 0);
        assert!(utp.trap_one_shot);
        assert_eq!(utp.trap_type, 0);
        assert_eq!(utp.bodybag_id, 0);
        assert_eq!(utp.type_id, 0);
        assert_eq!(utp.palette_id, 6);

        assert_eq!(utp.inventory.len(), 2);
        assert_eq!(utp.inventory[0].inventory_res, "g_w_iongren01");
        assert!(!utp.inventory[0].droppable);
        assert_eq!(utp.inventory[1].inventory_res, "g_w_iongren02");
        assert!(utp.inventory[1].droppable);
    }

    #[test]
    fn all_fields_survive_typed_roundtrip() {
        let utp = read_utp_from_bytes(TEST_UTP).expect("fixture must parse");
        let bytes = write_utp_to_vec(&utp).expect("write succeeds");
        let reparsed = read_utp_from_bytes(&bytes).expect("reparse succeeds");
        assert_eq!(reparsed, utp);
    }

    #[test]
    fn typed_edits_roundtrip_through_gff_writer() {
        let mut utp = read_utp_from_bytes(TEST_UTP).expect("fixture must parse");
        utp.tag = "SecLocRust".into();
        utp.lock.open_lock_dc = 33;
        utp.lock.locked = false;
        utp.inventory[0].droppable = true;
        utp.comment = "Rust comment".into();
        utp.on_open = ResRef::new("k_on_open_new").expect("valid test resref");

        let encoded = write_utp_to_vec(&utp).expect("encode");
        let reparsed = read_utp_from_bytes(&encoded).expect("decode");

        assert_eq!(reparsed.tag, "SecLocRust");
        assert_eq!(reparsed.lock.open_lock_dc, 33);
        assert!(!reparsed.lock.locked);
        assert!(reparsed.inventory[0].droppable);
        assert_eq!(reparsed.comment, "Rust comment");
        assert_eq!(reparsed.on_open, "k_on_open_new");
    }

    #[test]
    fn static_defaults_to_inverse_of_useable_when_static_missing() {
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("Useable"), GffValue::UInt8(1));
        root.push_field(gff_label!("ItemList"), GffValue::List(Vec::new()));
        let utp = Utp::from_gff(&Gff::new(*b"UTP ", root)).expect("must parse");
        assert!(!utp.is_static);

        let mut root2 = GffStruct::new(-1);
        root2.push_field(gff_label!("Useable"), GffValue::UInt8(0));
        root2.push_field(gff_label!("ItemList"), GffValue::List(Vec::new()));
        let utp2 = Utp::from_gff(&Gff::new(*b"UTP ", root2)).expect("must parse");
        assert!(utp2.is_static);
    }

    #[test]
    fn rejects_non_utp_file_type() {
        let gff = Gff::new(*b"UTC ", GffStruct::new(-1));
        let err = Utp::from_gff(&gff).expect_err("must fail");
        assert!(matches!(err, UtpError::UnsupportedFileType(file_type) if file_type == *b"UTC "));
    }

    #[test]
    fn read_utp_from_reader_matches_bytes_path() {
        let mut cursor = Cursor::new(TEST_UTP);
        let via_reader = read_utp(&mut cursor).expect("reader parse");
        let via_bytes = read_utp_from_bytes(TEST_UTP).expect("bytes parse");
        assert_eq!(via_reader.tag, via_bytes.tag);
        assert_eq!(via_reader.inventory.len(), via_bytes.inventory.len());
    }

    #[test]
    fn a_mistyped_item_list_reads_as_empty() {
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("ItemList"), GffValue::UInt32(7));
        let gff = Gff::new(*b"UTP ", root);

        let utp = Utp::from_gff(&gff).expect("a mistyped list is not a read failure");

        assert!(utp.inventory.is_empty());
    }

    #[test]
    fn write_utp_matches_direct_gff_writer() {
        let utp = read_utp_from_bytes(TEST_UTP).expect("fixture parse");
        let from_utp = write_utp_to_vec(&utp).expect("utp encode");

        let gff = utp.to_gff();
        let from_gff = rakata_formats::write_gff_to_vec(&gff).expect("gff encode");
        assert_eq!(from_utp, from_gff);
    }

    #[test]
    fn schema_field_count() {
        assert_eq!(Utp::schema().len(), 71);
    }

    #[test]
    fn schema_no_duplicate_labels() {
        let schema = Utp::schema();
        let mut labels: Vec<&str> = schema.iter().map(|f| f.label).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in UTP schema");
    }

    #[test]
    fn schema_item_list_has_children() {
        let item_list = Utp::schema()
            .iter()
            .find(|f| f.label == "ItemList")
            .expect("test fixture must be valid");
        assert!(item_list.children.is_some());
        assert_eq!(
            item_list
                .children
                .expect("test fixture must be valid")
                .len(),
            7
        );
    }
}
