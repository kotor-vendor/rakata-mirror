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

use crate::shared::{PORTRAIT_ID_USE_RESREF, SCRIPT_SLOT_SEED, SOUNDSET_UNASSIGNED};
use rakata_core::{ResRef, StrRef};
use rakata_formats::gff::upsert_unless_default;
use rakata_formats::gff::GffLabel;
use rakata_formats::gff::{
    get_bool, get_f32, get_i16, get_i32, get_locstring, get_resref, get_string, get_u16, get_u32,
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

/// Typed UTC model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq)]
pub struct Utc {
    /// Creature template resref (`TemplateResRef`).
    pub template_resref: ResRef,
    /// Creature tag (`Tag`).
    pub tag: String,
    /// Toolset/comment field (`Comment`). Never read by the K1 engine.
    pub comment: String,
    /// Conversation resref (`Conversation`).
    pub conversation: ResRef,
    /// Localized first name (`FirstName`).
    pub first_name: GffLocalizedString,
    /// Localized last name (`LastName`).
    pub last_name: GffLocalizedString,
    /// Age (`Age`).
    pub age: i32,
    /// Starting package ID (`StartingPackage`).
    pub starting_package: u8,
    /// Gold carried (`Gold`).
    pub gold: u32,
    /// Invulnerability flag (`Invulnerable`).
    pub invulnerable: bool,
    /// Accumulated experience (`Experience`).
    pub experience: u32,
    /// Subrace ID (`SubraceIndex`).
    pub subrace_id: u8,
    /// Perception range ID (`PerceptionRange`).
    pub perception_id: u8,
    /// Race ID (`Race`).
    pub race_id: u8,
    /// Skin color index (`Color_Skin`).
    pub color_skin: u8,
    /// Hair color index (`Color_Hair`).
    pub color_hair: u8,
    /// First tattoo color index (`Color_Tattoo1`).
    pub color_tattoo1: u8,
    /// Second tattoo color index (`Color_Tattoo2`).
    pub color_tattoo2: u8,
    /// Head appearance index (`Appearance_Head`). If 0, the engine forces this to 1 at runtime.
    pub appearance_head: u8,
    /// Duplicating-head index (`DuplicatingHead`).
    pub duplicating_head: u8,
    /// Backup-head flag (`UseBackupHead`).
    pub use_backup_head: u8,
    /// Appearance ID (`Appearance_Type`).
    pub appearance_id: u16,
    /// Gender ID (`Gender`). Natively clamped by the engine to a maximum of 4.
    pub gender_id: u8,
    /// Faction ID (`FactionID`).
    pub faction_id: u16,
    /// Walk-rate ID (`WalkRate`).
    pub walkrate_id: i32,
    /// AI state flags (`AIState`).
    pub ai_state: u16,
    /// Unspent skill points (`SkillPoints`).
    pub skill_points: u16,
    /// Movement rate ID (`MovementRate`).
    pub movement_rate: u8,
    /// Sound-set ID (`SoundSetFile`).
    pub soundset_id: u16,
    /// Portrait ID (`PortraitId`).
    pub portrait_id: u16,
    /// Portrait resref override (`Portrait`).
    pub portrait_resref: ResRef,
    /// Will save (`SaveWill`). Strictly ignored by the KOTOR engine; reads `willbonus` instead.
    pub save_will: u8,
    /// Fortitude save (`SaveFortitude`). Strictly ignored by the KOTOR engine; reads `fortbonus` instead.
    pub save_fortitude: u8,
    /// Morale (`Morale`). Never read by the K1 engine.
    pub morale: u8,
    /// Morale recovery (`MoraleRecovery`). Never read by the K1 engine.
    pub morale_recovery: u8,
    /// Morale breakpoint (`MoraleBreakpoint`). Never read by the K1 engine.
    pub morale_breakpoint: u8,
    /// Palette ID (`PaletteID`). Never read by the K1 engine.
    pub palette_id: u8,
    /// Body-bag ID (`BodyBag`).
    pub bodybag_id: u8,
    /// Body variation (`BodyVariation`). Never read by the K1 engine.
    pub body_variation: u8,
    /// Texture variation (`TextureVar`). Never read by the K1 engine.
    pub texture_variation: u8,
    /// Good/Evil alignment (`GoodEvil`). Natively clamped by the engine to a maximum of 100.
    pub alignment: u8,
    /// Challenge rating (`ChallengeRating`).
    pub challenge_rating: f32,
    /// Blind-spot value (`BlindSpot`). Never read by the K1 engine.
    pub blindspot: f32,
    /// Multiplier-set ID (`MultiplierSet`). Never read by the K1 engine.
    pub multiplier_set: u8,
    /// Natural armor class (`NaturalAC`).
    pub natural_ac: u8,
    /// Reflex save bonus (`refbonus`).
    pub reflex_bonus: i16,
    /// Will save bonus (`willbonus`).
    pub willpower_bonus: i16,
    /// Fortitude save bonus (`fortbonus`).
    pub fortitude_bonus: i16,
    /// Strength (`Str`).
    pub strength: u8,
    /// Dexterity (`Dex`).
    pub dexterity: u8,
    /// Constitution (`Con`).
    pub constitution: u8,
    /// Intelligence (`Int`).
    pub intelligence: u8,
    /// Wisdom (`Wis`).
    pub wisdom: u8,
    /// Charisma (`Cha`).
    pub charisma: u8,
    /// Current hit points (`CurrentHitPoints`).
    pub current_hp: i16,
    /// Maximum hit points (`MaxHitPoints`).
    pub max_hp: i16,
    /// Base hit points (`HitPoints`).
    pub hp: i16,
    /// Current force points (`CurrentForce`).
    pub fp: i16,
    /// Maximum force points (`ForcePoints`).
    pub max_fp: i16,
    /// Non-reorienting flag (`NotReorienting`).
    pub not_reorienting: bool,
    /// Party-interact flag (`PartyInteract`).
    pub party_interact: bool,
    /// Permanent-death disabled flag (`NoPermDeath`). Never read by the K1 engine.
    pub no_perm_death: bool,
    /// Min-1HP flag (`Min1HP`).
    pub min1_hp: bool,
    /// Plot flag (`Plot`).
    pub plot: bool,
    /// Interruptable flag (`Interruptable`).
    pub interruptable: bool,
    /// Player-character flag (`IsPC`).
    pub is_pc: bool,
    /// Disarmable flag (`Disarmable`).
    pub disarmable: bool,
    /// Ignore creature pathing (`IgnoreCrePath`). Never read by the K1 engine.
    pub ignore_cre_path: bool,
    /// Hologram flag (`Hologram`). Never read by the K1 engine.
    pub hologram: bool,
    /// Will-not-render flag (`WillNotRender`). Never read by the K1 engine.
    pub will_not_render: bool,
    /// Deprecated deity field (`Deity`).
    pub deity: String,
    /// Deprecated localized description (`Description`).
    pub description: GffLocalizedString,
    /// Deprecated lawfulness alignment (`LawfulChaotic`). Never read by the K1 engine.
    pub lawfulness: u8,
    /// Deprecated phenotype (`Phenotype`).
    pub phenotype_id: i32,
    /// Deprecated textual subrace (`Subrace`).
    pub subrace_name: String,
    /// On-end-dialog script (`ScriptEndDialogu`).
    pub on_end_dialog: ResRef,
    /// On-blocked script (`ScriptOnBlocked`).
    pub on_blocked: ResRef,
    /// On-heartbeat script (`ScriptHeartbeat`).
    pub on_heartbeat: ResRef,
    /// On-notice script (`ScriptOnNotice`).
    pub on_notice: ResRef,
    /// On-spell-at script (`ScriptSpellAt`).
    pub on_spell: ResRef,
    /// On-attacked script (`ScriptAttacked`).
    pub on_attacked: ResRef,
    /// On-damaged script (`ScriptDamaged`).
    pub on_damaged: ResRef,
    /// On-disturbed script (`ScriptDisturbed`).
    pub on_disturbed: ResRef,
    /// On-end-round script (`ScriptEndRound`).
    pub on_end_round: ResRef,
    /// On-dialogue script (`ScriptDialogue`).
    pub on_dialog: ResRef,
    /// On-spawn script (`ScriptSpawn`).
    pub on_spawn: ResRef,
    /// On-rested script (`ScriptRested`).
    pub on_rested: ResRef,
    /// On-death script (`ScriptDeath`).
    pub on_death: ResRef,
    /// On-user-defined script (`ScriptUserDefine`).
    pub on_user_defined: ResRef,
    /// Skill ranks from `SkillList`.
    pub skills: UtcSkills,
    /// Class entries from `ClassList`. Engine ignores classes beyond the second. Duplicate class IDs cause a fatal engine crash.
    pub classes: Vec<UtcClass>,
    /// Special abilities from `SpecAbilityList`.
    pub special_abilities: Vec<UtcSpecialAbility>,
    /// Feat identifiers from `FeatList` (`Feat`).
    pub feats: Vec<u16>,
    /// Equipped-item entries from `Equip_ItemList`.
    pub equipment: Vec<UtcEquipmentItem>,
    /// Inventory entries from `ItemList`.
    pub inventory: Vec<UtcInventoryItem>,
}

impl Default for Utc {
    fn default() -> Self {
        Self {
            template_resref: ResRef::blank(),
            tag: String::new(),
            comment: String::new(),
            conversation: ResRef::blank(),
            first_name: GffLocalizedString::new(StrRef::invalid()),
            last_name: GffLocalizedString::new(StrRef::invalid()),
            age: 0,
            starting_package: 0,
            gold: 0,
            invulnerable: false,
            experience: 0,
            subrace_id: 0,
            perception_id: 0,
            race_id: 0,
            color_skin: 0,
            color_hair: 0,
            color_tattoo1: 0,
            color_tattoo2: 0,
            appearance_head: 0,
            duplicating_head: 0,
            use_backup_head: 0,
            appearance_id: 0,
            gender_id: 0,
            faction_id: 0,
            walkrate_id: 0,
            ai_state: 0,
            skill_points: 0,
            movement_rate: 0,
            // A soundset.2da row index, not a resref, and it constructs to
            // -1 rather than 0. Row 0 is a real soundset.
            soundset_id: SOUNDSET_UNASSIGNED,
            portrait_id: PORTRAIT_ID_USE_RESREF,
            portrait_resref: ResRef::blank(),
            save_will: 0,
            save_fortitude: 0,
            morale: 0,
            morale_recovery: 0,
            morale_breakpoint: 0,
            palette_id: 0,
            bodybag_id: 0,
            body_variation: 0,
            texture_variation: 0,
            alignment: 0,
            challenge_rating: 0.0,
            blindspot: 0.0,
            multiplier_set: 0,
            natural_ac: 0,
            reflex_bonus: 0,
            willpower_bonus: 0,
            fortitude_bonus: 0,
            strength: 0,
            dexterity: 0,
            constitution: 0,
            intelligence: 0,
            wisdom: 0,
            charisma: 0,
            current_hp: 0,
            max_hp: 0,
            // The engine's object constructor holds 1 here, not 0.
            hp: 1,
            fp: 0,
            max_fp: 0,
            not_reorienting: false,
            party_interact: false,
            no_perm_death: false,
            min1_hp: false,
            plot: false,
            interruptable: false,
            is_pc: false,
            disarmable: false,
            ignore_cre_path: false,
            hologram: false,
            will_not_render: false,
            deity: String::new(),
            description: GffLocalizedString::new(StrRef::invalid()),
            lawfulness: 0,
            phenotype_id: 0,
            subrace_name: String::new(),
            on_end_dialog: SCRIPT_SLOT_SEED,
            on_blocked: SCRIPT_SLOT_SEED,
            on_heartbeat: SCRIPT_SLOT_SEED,
            on_notice: SCRIPT_SLOT_SEED,
            on_spell: SCRIPT_SLOT_SEED,
            on_attacked: SCRIPT_SLOT_SEED,
            on_damaged: SCRIPT_SLOT_SEED,
            on_disturbed: SCRIPT_SLOT_SEED,
            on_end_round: SCRIPT_SLOT_SEED,
            on_dialog: SCRIPT_SLOT_SEED,
            on_spawn: SCRIPT_SLOT_SEED,
            on_rested: SCRIPT_SLOT_SEED,
            on_death: SCRIPT_SLOT_SEED,
            on_user_defined: SCRIPT_SLOT_SEED,
            skills: UtcSkills::default(),
            classes: Vec::new(),
            special_abilities: Vec::new(),
            feats: Vec::new(),
            equipment: Vec::new(),
            inventory: Vec::new(),
        }
    }
}

impl Utc {
    /// Creates an empty UTC value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds typed UTC data from a parsed GFF container.
    pub fn from_gff(gff: &Gff) -> Result<Self, UtcError> {
        if gff.file_type != *b"UTC " && gff.file_type != *b"GFF " {
            return Err(UtcError::UnsupportedFileType(gff.file_type));
        }

        let root = &gff.root;

        let skills = match root.field("SkillList") {
            Some(GffValue::List(skill_structs)) => UtcSkills::from_list(skill_structs),
            _ => UtcSkills::default(),
        };

        let classes = match root.field("ClassList") {
            Some(GffValue::List(class_structs)) => class_structs
                .iter()
                .map(UtcClass::from_struct)
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        };

        let special_abilities = match root.field("SpecAbilityList") {
            Some(GffValue::List(ability_structs)) => ability_structs
                .iter()
                .map(UtcSpecialAbility::from_struct)
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        };

        let feats = match root.field("FeatList") {
            Some(GffValue::List(feat_structs)) => feat_structs
                .iter()
                .map(|feat_struct| get_u16(feat_struct, "Feat").unwrap_or(0))
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        };

        let equipment = match root.field("Equip_ItemList") {
            Some(GffValue::List(equipment_structs)) => equipment_structs
                .iter()
                .map(UtcEquipmentItem::from_struct)
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        };

        let inventory = match root.field("ItemList") {
            Some(GffValue::List(inventory_structs)) => inventory_structs
                .iter()
                .map(UtcInventoryItem::from_struct)
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        };

        Ok(Self {
            template_resref: get_resref(root, "TemplateResRef").unwrap_or_default(),
            tag: get_string(root, "Tag").unwrap_or_default(),
            comment: get_string(root, "Comment").unwrap_or_default(),
            conversation: get_resref(root, "Conversation").unwrap_or_default(),
            first_name: get_locstring(root, "FirstName")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            last_name: get_locstring(root, "LastName")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            age: get_i32(root, "Age").unwrap_or(0),
            starting_package: get_u8(root, "StartingPackage").unwrap_or(0),
            gold: get_u32(root, "Gold").unwrap_or(0),
            invulnerable: get_bool(root, "Invulnerable").unwrap_or(false),
            experience: get_u32(root, "Experience").unwrap_or(0),
            subrace_id: get_u8(root, "SubraceIndex").unwrap_or(0),
            // 11 is itself the sentinel that routes into the appearance.2da
            // PERCEPTIONDIST lookup, and a non-PC that fails to resolve it
            // fails the whole creature load.
            perception_id: get_u8(root, "PerceptionRange").unwrap_or(11),
            race_id: get_u8(root, "Race").unwrap_or(0),
            color_skin: get_u8(root, "Color_Skin").unwrap_or(0),
            color_hair: get_u8(root, "Color_Hair").unwrap_or(0),
            color_tattoo1: get_u8(root, "Color_Tattoo1").unwrap_or(0),
            color_tattoo2: get_u8(root, "Color_Tattoo2").unwrap_or(0),
            appearance_head: get_u8(root, "Appearance_Head").unwrap_or(0),
            duplicating_head: get_u8(root, "DuplicatingHead").unwrap_or(0),
            use_backup_head: get_u8(root, "UseBackupHead").unwrap_or(0),
            appearance_id: get_u16(root, "Appearance_Type").unwrap_or(0),
            gender_id: get_u8(root, "Gender").unwrap_or(0),
            faction_id: get_u16(root, "FactionID").unwrap_or(0),
            walkrate_id: get_i32(root, "WalkRate").unwrap_or(0),
            ai_state: get_u16(root, "AIState")
                .or_else(|| get_i32(root, "AIState").and_then(|v| u16::try_from(v).ok()))
                .unwrap_or(0),
            skill_points: get_u16(root, "SkillPoints").unwrap_or(0),
            // utc.md: `MovementRate` falls back to the `WalkRate` label, the
            // same legacy-label shape as `Plot`/`Invulnerable`. Reading `0`
            // for an absent field claimed a real `creaturespeed.2da` row.
            // `WalkRate` is attempted only when `MovementRate` was absent; if
            // it was present the `WalkRate` read is skipped outright rather
            // than defaulted, so the two are not symmetric.
            //
            // A resolved value of exactly `7` is a sentinel: it sends the
            // engine to an `appearance.2da` name lookup instead of a direct
            // row index. Unreachable from the both-absent path, which lands on
            // `0`, but it makes an edit to this field able to change which
            // table the engine consults rather than only which row.
            movement_rate: get_u8(root, "MovementRate")
                .or_else(|| get_i32(root, "WalkRate").and_then(|v| u8::try_from(v).ok()))
                .unwrap_or(0),
            soundset_id: get_u16(root, "SoundSetFile").unwrap_or(SOUNDSET_UNASSIGNED),
            portrait_id: get_u16(root, "PortraitId").unwrap_or(PORTRAIT_ID_USE_RESREF),
            portrait_resref: get_resref(root, "Portrait").unwrap_or_default(),
            save_will: get_u8(root, "SaveWill").unwrap_or(0),
            save_fortitude: get_u8(root, "SaveFortitude").unwrap_or(0),
            morale: get_u8(root, "Morale").unwrap_or(0),
            morale_recovery: get_u8(root, "MoraleRecovery").unwrap_or(0),
            morale_breakpoint: get_u8(root, "MoraleBreakpoint").unwrap_or(0),
            palette_id: get_u8(root, "PaletteID").unwrap_or(0),
            bodybag_id: get_u8(root, "BodyBag").unwrap_or(0),
            body_variation: get_u8(root, "BodyVariation").unwrap_or(0),
            texture_variation: get_u8(root, "TextureVar").unwrap_or(0),
            alignment: get_u8(root, "GoodEvil").unwrap_or(0),
            challenge_rating: get_f32(root, "ChallengeRating").unwrap_or(0.0),
            blindspot: get_f32(root, "BlindSpot").unwrap_or(0.0),
            multiplier_set: get_u8(root, "MultiplierSet").unwrap_or(0),
            natural_ac: get_u8(root, "NaturalAC").unwrap_or(0),
            reflex_bonus: get_i16(root, "refbonus").unwrap_or(0),
            willpower_bonus: get_i16(root, "willbonus").unwrap_or(0),
            fortitude_bonus: get_i16(root, "fortbonus").unwrap_or(0),
            strength: get_u8(root, "Str").unwrap_or(0),
            dexterity: get_u8(root, "Dex").unwrap_or(0),
            constitution: get_u8(root, "Con").unwrap_or(0),
            intelligence: get_u8(root, "Int").unwrap_or(0),
            wisdom: get_u8(root, "Wis").unwrap_or(0),
            charisma: get_u8(root, "Cha").unwrap_or(0),
            current_hp: get_i16(root, "CurrentHitPoints").unwrap_or(0),
            max_hp: get_i16(root, "MaxHitPoints").unwrap_or(0),
            // Not 0. The object constructor sets hit points to 1 before any
            // GFF field is read, so an absent HitPoints leaves a creature on 1.
            hp: get_i16(root, "HitPoints").unwrap_or(1),
            fp: get_i16(root, "CurrentForce").unwrap_or(0),
            max_fp: get_i16(root, "ForcePoints").unwrap_or(0),
            not_reorienting: get_bool(root, "NotReorienting").unwrap_or(false),
            party_interact: get_bool(root, "PartyInteract").unwrap_or(false),
            no_perm_death: get_bool(root, "NoPermDeath").unwrap_or(false),
            min1_hp: get_bool(root, "Min1HP").unwrap_or(false),
            plot: get_bool(root, "Plot").unwrap_or(false),
            interruptable: get_bool(root, "Interruptable").unwrap_or(false),
            is_pc: get_bool(root, "IsPC").unwrap_or(false),
            disarmable: get_bool(root, "Disarmable").unwrap_or(false),
            ignore_cre_path: get_bool(root, "IgnoreCrePath").unwrap_or(false),
            hologram: get_bool(root, "Hologram").unwrap_or(false),
            will_not_render: get_bool(root, "WillNotRender").unwrap_or(false),
            deity: get_string(root, "Deity").unwrap_or_default(),
            description: get_locstring(root, "Description")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            lawfulness: get_u8(root, "LawfulChaotic").unwrap_or(0),
            phenotype_id: get_i32(root, "Phenotype").unwrap_or(0),
            subrace_name: get_string(root, "Subrace").unwrap_or_default(),
            on_end_dialog: get_resref(root, "ScriptEndDialogu").unwrap_or(SCRIPT_SLOT_SEED),
            on_blocked: get_resref(root, "ScriptOnBlocked").unwrap_or(SCRIPT_SLOT_SEED),
            on_heartbeat: get_resref(root, "ScriptHeartbeat").unwrap_or(SCRIPT_SLOT_SEED),
            on_notice: get_resref(root, "ScriptOnNotice").unwrap_or(SCRIPT_SLOT_SEED),
            on_spell: get_resref(root, "ScriptSpellAt").unwrap_or(SCRIPT_SLOT_SEED),
            on_attacked: get_resref(root, "ScriptAttacked").unwrap_or(SCRIPT_SLOT_SEED),
            on_damaged: get_resref(root, "ScriptDamaged").unwrap_or(SCRIPT_SLOT_SEED),
            on_disturbed: get_resref(root, "ScriptDisturbed").unwrap_or(SCRIPT_SLOT_SEED),
            on_end_round: get_resref(root, "ScriptEndRound").unwrap_or(SCRIPT_SLOT_SEED),
            on_dialog: get_resref(root, "ScriptDialogue").unwrap_or(SCRIPT_SLOT_SEED),
            on_spawn: get_resref(root, "ScriptSpawn").unwrap_or(SCRIPT_SLOT_SEED),
            on_rested: get_resref(root, "ScriptRested").unwrap_or(SCRIPT_SLOT_SEED),
            on_death: get_resref(root, "ScriptDeath").unwrap_or(SCRIPT_SLOT_SEED),
            on_user_defined: get_resref(root, "ScriptUserDefine").unwrap_or(SCRIPT_SLOT_SEED),
            skills,
            classes,
            special_abilities,
            feats,
            equipment,
            inventory,
        })
    }

    /// Converts this typed UTC value into a GFF container.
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
            gff_label!("FirstName"),
            GffValue::LocalizedString(self.first_name.clone()),
        );
        upsert_field(
            &mut root,
            gff_label!("LastName"),
            GffValue::LocalizedString(self.last_name.clone()),
        );

        upsert_field(&mut root, gff_label!("Age"), GffValue::Int32(self.age));
        upsert_field(
            &mut root,
            gff_label!("StartingPackage"),
            GffValue::UInt8(self.starting_package),
        );
        upsert_field(&mut root, gff_label!("Gold"), GffValue::UInt32(self.gold));
        upsert_unless_default(
            &mut root,
            Self::schema(),
            gff_label!("Invulnerable"),
            GffValue::UInt8(u8::from(self.invulnerable)),
        );
        upsert_field(
            &mut root,
            gff_label!("Experience"),
            GffValue::UInt32(self.experience),
        );

        upsert_field(
            &mut root,
            gff_label!("SubraceIndex"),
            GffValue::UInt8(self.subrace_id),
        );
        upsert_field(
            &mut root,
            gff_label!("PerceptionRange"),
            GffValue::UInt8(self.perception_id),
        );
        upsert_field(&mut root, gff_label!("Race"), GffValue::UInt8(self.race_id));
        upsert_field(
            &mut root,
            gff_label!("Color_Skin"),
            GffValue::UInt8(self.color_skin),
        );
        upsert_field(
            &mut root,
            gff_label!("Color_Hair"),
            GffValue::UInt8(self.color_hair),
        );
        upsert_field(
            &mut root,
            gff_label!("Color_Tattoo1"),
            GffValue::UInt8(self.color_tattoo1),
        );
        upsert_field(
            &mut root,
            gff_label!("Color_Tattoo2"),
            GffValue::UInt8(self.color_tattoo2),
        );
        upsert_field(
            &mut root,
            gff_label!("Appearance_Head"),
            GffValue::UInt8(self.appearance_head),
        );
        upsert_field(
            &mut root,
            gff_label!("DuplicatingHead"),
            GffValue::UInt8(self.duplicating_head),
        );
        upsert_field(
            &mut root,
            gff_label!("UseBackupHead"),
            GffValue::UInt8(self.use_backup_head),
        );
        upsert_field(
            &mut root,
            gff_label!("Appearance_Type"),
            GffValue::UInt16(self.appearance_id),
        );
        upsert_field(
            &mut root,
            gff_label!("Gender"),
            GffValue::UInt8(self.gender_id),
        );
        upsert_field(
            &mut root,
            gff_label!("FactionID"),
            GffValue::UInt16(self.faction_id),
        );
        upsert_field(
            &mut root,
            gff_label!("WalkRate"),
            GffValue::Int32(self.walkrate_id),
        );
        // Engine reads AIState as INT but stores only ushort range.
        upsert_field(
            &mut root,
            gff_label!("AIState"),
            GffValue::Int32(i32::from(self.ai_state)),
        );
        upsert_field(
            &mut root,
            gff_label!("SkillPoints"),
            GffValue::UInt16(self.skill_points),
        );
        upsert_field(
            &mut root,
            gff_label!("MovementRate"),
            GffValue::UInt8(self.movement_rate),
        );
        upsert_field(
            &mut root,
            gff_label!("SoundSetFile"),
            GffValue::UInt16(self.soundset_id),
        );
        upsert_field(
            &mut root,
            gff_label!("PortraitId"),
            GffValue::UInt16(self.portrait_id),
        );
        upsert_field(
            &mut root,
            gff_label!("Portrait"),
            GffValue::ResRef(self.portrait_resref),
        );
        upsert_field(
            &mut root,
            gff_label!("SaveWill"),
            GffValue::UInt8(self.save_will),
        );
        upsert_field(
            &mut root,
            gff_label!("SaveFortitude"),
            GffValue::UInt8(self.save_fortitude),
        );
        upsert_field(
            &mut root,
            gff_label!("Morale"),
            GffValue::UInt8(self.morale),
        );
        upsert_field(
            &mut root,
            gff_label!("MoraleRecovery"),
            GffValue::UInt8(self.morale_recovery),
        );
        upsert_field(
            &mut root,
            gff_label!("MoraleBreakpoint"),
            GffValue::UInt8(self.morale_breakpoint),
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
        upsert_field(
            &mut root,
            gff_label!("BodyVariation"),
            GffValue::UInt8(self.body_variation),
        );
        upsert_field(
            &mut root,
            gff_label!("TextureVar"),
            GffValue::UInt8(self.texture_variation),
        );

        upsert_field(
            &mut root,
            gff_label!("GoodEvil"),
            GffValue::UInt8(self.alignment),
        );
        upsert_field(
            &mut root,
            gff_label!("ChallengeRating"),
            GffValue::Single(self.challenge_rating),
        );
        upsert_field(
            &mut root,
            gff_label!("BlindSpot"),
            GffValue::Single(self.blindspot),
        );
        upsert_field(
            &mut root,
            gff_label!("MultiplierSet"),
            GffValue::UInt8(self.multiplier_set),
        );
        upsert_field(
            &mut root,
            gff_label!("NaturalAC"),
            GffValue::UInt8(self.natural_ac),
        );
        upsert_field(
            &mut root,
            gff_label!("refbonus"),
            GffValue::Int16(self.reflex_bonus),
        );
        upsert_field(
            &mut root,
            gff_label!("willbonus"),
            GffValue::Int16(self.willpower_bonus),
        );
        upsert_field(
            &mut root,
            gff_label!("fortbonus"),
            GffValue::Int16(self.fortitude_bonus),
        );

        upsert_field(&mut root, gff_label!("Str"), GffValue::UInt8(self.strength));
        upsert_field(
            &mut root,
            gff_label!("Dex"),
            GffValue::UInt8(self.dexterity),
        );
        upsert_field(
            &mut root,
            gff_label!("Con"),
            GffValue::UInt8(self.constitution),
        );
        upsert_field(
            &mut root,
            gff_label!("Int"),
            GffValue::UInt8(self.intelligence),
        );
        upsert_field(&mut root, gff_label!("Wis"), GffValue::UInt8(self.wisdom));
        upsert_field(&mut root, gff_label!("Cha"), GffValue::UInt8(self.charisma));

        upsert_field(
            &mut root,
            gff_label!("CurrentHitPoints"),
            GffValue::Int16(self.current_hp),
        );
        upsert_field(
            &mut root,
            gff_label!("MaxHitPoints"),
            GffValue::Int16(self.max_hp),
        );
        upsert_field(&mut root, gff_label!("HitPoints"), GffValue::Int16(self.hp));
        upsert_field(
            &mut root,
            gff_label!("CurrentForce"),
            GffValue::Int16(self.fp),
        );
        upsert_field(
            &mut root,
            gff_label!("ForcePoints"),
            GffValue::Int16(self.max_fp),
        );

        upsert_field(
            &mut root,
            gff_label!("NotReorienting"),
            GffValue::UInt8(u8::from(self.not_reorienting)),
        );
        upsert_field(
            &mut root,
            gff_label!("PartyInteract"),
            GffValue::UInt8(u8::from(self.party_interact)),
        );
        upsert_field(
            &mut root,
            gff_label!("NoPermDeath"),
            GffValue::UInt8(u8::from(self.no_perm_death)),
        );
        upsert_field(
            &mut root,
            gff_label!("Min1HP"),
            GffValue::UInt8(u8::from(self.min1_hp)),
        );
        upsert_field(
            &mut root,
            gff_label!("Plot"),
            GffValue::UInt8(u8::from(self.plot)),
        );
        upsert_field(
            &mut root,
            gff_label!("Interruptable"),
            GffValue::UInt8(u8::from(self.interruptable)),
        );
        upsert_field(
            &mut root,
            gff_label!("IsPC"),
            GffValue::UInt8(u8::from(self.is_pc)),
        );
        upsert_field(
            &mut root,
            gff_label!("Disarmable"),
            GffValue::UInt8(u8::from(self.disarmable)),
        );
        upsert_field(
            &mut root,
            gff_label!("IgnoreCrePath"),
            GffValue::UInt8(u8::from(self.ignore_cre_path)),
        );
        upsert_field(
            &mut root,
            gff_label!("Hologram"),
            GffValue::UInt8(u8::from(self.hologram)),
        );
        upsert_field(
            &mut root,
            gff_label!("WillNotRender"),
            GffValue::UInt8(u8::from(self.will_not_render)),
        );
        upsert_field(
            &mut root,
            gff_label!("Deity"),
            GffValue::String(self.deity.clone()),
        );
        upsert_field(
            &mut root,
            gff_label!("Description"),
            GffValue::LocalizedString(self.description.clone()),
        );
        upsert_field(
            &mut root,
            gff_label!("LawfulChaotic"),
            GffValue::UInt8(self.lawfulness),
        );
        upsert_field(
            &mut root,
            gff_label!("Phenotype"),
            GffValue::Int32(self.phenotype_id),
        );
        upsert_field(
            &mut root,
            gff_label!("Subrace"),
            GffValue::String(self.subrace_name.clone()),
        );

        upsert_field(
            &mut root,
            gff_label!("ScriptEndDialogu"),
            GffValue::ResRef(self.on_end_dialog),
        );
        upsert_field(
            &mut root,
            gff_label!("ScriptOnBlocked"),
            GffValue::ResRef(self.on_blocked),
        );
        upsert_field(
            &mut root,
            gff_label!("ScriptHeartbeat"),
            GffValue::ResRef(self.on_heartbeat),
        );
        upsert_field(
            &mut root,
            gff_label!("ScriptOnNotice"),
            GffValue::ResRef(self.on_notice),
        );
        upsert_field(
            &mut root,
            gff_label!("ScriptSpellAt"),
            GffValue::ResRef(self.on_spell),
        );
        upsert_field(
            &mut root,
            gff_label!("ScriptAttacked"),
            GffValue::ResRef(self.on_attacked),
        );
        upsert_field(
            &mut root,
            gff_label!("ScriptDamaged"),
            GffValue::ResRef(self.on_damaged),
        );
        upsert_field(
            &mut root,
            gff_label!("ScriptDisturbed"),
            GffValue::ResRef(self.on_disturbed),
        );
        upsert_field(
            &mut root,
            gff_label!("ScriptEndRound"),
            GffValue::ResRef(self.on_end_round),
        );
        upsert_field(
            &mut root,
            gff_label!("ScriptDialogue"),
            GffValue::ResRef(self.on_dialog),
        );
        upsert_field(
            &mut root,
            gff_label!("ScriptSpawn"),
            GffValue::ResRef(self.on_spawn),
        );
        upsert_field(
            &mut root,
            gff_label!("ScriptRested"),
            GffValue::ResRef(self.on_rested),
        );
        upsert_field(
            &mut root,
            gff_label!("ScriptDeath"),
            GffValue::ResRef(self.on_death),
        );
        upsert_field(
            &mut root,
            gff_label!("ScriptUserDefine"),
            GffValue::ResRef(self.on_user_defined),
        );

        upsert_field(
            &mut root,
            gff_label!("SkillList"),
            GffValue::List(self.skills.to_list()),
        );

        let class_structs = self
            .classes
            .iter()
            .map(UtcClass::to_struct)
            .collect::<Vec<GffStruct>>();
        upsert_field(
            &mut root,
            gff_label!("ClassList"),
            GffValue::List(class_structs),
        );

        let special_ability_structs = self
            .special_abilities
            .iter()
            .map(UtcSpecialAbility::to_struct)
            .collect::<Vec<GffStruct>>();
        upsert_field(
            &mut root,
            gff_label!("SpecAbilityList"),
            GffValue::List(special_ability_structs),
        );

        upsert_field(
            &mut root,
            gff_label!("FeatList"),
            GffValue::List(write_feat_structs(&self.feats, None)),
        );

        let equipment_structs = self
            .equipment
            .iter()
            .map(UtcEquipmentItem::to_struct)
            .collect::<Vec<GffStruct>>();
        upsert_field(
            &mut root,
            gff_label!("Equip_ItemList"),
            GffValue::List(equipment_structs),
        );

        let inventory_structs = self
            .inventory
            .iter()
            .map(UtcInventoryItem::to_struct)
            .collect::<Vec<GffStruct>>();
        upsert_field(
            &mut root,
            gff_label!("ItemList"),
            GffValue::List(inventory_structs),
        );

        Gff::new(*b"UTC ", root)
    }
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

/// One UTC class entry in `ClassList`.
#[derive(Debug, Clone, PartialEq)]
pub struct UtcClass {
    /// Class identifier (`Class`).
    pub class_id: i32,
    /// Class level (`ClassLevel`).
    pub class_level: i16,
    /// Spell/power identifiers from `KnownList0` (`Spell`).
    pub powers: Vec<u16>,
}

impl UtcClass {
    fn from_struct(structure: &GffStruct) -> Self {
        Self {
            class_id: get_i32(structure, "Class").unwrap_or(0),
            class_level: get_i16(structure, "ClassLevel").unwrap_or(0),
            powers: parse_known_list(structure, "KnownList0"),
        }
    }

    fn to_struct(&self) -> GffStruct {
        let mut structure = GffStruct::new(2);

        upsert_field(
            &mut structure,
            gff_label!("Class"),
            GffValue::Int32(self.class_id),
        );
        upsert_field(
            &mut structure,
            gff_label!("ClassLevel"),
            GffValue::Int16(self.class_level),
        );
        write_known_list(&mut structure, gff_label!("KnownList0"), &self.powers);
        structure
    }
}

/// One UTC special-ability entry from `SpecAbilityList`.
#[derive(Debug, Clone, PartialEq)]
pub struct UtcSpecialAbility {
    /// Ability spell identifier (`Spell`).
    pub spell_id: u16,
    /// Ability behavior flags (`SpellFlags`).
    pub spell_flags: u8,
    /// Ability caster level (`SpellCasterLevel`).
    pub spell_caster_level: u8,
}

impl UtcSpecialAbility {
    fn from_struct(structure: &GffStruct) -> Self {
        Self {
            spell_id: get_u16(structure, "Spell").unwrap_or(0),
            spell_flags: get_u8(structure, "SpellFlags").unwrap_or(0),
            spell_caster_level: get_u8(structure, "SpellCasterLevel").unwrap_or(0),
        }
    }

    fn to_struct(&self) -> GffStruct {
        let mut structure = GffStruct::new(4);

        upsert_field(
            &mut structure,
            gff_label!("Spell"),
            GffValue::UInt16(self.spell_id),
        );
        upsert_field(
            &mut structure,
            gff_label!("SpellFlags"),
            GffValue::UInt8(self.spell_flags),
        );
        upsert_field(
            &mut structure,
            gff_label!("SpellCasterLevel"),
            GffValue::UInt8(self.spell_caster_level),
        );
        structure
    }
}

/// The `Spell` value that means "no power here".
///
/// `ReadSpellsFromGff` skips a `KnownList0` entry whose `Spell` resolves to
/// this, appending nothing, so it is a drop marker rather than a value to
/// load. An absent `Spell` resolves to it too, which is why both cases take
/// the same branch.
const SPELL_ABSENT: u16 = 0xFFFF;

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

/// One equipped item entry from `Equip_ItemList`.
#[derive(Debug, Clone, PartialEq)]
pub struct UtcEquipmentItem {
    /// Equipment slot identifier from list struct id.
    pub slot_id: i32,
    /// Equipped item resref (`EquippedRes`).
    pub resref: ResRef,
    /// Drop flag (`Dropable`).
    pub droppable: bool,
}

impl UtcEquipmentItem {
    /// Creates a new equipped-item entry.
    pub fn new(slot_id: i32, resref: ResRef) -> Self {
        Self {
            slot_id,
            resref,
            droppable: false,
        }
    }

    fn from_struct(structure: &GffStruct) -> Self {
        Self {
            slot_id: structure.struct_id,
            resref: get_resref(structure, "EquippedRes").unwrap_or_default(),
            droppable: get_bool(structure, "Dropable").unwrap_or(false),
        }
    }

    fn to_struct(&self) -> GffStruct {
        let mut structure = GffStruct::new(self.slot_id);

        upsert_field(
            &mut structure,
            gff_label!("EquippedRes"),
            GffValue::ResRef(self.resref),
        );
        if self.droppable {
            upsert_field(&mut structure, gff_label!("Dropable"), GffValue::UInt8(1));
        }

        structure
    }
}

/// One inventory item entry from `ItemList`.
#[derive(Debug, Clone, PartialEq)]
pub struct UtcInventoryItem {
    /// Inventory entry identifier from list struct id.
    pub entry_id: i32,
    /// Inventory item resref (`InventoryRes`).
    pub resref: ResRef,
    /// Drop flag (`Dropable`).
    pub droppable: bool,
    /// Optional inventory grid X (`Repos_PosX`).
    pub repos_pos_x: Option<u16>,
    /// Optional inventory grid Y (`Repos_Posy`).
    pub repos_pos_y: Option<u16>,
}

impl UtcInventoryItem {
    /// Creates a new inventory-item entry.
    pub fn new(entry_id: i32, resref: ResRef) -> Self {
        Self {
            entry_id,
            resref,
            droppable: false,
            repos_pos_x: None,
            repos_pos_y: None,
        }
    }

    fn from_struct(structure: &GffStruct) -> Self {
        Self {
            entry_id: structure.struct_id,
            resref: get_resref(structure, "InventoryRes").unwrap_or_default(),
            droppable: get_bool(structure, "Dropable").unwrap_or(false),
            repos_pos_x: get_u16(structure, "Repos_PosX"),
            repos_pos_y: get_u16(structure, "Repos_Posy"),
        }
    }

    fn to_struct(&self) -> GffStruct {
        let mut structure = GffStruct::new(self.entry_id);

        upsert_field(
            &mut structure,
            gff_label!("InventoryRes"),
            GffValue::ResRef(self.resref),
        );
        if self.droppable {
            upsert_field(&mut structure, gff_label!("Dropable"), GffValue::UInt8(1));
        }

        if let Some(value) = self.repos_pos_x {
            upsert_field(
                &mut structure,
                gff_label!("Repos_PosX"),
                GffValue::UInt16(value),
            );
        }
        if let Some(value) = self.repos_pos_y {
            upsert_field(
                &mut structure,
                gff_label!("Repos_Posy"),
                GffValue::UInt16(value),
            );
        }

        structure
    }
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
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_utc<R: Read>(reader: &mut R) -> Result<Utc, UtcError> {
    let gff = read_gff(reader)?;
    Utc::from_gff(&gff)
}

/// Reads typed UTC data directly from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_utc_from_bytes(bytes: &[u8]) -> Result<Utc, UtcError> {
    let gff = read_gff_from_bytes(bytes)?;
    Utc::from_gff(&gff)
}

/// Writes typed UTC data to an output writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, utc))
)]
pub fn write_utc<W: Write>(writer: &mut W, utc: &Utc) -> Result<(), UtcError> {
    let gff = utc.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Serializes typed UTC data into a byte vector.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(utc)))]
pub fn write_utc_to_vec(utc: &Utc) -> Result<Vec<u8>, UtcError> {
    let mut cursor = Cursor::new(Vec::new());
    write_utc(&mut cursor, utc)?;
    Ok(cursor.into_inner())
}

fn write_feat_structs(feats: &[u16], existing: Option<&[GffStruct]>) -> Vec<GffStruct> {
    let mut feat_structs = existing.map_or_else(Vec::new, <[GffStruct]>::to_vec);

    while feat_structs.len() < feats.len() {
        feat_structs.push(GffStruct::new(1));
    }
    if feat_structs.len() > feats.len() {
        feat_structs.truncate(feats.len());
    }

    for (idx, feat_id) in feats.iter().copied().enumerate() {
        let feat_struct = &mut feat_structs[idx];
        upsert_field(feat_struct, gff_label!("Feat"), GffValue::UInt16(feat_id));
    }

    feat_structs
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

fn read_skill_rank(list: &[GffStruct], index: usize) -> u8 {
    list.get(index)
        .and_then(|skill| get_u8(skill, "Rank"))
        .unwrap_or(0)
}

fn write_skill_rank(skill: &mut GffStruct, rank: u8) {
    upsert_field(skill, gff_label!("Rank"), GffValue::UInt8(rank));
}

/// UTC `ClassList` entry child schema.
static CLASS_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "KnownList0",
        expected_type: GffType::List,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("utc.md: an absent or empty KnownList0 simply leaves that class with zero known powers, no abort"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Class",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ClassLevel",
        expected_type: GffType::Int16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "SpellsPerDayList",
        expected_type: GffType::List,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("utc.md: a Jedi-only SpellsPerDayList/NumSpellsLeft block; an absent list is a soft no-op"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

/// UTC `FeatList` entry child schema.
static FEAT_LIST_CHILDREN: &[FieldSchema] = &[FieldSchema {
    label: "Feat",
    expected_type: GffType::UInt16,
    life: FieldLife::Unexamined,
    required: true,
    absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
    children: None,
    constraint: None,
    omit_at_default: None,
}];

/// UTC `SkillList` entry child schema.
static SKILL_LIST_CHILDREN: &[FieldSchema] = &[FieldSchema {
    label: "Rank",
    expected_type: GffType::UInt8,
    life: FieldLife::Unexamined,
    required: true,
    absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
    children: None,
    constraint: None,
    omit_at_default: None,
}];

/// UTC `SpecAbilityList` entry child schema.
static SPEC_ABILITY_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "Spell",
        expected_type: GffType::UInt16,
        life: FieldLife::Unexamined,
        required: true,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "SpellFlags",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "SpellCasterLevel",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

/// UTC `ItemList` entry child schema.
static ITEM_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "InventoryRes",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: true,
        absent: AbsentDefault::NotAConstant(DocCitation::new("utc.md: presence-gated, and a missing or unresolvable resref destroys the freshly-allocated item on the spot; a resref-less entry is dropped entirely rather than kept with an empty resref"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Infinite",
        expected_type: GffType::UInt8,
        life: FieldLife::ReadOnlyDead(
            "utc.md: the Infinite label has exactly two cross-references in the binary, both inside CSWSStore::LoadStore and SaveStore, so no function in this type's item-loading call graph reads it",
        ),
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("utc.md: nothing reads this on this path, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0x7F00_0000), DocCitation::new("utc.md: a creature's Equip_ItemList and ItemList ObjectId are read by the identical mechanism, the object-reference sentinel rather than a plain zero")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Dropable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utc.md: Dropable is unconditional on both item lists, a literal 0 stamped regardless of presence")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Repos_PosX",
        expected_type: GffType::UInt16,
        life: FieldLife::ReadOnlyDead(
                    "never read anywhere in the creature item-loading call graph; the only reader of either label is ReadContainerItemsFromGff, serving placeable and store containers, which no creature load reaches",
                ),
        required: false,
        absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: nothing on the creature path reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Repos_PosY",
        expected_type: GffType::UInt16,
        life: FieldLife::ReadOnlyDead(
                    "never read anywhere in the creature item-loading call graph; the only reader of either label is ReadContainerItemsFromGff, serving placeable and store containers, which no creature load reaches",
                ),
        required: false,
        absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: nothing on the creature path reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Repos_Posy",
        expected_type: GffType::UInt16,
        life: FieldLife::ReadOnlyDead(
                    "never read anywhere in the creature item-loading call graph; the only reader of either label is ReadContainerItemsFromGff, serving placeable and store containers, which no creature load reaches",
                ),
        required: false,
        absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: nothing on the creature path reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

/// UTC `Equip_ItemList` entry child schema.
static EQUIP_ITEM_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "EquippedRes",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: true,
        absent: AbsentDefault::NotAConstant(DocCitation::new("utc.md: presence-gated, and a missing or unresolvable resref destroys the freshly-allocated item on the spot; a resref-less entry is dropped entirely rather than kept with an empty resref"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt32(0x7F00_0000), DocCitation::new("utc.md: a creature's Equip_ItemList and ItemList ObjectId are read by the identical mechanism, the object-reference sentinel rather than a plain zero")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Dropable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utc.md: Dropable is unconditional on both item lists, a literal 0 stamped regardless of presence, with no gating")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

impl GffSchema for Utc {
    fn schema() -> &'static [FieldSchema] {
        static SCHEMA: &[FieldSchema] = &[
            FieldSchema {
                label: "MaxHitPoints",
                expected_type: GffType::Int16,
                life: FieldLife::WriteOnlyDead(
                    "the field-name string has exactly two cross-references in the binary, both writers, and zero readers anywhere on any path",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: nothing reads this back, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // ===== ReadStatsFromGff scalars (57) =====
            // --- Names / identity ---
            FieldSchema {
                label: "FirstName",
                expected_type: GffType::LocalizedString,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::EmptyLocalizedString, DocCitation::new("utc.md: FirstName and LastName are read against a freshly default-constructed empty localized string, so an absent one overwrites rather than carrying over")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "LastName",
                expected_type: GffType::LocalizedString,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::EmptyLocalizedString, DocCitation::new("utc.md: FirstName and LastName are read against a freshly default-constructed empty localized string, so an absent one overwrites rather than carrying over")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Description",
                expected_type: GffType::LocalizedString,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::EmptyLocalizedString, DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "IsPC",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Tag",
                expected_type: GffType::String,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text(""), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Conversation",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text(""), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Interruptable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: BodyBag and Interruptable are read live via an ordinary carry-over byte read, unlike the identically-named dead field on UTD and UTP")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Demographics ---
            FieldSchema {
                label: "Age",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Int32(0), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Gender",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: Some(FieldConstraint::RangeInt(0, 4)),
                omit_at_default: None,
            },
            FieldSchema {
                label: "StartingPackage",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Race",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Subrace",
                expected_type: GffType::String,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text(""), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "SubraceIndex",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Deity",
                expected_type: GffType::String,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text(""), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Ability scores ---
            FieldSchema {
                label: "Str",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the constructor initializes all six ability scores to a literal 0 before any read, so an absent score resolves to 0 rather than a tabletop 10")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Dex",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the constructor initializes all six ability scores to a literal 0 before any read, so an absent score resolves to 0 rather than a tabletop 10")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Int",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the constructor initializes all six ability scores to a literal 0 before any read, so an absent score resolves to 0 rather than a tabletop 10")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Wis",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the constructor initializes all six ability scores to a literal 0 before any read, so an absent score resolves to 0 rather than a tabletop 10")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Con",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the constructor initializes all six ability scores to a literal 0 before any read, so an absent score resolves to 0 rather than a tabletop 10")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Cha",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the constructor initializes all six ability scores to a literal 0 before any read, so an absent score resolves to 0 rather than a tabletop 10")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "NaturalAC",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Audio / gold ---
            FieldSchema {
                label: "SoundSetFile",
                expected_type: GffType::UInt16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(
                    DefaultValue::UInt16(SOUNDSET_UNASSIGNED),
                    DocCitation::new("utc.md: a soundset.2da row index read as a WORD despite the resref-shaped name, constructing to -1, the same nothing-assigned sentinel PortraitId and FactionID use"),
                ),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Gold",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt32(0), DocCitation::new("utc.md: unconditional carry-over on the stats path, the read's own default being the object's current value; the backing storage is CSWSCreature::gold, proxied through GetGold and SetGold")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Flags ---
            FieldSchema {
                label: "Invulnerable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the Invulnerable and Plot labels both land in one member, with a final fallback of the object's own prior plot value")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 2361,
            }),
            },
            FieldSchema {
                label: "Plot",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the Invulnerable and Plot labels both land in one member, with a final fallback of the object's own prior plot value")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Min1HP",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "PartyInteract",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "NotReorienting",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: unconditional carry-over on the stats path, the read's own default being the object's current value; the backing storage is CSWSObject::reorienting, which constructs to 1, so the inverted label constructs to 0")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Disarmable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Combat / experience ---
            FieldSchema {
                label: "Experience",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt32(0), DocCitation::new("utc.md: Experience is absent from every vanilla file; the constructor holds 0 and SetExperience refuses to lower XP, so both sides agree")),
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
                absent: AbsentDefault::Stamped(DefaultValue::UInt16(65535), DocCitation::new("utc.md: PortraitId uses a fresh literal sentinel 0xFFFF, which fails the same < 0xFFFE check and routes to the Portrait resref path")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Portrait",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text(""), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Alignment ---
            FieldSchema {
                label: "GoodEvil",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: Some(FieldConstraint::RangeInt(0, 100)),
                omit_at_default: None,
            },
            // --- Appearance ---
            FieldSchema {
                label: "Color_Skin",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Color_Hair",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Color_Tattoo1",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Color_Tattoo2",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Phenotype",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Int32(0), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Appearance_Type",
                expected_type: GffType::UInt16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt16(0), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Appearance_Head",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the head constructor default is 0; the engine override of 0 to 1 checks the resolved value rather than presence, so it is resolution and not a read fallback")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DuplicatingHead",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "UseBackupHead",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Faction ---
            FieldSchema {
                label: "FactionID",
                expected_type: GffType::UInt16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt16(0), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- CR / AI ---
            FieldSchema {
                label: "ChallengeRating",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Single(0.0), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "AIState",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Int32(0), DocCitation::new("utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "BodyBag",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utc.md: BodyBag and Interruptable are read live via an ordinary carry-over byte read, unlike the identically-named dead field on UTD and UTP")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "PerceptionRange",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(11), DocCitation::new("utc.md: a non-PC PerceptionRange defaults to a hardcoded literal 11, itself the sentinel routing into the appearance.2da lookup, and the field is never read at all for a PC")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Saves (engine reads bonus, NOT SaveWill/SaveFortitude) ---
            FieldSchema {
                label: "willbonus",
                expected_type: GffType::Int16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Int16(0), DocCitation::new("utc.md: unconditional carry-over on the stats path, the read's own default being the object's current value; the permanent-bonus bytes construct to 0")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "fortbonus",
                expected_type: GffType::Int16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Int16(0), DocCitation::new("utc.md: unconditional carry-over on the stats path, the read's own default being the object's current value; the permanent-bonus bytes construct to 0")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "refbonus",
                expected_type: GffType::Int16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Int16(0), DocCitation::new("utc.md: unconditional carry-over on the stats path, the read's own default being the object's current value; the permanent-bonus bytes construct to 0")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Hit points / force ---
            FieldSchema {
                label: "HitPoints",
                expected_type: GffType::Int16,
                life: FieldLife::Live(
                    DocCitation::new("utc.md: read on the stats path, and traced past the carry-over to its origin"),
                ),
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Int16(1), DocCitation::new("utc.md: the read carries over the object's current hit points, and the object constructor sets that to 1 before any GFF field is read, so a blueprint omitting this leaves the creature on 1 hit point")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ForcePoints",
                expected_type: GffType::Int16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Int16(0), DocCitation::new("utc.md: the save-snapshot table gives this field's blueprint-path answer directly: unconditional, carrying over the object's own constructed value of 0")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "CurrentHitPoints",
                expected_type: GffType::Int16,
                life: FieldLife::Live(
                    DocCitation::new("utc.md: read on the stats path, immediately after HitPoints"),
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utc.md: derives from whatever HitPoints resolved to, so no literal describes it in general; where HitPoints is also absent the chain bottoms out at the constructor's 1"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "CurrentForce",
                expected_type: GffType::Int16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utc.md: sibling-derived rather than carried over independently, so no literal describes the absent case; CurrentForce derives from ForcePoints"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Skill points / movement ---
            FieldSchema {
                label: "SkillPoints",
                expected_type: GffType::UInt16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(
                    DefaultValue::UInt16(0),
                    DocCitation::new("utc.md: the flat top-level read is the ordinary idiom, its default being the top-level member's own constructed value; the separate per-entry read inside LvlStatList borrows from this same member and is not modelled here"),
                ),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "MovementRate",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utc.md: MovementRate falls back to the WalkRate label; what the pair resolves to when neither is present is not documented"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "WalkRate",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utc.md: WalkRate falls back to the object's current movement_rate, the mirror of the MovementRate-falls-back-to-WalkRate rule"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // ===== LoadCreature scalars (13) =====
            FieldSchema {
                label: "CreatureSize",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Int32(3), DocCitation::new("utc.md: LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field, and this one disagrees with the true constructed value of 0")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "IsDestroyable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(1), DocCitation::new("utc.md: LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "IsRaiseable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(1), DocCitation::new("utc.md: LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field, and this one disagrees with the true constructed value of 0")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DeadSelectable",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(1), DocCitation::new("utc.md: LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field, and this one disagrees with the true constructed value of 0")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "AmbientAnimState",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utc.md: LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Animation",
                expected_type: GffType::Int32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Int32(10000), DocCitation::new("utc.md: LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field, and this one disagrees with the true constructed value of 10001, which CSWSCreature's constructor reaches through its own SetAnimation call")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "CreatnScrptFird",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utc.md: LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "PM_IsDisguised",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utc.md: LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "PM_Appearance",
                expected_type: GffType::UInt16,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt16(0), DocCitation::new("utc.md: LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Listening",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utc.md: LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "AreaId",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt32(0), DocCitation::new("utc.md: LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field, and this one disagrees with the true constructed value of 0x7F000000: the read genuinely stamps a plain zero despite the field being an object reference")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "DetectMode",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utc.md: LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field, and this one disagrees with the true constructed value of 1, which an internal SetDetectMode call reaches after LoadCreature returns")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "StealthMode",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utc.md: LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // ===== Scripts (14) =====
            FieldSchema {
                label: "ScriptHeartbeat",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utc.md: the creature constructor pre-arms all fourteen script slots with the literal `default` before any GFF read happens")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ScriptOnNotice",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utc.md: the creature constructor pre-arms all fourteen script slots with the literal `default` before any GFF read happens")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ScriptSpellAt",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utc.md: the creature constructor pre-arms all fourteen script slots with the literal `default` before any GFF read happens")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ScriptAttacked",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utc.md: the creature constructor pre-arms all fourteen script slots with the literal `default` before any GFF read happens")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ScriptDamaged",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utc.md: the creature constructor pre-arms all fourteen script slots with the literal `default` before any GFF read happens")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ScriptDisturbed",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utc.md: the creature constructor pre-arms all fourteen script slots with the literal `default` before any GFF read happens")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ScriptEndRound",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utc.md: the creature constructor pre-arms all fourteen script slots with the literal `default` before any GFF read happens")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ScriptDialogue",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utc.md: the creature constructor pre-arms all fourteen script slots with the literal `default` before any GFF read happens")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ScriptSpawn",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utc.md: the creature constructor pre-arms all fourteen script slots with the literal `default` before any GFF read happens")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ScriptRested",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utc.md: the creature constructor pre-arms all fourteen script slots with the literal `default` before any GFF read happens")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ScriptDeath",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utc.md: the creature constructor pre-arms all fourteen script slots with the literal `default` before any GFF read happens")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ScriptUserDefine",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utc.md: the creature constructor pre-arms all fourteen script slots with the literal `default` before any GFF read happens")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ScriptOnBlocked",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utc.md: the creature constructor pre-arms all fourteen script slots with the literal `default` before any GFF read happens")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ScriptEndDialogu",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utc.md: the creature constructor pre-arms all fourteen script slots with the literal `default` before any GFF read happens")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // ===== Lists (7) =====
            FieldSchema {
                label: "ClassList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: Some(CLASS_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "FeatList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: Some(FEAT_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "SkillList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: an absent SkillList skips the block and leaves the eight skill ranks at whatever they held, eight zeroes on a fresh load, which is a structured value rather than one constant"), ReaderSubstitute::NotDerived),
                children: Some(SKILL_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Equip_ItemList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: Some(EQUIP_ITEM_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ItemList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utc.md: a variable-length list has no fixed slots to reset, so absent and present-but-empty are the same skip; the force-zero-then-refill step exists only for SkillList's eight fixed ranks"), ReaderSubstitute::NotDerived),
                children: Some(ITEM_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "SpecAbilityList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utc.md: a variable-length list has no fixed slots to reset, so absent and present-but-empty are the same skip; the force-zero-then-refill step exists only for SkillList's eight fixed ranks"), ReaderSubstitute::NotDerived),
                children: Some(SPEC_ABILITY_LIST_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "LvlStatList",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utc.md: a variable-length list has no fixed slots to reset, so absent and present-but-empty are the same skip; the force-zero-then-refill step exists only for SkillList's eight fixed ranks"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // ===== Toolset-only / K2 / computed (17) =====
            FieldSchema {
                label: "TemplateResRef",
                expected_type: GffType::ResRef,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utc.md: read one level up by the area loader and only on the GIT blueprint-reference branch, where the presence flag is checked explicitly: an absent TemplateResRef destroys the just-allocated creature and drops the entry"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Comment",
                expected_type: GffType::String,
                life: FieldLife::ReadOnlyDead(
                    "utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: nothing reads this on the creature path, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "PaletteID",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: nothing reads this on the creature path, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "SaveWill",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "the template's own save-throw fields are ignored; the engine computes saving throws from base plus ability modifier plus active effects and reads these never",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: nothing reads this back, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "SaveFortitude",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "the template's own save-throw fields are ignored; the engine computes saving throws from base plus ability modifier plus active effects and reads these never",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: nothing reads this back, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "BodyVariation",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "utc.md: the string exists in the binary but its only cross-references are the item loader and saver, so it is a real field name on a different format and no creature function reads it",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: nothing reads this on the creature path, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "TextureVar",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "utc.md: the string exists in the binary but its only cross-references are the item loader and saver, so it is a real field name on a different format and no creature function reads it",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: nothing reads this on the creature path, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Morale",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: nothing reads this on the creature path, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "MoraleRecovery",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: nothing reads this on the creature path, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "MoraleBreakpoint",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: nothing reads this on the creature path, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "BlindSpot",
                expected_type: GffType::Single,
                life: FieldLife::ReadOnlyDead(
                    "utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: nothing reads this on the creature path, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "MultiplierSet",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: nothing reads this on the creature path, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "NoPermDeath",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: nothing reads this on the creature path, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "IgnoreCrePath",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: nothing reads this on the creature path, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Hologram",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: nothing reads this on the creature path, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "WillNotRender",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: nothing reads this on the creature path, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "LawfulChaotic",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utc.md: nothing reads this on the creature path, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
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
        assert_eq!(utc.inventory[0].entry_id, 0);
        assert_eq!(utc.inventory[0].resref, "g_w_thermldet01");
        assert!(utc.inventory[0].droppable);
        assert_eq!(utc.inventory[1].entry_id, 1);
        assert_eq!(utc.inventory[1].resref, "g_w_thermldet01");
        assert!(!utc.inventory[1].droppable);
        assert_eq!(utc.inventory[3].resref, "g_w_thermldet02");
        assert_eq!(utc.inventory[3].repos_pos_x, Some(3));
        assert_eq!(utc.inventory[3].repos_pos_y, Some(0));
    }

    #[test]
    fn all_fields_survive_typed_roundtrip() {
        let utc = read_utc_from_bytes(TEST_UTC).expect("fixture must parse");
        let encoded = write_utc_to_vec(&utc).expect("encode must succeed");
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
            entry_id: 4,
            resref: ResRef::new("g_i_progspike01").expect("valid test resref"),
            droppable: true,
            repos_pos_x: Some(4),
            repos_pos_y: Some(0),
        });

        let encoded = write_utc_to_vec(&utc).expect("encode");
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
        assert_eq!(reparsed.inventory[4].entry_id, 4);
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
        let from_utc = write_utc_to_vec(&utc).expect("utc encode");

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
        let schema = Utc::schema();
        let mut labels: Vec<&str> = schema.iter().map(|f| f.label).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in UTC schema");
    }

    #[test]
    fn schema_has_expected_list_children() {
        let schema = Utc::schema();
        let expected: &[(&str, usize)] = &[
            ("ClassList", 4),
            ("FeatList", 1),
            ("SkillList", 1),
            ("SpecAbilityList", 3),
            ("ItemList", 7),
            ("Equip_ItemList", 3),
        ];
        for (label, child_count) in expected {
            let field = schema
                .iter()
                .find(|f| f.label == *label)
                .unwrap_or_else(|| panic!("missing list field {label}"));
            let children = field
                .children
                .unwrap_or_else(|| panic!("{label} should have children"));
            assert_eq!(
                children.len(),
                *child_count,
                "{label} children count mismatch"
            );
        }
    }
}
