//! Creature placements in a GIT.

use rakata_core::ResRef;
use rakata_formats::gff::{get_u16, get_u8, upsert_field};
use rakata_formats::gff_label;
use rakata_formats::{GffLocalizedString, GffModel, GffStruct, GffValue};

use super::item::SavedItem;
use super::GitObjectPlacement;
use crate::shared::ObjectId;
use crate::utc::UtcSkills;

/// The struct id every `SpellsPerDayList` element in a saved creature carries.
///
/// A hand-picked marker of the same family as `0xbead` on a saved roster entry
/// and `0x7f000000` for an invalid object. Named because the declaration and
/// the hand-written codec both need it and nothing else pairs them.
const SAVED_SPELLS_PER_DAY_ELEMENT_ID: i32 = 0x4567;
/// The part of a `creature` entry that is what every creature entry carries, whichever form it takes.
///
/// Both arms flatten it and the list's element is it, so the labels here
/// are one declaration reached from both forms rather than two copies.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct GitCreatureCommon {
    /// X position (`XPosition`).
    #[gff(XPosition, unexamined)]
    pub x_position: f32,
    /// Y position (`YPosition`).
    #[gff(YPosition, unexamined)]
    pub y_position: f32,
    /// Z position (`ZPosition`).
    #[gff(ZPosition, unexamined)]
    pub z_position: f32,
    /// X orientation (`XOrientation`).
    #[gff(XOrientation, unexamined)]
    pub x_orientation: f32,
    /// Y orientation (`YOrientation`).
    #[gff(YOrientation, unexamined)]
    pub y_orientation: f32,
    /// Z orientation (`ZOrientation`).
    /// Z orientation (`ZOrientation`), which only a saved form carries.
    ///
    /// A static placement stores a two-component facing and stops: `XOrientation`
    /// and `YOrientation` are on every install element and this is on none of
    /// them, where every saved creature carries all three. Held as the absence so
    /// writing a static placement back does not give it a third component.
    #[gff(ZOrientation, unexamined, optional = f32)]
    pub z_orientation: Option<f32>,
}

/// A creature instance placed in the area (struct type 4).
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_manual_element]
pub struct GitCreature {
    /// The block both forms carry, which the list declares as its element.
    ///
    /// No `#[gff]`: the arm contributes its parts to the split, and the
    /// element is this block, so declaring it here too would make one label
    /// two declarations. The arm's own codec reads and writes it.
    pub common: GitCreatureCommon,
    /// Template resref (`TemplateResRef`).
    #[gff(TemplateResRef, unexamined)]
    pub template_resref: ResRef,
}

// `ObjectId` is modelled on `SavedCreature` below and deliberately not here,
// which reads as an oversight now that the two forms share a file.
//
// The static creature path never reads the label. The constructor takes the
// placeholder as a bare literal with no lookup against `ObjectId` anywhere in
// that branch, which is the same never-looked-up status as `.utc`'s `Tail`
// and `Wings` rather than a read with a default behind it.
//
// This is creature-specific. Every other object type reads the label once
// before the static-versus-saved branch, so their static forms are genuinely
// read-with-default and keep the field.
//
// The label stays declared in the schema, so a static creature carrying one
// is legitimate content rather than an unrecognized field. Saying it is dead
// *here* and live on the saved form is not something the liveness axis can
// express, since it is one path with two lives, and that gap is recorded with
// the wider schema question rather than worked around.

// =========================================================================
// The saved form
// =========================================================================

// Saved creature snapshots from a save game's module `GIT`.
//
// A module `GIT` inside a save sets `UseTemplates = 0`, so each creature
// element is a full snapshot rather than a placement pointing at a `.utc`.
// See `docs/src/formats/save/index.md` for what that changes.
//
// ## Why this is not built on [`Utc`](crate::utc::Utc)
//
// The two serializations overlap heavily but neither contains the other, and
// the fields they do not share are not a tidy category. A handful are genuine
// authoring metadata that a runtime snapshot has no use for
// (`TemplateResRef`, `PaletteID`, `Comment`). The rest are ordinary character
// data that the save writer either drops or stores differently: a blueprint
// carries both `Portrait` and `PortraitId` while a snapshot carries only
// `PortraitId`; a blueprint's `SaveWill` / `SaveFortitude` are the documented
// dead fields while a snapshot carries computed `WillSaveThrow` /
// `FortSaveThrow` totals plus round-tripping `willbonus` / `fortbonus`
// inputs; `WalkRate` becomes `MovementRate`.
//
// Sharing a "creature core" between the two would therefore draw a line
// through the middle of character data based on which representation the save
// writer happened to pick, which describes no real concept. So the overlapping
// fields are spelled out here as well as in [`Utc`](crate::utc::Utc). The cost
// is duplication; the benefit is that each type writes exactly the field set
// it enumerates, with no hand-maintained list of exceptions.
//
// If you go looking to quantify that overlap, note that "a root-level field of
// [`Utc`](crate::utc::Utc)" is not a well-defined set. Its list helpers handle
// both the list's own label and the labels of the elements inside it, so
// whether `Spell`, `Feat` or `Rank` counts as root or nested depends entirely
// on how you slice the source. Counts derived that way do not reconcile and
// are not worth deriving. The field *names* on either side are exact; the
// arithmetic over them is not, and nothing here depends on it.
//
// ## What is not modelled yet
//
// Progression and inventory are covered: `ClassList`, `FeatList`,
// `SkillList`, `ItemList` and `Equip_ItemList` all read and write.
//
// `ActionList`, `EffectList`, `ExpressionList`, `PerceptionList`, `VarTable`
// and the `CombatInfo` / `CombatRoundData` / `SWVarTable` structs are live
// runtime state whose layouts are only partly audited.
//
// Neither group is read or written here. That follows the projection rule: a
// typed view models what it enumerates and drops the rest, and byte-exact
// preservation stays with the raw [`Gff`](rakata_formats::Gff) tree.

/// A creature as stored inside a save game's module `GIT`.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_manual_element]
pub struct SavedCreature {
    /// The block both forms carry, which the list declares as its element.
    ///
    /// No `#[gff]`: the arm contributes its parts to the split, and the
    /// element is this block, so declaring it here too would make one label
    /// two declarations. The arm's own codec reads and writes it.
    pub common: GitCreatureCommon,
    /// Runtime object id (`ObjectId`).
    #[gff(ObjectId, stamped = ObjectId::INVALID)]
    pub object_id: ObjectId,
    /// AI state (`AIState`).
    #[gff(AIState, unexamined)]
    pub ai_state: i32,
    /// Age (`Age`).
    #[gff(Age, unexamined)]
    pub age: i32,
    /// Ambient animation state (`AmbientAnimState`).
    #[gff(AmbientAnimState, unexamined)]
    pub ambient_anim_state: u8,
    /// Current animation (`Animation`).
    #[gff(Animation, unexamined)]
    pub animation: i32,
    /// Head appearance (`Appearance_Head`).
    #[gff(Appearance_Head, unexamined)]
    pub appearance_head: u8,
    /// Appearance row (`Appearance_Type`).
    #[gff(Appearance_Type, unexamined)]
    pub appearance_type: u16,
    /// Runtime area id the creature belongs to (`AreaId`).
    #[gff(AreaId, unexamined)]
    pub area_id: u32,
    /// Computed armour class (`ArmorClass`). Rebuilt on load from armour
    /// tables, natural AC, the Dexterity modifier, feats and active effects.
    #[gff(ArmorClass, unexamined)]
    pub armor_class: i16,
    /// Corpse body-bag appearance (`BodyBag`).
    #[gff(BodyBag, unexamined)]
    pub body_bag: u8,
    /// Charisma (`Cha`).
    #[gff(Cha, unexamined)]
    pub charisma: u8,
    /// Challenge rating (`ChallengeRating`).
    #[gff(ChallengeRating, unexamined)]
    pub challenge_rating: f32,
    /// Class levels and known powers (`ClassList`).
    #[gff(
        ClassList,
        unexamined,
        list = SavedClass,
        element_id = 2,
        manual_read,
        manual_write
    )]
    pub classes: Vec<SavedClass>,
    /// Hair colour index (`Color_Hair`).
    #[gff(Color_Hair, unexamined)]
    pub color_hair: u8,
    /// Skin colour index (`Color_Skin`).
    #[gff(Color_Skin, unexamined)]
    pub color_skin: u8,
    /// First tattoo colour index (`Color_Tattoo1`).
    #[gff(Color_Tattoo1, unexamined)]
    pub color_tattoo1: u8,
    /// Second tattoo colour index (`Color_Tattoo2`).
    #[gff(Color_Tattoo2, unexamined)]
    pub color_tattoo2: u8,
    /// Player-commandable flag (`Commandable`).
    #[gff(Commandable, unexamined)]
    pub commandable: u8,
    /// Constitution (`Con`).
    #[gff(Con, unexamined)]
    pub constitution: u8,
    /// Dialogue this creature opens (`Conversation`). Not a script hook.
    #[gff(Conversation, unexamined)]
    pub conversation: ResRef,
    /// Spawn-script-fired flag (`CreatnScrptFird`).
    #[gff(CreatnScrptFird, unexamined)]
    pub creation_script_fired: u8,
    /// Creature size row (`CreatureSize`).
    #[gff(CreatureSize, unexamined)]
    pub creature_size: i32,
    /// Current Force pool (`CurrentForce`).
    #[gff(CurrentForce, unexamined)]
    pub current_force: i16,
    /// Live hit points (`CurrentHitPoints`).
    #[gff(CurrentHitPoints, unexamined)]
    pub current_hit_points: i16,
    /// Corpse-selectable flag (`DeadSelectable`).
    #[gff(DeadSelectable, unexamined)]
    pub dead_selectable: u8,
    /// Deity name (`Deity`).
    #[gff(Deity, unexamined)]
    pub deity: String,
    /// Localized description (`Description`).
    #[gff(Description, unexamined)]
    pub description: GffLocalizedString,
    /// Detect mode (`DetectMode`). The loader reads the byte only to step
    /// past it and resets every restored creature to mode 1.
    #[gff(DetectMode, unexamined)]
    pub detect_mode: u8,
    /// Dexterity (`Dex`).
    #[gff(Dex, unexamined)]
    pub dexterity: u8,
    /// Disarmable flag (`Disarmable`).
    #[gff(Disarmable, unexamined)]
    pub disarmable: u8,
    /// Head-duplication flag (`DuplicatingHead`).
    #[gff(DuplicatingHead, unexamined)]
    pub duplicating_head: u8,
    /// Equipped items (`Equip_ItemList`).
    ///
    /// Hand-written both ways because the element's struct id is the equipment
    /// slot: the engine reads it off the header and no label repeats it, so a
    /// generated codec has nowhere to take it from and nothing to put it back.
    #[gff(
        Equip_ItemList,
        unexamined,
        list = SavedItem,
        element_extra = GitObjectPlacement,
        element_id = meaningful,
        manual_read,
        manual_write
    )]
    pub equipment: Vec<SavedItem>,
    /// Accumulated experience (`Experience`).
    #[gff(Experience, unexamined)]
    pub experience: u32,
    /// Faction id indexing the session faction table (`FactionID`).
    #[gff(FactionID, unexamined)]
    pub faction_id: u16,
    /// Feat ids (`FeatList`).
    #[gff(
        FeatList,
        not_a_constant,
        list = SavedFeatEntry,
        element_id = 1,
        manual_read,
        manual_write
    )]
    pub feats: Vec<u16>,
    /// Localized first name (`FirstName`).
    #[gff(FirstName, unexamined)]
    pub first_name: GffLocalizedString,
    /// Live Force points (`ForcePoints`).
    #[gff(ForcePoints, unexamined)]
    pub force_points: i16,
    /// Computed Fortitude save total (`FortSaveThrow`). Rebuilt on load.
    #[gff(FortSaveThrow, unexamined)]
    pub fort_save_throw: i8,
    /// Gender row (`Gender`).
    #[gff(Gender, unexamined)]
    pub gender: u8,
    /// Carried gold (`Gold`). Skipped on load for creatures currently in the
    /// party, whose wealth lives in the shared party pool instead.
    #[gff(Gold, unexamined)]
    pub gold: u32,
    /// Alignment on the light/dark axis (`GoodEvil`). The engine clamps this
    /// to a maximum of 100.
    #[gff(GoodEvil, unexamined)]
    pub good_evil: u8,
    /// Base hit points carried from the template (`HitPoints`).
    #[gff(HitPoints, unexamined)]
    pub hit_points: i16,
    /// Intelligence (`Int`).
    #[gff(Int, unexamined)]
    pub intelligence: u8,
    /// Interruptable flag (`Interruptable`).
    #[gff(Interruptable, unexamined)]
    pub interruptable: u8,
    /// Destroyable flag (`IsDestroyable`).
    #[gff(IsDestroyable, unexamined)]
    pub is_destroyable: u8,
    /// Player-character flag (`IsPC`).
    #[gff(IsPC, unexamined)]
    pub is_pc: u8,
    /// Raiseable flag (`IsRaiseable`).
    #[gff(IsRaiseable, unexamined)]
    pub is_raiseable: u8,
    /// Carried inventory (`ItemList`).
    ///
    /// Every element is struct id `0`, not its index. The two readings agree
    /// on a one-item inventory and most of them hold one item, which is what
    /// kept the wrong one standing; the multi-element lists in the save corpus
    /// are all zero throughout.
    #[gff(ItemList, unexamined, list = SavedItem, element_extra = GitObjectPlacement, element_id = 0)]
    pub inventory: Vec<SavedItem>,
    /// Joining experience (`JoiningXP`). Read only by the fresh-spawn path,
    /// so it resets to zero when a save is continued.
    #[gff(JoiningXP, unexamined)]
    pub joining_xp: i32,
    /// Localized last name (`LastName`).
    #[gff(LastName, unexamined)]
    pub last_name: GffLocalizedString,
    /// Listening flag (`Listening`).
    #[gff(Listening, unexamined)]
    pub listening: u8,
    /// Multiclass level-up bookkeeping (`MClassLevUpIn`). Written on every
    /// save and read by nothing.
    #[gff(MClassLevUpIn, unexamined)]
    pub multiclass_level_up_in: u8,
    /// Computed maximum Force points (`MaxForcePoints`).
    #[gff(MaxForcePoints, unexamined)]
    pub max_force_points: i16,
    /// Computed maximum hit points (`MaxHitPoints`). Rebuilt on load from
    /// class levels and the Constitution modifier, so an edit here does
    /// nothing.
    #[gff(MaxHitPoints, unexamined)]
    pub max_hit_points: i16,
    /// Minimum-one-hit-point flag (`Min1HP`).
    #[gff(Min1HP, unexamined)]
    pub min1_hp: u8,
    /// Movement rate row (`MovementRate`). A blueprint spells this `WalkRate`.
    #[gff(MovementRate, unexamined)]
    pub movement_rate: u8,
    /// Natural armour class (`NaturalAC`).
    #[gff(NaturalAC, unexamined)]
    pub natural_ac: u8,
    /// Orientation-lock flag (`NotReorienting`).
    #[gff(NotReorienting, unexamined)]
    pub not_reorienting: u8,
    /// Party-member disguise flag (`PM_IsDisguised`).
    #[gff(PM_IsDisguised, unexamined)]
    pub is_disguised: u8,
    /// Party-interaction flag (`PartyInteract`).
    #[gff(PartyInteract, unexamined)]
    pub party_interact: u8,
    /// Body-model phenotype (`Phenotype`).
    #[gff(Phenotype, unexamined)]
    pub phenotype: i32,
    /// Plot-protection flag (`Plot`).
    #[gff(Plot, unexamined)]
    pub plot: u8,
    /// Portrait row (`PortraitId`). A snapshot carries only the id; a
    /// blueprint additionally carries a `Portrait` resref.
    #[gff(PortraitId, stamped = 65535)]
    pub portrait_id: u16,
    /// Current-HP mirror (`PregameCurrent`). Written on every save and read
    /// by nothing.
    #[gff(PregameCurrent, unexamined)]
    pub pregame_current: i16,
    /// Race row (`Race`).
    #[gff(Race, unexamined)]
    pub race: u8,
    /// Computed Reflex save total (`RefSaveThrow`). Rebuilt on load.
    #[gff(RefSaveThrow, unexamined)]
    pub ref_save_throw: i8,
    /// On-attacked script (`ScriptAttacked`).
    #[gff(ScriptAttacked, unexamined)]
    pub on_attacked: ResRef,
    /// On-damaged script (`ScriptDamaged`).
    #[gff(ScriptDamaged, unexamined)]
    pub on_damaged: ResRef,
    /// On-death script (`ScriptDeath`).
    #[gff(ScriptDeath, unexamined)]
    pub on_death: ResRef,
    /// On-dialogue script (`ScriptDialogue`).
    #[gff(ScriptDialogue, unexamined)]
    pub on_dialog: ResRef,
    /// On-disturbed script (`ScriptDisturbed`).
    #[gff(ScriptDisturbed, unexamined)]
    pub on_disturbed: ResRef,
    /// On-end-dialog script (`ScriptEndDialogu`).
    #[gff(ScriptEndDialogu, unexamined)]
    pub on_end_dialog: ResRef,
    /// On-end-round script (`ScriptEndRound`).
    #[gff(ScriptEndRound, unexamined)]
    pub on_end_round: ResRef,
    /// On-heartbeat script (`ScriptHeartbeat`).
    #[gff(ScriptHeartbeat, unexamined)]
    pub on_heartbeat: ResRef,
    /// On-blocked script (`ScriptOnBlocked`).
    #[gff(ScriptOnBlocked, unexamined)]
    pub on_blocked: ResRef,
    /// On-notice script (`ScriptOnNotice`).
    #[gff(ScriptOnNotice, unexamined)]
    pub on_notice: ResRef,
    /// On-rested script (`ScriptRested`).
    #[gff(ScriptRested, unexamined)]
    pub on_rested: ResRef,
    /// On-spawn script (`ScriptSpawn`).
    #[gff(ScriptSpawn, unexamined)]
    pub on_spawn: ResRef,
    /// On-spell-at script (`ScriptSpellAt`).
    #[gff(ScriptSpellAt, unexamined)]
    pub on_spell: ResRef,
    /// On-user-defined script (`ScriptUserDefine`).
    #[gff(ScriptUserDefine, unexamined)]
    pub on_user_defined: ResRef,
    /// Skill ranks (`SkillList`), in the fixed order the engine stores them.
    ///
    /// The order is the meaning: index zero is computer use and index seven is
    /// treat injury, with no label naming which skill an element is. The
    /// element's struct id carries nothing and is zero throughout.
    #[gff(
        SkillList,
        unexamined,
        list = SavedSkillRank,
        element_id = 0,
        manual_read,
        manual_write
    )]
    pub skills: UtcSkills,
    /// Unspent skill points (`SkillPoints`).
    #[gff(SkillPoints, unexamined)]
    pub skill_points: u16,
    /// Sound-set row (`SoundSetFile`).
    #[gff(SoundSetFile, unexamined)]
    pub sound_set_file: u16,
    /// Starting package row (`StartingPackage`).
    #[gff(StartingPackage, unexamined)]
    pub starting_package: u8,
    /// Stealth mode (`StealthMode`).
    #[gff(StealthMode, unexamined)]
    pub stealth_mode: u8,
    /// Strength (`Str`).
    #[gff(Str, unexamined)]
    pub strength: u8,
    /// Subrace name (`Subrace`).
    #[gff(Subrace, unexamined)]
    pub subrace: String,
    /// Subrace row (`SubraceIndex`).
    #[gff(SubraceIndex, unexamined)]
    pub subrace_index: u8,
    /// Object tag (`Tag`).
    #[gff(Tag, unexamined)]
    pub tag: String,
    /// Tail appearance (`Tail`). Hardcoded to zero on read; written anyway.
    #[gff(Tail, unexamined)]
    pub tail: u8,
    /// Backup-head flag (`UseBackupHead`).
    #[gff(UseBackupHead, unexamined)]
    pub use_backup_head: u8,
    /// Computed Will save total (`WillSaveThrow`). Rebuilt on load.
    #[gff(WillSaveThrow, unexamined)]
    pub will_save_throw: i8,
    /// Wing appearance (`Wings`). Hardcoded to zero on read; written anyway.
    #[gff(Wings, unexamined)]
    pub wings: u8,
    /// Wisdom (`Wis`).
    #[gff(Wis, unexamined)]
    pub wisdom: u8,
    /// Permanent Fortitude bonus (`fortbonus`). Read back on load.
    #[gff(fortbonus, unexamined)]
    pub fort_bonus: i16,
    /// Permanent Reflex bonus (`refbonus`). Unlike the total above, this is
    /// an input the engine reads back.
    #[gff(refbonus, unexamined)]
    pub ref_bonus: i16,
    /// Permanent Will bonus (`willbonus`). Read back on load.
    #[gff(willbonus, unexamined)]
    pub will_bonus: i16,
}

/// One `FeatList` element of a saved creature.
///
/// Not shared with UTC's, which declares the same label `required`; a saved
/// creature's does not, so the two are different facts at different paths.
#[derive(Debug, Clone, PartialEq, Eq, GffModel)]
pub struct SavedFeatEntry {
    #[gff(Feat, unexamined)]
    feat: u16,
}

/// One `SkillList` element of a saved creature, parting from UTC's for the
/// same reason as the feat entry.
#[derive(Debug, Clone, PartialEq, Eq, GffModel)]
pub struct SavedSkillRank {
    #[gff(Rank, unexamined)]
    rank: u8,
}

/// One entry of a saved creature's `ClassList`.
///
/// Not shared with [`UtcClass`](crate::utc::Utc): the four labels both carry
/// agree on every audited axis, but a saved creature declares
/// `SpellsPerDayList`'s own element where a UTC models nothing behind it, so
/// the sets differ and the types stay apart.
#[derive(Debug, Clone, PartialEq, Eq, GffModel)]
pub struct SavedClass {
    /// Class row (`Class`).
    #[gff(Class, unexamined)]
    pub class_id: i32,
    /// Level in this class (`ClassLevel`).
    #[gff(ClassLevel, unexamined)]
    pub class_level: i16,
    /// Known power ids from `KnownList0` (`Spell`).
    #[gff(
        KnownList0,
        not_a_constant,
        list = SavedKnownPower,
        element_id = 3,
        manual_read,
        manual_write
    )]
    pub powers: Vec<u16>,
    /// Remaining casts per level from `SpellsPerDayList` (`NumSpellsLeft`).
    ///
    /// Every element carries `0x4567`, a hand-picked marker rather than an
    /// index, a count or anything derived from the element. What the engine
    /// does with it is unexamined; what it writes is not in doubt.
    #[gff(
        SpellsPerDayList,
        not_a_constant,
        list = SavedSpellsPerDay,
        element_id = 0x4567,
        manual_read,
        manual_write
    )]
    pub spells_per_day: Vec<u8>,
}

/// One `KnownList0` element, declared only to give the entry its schema.
#[derive(Debug, Clone, PartialEq, Eq, GffModel)]
pub struct SavedKnownPower {
    #[gff(Spell, unexamined)]
    spell: u16,
}

/// One `SpellsPerDayList` element, declared only to give the entry its schema.
#[derive(Debug, Clone, PartialEq, Eq, GffModel)]
pub struct SavedSpellsPerDay {
    #[gff(NumSpellsLeft, unexamined)]
    num_spells_left: u8,
}

/// Maps each element of a list field through `build`, or yields nothing when
/// the field is absent or not a list.
impl SavedCreature {
    /// Reads one saved creature.
    ///
    /// Three lists the model unwraps rather than mirrors, which is why the
    /// derive supplies neither element half: the skills are a fixed-size
    /// positional array by name, and the feats and the per-class power lists
    /// are one-field elements the model holds as bare ids.
    pub fn read_element(structure: &GffStruct) -> Self {
        Self {
            common: GitCreatureCommon::read_declared(structure),
            equipment: read_equipment(structure),
            classes: read_list(structure, "ClassList", SavedClass::read_class),
            feats: read_list(structure, "FeatList", |e| get_u16(e, "Feat").unwrap_or(0)),
            skills: read_skills(structure),
            ..Self::read_declared(structure)
        }
    }

    /// Writes one saved creature.
    pub fn write_element(&self, structure: &mut GffStruct) {
        self.write_declared(structure);
        self.common.write_declared(structure);
        upsert_field(
            structure,
            gff_label!("ClassList"),
            GffValue::List(self.classes.iter().map(SavedClass::write_class).collect()),
        );
        upsert_field(
            structure,
            gff_label!("FeatList"),
            GffValue::List(
                self.feats
                    .iter()
                    .map(|feat| {
                        let mut e = GffStruct::new(1);
                        upsert_field(&mut e, gff_label!("Feat"), GffValue::UInt16(*feat));
                        e
                    })
                    .collect(),
            ),
        );
        upsert_field(
            structure,
            gff_label!("SkillList"),
            GffValue::List(write_skills(&self.skills)),
        );
        // The struct id is the slot the engine equips into, so it comes off
        // the entry rather than off a counter or a constant.
        upsert_field(
            structure,
            gff_label!("Equip_ItemList"),
            GffValue::List(
                self.equipment
                    .iter()
                    .map(|item| {
                        let mut element = GffStruct::new(item.slot_id);
                        item.write_element(&mut element);
                        element
                    })
                    .collect(),
            ),
        );
    }
}

/// Reads `Equip_ItemList`, keeping each element's slot off its struct id.
fn read_equipment(structure: &GffStruct) -> Vec<SavedItem> {
    let Some(GffValue::List(items)) = structure.field("Equip_ItemList") else {
        return Vec::new();
    };
    items
        .iter()
        .map(|element| SavedItem {
            slot_id: element.struct_id,
            ..SavedItem::read_element(element)
        })
        .collect()
}

impl SavedClass {
    /// Reads one `ClassList` element, with its two unwrapped lists.
    fn read_class(structure: &GffStruct) -> Self {
        Self {
            powers: read_list(structure, "KnownList0", |e| {
                get_u16(e, "Spell").unwrap_or(0)
            }),
            spells_per_day: read_list(structure, "SpellsPerDayList", |e| {
                get_u8(e, "NumSpellsLeft").unwrap_or(0)
            }),
            ..Self::read_declared(structure)
        }
    }

    /// Writes one `ClassList` element.
    fn write_class(&self) -> GffStruct {
        let mut element = GffStruct::new(2);
        self.write_declared(&mut element);
        upsert_field(
            &mut element,
            gff_label!("KnownList0"),
            GffValue::List(
                self.powers
                    .iter()
                    .map(|spell| {
                        let mut e = GffStruct::new(3);
                        upsert_field(&mut e, gff_label!("Spell"), GffValue::UInt16(*spell));
                        e
                    })
                    .collect(),
            ),
        );
        upsert_field(
            &mut element,
            gff_label!("SpellsPerDayList"),
            GffValue::List(
                self.spells_per_day
                    .iter()
                    .map(|left| {
                        // The marker the declaration names, not zero. This is
                        // hand-written, so nothing but the guard pairs the two.
                        let mut e = GffStruct::new(SAVED_SPELLS_PER_DAY_ELEMENT_ID);
                        upsert_field(&mut e, gff_label!("NumSpellsLeft"), GffValue::UInt8(*left));
                        e
                    })
                    .collect(),
            ),
        );
        element
    }
}

fn read_list<T>(structure: &GffStruct, label: &str, build: impl Fn(&GffStruct) -> T) -> Vec<T> {
    match structure.field(label) {
        Some(GffValue::List(entries)) => entries.iter().map(build).collect(),
        _ => Vec::new(),
    }
}

/// Reads `SkillList`, which the engine stores positionally: one `Rank` per
/// skill row, in `skills.2da` order.
fn read_skills(structure: &GffStruct) -> UtcSkills {
    let ranks = read_list(structure, "SkillList", |e| get_u8(e, "Rank").unwrap_or(0));
    let at = |index: usize| ranks.get(index).copied().unwrap_or(0);
    UtcSkills {
        computer_use: at(0),
        demolitions: at(1),
        stealth: at(2),
        awareness: at(3),
        persuade: at(4),
        repair: at(5),
        security: at(6),
        treat_injury: at(7),
    }
}

/// Writes the eight skill ranks back in engine order.
fn write_skills(skills: &UtcSkills) -> Vec<GffStruct> {
    [
        skills.computer_use,
        skills.demolitions,
        skills.stealth,
        skills.awareness,
        skills.persuade,
        skills.repair,
        skills.security,
        skills.treat_injury,
    ]
    .iter()
    .map(|rank| {
        // Position carries the meaning and the struct id does not: every
        // element of every skill list in the save corpus is `0`, which is what
        // the declaration says and what this used to contradict by numbering
        // the elements as it walked them.
        let mut e = GffStruct::new(0);
        upsert_field(&mut e, gff_label!("Rank"), GffValue::UInt8(*rank));
        e
    })
    .collect()
}

impl GitCreature {
    /// Reads one element, with the block the list declares as its element.
    pub fn read_element(structure: &GffStruct) -> Self {
        Self {
            common: GitCreatureCommon::read_declared(structure),
            ..Self::read_declared(structure)
        }
    }

    /// Writes one element, the common block included.
    pub fn write_element(&self, structure: &mut GffStruct) {
        self.write_declared(structure);
        self.common.write_declared(structure);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One value written into an element struct carrying the list's own id.
    macro_rules! written {
        ($value:expr, $id:expr) => {{
            let mut element = GffStruct::new($id);
            $value.write_element(&mut element);
            element
        }};
    }

    #[test]
    fn round_trips_through_a_gff_struct() {
        let creature = SavedCreature {
            tag: "bastila".to_string(),
            current_hit_points: 42,
            gold: 1250,
            good_evil: 75,
            ref_bonus: -3,
            on_death: ResRef::new("k_hen_death").expect("valid resref"),
            conversation: ResRef::new("k_hen_dlg").expect("valid resref"),
            ..SavedCreature::default()
        };

        let parsed = SavedCreature::read_element(&written!(creature, 0));

        assert_eq!(parsed, creature);
    }

    #[test]
    fn an_absent_field_falls_back_to_the_engine_default() {
        // A UseTemplates = 0 element that omits a field gets the engine's
        // hardcoded default, not a blueprint value.
        let empty = SavedCreature::read_element(&GffStruct::new(0));

        assert_eq!(empty.current_hit_points, 0);
        assert_eq!(empty.gold, 0);
        assert!(empty.tag.is_empty());
    }

    #[test]
    fn progression_lists_round_trip() {
        let creature = SavedCreature {
            classes: vec![SavedClass {
                class_id: 3,
                class_level: 7,
                powers: vec![10, 22, 41],
                spells_per_day: vec![0, 2, 1],
            }],
            feats: vec![1, 5, 9, 44],
            skills: UtcSkills {
                stealth: 6,
                treat_injury: 12,
                ..UtcSkills::default()
            },
            ..SavedCreature::default()
        };

        let parsed = SavedCreature::read_element(&written!(creature, 0));

        assert_eq!(parsed.classes, creature.classes);
        assert_eq!(parsed.feats, creature.feats);
        assert_eq!(parsed.skills, creature.skills);
    }

    #[test]
    fn skill_ranks_keep_their_engine_order() {
        // SkillList is positional: rank N belongs to skills.2da row N.
        let mut creature = SavedCreature::default();
        creature.skills.computer_use = 1;
        creature.skills.persuade = 4;

        let written = written!(creature, 0);
        let GffValue::List(entries) = written.field("SkillList").expect("written") else {
            panic!("SkillList should be a list");
        };

        assert_eq!(entries.len(), 8);
        assert_eq!(get_u8(&entries[0], "Rank"), Some(1));
        assert_eq!(get_u8(&entries[4], "Rank"), Some(4));
    }

    #[test]
    fn a_class_without_powers_still_round_trips() {
        let creature = SavedCreature {
            classes: vec![SavedClass {
                class_id: 1,
                class_level: 2,
                ..SavedClass::default()
            }],
            ..SavedCreature::default()
        };

        let parsed = SavedCreature::read_element(&written!(creature, 0));

        assert_eq!(parsed.classes[0].class_id, 1);
        assert!(parsed.classes[0].powers.is_empty());
        assert!(parsed.classes[0].spells_per_day.is_empty());
    }

    #[test]
    fn a_default_snapshot_writes_every_script_hook() {
        // The positional Vec this replaced wrote nothing by default and
        // truncated silently if it were short.
        let written = written!(SavedCreature::default(), 0);

        for label in [
            "ScriptAttacked",
            "ScriptDamaged",
            "ScriptDeath",
            "ScriptDialogue",
            "ScriptDisturbed",
            "ScriptEndDialogu",
            "ScriptEndRound",
            "ScriptHeartbeat",
            "ScriptOnBlocked",
            "ScriptOnNotice",
            "ScriptRested",
            "ScriptSpawn",
            "ScriptSpellAt",
            "ScriptUserDefine",
            "Conversation",
        ] {
            assert!(written.field(label).is_some(), "{label} was not written");
        }
    }

    #[test]
    fn negative_save_bonuses_survive() {
        // refbonus / willbonus / fortbonus are signed inputs the engine reads
        // back, unlike the computed totals beside them.
        let creature = SavedCreature {
            ref_bonus: -5,
            will_bonus: -1,
            fort_save_throw: -2,
            ..SavedCreature::default()
        };

        let parsed = SavedCreature::read_element(&written!(creature, 0));

        assert_eq!(parsed.ref_bonus, -5);
        assert_eq!(parsed.will_bonus, -1);
        assert_eq!(parsed.fort_save_throw, -2);
    }
    /// The slot is the element's struct id and appears in no field, so a codec
    /// that loses it moves every item and nothing in the file says so. Several
    /// slots at once: a single-item list cannot tell a preserved id from a
    /// constant.
    #[test]
    fn equipment_slots_survive_a_round_trip() {
        const SLOTS: [i32; 4] = [1, 16, 1024, 131_072];

        let mut source = GffStruct::new(4);
        upsert_field(
            &mut source,
            gff_label!("Equip_ItemList"),
            GffValue::List(
                SLOTS
                    .iter()
                    .enumerate()
                    .map(|(at, slot)| {
                        let mut element = GffStruct::new(*slot);
                        upsert_field(
                            &mut element,
                            gff_label!("BaseItem"),
                            GffValue::Int32(i32::try_from(at).expect("small")),
                        );
                        element
                    })
                    .collect(),
            ),
        );

        let creature = SavedCreature::read_element(&source);
        let read: Vec<i32> = creature.equipment.iter().map(|item| item.slot_id).collect();
        assert_eq!(
            read, SLOTS,
            "the slots did not come off the element headers"
        );

        let mut written = GffStruct::new(4);
        creature.write_element(&mut written);
        let Some(GffValue::List(elements)) = written.field("Equip_ItemList") else {
            panic!("the equipment list is written back");
        };
        let back: Vec<i32> = elements.iter().map(|element| element.struct_id).collect();
        assert_eq!(back, SLOTS, "the slots did not survive the write");

        // The items stayed with their slots rather than merely the ids being
        // reproduced in order.
        let reread = SavedCreature::read_element(&written);
        assert_eq!(reread.equipment, creature.equipment);
    }
}
