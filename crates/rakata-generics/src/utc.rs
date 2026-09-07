//! UTC (`.utc`) typed generic wrapper.
//!
//! Creatures cover every NPC and monster: identity, class and level,
//! appearance, equipment and event scripts. The heaviest of these formats by
//! field count, and the one that carries the most save-game state.
//!
//! ## Coverage
//! - Typed access for creature fields (identity, scripts, core stats, appearance,
//!   demographics, combat, AI, and movement).
//! - Typed handling for `SkillList` and `ClassList` / canonical `KnownList0` spell data.
//! - Typed handling for `SpecAbilityList` (`Spell`, `SpellFlags`, `SpellCasterLevel`).
//! - Typed handling for `FeatList`, `Equip_ItemList`, and `ItemList`.
//!
//! ## Field Layout (simplified)
//! ```text
//! UTC root struct
//! +-- TemplateResRef / Tag / Comment / Conversation
//! +-- FirstName / LastName               (CExoLocString)
//! +-- Appearance_Type / Gender / Race / FactionID / WalkRate
//! +-- Age / StartingPackage / Gold / Experience
//! +-- Color_Skin / Color_Hair / Color_Tattoo1 / Color_Tattoo2
//! +-- Appearance_Head / DuplicatingHead / UseBackupHead
//! +-- AIState / SkillPoints / MovementRate / Invulnerable
//! +-- Character stats / saves / HP / FP
//! +-- Script* hooks                      (CResRef)
//! +-- SkillList                          (List<Struct Rank>)
//! +-- ClassList                          (List<Struct>)
//! |   +-- Class / ClassLevel
//! |   `-- KnownList0                     (List<Struct Spell>)
//! +-- SpecAbilityList                    (List<Struct Spell/SpellFlags/SpellCasterLevel>)
//! +-- FeatList                           (List<Struct Feat>)
//! +-- Equip_ItemList                     (List<Struct EquippedRes/Dropable>)
//! +-- ItemList                           (List<Struct InventoryRes/...>)
//! ```

use std::io::{Cursor, Read, Write};

use rakata_core::ResRef;
use rakata_formats::gff::{get_i32, get_u16, get_u8, upsert_field, GffLabel};
use rakata_formats::gff_label;
use rakata_formats::schema::FromGff;
use rakata_formats::GENERIC_FILE_TYPE;
use rakata_formats::{
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffModel,
    GffStruct, GffValue,
};
use thiserror::Error;

/// Typed UTC model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(CreatureSize, wire = i32, stamped = 3)]
#[gff_entry(IsDestroyable, wire = u8, stamped = 1)]
#[gff_entry(IsRaiseable, wire = u8, stamped = 1)]
#[gff_entry(DeadSelectable, wire = u8, stamped = 1)]
#[gff_entry(AmbientAnimState, wire = u8, stamped)]
#[gff_entry(Animation, wire = i32, stamped = 10000)]
#[gff_entry(CreatnScrptFird, wire = u8, stamped)]
#[gff_entry(PM_IsDisguised, wire = u8, stamped)]
#[gff_entry(PM_Appearance, wire = u16, stamped)]
#[gff_entry(Listening, wire = u8, stamped)]
#[gff_entry(AreaId, wire = u32, stamped)]
#[gff_entry(DetectMode, wire = u8, stamped)]
#[gff_entry(StealthMode, wire = u8, stamped)]
#[gff_entry(LvlStatList, container = list, not_a_constant)]
pub struct Utc {
    /// Maximum hit points (`MaxHitPoints`).
    #[gff(
        MaxHitPoints,
        write_only_dead = "the field-name string has exactly two cross-references in the binary, both writers, and zero readers anywhere on any path",
        not_a_constant
    )]
    pub max_hp: i16,
    /// Localized first name (`FirstName`).
    #[gff(FirstName, stamped)]
    pub first_name: GffLocalizedString,
    /// Localized last name (`LastName`).
    #[gff(LastName, stamped)]
    pub last_name: GffLocalizedString,
    /// Deprecated localized description (`Description`).
    #[gff(Description, constructed)]
    pub description: GffLocalizedString,
    /// Player-character flag (`IsPC`).
    #[gff(IsPC, unexamined)]
    pub is_pc: bool,
    /// Creature tag (`Tag`).
    #[gff(Tag, constructed)]
    pub tag: String,
    /// Conversation resref (`Conversation`).
    #[gff(Conversation, constructed)]
    pub conversation: ResRef,
    /// Interruptable flag (`Interruptable`).
    #[gff(Interruptable, constructed)]
    pub interruptable: bool,
    /// Age (`Age`).
    #[gff(Age, constructed)]
    pub age: i32,
    /// Gender ID (`Gender`). Natively clamped by the engine to a maximum of 4.
    #[gff(Gender, constructed, range_int = (0, 4))]
    pub gender_id: u8,
    /// Starting package ID (`StartingPackage`).
    #[gff(StartingPackage, constructed)]
    pub starting_package: u8,
    /// Race ID (`Race`).
    #[gff(Race, unexamined)]
    pub race_id: u8,
    /// Deprecated textual subrace (`Subrace`).
    #[gff(Subrace, constructed)]
    pub subrace_name: String,
    /// Subrace ID (`SubraceIndex`).
    #[gff(SubraceIndex, constructed)]
    pub subrace_id: u8,
    /// Deprecated deity field (`Deity`).
    #[gff(Deity, constructed)]
    pub deity: String,
    /// Strength (`Str`).
    #[gff(Str, constructed)]
    pub strength: u8,
    /// Dexterity (`Dex`).
    #[gff(Dex, constructed)]
    pub dexterity: u8,
    /// Intelligence (`Int`).
    #[gff(Int, constructed)]
    pub intelligence: u8,
    /// Wisdom (`Wis`).
    #[gff(Wis, constructed)]
    pub wisdom: u8,
    /// Constitution (`Con`).
    #[gff(Con, constructed)]
    pub constitution: u8,
    /// Charisma (`Cha`).
    #[gff(Cha, constructed)]
    pub charisma: u8,
    /// Natural armor class (`NaturalAC`).
    #[gff(NaturalAC, constructed)]
    pub natural_ac: u8,
    /// Sound-set ID (`SoundSetFile`).
    #[gff(SoundSetFile, stamped = 65535)]
    pub soundset_id: u16,
    /// Gold carried (`Gold`).
    #[gff(Gold, constructed)]
    pub gold: u32,
    /// Invulnerability flag (`Invulnerable`).
    #[gff(Invulnerable, constructed, omit = audited_constant(2361))]
    pub invulnerable: bool,
    /// Plot flag (`Plot`).
    #[gff(Plot, constructed)]
    pub plot: bool,
    /// Min-1HP flag (`Min1HP`).
    #[gff(Min1HP, constructed)]
    pub min1_hp: bool,
    /// Party-interact flag (`PartyInteract`).
    #[gff(PartyInteract, constructed)]
    pub party_interact: bool,
    /// Non-reorienting flag (`NotReorienting`).
    #[gff(NotReorienting, constructed)]
    pub not_reorienting: bool,
    /// Disarmable flag (`Disarmable`).
    #[gff(Disarmable, constructed)]
    pub disarmable: bool,
    /// Accumulated experience (`Experience`).
    #[gff(Experience, constructed)]
    pub experience: u32,
    /// Portrait ID (`PortraitId`).
    #[gff(PortraitId, stamped = 65535)]
    pub portrait_id: u16,
    /// Portrait resref override (`Portrait`).
    #[gff(Portrait, constructed)]
    pub portrait_resref: ResRef,
    /// Good/Evil alignment (`GoodEvil`). Natively clamped by the engine to a maximum of 100.
    #[gff(GoodEvil, constructed, range_int = (0, 100))]
    pub alignment: u8,
    /// Skin color index (`Color_Skin`).
    #[gff(Color_Skin, constructed)]
    pub color_skin: u8,
    /// Hair color index (`Color_Hair`).
    #[gff(Color_Hair, constructed)]
    pub color_hair: u8,
    /// First tattoo color index (`Color_Tattoo1`).
    #[gff(Color_Tattoo1, constructed)]
    pub color_tattoo1: u8,
    /// Second tattoo color index (`Color_Tattoo2`).
    #[gff(Color_Tattoo2, constructed)]
    pub color_tattoo2: u8,
    /// Deprecated phenotype (`Phenotype`).
    #[gff(Phenotype, constructed)]
    pub phenotype_id: i32,
    /// Appearance ID (`Appearance_Type`).
    #[gff(Appearance_Type, constructed)]
    pub appearance_id: u16,
    /// Head appearance index (`Appearance_Head`). If 0, the engine forces this to 1 at runtime.
    #[gff(Appearance_Head, constructed)]
    pub appearance_head: u8,
    /// Duplicating-head index (`DuplicatingHead`).
    #[gff(DuplicatingHead, constructed)]
    pub duplicating_head: u8,
    /// Backup-head flag (`UseBackupHead`).
    #[gff(UseBackupHead, constructed)]
    pub use_backup_head: u8,
    /// Faction ID (`FactionID`).
    #[gff(FactionID, constructed)]
    pub faction_id: u16,
    /// Challenge rating (`ChallengeRating`).
    #[gff(ChallengeRating, constructed)]
    pub challenge_rating: f32,
    /// AI state flags (`AIState`).
    #[gff(AIState, constructed, wire = i32)]
    pub ai_state: u16,
    /// Body-bag ID (`BodyBag`).
    #[gff(BodyBag, constructed)]
    pub bodybag_id: u8,
    /// Perception range ID (`PerceptionRange`).
    #[gff(PerceptionRange, stamped = 11)]
    pub perception_id: u8,
    /// Will save bonus (`willbonus`).
    #[gff(willbonus, constructed)]
    pub willpower_bonus: i16,
    /// Fortitude save bonus (`fortbonus`).
    #[gff(fortbonus, constructed)]
    pub fortitude_bonus: i16,
    /// Reflex save bonus (`refbonus`).
    #[gff(refbonus, constructed)]
    pub reflex_bonus: i16,
    /// Base hit points (`HitPoints`).
    #[gff(HitPoints, live, constructed = 1)]
    pub hp: i16,
    /// Maximum force points (`ForcePoints`).
    #[gff(ForcePoints, constructed)]
    pub max_fp: i16,
    /// Current hit points (`CurrentHitPoints`).
    #[gff(CurrentHitPoints, live, not_a_constant)]
    pub current_hp: i16,
    /// Current force points (`CurrentForce`).
    #[gff(CurrentForce, not_a_constant)]
    pub fp: i16,
    /// Unspent skill points (`SkillPoints`).
    #[gff(SkillPoints, constructed)]
    pub skill_points: u16,
    /// Movement rate ID (`MovementRate`).
    #[gff(MovementRate, manual_read, from_siblings, not_a_constant)]
    pub movement_rate: u8,
    /// Walk-rate ID (`WalkRate`).
    #[gff(WalkRate, not_a_constant)]
    pub walkrate_id: i32,
    /// On-heartbeat script (`ScriptHeartbeat`).
    #[gff(ScriptHeartbeat, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_heartbeat: ResRef,
    /// On-notice script (`ScriptOnNotice`).
    #[gff(ScriptOnNotice, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_notice: ResRef,
    /// On-spell-at script (`ScriptSpellAt`).
    #[gff(ScriptSpellAt, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_spell: ResRef,
    /// On-attacked script (`ScriptAttacked`).
    #[gff(ScriptAttacked, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_attacked: ResRef,
    /// On-damaged script (`ScriptDamaged`).
    #[gff(ScriptDamaged, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_damaged: ResRef,
    /// On-disturbed script (`ScriptDisturbed`).
    #[gff(ScriptDisturbed, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_disturbed: ResRef,
    /// On-end-round script (`ScriptEndRound`).
    #[gff(ScriptEndRound, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_end_round: ResRef,
    /// On-dialogue script (`ScriptDialogue`).
    #[gff(ScriptDialogue, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_dialog: ResRef,
    /// On-spawn script (`ScriptSpawn`).
    #[gff(ScriptSpawn, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_spawn: ResRef,
    /// On-rested script (`ScriptRested`).
    #[gff(ScriptRested, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_rested: ResRef,
    /// On-death script (`ScriptDeath`).
    #[gff(ScriptDeath, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_death: ResRef,
    /// On-user-defined script (`ScriptUserDefine`).
    #[gff(ScriptUserDefine, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_user_defined: ResRef,
    /// On-blocked script (`ScriptOnBlocked`).
    #[gff(ScriptOnBlocked, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_blocked: ResRef,
    /// On-end-dialog script (`ScriptEndDialogu`).
    #[gff(ScriptEndDialogu, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_end_dialog: ResRef,
    /// Class entries from `ClassList`.
    ///
    /// A creature object carries two class slots, so a longer list has nowhere
    /// to put the rest. What the loader does with a third valid entry is not
    /// traced; see `docs/src/formats/gff/utc.md`. A duplicate or out-of-range
    /// class id is traced, and both crash the engine with `0x5f7`.
    #[gff(ClassList, unexamined, list = UtcClass, element_id = 2)]
    pub classes: Vec<UtcClass>,
    /// Feat identifiers from `FeatList` (`Feat`).
    #[gff(FeatList, manual_read, manual_write, unexamined, list = UtcFeatEntry, element_id = 1)]
    pub feats: Vec<u16>,
    /// Skill ranks from `SkillList`.
    #[gff(SkillList, manual_read, manual_write, not_a_constant, list = UtcSkillRank, element_id = 0)]
    pub skills: UtcSkills,
    /// Equipped-item entries from `Equip_ItemList`.
    #[gff(Equip_ItemList, manual_read, manual_write, unexamined, list = UtcEquipmentItem, element_id = meaningful)]
    pub equipment: Vec<UtcEquipmentItem>,
    /// Inventory entries from `ItemList`.
    #[gff(ItemList, not_a_constant, list = UtcInventoryItem, element_id = positional)]
    pub inventory: Vec<UtcInventoryItem>,
    /// Special abilities from `SpecAbilityList`.
    #[gff(SpecAbilityList, not_a_constant, list = UtcSpecialAbility, element_id = 4)]
    pub special_abilities: Vec<UtcSpecialAbility>,
    /// Creature template resref (`TemplateResRef`).
    #[gff(TemplateResRef, not_a_constant)]
    pub template_resref: ResRef,
    /// Toolset/comment field (`Comment`). Never read by the K1 engine.
    #[gff(
        Comment,
        read_only_dead = "the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
        not_a_constant
    )]
    pub comment: String,
    /// Palette ID (`PaletteID`). Never read by the K1 engine.
    #[gff(
        PaletteID,
        read_only_dead = "the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
        not_a_constant
    )]
    pub palette_id: u8,
    /// Will save (`SaveWill`). Strictly ignored by the KOTOR engine; reads `willbonus` instead.
    #[gff(
        SaveWill,
        read_only_dead = "the template's own save-throw fields are ignored; the engine computes saving throws from base plus ability modifier plus active effects and reads these never",
        not_a_constant
    )]
    pub save_will: u8,
    /// Fortitude save (`SaveFortitude`). Strictly ignored by the KOTOR engine; reads `fortbonus` instead.
    #[gff(
        SaveFortitude,
        read_only_dead = "the template's own save-throw fields are ignored; the engine computes saving throws from base plus ability modifier plus active effects and reads these never",
        not_a_constant
    )]
    pub save_fortitude: u8,
    /// Body variation (`BodyVariation`). Never read by the K1 engine.
    #[gff(
        BodyVariation,
        read_only_dead = "the string exists in the binary but its only cross-references are the item loader and saver, so it is a real field name on a different format and no creature function reads it",
        not_a_constant
    )]
    pub body_variation: u8,
    /// Texture variation (`TextureVar`). Never read by the K1 engine.
    #[gff(
        TextureVar,
        read_only_dead = "the string exists in the binary but its only cross-references are the item loader and saver, so it is a real field name on a different format and no creature function reads it",
        not_a_constant
    )]
    pub texture_variation: u8,
    /// Morale (`Morale`). Never read by the K1 engine.
    #[gff(
        Morale,
        read_only_dead = "the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
        not_a_constant
    )]
    pub morale: u8,
    /// Morale recovery (`MoraleRecovery`). Never read by the K1 engine.
    #[gff(
        MoraleRecovery,
        read_only_dead = "the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
        not_a_constant
    )]
    pub morale_recovery: u8,
    /// Morale breakpoint (`MoraleBreakpoint`). Never read by the K1 engine.
    #[gff(
        MoraleBreakpoint,
        read_only_dead = "the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
        not_a_constant
    )]
    pub morale_breakpoint: u8,
    /// Blind-spot value (`BlindSpot`). Never read by the K1 engine.
    #[gff(
        BlindSpot,
        read_only_dead = "the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
        not_a_constant
    )]
    pub blindspot: f32,
    /// Multiplier-set ID (`MultiplierSet`). Never read by the K1 engine.
    #[gff(
        MultiplierSet,
        read_only_dead = "the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
        not_a_constant
    )]
    pub multiplier_set: u8,
    /// Permanent-death disabled flag (`NoPermDeath`). Never read by the K1 engine.
    #[gff(
        NoPermDeath,
        read_only_dead = "the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
        not_a_constant
    )]
    pub no_perm_death: bool,
    /// Ignore creature pathing (`IgnoreCrePath`). Never read by the K1 engine.
    #[gff(
        IgnoreCrePath,
        read_only_dead = "the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
        not_a_constant
    )]
    pub ignore_cre_path: bool,
    /// Hologram flag (`Hologram`). Never read by the K1 engine.
    #[gff(
        Hologram,
        read_only_dead = "the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
        not_a_constant
    )]
    pub hologram: bool,
    /// Will-not-render flag (`WillNotRender`). Never read by the K1 engine.
    #[gff(
        WillNotRender,
        read_only_dead = "the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
        not_a_constant
    )]
    pub will_not_render: bool,
    /// Deprecated lawfulness alignment (`LawfulChaotic`). Never read by the K1 engine.
    #[gff(
        LawfulChaotic,
        read_only_dead = "the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
        not_a_constant
    )]
    pub lawfulness: u8,
}

/// The `Spell` value that means "no power here".
///
/// `ReadSpellsFromGff` skips a `KnownList0` entry whose `Spell` resolves to
/// this, appending nothing, so it is a drop marker rather than a value to
/// load. An absent `Spell` resolves to it too, which is why both cases take
/// the same branch.
const SPELL_ABSENT: u16 = 0xFFFF;

impl UtcClass {
    /// Reads one `ClassList` element.
    ///
    /// The derive supplies neither element half for a type with a
    /// hand-written codec, so the powers rule lives here: a `Spell` defaults
    /// to the absent sentinel and the whole entry is skipped on it.
    fn read_element(structure: &GffStruct) -> Self {
        let mut class = Self::read_declared(structure);
        class.powers = parse_known_list(structure, "KnownList0");
        class
    }

    /// Writes one `ClassList` element.
    fn write_element(&self, structure: &mut GffStruct) {
        self.write_declared(structure);
        write_known_list(structure, gff_label!("KnownList0"), &self.powers);
    }
}

/// One `SkillList` element, which carries the rank and nothing else.
///
/// Declared only to give the entry its element schema. The model holds the
/// eight ranks by name in [`UtcSkills`], because the list is a fixed-size
/// positional array rather than a collection.
#[derive(Debug, Clone, PartialEq, Eq, GffModel)]
struct UtcSkillRank {
    #[gff(Rank, required, unexamined)]
    rank: u8,
}

/// One `KnownList0` element.
///
/// Declared only to give the entry its element schema; the model holds the
/// power identifiers alone, because an entry at the absent sentinel is one the
/// engine drops rather than one it loads at some default.
///
/// The two flags beside the id are written and never read back. They are here
/// because the view emits them, and a schema that left them out would say this
/// list holds one label when the file and this crate's writer both carry three.
#[derive(Debug, Clone, PartialEq, Eq, GffModel)]
struct UtcKnownPower {
    #[gff(Spell, unexamined)]
    spell: u16,
    #[gff(SpellFlags, unexamined)]
    spell_flags: u8,
    #[gff(SpellMetaMagic, unexamined)]
    spell_meta_magic: u8,
}

/// One `FeatList` element, which carries the feat id and nothing else.
///
/// Declared only to give the entry its element schema; the model holds the
/// ids directly, since an entry has nothing else in it.
#[derive(Debug, Clone, PartialEq, Eq, GffModel)]
struct UtcFeatEntry {
    #[gff(Feat, required, unexamined)]
    feat: u16,
}

/// Skill ranks mirrored from UTC `SkillList` index ordering.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UtcSkills {
    /// Skill index `0` (`Computer Use`).
    pub computer_use: u8,
    /// Skill index `1` (`Demolitions`).
    pub demolitions: u8,
    /// Skill index `2` (`Stealth`).
    pub stealth: u8,
    /// Skill index `3` (`Awareness`).
    pub awareness: u8,
    /// Skill index `4` (`Persuade`).
    pub persuade: u8,
    /// Skill index `5` (`Repair`).
    pub repair: u8,
    /// Skill index `6` (`Security`).
    pub security: u8,
    /// Skill index `7` (`Treat Injury`).
    pub treat_injury: u8,
}

impl UtcSkills {
    fn from_list(list: &[GffStruct]) -> Self {
        Self {
            computer_use: read_skill_rank(list, 0),
            demolitions: read_skill_rank(list, 1),
            stealth: read_skill_rank(list, 2),
            awareness: read_skill_rank(list, 3),
            persuade: read_skill_rank(list, 4),
            repair: read_skill_rank(list, 5),
            security: read_skill_rank(list, 6),
            treat_injury: read_skill_rank(list, 7),
        }
    }

    fn to_list(&self) -> Vec<GffStruct> {
        let mut list = default_skill_structs();

        write_skill_rank(&mut list[0], self.computer_use);
        write_skill_rank(&mut list[1], self.demolitions);
        write_skill_rank(&mut list[2], self.stealth);
        write_skill_rank(&mut list[3], self.awareness);
        write_skill_rank(&mut list[4], self.persuade);
        write_skill_rank(&mut list[5], self.repair);
        write_skill_rank(&mut list[6], self.security);
        write_skill_rank(&mut list[7], self.treat_injury);

        list
    }
}

impl Utc {
    /// Creates an empty UTC value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds typed UTC data from a parsed GFF container.
    ///
    /// # Errors
    ///
    /// Returns [`UtcError::UnsupportedFileType`] for a container that is
    /// neither `UTC ` nor the generic `GFF ` form.
    pub fn from_gff(gff: &Gff) -> Result<Self, UtcError> {
        if gff.file_type != <Utc as FromGff>::MAGIC && gff.file_type != GENERIC_FILE_TYPE {
            return Err(UtcError::UnsupportedFileType(gff.file_type));
        }

        let root = &gff.root;
        let mut utc = Self::read_declared(root);

        // Three lists whose elements the model unwraps, each by a different
        // rule. `utc.md` states the divergence: the skills are a fixed-size
        // positional array needing a defined baseline, a feat contributes
        // nothing where it is absent because feats have no slots to reset, and
        // a power is skipped on the sentinel its read defaults to.
        if let Some(GffValue::List(ranks)) = root.field("SkillList") {
            utc.skills = UtcSkills::from_list(ranks);
        }
        // The slot is the element's own struct id rather than any label, so
        // the read takes it off the header the way the engine does.
        if let Some(GffValue::List(items)) = root.field("Equip_ItemList") {
            utc.equipment = items
                .iter()
                .map(|element| {
                    let mut item = UtcEquipmentItem::read_declared(element);
                    item.slot_id = element.struct_id;
                    item
                })
                .collect();
        }
        // `MovementRate` falls back to `WalkRate`, which is a sibling rather
        // than a constant. What the pair resolves to when neither is present
        // is not documented, so the reader keeps the zero it already holds.
        utc.movement_rate = get_u8(root, "MovementRate")
            .or_else(|| get_i32(root, "WalkRate").and_then(|v| u8::try_from(v).ok()))
            .unwrap_or(0);
        if let Some(GffValue::List(feats)) = root.field("FeatList") {
            utc.feats = feats
                .iter()
                .map(|entry| get_u16(entry, "Feat").unwrap_or(0))
                .collect();
        }

        Ok(utc)
    }

    /// Converts this typed UTC value into a GFF container.
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);
        self.write_declared(&mut root);

        upsert_field(
            &mut root,
            gff_label!("SkillList"),
            GffValue::List(self.skills.to_list()),
        );
        upsert_field(
            &mut root,
            gff_label!("FeatList"),
            GffValue::List(
                self.feats
                    .iter()
                    .map(|feat| {
                        let mut element = GffStruct::new(1);
                        element.push_field(gff_label!("Feat"), GffValue::UInt16(*feat));
                        element
                    })
                    .collect(),
            ),
        );
        // The element's struct id is the equipment slot the engine reads off
        // the header, so it comes from the entry rather than from a counter.
        upsert_field(
            &mut root,
            gff_label!("Equip_ItemList"),
            GffValue::List(
                self.equipment
                    .iter()
                    .map(|item| {
                        let mut element = GffStruct::new(item.slot_id);
                        item.write_declared(&mut element);
                        element
                    })
                    .collect(),
            ),
        );

        Gff::new(*b"UTC ", root)
    }
}

/// Typed UTC one entry of `ClassList`.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(SpellsPerDayList, container = list, not_a_constant)]
pub struct UtcClass {
    /// Spell/power identifiers from `KnownList0` (`Spell`).
    #[gff(
        KnownList0,
        manual_read,
        manual_write,
        not_a_constant,
        list = UtcKnownPower,
        element_id = 3
    )]
    pub powers: Vec<u16>,
    /// Class identifier (`Class`).
    #[gff(Class, unexamined)]
    pub class_id: i32,
    /// Class level (`ClassLevel`).
    #[gff(ClassLevel, unexamined)]
    pub class_level: i16,
}

/// Typed UTC one entry of `SpecAbilityList`.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct UtcSpecialAbility {
    /// Ability spell identifier (`Spell`).
    #[gff(Spell, required, unexamined)]
    pub spell_id: u16,
    /// Ability behavior flags (`SpellFlags`).
    #[gff(SpellFlags, unexamined)]
    pub spell_flags: u8,
    /// Ability caster level (`SpellCasterLevel`).
    #[gff(SpellCasterLevel, unexamined)]
    pub spell_caster_level: u8,
}

/// Typed UTC one entry of `Equip_ItemList`.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(ObjectId, wire = u32, stamped = 2130706432)]
pub struct UtcEquipmentItem {
    /// Equipment slot, which is the element's own struct id rather than a
    /// label. The engine reads it off the GFF element header, so it has to be
    /// carried somewhere and no field in the file repeats it.
    pub slot_id: i32,
    /// Equipped item resref (`EquippedRes`).
    #[gff(EquippedRes, required, not_a_constant)]
    pub resref: ResRef,
    /// Drop flag (`Dropable`).
    #[gff(Dropable, stamped)]
    pub droppable: bool,
}

/// Typed UTC one entry of `ItemList`.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(Infinite, wire = u8, read_only_dead = "the Infinite label has exactly two cross-references in the binary, both inside CSWSStore::LoadStore and SaveStore, so no function in this type's item-loading call graph reads it", not_a_constant)]
#[gff_entry(ObjectId, wire = u32, stamped = 2130706432)]
#[gff_entry(Repos_PosY, wire = u16, read_only_dead = "never read anywhere in the creature item-loading call graph; the only reader of either label is ReadContainerItemsFromGff, serving placeable and store containers, which no creature load reaches", not_a_constant)]
pub struct UtcInventoryItem {
    /// Item template resref (`InventoryRes`).
    #[gff(InventoryRes, required, not_a_constant)]
    pub resref: ResRef,
    /// Drop flag (`Dropable`).
    #[gff(Dropable, stamped)]
    pub droppable: bool,
    /// Optional inventory grid X (`Repos_PosX`).
    #[gff(Repos_PosX, read_only_dead = "never read anywhere in the creature item-loading call graph; the only reader of either label is ReadContainerItemsFromGff, serving placeable and store containers, which no creature load reaches", not_a_constant, optional = u16)]
    pub repos_pos_x: Option<u16>,
    /// Optional inventory grid Y (`Repos_Posy`).
    #[gff(Repos_Posy, read_only_dead = "never read anywhere in the creature item-loading call graph; the only reader of either label is ReadContainerItemsFromGff, serving placeable and store containers, which no creature load reaches", not_a_constant, optional = u16)]
    pub repos_pos_y: Option<u16>,
}

fn read_skill_rank(list: &[GffStruct], index: usize) -> u8 {
    list.get(index)
        .and_then(|skill| get_u8(skill, "Rank"))
        .unwrap_or(0)
}

fn write_skill_rank(skill: &mut GffStruct, rank: u8) {
    upsert_field(skill, gff_label!("Rank"), GffValue::UInt8(rank));
}

fn default_skill_structs() -> Vec<GffStruct> {
    let mut list = Vec::with_capacity(8);
    for _ in 0..8 {
        let mut skill = GffStruct::new(0);
        upsert_field(&mut skill, gff_label!("Rank"), GffValue::UInt8(0));
        list.push(skill);
    }
    list
}

fn parse_known_list(structure: &GffStruct, label: &'static str) -> Vec<u16> {
    match structure.field(label) {
        // A power whose `Spell` is absent, or explicitly the `0xFFFF`
        // sentinel, is dropped by the engine rather than loaded at some
        // default: `ReadSpellsFromGff` never appends the entry. Defaulting to
        // `0` and pushing it invented a power the creature does not have, and
        // `0` is a real `spells.2da` row rather than a harmless placeholder.
        Some(GffValue::List(power_structs)) => power_structs
            .iter()
            .filter_map(|power_struct| get_u16(power_struct, "Spell"))
            .filter(|spell| *spell != SPELL_ABSENT)
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    }
}

fn write_known_list(structure: &mut GffStruct, label: GffLabel, powers: &[u16]) {
    let power_structs = powers
        .iter()
        .copied()
        .map(|spell| {
            let mut s = GffStruct::new(3);
            upsert_field(&mut s, gff_label!("Spell"), GffValue::UInt16(spell));
            upsert_field(&mut s, gff_label!("SpellFlags"), GffValue::UInt8(1));
            upsert_field(&mut s, gff_label!("SpellMetaMagic"), GffValue::UInt8(0));
            s
        })
        .collect::<Vec<_>>();

    upsert_field(structure, label, GffValue::List(power_structs));
}

/// Errors produced while reading or writing typed UTC data.
#[derive(Debug, Error)]
pub enum UtcError {
    /// Source file type is not supported by this parser.
    #[error("unsupported UTC file type: {0:?}")]
    UnsupportedFileType([u8; 4]),
    /// Underlying GFF parser/writer error.
    #[error(transparent)]
    Gff(#[from] GffBinaryError),
}

/// Reads typed UTC data from a reader at the current stream position.
///
/// # Errors
///
/// [`UtcError::Gff`] when the stream is not a readable GFF, and
/// [`UtcError::UnsupportedFileType`] when it is a GFF of some other format,
/// carrying the fourcc that was found.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_utc<R: Read>(reader: &mut R) -> Result<Utc, UtcError> {
    let gff = read_gff(reader)?;
    Utc::from_gff(&gff)
}

/// Reads typed UTC data directly from bytes.
///
/// # Errors
///
/// [`UtcError::Gff`] when `bytes` are not a readable GFF, and
/// [`UtcError::UnsupportedFileType`] when they are a GFF of some other format,
/// carrying the fourcc that was found.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_utc_from_bytes(bytes: &[u8]) -> Result<Utc, UtcError> {
    let gff = read_gff_from_bytes(bytes)?;
    Utc::from_gff(&gff)
}

/// Authors the UTC file the typed view describes, into a writer.
///
/// # Errors
///
/// [`UtcError::Gff`] when the writer fails or a value will not encode. The
/// typed view fixes the file type, so `UnsupportedFileType` cannot arise on
/// this side.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, utc))
)]
pub fn author_utc<W: Write>(writer: &mut W, utc: &Utc) -> Result<(), UtcError> {
    let gff = utc.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Authors the UTC file the typed view describes, as bytes.
///
/// # Errors
///
/// [`UtcError::Gff`] when a value will not encode. Writing into a `Vec` has no
/// I/O to fail at.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(utc)))]
pub fn author_utc_to_vec(utc: &Utc) -> Result<Vec<u8>, UtcError> {
    let mut cursor = Cursor::new(Vec::new());
    author_utc(&mut cursor, utc)?;
    Ok(cursor.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_core::StrRef;
    use rakata_formats::schema::{HasSchema, Shape};
    use rakata_formats::{gff_label, GffValue};

    const TEST_UTC: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.utc"
    ));

    /// A power entry the engine would drop must not survive the read.
    ///
    /// `ReadSpellsFromGff` appends nothing for an entry whose `Spell` is absent
    /// or holds the `0xFFFF` sentinel. Defaulting it to `0` and pushing anyway
    /// invented a power the creature does not have, and `0` names a real
    /// `spells.2da` row rather than an obviously-empty one.
    #[test]
    fn known_list_drops_the_entries_the_engine_never_appends() {
        let entry = |spell: Option<u16>| {
            let mut s = GffStruct::new(3);
            if let Some(value) = spell {
                upsert_field(&mut s, gff_label!("Spell"), GffValue::UInt16(value));
            }
            s
        };
        let mut list = GffStruct::new(0);
        upsert_field(
            &mut list,
            gff_label!("KnownList0"),
            GffValue::List(vec![
                entry(Some(7)),
                entry(Some(SPELL_ABSENT)),
                entry(Some(9)),
                entry(None),
            ]),
        );

        let powers = parse_known_list(&list, "KnownList0");
        assert_eq!(
            powers,
            vec![7, 9],
            "the sentinel entry and the one with no Spell should both be gone"
        );
    }

    /// `MovementRate` and `WalkRate` in all three presence combinations.
    ///
    /// `utc.md` gives a two-label fallback with an asymmetry that is easy to
    /// get half right: `WalkRate` is attempted only when `MovementRate` was
    /// absent, and skipped outright rather than defaulted when it was present.
    /// A check that only exercised the both-absent case would pass on a reader
    /// that ignored `WalkRate` entirely.
    #[test]
    fn movement_rate_resolves_across_every_presence_combination() {
        let build = |movement: Option<u8>, walk: Option<i32>| {
            let mut gff = Gff::new(*b"UTC ", GffStruct::new(0));
            if let Some(v) = movement {
                upsert_field(
                    &mut gff.root,
                    gff_label!("MovementRate"),
                    GffValue::UInt8(v),
                );
            }
            if let Some(v) = walk {
                upsert_field(&mut gff.root, gff_label!("WalkRate"), GffValue::Int32(v));
            }
            Utc::from_gff(&gff).expect("a UTC with no required fields parses")
        };

        // Present wins, and the WalkRate value must not leak into it.
        assert_eq!(build(Some(3), Some(9)).movement_rate, 3);
        // Absent falls back to the WalkRate label.
        assert_eq!(build(None, Some(9)).movement_rate, 9);
        // Neither present resolves to the constructed zero.
        assert_eq!(build(None, None).movement_rate, 0);
        // The file's own WalkRate is still projected faithfully, because the
        // typed view models the labels the file carries; the engine collapsing
        // them into one member is resolution and happens elsewhere.
        assert_eq!(build(Some(3), Some(9)).walkrate_id, 9);
    }

    #[test]
    fn reads_core_utc_fields_from_fixture() {
        let utc = read_utc_from_bytes(TEST_UTC).expect("fixture must parse");

        assert_eq!(utc.template_resref, "n_minecoorta");
        assert_eq!(utc.tag, "Coorta");
        assert_eq!(utc.comment, "comment");
        assert_eq!(utc.conversation, "coorta");

        assert_eq!(utc.first_name.string_ref.raw(), 76_046);
        assert_eq!(utc.last_name.string_ref.raw(), 123);

        assert_eq!(utc.age, 25);
        assert_eq!(utc.starting_package, 3);
        assert_eq!(utc.gold, 500);
        assert!(utc.invulnerable);
        assert_eq!(utc.experience, 1200);
        assert_eq!(utc.color_skin, 2);
        assert_eq!(utc.color_hair, 4);
        assert_eq!(utc.color_tattoo1, 1);
        assert_eq!(utc.color_tattoo2, 3);
        assert_eq!(utc.appearance_head, 5);
        assert_eq!(utc.duplicating_head, 0);
        assert_eq!(utc.use_backup_head, 0);
        assert_eq!(utc.ai_state, 100);
        assert_eq!(utc.skill_points, 8);
        assert_eq!(utc.movement_rate, 7);

        assert_eq!(utc.appearance_id, 636);
        assert_eq!(utc.gender_id, 2);
        assert_eq!(utc.race_id, 6);
        assert_eq!(utc.faction_id, 5);
        assert_eq!(utc.perception_id, 11);
        assert_eq!(utc.walkrate_id, 7);
        assert_eq!(utc.soundset_id, 46);
        assert_eq!(utc.portrait_id, 1);
        assert!(utc.portrait_resref.is_empty());
        assert_eq!(utc.save_will, 0);
        assert_eq!(utc.save_fortitude, 0);
        assert_eq!(utc.morale, 0);
        assert_eq!(utc.morale_recovery, 0);
        assert_eq!(utc.morale_breakpoint, 0);
        assert_eq!(utc.description.string_ref.raw(), 123);
        assert_eq!(utc.lawfulness, 0);
        assert_eq!(utc.phenotype_id, 0);
        assert!(utc.deity.is_empty());
        assert!(utc.subrace_name.is_empty());

        assert_eq!(utc.alignment, 50);
        assert!((utc.challenge_rating - 1.0).abs() < f32::EPSILON);
        assert!((utc.blindspot - 120.0).abs() < f32::EPSILON);
        assert_eq!(utc.natural_ac, 1);
        assert_eq!(utc.reflex_bonus, 1);
        assert_eq!(utc.willpower_bonus, 1);
        assert_eq!(utc.fortitude_bonus, 1);

        assert_eq!(utc.strength, 10);
        assert_eq!(utc.dexterity, 10);
        assert_eq!(utc.constitution, 10);
        assert_eq!(utc.intelligence, 10);
        assert_eq!(utc.wisdom, 10);
        assert_eq!(utc.charisma, 10);

        assert_eq!(utc.current_hp, 8);
        assert_eq!(utc.max_hp, 8);
        assert_eq!(utc.hp, 8);
        assert_eq!(utc.fp, 1);
        assert_eq!(utc.max_fp, 1);

        assert!(utc.not_reorienting);
        assert!(utc.party_interact);
        assert!(utc.no_perm_death);
        assert!(utc.min1_hp);
        assert!(utc.plot);
        assert!(utc.interruptable);
        assert!(utc.is_pc);
        assert!(utc.disarmable);
        assert!(utc.ignore_cre_path);
        assert!(utc.hologram);

        assert_eq!(utc.on_attacked, "k_def_attacked01");
        assert_eq!(utc.on_damaged, "k_def_damage01");
        assert_eq!(utc.on_death, "k_def_death01");
        assert_eq!(utc.on_dialog, "k_def_dialogue01");
        assert_eq!(utc.on_disturbed, "k_def_disturb01");
        assert_eq!(utc.on_end_dialog, "k_def_endconv");
        assert_eq!(utc.on_end_round, "k_def_combend01");
        assert_eq!(utc.on_heartbeat, "k_def_heartbt01");
        assert_eq!(utc.on_blocked, "k_def_blocked01");
        assert_eq!(utc.on_notice, "k_def_percept01");
        assert_eq!(utc.on_spawn, "k_def_spawn01");
        assert_eq!(utc.on_spell, "k_def_spellat01");
        assert_eq!(utc.on_user_defined, "k_def_userdef01");

        assert_eq!(utc.skills.computer_use, 1);
        assert_eq!(utc.skills.demolitions, 2);
        assert_eq!(utc.skills.stealth, 3);
        assert_eq!(utc.skills.awareness, 4);
        assert_eq!(utc.skills.persuade, 5);
        assert_eq!(utc.skills.repair, 6);
        assert_eq!(utc.skills.security, 7);
        assert_eq!(utc.skills.treat_injury, 8);

        assert_eq!(utc.classes.len(), 2);
        let scout_class = utc
            .classes
            .iter()
            .find(|class| class.class_id == 1 && class.class_level == 3)
            .expect("fixture should contain class_id=1 level=3");
        assert_eq!(scout_class.powers, vec![9, 11]);
        assert!(utc.special_abilities.is_empty());

        assert_eq!(utc.feats, vec![93, 94]);

        assert_eq!(utc.equipment.len(), 2);
        assert_eq!(utc.equipment[0].slot_id, 2);
        assert_eq!(utc.equipment[0].resref, "mineruniform");
        assert!(utc.equipment[0].droppable);
        assert_eq!(utc.equipment[1].slot_id, 131_072);
        assert_eq!(utc.equipment[1].resref, "g_i_crhide008");
        assert!(!utc.equipment[1].droppable);

        assert_eq!(utc.inventory.len(), 4);
        // No `entry_id`: the engine walks ItemList by position and never
        // reads those struct ids, so the model does not carry them.
        assert_eq!(utc.inventory[0].resref, "g_w_thermldet01");
        assert!(utc.inventory[0].droppable);
        assert_eq!(utc.inventory[1].resref, "g_w_thermldet01");
        assert!(!utc.inventory[1].droppable);
        assert_eq!(utc.inventory[3].resref, "g_w_thermldet02");
        assert_eq!(utc.inventory[3].repos_pos_x, Some(3));
        assert_eq!(utc.inventory[3].repos_pos_y, Some(0));
    }

    #[test]
    fn all_fields_survive_typed_roundtrip() {
        let utc = read_utc_from_bytes(TEST_UTC).expect("fixture must parse");
        let encoded = author_utc_to_vec(&utc).expect("encode must succeed");
        let reparsed = read_utc_from_bytes(&encoded).expect("decode must succeed");
        assert_eq!(utc, reparsed);
    }

    #[test]
    fn typed_edits_roundtrip_through_gff_writer() {
        let mut utc = read_utc_from_bytes(TEST_UTC).expect("fixture must parse");
        utc.tag = "Coorta_Mod".into();
        utc.on_spawn = ResRef::new("k_new_spawn").expect("valid test resref");
        utc.skills.persuade = 12;
        utc.portrait_resref = ResRef::new("po_pfha01").expect("valid test resref");
        utc.save_will = 11;
        utc.save_fortitude = 9;
        utc.morale = 8;
        utc.morale_recovery = 7;
        utc.morale_breakpoint = 6;
        utc.description = GffLocalizedString::new(StrRef::from_raw(42_424));
        utc.lawfulness = 35;
        utc.phenotype_id = 2;
        utc.deity = "The Force".into();
        utc.subrace_name = "Miner".into();
        utc.feats = vec![94, 93, 120];
        utc.classes[0].powers = vec![9, 12, 15];
        utc.special_abilities = vec![UtcSpecialAbility {
            spell_id: 321,
            spell_flags: 0b11,
            spell_caster_level: 7,
        }];
        utc.equipment[0].resref = ResRef::new("g_a_class4001").expect("valid test resref");
        utc.equipment[0].droppable = false;
        utc.inventory[0].resref = ResRef::new("g_w_blstrrfl01").expect("valid test resref");
        utc.inventory.push(UtcInventoryItem {
            resref: ResRef::new("g_i_progspike01").expect("valid test resref"),
            droppable: true,
            repos_pos_x: Some(4),
            repos_pos_y: Some(0),
        });

        let encoded = author_utc_to_vec(&utc).expect("encode");
        let reparsed = read_utc_from_bytes(&encoded).expect("decode");

        assert_eq!(reparsed.tag, "Coorta_Mod");
        assert_eq!(reparsed.on_spawn, "k_new_spawn");
        assert_eq!(reparsed.skills.persuade, 12);
        assert_eq!(reparsed.portrait_resref, "po_pfha01");
        assert_eq!(reparsed.save_will, 11);
        assert_eq!(reparsed.save_fortitude, 9);
        assert_eq!(reparsed.morale, 8);
        assert_eq!(reparsed.morale_recovery, 7);
        assert_eq!(reparsed.morale_breakpoint, 6);
        assert_eq!(reparsed.description.string_ref.raw(), 42_424);
        assert_eq!(reparsed.lawfulness, 35);
        assert_eq!(reparsed.phenotype_id, 2);
        assert_eq!(reparsed.deity, "The Force");
        assert_eq!(reparsed.subrace_name, "Miner");
        assert_eq!(reparsed.feats, vec![94, 93, 120]);
        assert_eq!(reparsed.classes[0].powers, vec![9, 12, 15]);
        assert_eq!(reparsed.special_abilities.len(), 1);
        assert_eq!(reparsed.special_abilities[0].spell_id, 321);
        assert_eq!(reparsed.special_abilities[0].spell_flags, 0b11);
        assert_eq!(reparsed.special_abilities[0].spell_caster_level, 7);
        assert_eq!(reparsed.equipment[0].resref, "g_a_class4001");
        assert!(!reparsed.equipment[0].droppable);
        assert_eq!(reparsed.inventory[0].resref, "g_w_blstrrfl01");
        assert_eq!(reparsed.inventory.len(), 5);
        assert_eq!(reparsed.inventory[4].resref, "g_i_progspike01");
        assert!(reparsed.inventory[4].droppable);
    }

    #[test]
    fn no_op_rebuild_preserves_list_order_and_struct_ids() {
        let utc = read_utc_from_bytes(TEST_UTC).expect("fixture must parse");
        let rebuilt = utc.to_gff();

        assert_eq!(
            list_struct_ids(find_list(&rebuilt.root, "FeatList")),
            vec![1, 1]
        );
        assert_eq!(
            list_struct_ids(find_list(&rebuilt.root, "Equip_ItemList")),
            vec![2, 131_072]
        );
        assert_eq!(
            list_struct_ids(find_list(&rebuilt.root, "ItemList")),
            vec![0, 1, 2, 3]
        );
        assert_eq!(
            list_u16_field(find_list(&rebuilt.root, "FeatList"), "Feat"),
            vec![93, 94]
        );
    }

    #[test]
    fn rejects_non_utc_file_type() {
        let gff = Gff::new(*b"UTI ", GffStruct::new(-1));
        let err = Utc::from_gff(&gff).expect_err("must fail");
        assert!(matches!(err, UtcError::UnsupportedFileType(file_type) if file_type == *b"UTI "));
    }

    #[test]
    fn read_utc_from_reader_matches_bytes_path() {
        let mut cursor = Cursor::new(TEST_UTC);
        let via_reader = read_utc(&mut cursor).expect("reader parse");
        let via_bytes = read_utc_from_bytes(TEST_UTC).expect("bytes parse");
        assert_eq!(via_reader.template_resref, via_bytes.template_resref);
        assert_eq!(via_reader.classes.len(), via_bytes.classes.len());
    }

    #[test]
    fn a_mistyped_class_list_reads_as_empty() {
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("ClassList"), GffValue::UInt32(7));
        let gff = Gff::new(*b"UTC ", root);

        let utc = Utc::from_gff(&gff).expect("a mistyped list is not a read failure");

        assert!(utc.classes.is_empty());
    }

    #[test]
    fn a_mistyped_spec_ability_list_reads_as_empty() {
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("SpecAbilityList"), GffValue::UInt32(7));
        let gff = Gff::new(*b"UTC ", root);

        let utc = Utc::from_gff(&gff).expect("a mistyped list is not a read failure");

        assert!(utc.special_abilities.is_empty());
    }

    #[test]
    fn write_utc_matches_direct_gff_writer() {
        let utc = read_utc_from_bytes(TEST_UTC).expect("fixture parse");
        let from_utc = author_utc_to_vec(&utc).expect("utc encode");

        let gff = utc.to_gff();
        let from_gff = rakata_formats::write_gff_to_vec(&gff).expect("gff encode");
        assert_eq!(from_utc, from_gff);
    }

    fn find_list<'a>(structure: &'a GffStruct, label: &str) -> &'a [GffStruct] {
        match structure.field(label) {
            Some(GffValue::List(values)) => values.as_slice(),
            Some(other) => panic!("field {label} is not a list: {other:?}"),
            None => panic!("missing list field {label}"),
        }
    }

    fn list_struct_ids(list: &[GffStruct]) -> Vec<i32> {
        list.iter().map(|entry| entry.struct_id).collect::<Vec<_>>()
    }

    fn list_u16_field(list: &[GffStruct], label: &str) -> Vec<u16> {
        list.iter()
            .map(|entry| match entry.field(label) {
                Some(GffValue::UInt16(value)) => *value,
                Some(other) => panic!("field {label} is not UInt16: {other:?}"),
                None => panic!("missing field {label}"),
            })
            .collect::<Vec<_>>()
    }

    #[test]
    fn schema_field_count() {
        assert_eq!(Utc::schema().len(), 109);
    }

    #[test]
    fn schema_no_duplicate_labels() {
        let mut labels: Vec<&str> = Utc::schema().iter().map(|f| f.label.as_str()).collect();
        labels.sort_unstable();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in UTC schema");
    }

    #[test]
    fn schema_lists_carry_their_elements() {
        let element_count = |label: &str| {
            let field = Utc::schema()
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
        assert_eq!(element_count("ClassList"), 4);
        assert_eq!(element_count("SpecAbilityList"), 3);
        assert_eq!(element_count("Equip_ItemList"), 3);
        assert_eq!(element_count("ItemList"), 7);
        // The three whose elements the model unwraps still declare what the
        // file holds: one label each, and none for the childless one.
        assert_eq!(element_count("SkillList"), 1);
        assert_eq!(element_count("FeatList"), 1);
        assert_eq!(element_count("LvlStatList"), 0);
    }
}
