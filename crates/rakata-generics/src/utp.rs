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
//!
//! ## The lock and saving-throw fields are declared here, not shared
//!
//! A placeable and a door carry the same seven lock labels and the same three
//! saving throws. Every one of those ten is recorded `stamped` here against
//! `constructed` on the door, so one shared entry would state the wrong
//! mechanism for one of them. A shared reader is still right, since the value
//! is the same; the record of how the engine reaches it is not shareable.

use std::io::{Cursor, Read, Write};

use crate::shared::{PORTRAIT_ID_USE_RESREF, REPOS_UNPLACED_WORD, TRAP_TYPE_ABSENT};
use rakata_core::ResRef;
use rakata_formats::gff::get_bool;
use rakata_formats::schema::FromGff;
use rakata_formats::GENERIC_FILE_TYPE;
use rakata_formats::{
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffModel,
    GffStruct,
};
use thiserror::Error;

/// Typed UTP model built from/to [`Gff`] data.
///
/// `LoadScreenID` and `OnFailToOpen` are declared without members: both are
/// legitimate file content the placeable loader never reads.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(
    LoadScreenID,
    wire = u16,
    read_only_dead = "utp.md never names the field, and the engine reads it on doors, triggers and areas rather than placeables",
    not_a_constant
)]
#[gff_entry(
    OnFailToOpen,
    wire = ResRef,
    read_only_dead = "this hook belongs to doors; a placeable never reads it",
    unexamined
)]
pub struct Utp {
    /// Placeable template resref (`TemplateResRef`).
    #[gff(TemplateResRef, unexamined)]
    pub template_resref: ResRef,
    /// Placeable tag (`Tag`).
    #[gff(Tag, stamped)]
    pub tag: String,
    /// Localized placeable name (`LocName`).
    #[gff(LocName, stamped)]
    pub name: GffLocalizedString,
    /// Localized description (`Description`).
    #[gff(Description, stamped)]
    pub description: GffLocalizedString,
    /// Toolset comment (`Comment`). Legacy Odyssey Engine artifact never natively evaluated by the KOTOR engine.
    #[gff(
        Comment,
        read_only_dead = "legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads",
        not_a_constant
    )]
    pub comment: String,
    /// Conversation resref (`Conversation`).
    #[gff(Conversation, stamped)]
    pub conversation: ResRef,
    /// Faction identifier (`Faction`).
    #[gff(Faction, stamped)]
    pub faction_id: u32,
    /// Appearance identifier (`Appearance`). Engine truncates to a single byte; values above 255 wrap to 0 and break placeable model rendering.
    #[gff(Appearance, unexamined, range_int = (0, 255))]
    pub appearance_id: u32,
    /// Animation state (`AnimationState`).
    #[gff(AnimationState, stamped)]
    pub animation_state: u8,
    /// Animation id (`Animation`).
    #[gff(Animation, stamped, omit = audited_constant(1784))]
    pub animation: i32,
    /// Open-state flag (`Open`).
    #[gff(Open, stamped, omit = audited_constant(1784))]
    pub open: bool,
    /// Whether the object can be locked at all (`Lockable`).
    #[gff(Lockable, stamped)]
    pub lockable: bool,
    /// Whether the object is currently locked (`Locked`).
    #[gff(Locked, stamped)]
    pub locked: bool,
    /// Whether opening requires the named key (`KeyRequired`).
    #[gff(KeyRequired, stamped)]
    pub key_required: bool,
    /// Tag of the key that opens it (`KeyName`).
    #[gff(KeyName, stamped)]
    pub key_name: String,
    /// Whether the key is consumed on use (`AutoRemoveKey`).
    #[gff(AutoRemoveKey, stamped)]
    pub auto_remove_key: bool,
    /// Security DC to pick the lock (`OpenLockDC`).
    #[gff(OpenLockDC, stamped)]
    pub open_lock_dc: u8,
    /// Security DC to relock it (`CloseLockDC`).
    #[gff(CloseLockDC, stamped)]
    pub close_lock_dc: u8,
    /// Open-lock diff (`OpenLockDiff`, K2-oriented field).
    #[gff(
        OpenLockDiff,
        read_only_dead = "legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads",
        not_a_constant
    )]
    pub open_lock_diff: u8,
    /// Open-lock diff modifier (`OpenLockDiffMod`, K2-oriented field).
    #[gff(
        OpenLockDiffMod,
        read_only_dead = "legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads",
        not_a_constant
    )]
    pub open_lock_diff_mod: i8,
    /// Current hit points (`CurrentHP`). Engine clamps this value to `maximum_hp` on template load.
    #[gff(CurrentHP, stamped)]
    pub current_hp: i16,
    /// Maximum hit points (`HP`).
    #[gff(HP, stamped)]
    pub maximum_hp: i16,
    /// Hardness (`Hardness`).
    #[gff(Hardness, stamped)]
    pub hardness: u8,
    /// Fortitude save (`Fort`).
    #[gff(Fort, stamped)]
    pub fortitude: u8,
    /// Reflex save (`Ref`).
    #[gff(Ref, stamped)]
    pub reflex: u8,
    /// Will save (`Will`).
    #[gff(Will, stamped)]
    pub will: u8,
    /// Plot flag (`Plot`). Forced to `true` at runtime if `is_static` is true.
    #[gff(Plot, constructed)]
    pub plot: bool,
    /// Invulnerable flag (`Invulnerable`).
    #[gff(Invulnerable, constructed, omit = audited_constant(1784))]
    pub invulnerable: bool,
    /// Min-1HP flag (`Min1HP`).
    #[gff(Min1HP, constructed)]
    pub min1_hp: bool,
    /// Not-blastable flag (`NotBlastable`, K2-oriented field).
    #[gff(
        NotBlastable,
        read_only_dead = "read by nothing on the placeable path",
        not_a_constant
    )]
    pub not_blastable: bool,
    /// Static flag (`Static`). If missing from the binary, the engine derives this as the inverse of `useable`.
    #[gff(Static, from_siblings, manual_read, not_a_constant)]
    pub is_static: bool,
    /// Useable flag (`Useable`).
    #[gff(Useable, stamped)]
    pub useable: bool,
    /// Party-interact flag (`PartyInteract`).
    #[gff(PartyInteract, stamped)]
    pub party_interact: bool,
    /// Has-inventory flag (`HasInventory`).
    #[gff(HasInventory, stamped)]
    pub has_inventory: bool,
    /// Die-when-empty flag (`DieWhenEmpty`).
    #[gff(DieWhenEmpty, stamped, omit = audited_constant(1784))]
    pub die_when_empty: bool,
    /// Ground-pile flag (`GroundPile`). The engine reads this value but immediately overwrites it with `true` at runtime.
    #[gff(
        GroundPile,
        read_only_dead = "the loader reads this and throws the result away, then forces the placeable to a ground pile regardless",
        unexamined = true
    )]
    pub ground_pile: bool,
    /// Light-state flag (`LightState`).
    #[gff(LightState, not_a_constant)]
    pub light_state: bool,
    /// Interruptable flag (`Interruptable`). Legacy Odyssey Engine artifact never natively evaluated by the KOTOR engine.
    #[gff(Interruptable, unexamined)]
    pub interruptable: bool,
    /// Portrait ID (`PortraitId`). If `< 0xFFFE`, the engine completely shadows and ignores the string `Portrait` resref field.
    #[gff(PortraitId, stamped = PORTRAIT_ID_USE_RESREF)]
    pub portrait_id: u16,
    /// Portrait resref (`Portrait`). Ignored by the engine if `portrait_id` is `< 0xFFFE`.
    #[gff(Portrait, stamped)]
    pub portrait: ResRef,
    /// Palette ID (`PaletteID`). Legacy Odyssey Engine artifact never natively evaluated by the KOTOR engine.
    #[gff(
        PaletteID,
        read_only_dead = "legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads",
        not_a_constant
    )]
    pub palette_id: u8,
    /// Body-bag type (`BodyBag`).
    #[gff(BodyBag, constructed)]
    pub bodybag_id: u8,
    /// Type ID (`Type`). Legacy Odyssey Engine artifact never natively evaluated by the KOTOR engine.
    #[gff(Type, unexamined)]
    pub type_id: u8,
    /// Is-body-bag flag (`IsBodyBag`).
    #[gff(IsBodyBag, constructed, omit = audited_constant(1784))]
    pub is_body_bag: bool,
    /// Is-corpse flag (`IsCorpse`).
    #[gff(IsCorpse, constructed, omit = audited_constant(1784))]
    pub is_corpse: bool,
    /// Trap-detectable flag (`TrapDetectable`).
    #[gff(TrapDetectable, stamped)]
    pub trap_detectable: bool,
    /// Trap detect DC (`TrapDetectDC`).
    #[gff(TrapDetectDC, stamped)]
    pub trap_detect_dc: u8,
    /// Trap-disarmable flag (`TrapDisarmable`).
    #[gff(TrapDisarmable, stamped)]
    pub trap_disarmable: bool,
    /// Trap disarm DC (`DisarmDC`).
    #[gff(DisarmDC, stamped)]
    pub trap_disarm_dc: u8,
    /// Trap flag (`TrapFlag`).
    #[gff(TrapFlag, stamped)]
    pub trap_flag: u8,
    /// Trap one-shot flag (`TrapOneShot`).
    #[gff(TrapOneShot, stamped)]
    pub trap_one_shot: bool,
    /// Trap type (`TrapType`).
    #[gff(TrapType, constructed = TRAP_TYPE_ABSENT)]
    pub trap_type: u8,
    /// On-closed script (`OnClosed`).
    #[gff(OnClosed, stamped)]
    pub on_closed: ResRef,
    /// On-damaged script (`OnDamaged`).
    #[gff(OnDamaged, stamped)]
    pub on_damaged: ResRef,
    /// On-death script (`OnDeath`).
    #[gff(OnDeath, stamped)]
    pub on_death: ResRef,
    /// On-disarm script (`OnDisarm`).
    #[gff(OnDisarm, stamped)]
    pub on_disarm: ResRef,
    /// On-heartbeat script (`OnHeartbeat`).
    #[gff(OnHeartbeat, stamped)]
    pub on_heartbeat: ResRef,
    /// On-inventory-disturbed script (`OnInvDisturbed`).
    #[gff(OnInvDisturbed, stamped)]
    pub on_inventory: ResRef,
    /// On-lock script (`OnLock`).
    #[gff(OnLock, stamped)]
    pub on_lock: ResRef,
    /// On-melee-attacked script (`OnMeleeAttacked`).
    #[gff(OnMeleeAttacked, stamped)]
    pub on_melee_attacked: ResRef,
    /// On-open script (`OnOpen`).
    #[gff(OnOpen, stamped)]
    pub on_open: ResRef,
    /// On-spell-cast-at script (`OnSpellCastAt`).
    #[gff(OnSpellCastAt, stamped)]
    pub on_spell_cast_at: ResRef,
    /// On-unlock script (`OnUnlock`).
    #[gff(OnUnlock, stamped)]
    pub on_unlock: ResRef,
    /// On-used script (`OnUsed`).
    #[gff(OnUsed, stamped)]
    pub on_used: ResRef,
    /// On-user-defined script (`OnUserDefined`).
    #[gff(OnUserDefined, stamped)]
    pub on_user_defined: ResRef,
    /// On-dialog script (`OnDialog`).
    #[gff(OnDialog, stamped, omit = audited_constant(1784))]
    pub on_dialog: ResRef,
    /// On-end-dialogue script (`OnEndDialogue`).
    #[gff(OnEndDialogue, stamped)]
    pub on_end_dialogue: ResRef,
    /// On-trap-triggered script (`OnTrapTriggered`). If empty, the engine falls back to the default script in `traps.2da` keyed by `trap_type`.
    #[gff(OnTrapTriggered, stamped)]
    pub on_trap_triggered: ResRef,
    /// Inventory entries (`ItemList`).
    #[gff(ItemList, not_a_constant, list = UtpInventoryItem, element_id = positional)]
    pub inventory: Vec<UtpInventoryItem>,
}

impl Utp {
    /// Creates an empty UTP value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds typed UTP data from a parsed GFF container.
    ///
    /// # Errors
    ///
    /// Returns [`UtpError::UnsupportedFileType`] for a container that is
    /// neither `UTP ` nor the generic `GFF ` form.
    pub fn from_gff(gff: &Gff) -> Result<Self, UtpError> {
        if gff.file_type != <Utp as FromGff>::MAGIC && gff.file_type != GENERIC_FILE_TYPE {
            return Err(UtpError::UnsupportedFileType(gff.file_type));
        }

        let root = &gff.root;
        let mut utp = Self::read_declared(root);

        // An absent `Static` is derived from the placeable being usable rather
        // than from a constant, so presence decides which answer applies. The
        // derive generates no read for it, which is why the present case is
        // spelled out too.
        utp.is_static = match root.field("Static") {
            Some(_) => get_bool(root, "Static").unwrap_or(false),
            None => !utp.useable,
        };

        Ok(utp)
    }

    /// Converts this typed UTP value into a GFF container.
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);
        self.write_declared(&mut root);
        Gff::new(*b"UTP ", root)
    }
}

/// One UTP inventory item entry from the `ItemList` field.
///
/// `Infinite`, `ObjectId` and `Repos_PosY` are declared without members:
/// the first two are read by the store loader rather than this one, and the
/// third is a spelling only non-binary sources produce.
#[derive(Debug, Clone, PartialEq, Eq, GffModel)]
#[gff_entry(
    Infinite,
    wire = bool,
    read_only_dead = "the Infinite label has exactly two cross-references in the binary, both inside CSWSStore::LoadStore and SaveStore, so no function in this type's item-loading call graph reads it",
    not_a_constant
)]
#[gff_entry(ObjectId, wire = u32, stamped = 0x7F00_0000)]
#[gff_entry(
    Repos_PosY,
    wire = u16,
    read_only_dead = "no Repos_PosY string exists in swkotor.exe on any object type; the engine reads Repos_PosX and lowercase Repos_Posy only",
    not_a_constant
)]
pub struct UtpInventoryItem {
    /// Inventory item resref (`InventoryRes`).
    #[gff(InventoryRes, unexamined)]
    pub inventory_res: ResRef,
    /// Droppable flag (`Dropable`).
    /// `CSWSItem::LoadDataFromGff` re-reads this with an unconditional
    /// literal zero, so a container-nested item with the label absent ends up
    /// undroppable whatever its constructor set. Vanilla omits it there.
    #[gff(Dropable, stamped, omit = audited_constant(1784))]
    pub droppable: bool,
    /// Repository position X (`Repos_PosX`).
    #[gff(Repos_PosX, stamped = REPOS_UNPLACED_WORD)]
    pub repos_pos_x: u16,
    /// Repository position Y (`Repos_PosY` or legacy `Repos_Posy`).
    #[gff(Repos_Posy, stamped = REPOS_UNPLACED_WORD)]
    pub repos_pos_y: u16,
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
///
/// # Errors
///
/// [`UtpError::Gff`] when the stream is not a readable GFF, and
/// [`UtpError::UnsupportedFileType`] when it is a GFF of some other format,
/// carrying the fourcc that was found.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_utp<R: Read>(reader: &mut R) -> Result<Utp, UtpError> {
    let gff = read_gff(reader)?;
    Utp::from_gff(&gff)
}

/// Reads typed UTP data directly from bytes.
///
/// # Errors
///
/// [`UtpError::Gff`] when `bytes` are not a readable GFF, and
/// [`UtpError::UnsupportedFileType`] when they are a GFF of some other format,
/// carrying the fourcc that was found.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_utp_from_bytes(bytes: &[u8]) -> Result<Utp, UtpError> {
    let gff = read_gff_from_bytes(bytes)?;
    Utp::from_gff(&gff)
}

/// Authors the UTP file the typed view describes, into a writer.
///
/// # Errors
///
/// [`UtpError::Gff`] when the writer fails or a value will not encode. The
/// typed view fixes the file type, so `UnsupportedFileType` cannot arise on
/// this side.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, utp))
)]
pub fn author_utp<W: Write>(writer: &mut W, utp: &Utp) -> Result<(), UtpError> {
    let gff = utp.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Authors the UTP file the typed view describes, as bytes.
///
/// # Errors
///
/// [`UtpError::Gff`] when a value will not encode. Writing into a `Vec` has no
/// I/O to fail at.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(utp)))]
pub fn author_utp_to_vec(utp: &Utp) -> Result<Vec<u8>, UtpError> {
    let mut cursor = Cursor::new(Vec::new());
    author_utp(&mut cursor, utp)?;
    Ok(cursor.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_formats::schema::{HasSchema, Shape};
    use rakata_formats::{gff_label, GffValue};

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
        assert!(utp.auto_remove_key);
        assert_eq!(utp.close_lock_dc, 13);
        assert_eq!(utp.conversation, "conversation");
        assert_eq!(utp.faction_id, 1);
        assert!(utp.plot);
        assert!(utp.not_blastable);
        assert!(utp.min1_hp);
        assert!(utp.key_required);
        assert!(!utp.lockable);
        assert!(utp.locked);
        assert_eq!(utp.open_lock_dc, 28);
        assert_eq!(utp.open_lock_diff, 1);
        assert_eq!(utp.open_lock_diff_mod, 1);
        assert_eq!(utp.key_name, "somekey");
        assert_eq!(utp.animation_state, 2);
        assert_eq!(utp.appearance_id, 67);
        assert_eq!(utp.maximum_hp, 15);
        assert_eq!(utp.current_hp, 15);
        assert_eq!(utp.hardness, 5);
        assert_eq!(utp.fortitude, 16);
        assert_eq!(utp.reflex, 0);
        assert_eq!(utp.will, 0);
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
        let bytes = author_utp_to_vec(&utp).expect("write succeeds");
        let reparsed = read_utp_from_bytes(&bytes).expect("reparse succeeds");
        assert_eq!(reparsed, utp);
    }

    #[test]
    fn typed_edits_roundtrip_through_gff_writer() {
        let mut utp = read_utp_from_bytes(TEST_UTP).expect("fixture must parse");
        utp.tag = "SecLocRust".into();
        utp.open_lock_dc = 33;
        utp.locked = false;
        utp.inventory[0].droppable = true;
        utp.comment = "Rust comment".into();
        utp.on_open = ResRef::new("k_on_open_new").expect("valid test resref");

        let encoded = author_utp_to_vec(&utp).expect("encode");
        let reparsed = read_utp_from_bytes(&encoded).expect("decode");

        assert_eq!(reparsed.tag, "SecLocRust");
        assert_eq!(reparsed.open_lock_dc, 33);
        assert!(!reparsed.locked);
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
        let from_utp = author_utp_to_vec(&utp).expect("utp encode");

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
        let mut labels: Vec<&str> = Utp::schema().iter().map(|f| f.label.as_str()).collect();
        labels.sort_unstable();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in UTP schema");
    }

    #[test]
    fn schema_item_list_carries_its_element() {
        let item_list = Utp::schema()
            .iter()
            .find(|f| f.label.as_str() == "ItemList")
            .expect("ItemList is declared");
        let Shape::List { element, .. } = item_list.shape else {
            panic!("ItemList is a list");
        };
        // Four members and the three labels no member holds.
        assert_eq!(element.iter().map(|p| p.len()).sum::<usize>(), 7);
    }
}
