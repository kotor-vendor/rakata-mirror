//! Saved creature snapshots from a save game's module `GIT`.
//!
//! A module `GIT` inside a save sets `UseTemplates = 0`, which makes each
//! creature element a full self-contained snapshot rather than a placement
//! that points at a `.utc` blueprint. There is no `TemplateResRef` to follow
//! and no blueprint load: every field the engine needs is on the element, and
//! a field that is missing falls back to the engine's hardcoded default rather
//! than to a template value.
//!
//! ## Why this is not built on [`Utc`](crate::utc::Utc)
//!
//! The two serializations overlap heavily but neither contains the other, and
//! the fields they do not share are not a tidy category. A handful are genuine
//! authoring metadata that a runtime snapshot has no use for
//! (`TemplateResRef`, `PaletteID`, `Comment`). The rest are ordinary character
//! data that the save writer either drops or stores differently: a blueprint
//! carries both `Portrait` and `PortraitId` while a snapshot carries only
//! `PortraitId`; a blueprint's `SaveWill` / `SaveFortitude` are the documented
//! dead fields while a snapshot carries computed `WillSaveThrow` /
//! `FortSaveThrow` totals plus round-tripping `willbonus` / `fortbonus`
//! inputs; `WalkRate` becomes `MovementRate`.
//!
//! Sharing a "creature core" between the two would therefore draw a line
//! through the middle of character data based on which representation the save
//! writer happened to pick, which describes no real concept. So the overlapping
//! fields are spelled out here as well as in [`Utc`](crate::utc::Utc). The cost
//! is duplication; the benefit is that each type writes exactly the field set
//! it enumerates, with no hand-maintained list of exceptions.
//!
//! ## Deferred: the runtime blocks
//!
//! A real snapshot also carries ten lists and three nested structs. Five of the
//! lists (`ClassList`, `FeatList`, `SkillList`, `ItemList`, `Equip_ItemList`)
//! describe progression and inventory. The remainder (`ActionList`,
//! `EffectList`, `ExpressionList`, `PerceptionList`, `VarTable`, and the
//! `CombatInfo` / `CombatRoundData` / `SWVarTable` structs) are live runtime
//! state whose layouts are only partly audited.
//!
//! None of them are modelled yet, so this type does not read or write them.
//! That follows the projection rule: a typed view models what it enumerates
//! and drops the rest, and byte-exact preservation stays with the raw
//! [`Gff`](rakata_formats::Gff) tree.

use crate::gff_helpers::{
    get_f32, get_i16, get_i32, get_i8, get_locstring, get_resref, get_string, get_u16, get_u32,
    get_u8, upsert_field,
};
use rakata_core::{ResRef, StrRef};
use rakata_formats::{GffLocalizedString, GffStruct, GffValue};

/// The engine's script-hook field labels, in the order the audit lists them.
///
/// [`SavedCreature::scripts`] is indexed by position in this list, so the two
/// are read together. [`SavedCreature::script`] does the lookup by label.
pub const SCRIPT_LABELS: [&str; 15] = [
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
];

/// A creature as stored inside a save game's module `GIT`.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedCreature {
    // --- Identity ---
    /// Object tag (`Tag`).
    pub tag: String,
    /// Localized first name (`FirstName`).
    pub first_name: GffLocalizedString,
    /// Localized last name (`LastName`).
    pub last_name: GffLocalizedString,
    /// Localized description (`Description`).
    pub description: GffLocalizedString,
    /// Runtime object id (`ObjectId`).
    pub object_id: u32,
    /// Runtime area id the creature belongs to (`AreaId`).
    pub area_id: u32,

    // --- Placement ---
    /// World X position (`XPosition`).
    pub x_position: f32,
    /// World Y position (`YPosition`).
    pub y_position: f32,
    /// World Z position (`ZPosition`).
    pub z_position: f32,
    /// Facing X component (`XOrientation`).
    pub x_orientation: f32,
    /// Facing Y component (`YOrientation`).
    pub y_orientation: f32,
    /// Facing Z component (`ZOrientation`).
    pub z_orientation: f32,

    // --- Appearance ---
    /// Appearance row (`Appearance_Type`).
    pub appearance_type: u16,
    /// Head appearance (`Appearance_Head`).
    pub appearance_head: u8,
    /// Portrait row (`PortraitId`). A snapshot carries only the id; a
    /// blueprint additionally carries a `Portrait` resref.
    pub portrait_id: u16,
    /// Body-model phenotype (`Phenotype`).
    pub phenotype: i32,
    /// Skin colour index (`Color_Skin`).
    pub color_skin: u8,
    /// Hair colour index (`Color_Hair`).
    pub color_hair: u8,
    /// First tattoo colour index (`Color_Tattoo1`).
    pub color_tattoo1: u8,
    /// Second tattoo colour index (`Color_Tattoo2`).
    pub color_tattoo2: u8,
    /// Head-duplication flag (`DuplicatingHead`).
    pub duplicating_head: u8,
    /// Backup-head flag (`UseBackupHead`).
    pub use_backup_head: u8,
    /// Party-member disguise flag (`PM_IsDisguised`).
    pub is_disguised: u8,
    /// Corpse body-bag appearance (`BodyBag`).
    pub body_bag: u8,

    // --- Abilities ---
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

    // --- Vitals ---
    /// Live hit points (`CurrentHitPoints`).
    pub current_hit_points: i16,
    /// Base hit points carried from the template (`HitPoints`).
    pub hit_points: i16,
    /// Computed maximum hit points (`MaxHitPoints`). Rebuilt on load from
    /// class levels and the Constitution modifier, so an edit here does
    /// nothing.
    pub max_hit_points: i16,
    /// Current-HP mirror (`PregameCurrent`). Written on every save and read
    /// by nothing.
    pub pregame_current: i16,
    /// Live Force points (`ForcePoints`).
    pub force_points: i16,
    /// Current Force pool (`CurrentForce`).
    pub current_force: i16,
    /// Computed maximum Force points (`MaxForcePoints`).
    pub max_force_points: i16,

    // --- Computed combat totals ---
    /// Computed armour class (`ArmorClass`). Rebuilt on load from armour
    /// tables, natural AC, the Dexterity modifier, feats and active effects.
    pub armor_class: i16,
    /// Computed Reflex save total (`RefSaveThrow`). Rebuilt on load.
    pub ref_save_throw: i8,
    /// Computed Will save total (`WillSaveThrow`). Rebuilt on load.
    pub will_save_throw: i8,
    /// Computed Fortitude save total (`FortSaveThrow`). Rebuilt on load.
    pub fort_save_throw: i8,
    /// Permanent Reflex bonus (`refbonus`). Unlike the total above, this is
    /// an input the engine reads back.
    pub ref_bonus: i16,
    /// Permanent Will bonus (`willbonus`). Read back on load.
    pub will_bonus: i16,
    /// Permanent Fortitude bonus (`fortbonus`). Read back on load.
    pub fort_bonus: i16,
    /// Natural armour class (`NaturalAC`).
    pub natural_ac: u8,

    // --- Progression ---
    /// Accumulated experience (`Experience`).
    pub experience: u32,
    /// Carried gold (`Gold`). Skipped on load for creatures currently in the
    /// party, whose wealth lives in the shared party pool instead.
    pub gold: u32,
    /// Unspent skill points (`SkillPoints`).
    pub skill_points: u16,
    /// Multiclass level-up bookkeeping (`MClassLevUpIn`). Written on every
    /// save and read by nothing.
    pub multiclass_level_up_in: u8,
    /// Joining experience (`JoiningXP`). Read only by the fresh-spawn path,
    /// so it resets to zero when a save is continued.
    pub joining_xp: i32,
    /// Starting package row (`StartingPackage`).
    pub starting_package: u8,
    /// Challenge rating (`ChallengeRating`).
    pub challenge_rating: f32,
    /// Age (`Age`).
    pub age: i32,

    // --- Identity tables ---
    /// Race row (`Race`).
    pub race: u8,
    /// Subrace name (`Subrace`).
    pub subrace: String,
    /// Subrace row (`SubraceIndex`).
    pub subrace_index: u8,
    /// Deity name (`Deity`).
    pub deity: String,
    /// Gender row (`Gender`).
    pub gender: u8,
    /// Alignment on the light/dark axis (`GoodEvil`). The engine clamps this
    /// to a maximum of 100.
    pub good_evil: u8,
    /// Faction id indexing the session faction table (`FactionID`).
    pub faction_id: u16,
    /// Sound-set row (`SoundSetFile`).
    pub sound_set_file: u16,

    // --- Runtime behaviour ---
    /// AI state (`AIState`).
    pub ai_state: i32,
    /// Orientation-lock flag (`NotReorienting`).
    pub not_reorienting: u8,
    /// Detect mode (`DetectMode`). The loader reads the byte only to step
    /// past it and resets every restored creature to mode 1.
    pub detect_mode: u8,
    /// Stealth mode (`StealthMode`).
    pub stealth_mode: u8,
    /// Player-commandable flag (`Commandable`).
    pub commandable: u8,
    /// Listening flag (`Listening`).
    pub listening: u8,
    /// Party-interaction flag (`PartyInteract`).
    pub party_interact: u8,
    /// Plot-protection flag (`Plot`).
    pub plot: u8,
    /// Minimum-one-hit-point flag (`Min1HP`).
    pub min1_hp: u8,
    /// Interruptable flag (`Interruptable`).
    pub interruptable: u8,
    /// Disarmable flag (`Disarmable`).
    pub disarmable: u8,
    /// Destroyable flag (`IsDestroyable`).
    pub is_destroyable: u8,
    /// Raiseable flag (`IsRaiseable`).
    pub is_raiseable: u8,
    /// Corpse-selectable flag (`DeadSelectable`).
    pub dead_selectable: u8,
    /// Player-character flag (`IsPC`).
    pub is_pc: u8,
    /// Spawn-script-fired flag (`CreatnScrptFird`).
    pub creation_script_fired: u8,
    /// Ambient animation state (`AmbientAnimState`).
    pub ambient_anim_state: u8,
    /// Current animation (`Animation`).
    pub animation: i32,
    /// Creature size row (`CreatureSize`).
    pub creature_size: i32,
    /// Movement rate row (`MovementRate`). A blueprint spells this `WalkRate`.
    pub movement_rate: u8,

    // --- Legacy ---
    /// Tail appearance (`Tail`). Hardcoded to zero on read; written anyway.
    pub tail: u8,
    /// Wing appearance (`Wings`). Hardcoded to zero on read; written anyway.
    pub wings: u8,

    // --- Scripts ---
    /// Script hooks and the conversation resref, keyed by their GFF labels in
    /// [`SCRIPT_LABELS`] order.
    pub scripts: Vec<ResRef>,
}

impl Default for SavedCreature {
    fn default() -> Self {
        Self {
            tag: String::new(),
            first_name: GffLocalizedString::new(StrRef::invalid()),
            last_name: GffLocalizedString::new(StrRef::invalid()),
            description: GffLocalizedString::new(StrRef::invalid()),
            object_id: 0,
            area_id: 0,
            x_position: 0.0,
            y_position: 0.0,
            z_position: 0.0,
            x_orientation: 0.0,
            y_orientation: 0.0,
            z_orientation: 0.0,
            appearance_type: 0,
            appearance_head: 0,
            portrait_id: 0,
            phenotype: 0,
            color_skin: 0,
            color_hair: 0,
            color_tattoo1: 0,
            color_tattoo2: 0,
            duplicating_head: 0,
            use_backup_head: 0,
            is_disguised: 0,
            body_bag: 0,
            strength: 0,
            dexterity: 0,
            constitution: 0,
            intelligence: 0,
            wisdom: 0,
            charisma: 0,
            current_hit_points: 0,
            hit_points: 0,
            max_hit_points: 0,
            pregame_current: 0,
            force_points: 0,
            current_force: 0,
            max_force_points: 0,
            armor_class: 0,
            ref_save_throw: 0,
            will_save_throw: 0,
            fort_save_throw: 0,
            ref_bonus: 0,
            will_bonus: 0,
            fort_bonus: 0,
            natural_ac: 0,
            experience: 0,
            gold: 0,
            skill_points: 0,
            multiclass_level_up_in: 0,
            joining_xp: 0,
            starting_package: 0,
            challenge_rating: 0.0,
            age: 0,
            race: 0,
            subrace: String::new(),
            subrace_index: 0,
            deity: String::new(),
            gender: 0,
            good_evil: 0,
            faction_id: 0,
            sound_set_file: 0,
            ai_state: 0,
            not_reorienting: 0,
            detect_mode: 0,
            stealth_mode: 0,
            commandable: 0,
            listening: 0,
            party_interact: 0,
            plot: 0,
            min1_hp: 0,
            interruptable: 0,
            disarmable: 0,
            is_destroyable: 0,
            is_raiseable: 0,
            dead_selectable: 0,
            is_pc: 0,
            creation_script_fired: 0,
            ambient_anim_state: 0,
            animation: 0,
            creature_size: 0,
            movement_rate: 0,
            tail: 0,
            wings: 0,
            scripts: Vec::new(),
        }
    }
}

impl SavedCreature {
    /// Creates an empty snapshot.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the script hook stored under `label`, when this type models it.
    pub fn script(&self, label: &str) -> Option<ResRef> {
        SCRIPT_LABELS
            .iter()
            .position(|candidate| *candidate == label)
            .and_then(|index| self.scripts.get(index).copied())
    }

    /// Reads a snapshot from one `Creature List` element.
    ///
    /// Every field is optional: a `UseTemplates = 0` element that omits one
    /// resolves to the engine's hardcoded default, which is what the
    /// per-field fallbacks here reproduce.
    pub fn from_struct(structure: &GffStruct) -> Self {
        Self {
            tag: get_string(structure, "Tag").unwrap_or_default(),
            first_name: locstring(structure, "FirstName"),
            last_name: locstring(structure, "LastName"),
            description: locstring(structure, "Description"),
            object_id: get_u32(structure, "ObjectId").unwrap_or(0),
            area_id: get_u32(structure, "AreaId").unwrap_or(0),

            x_position: get_f32(structure, "XPosition").unwrap_or(0.0),
            y_position: get_f32(structure, "YPosition").unwrap_or(0.0),
            z_position: get_f32(structure, "ZPosition").unwrap_or(0.0),
            x_orientation: get_f32(structure, "XOrientation").unwrap_or(0.0),
            y_orientation: get_f32(structure, "YOrientation").unwrap_or(0.0),
            z_orientation: get_f32(structure, "ZOrientation").unwrap_or(0.0),

            appearance_type: get_u16(structure, "Appearance_Type").unwrap_or(0),
            appearance_head: get_u8(structure, "Appearance_Head").unwrap_or(0),
            portrait_id: get_u16(structure, "PortraitId").unwrap_or(0),
            phenotype: get_i32(structure, "Phenotype").unwrap_or(0),
            color_skin: get_u8(structure, "Color_Skin").unwrap_or(0),
            color_hair: get_u8(structure, "Color_Hair").unwrap_or(0),
            color_tattoo1: get_u8(structure, "Color_Tattoo1").unwrap_or(0),
            color_tattoo2: get_u8(structure, "Color_Tattoo2").unwrap_or(0),
            duplicating_head: get_u8(structure, "DuplicatingHead").unwrap_or(0),
            use_backup_head: get_u8(structure, "UseBackupHead").unwrap_or(0),
            is_disguised: get_u8(structure, "PM_IsDisguised").unwrap_or(0),
            body_bag: get_u8(structure, "BodyBag").unwrap_or(0),

            strength: get_u8(structure, "Str").unwrap_or(0),
            dexterity: get_u8(structure, "Dex").unwrap_or(0),
            constitution: get_u8(structure, "Con").unwrap_or(0),
            intelligence: get_u8(structure, "Int").unwrap_or(0),
            wisdom: get_u8(structure, "Wis").unwrap_or(0),
            charisma: get_u8(structure, "Cha").unwrap_or(0),

            current_hit_points: get_i16(structure, "CurrentHitPoints").unwrap_or(0),
            hit_points: get_i16(structure, "HitPoints").unwrap_or(0),
            max_hit_points: get_i16(structure, "MaxHitPoints").unwrap_or(0),
            pregame_current: get_i16(structure, "PregameCurrent").unwrap_or(0),
            force_points: get_i16(structure, "ForcePoints").unwrap_or(0),
            current_force: get_i16(structure, "CurrentForce").unwrap_or(0),
            max_force_points: get_i16(structure, "MaxForcePoints").unwrap_or(0),

            armor_class: get_i16(structure, "ArmorClass").unwrap_or(0),
            ref_save_throw: get_i8(structure, "RefSaveThrow").unwrap_or(0),
            will_save_throw: get_i8(structure, "WillSaveThrow").unwrap_or(0),
            fort_save_throw: get_i8(structure, "FortSaveThrow").unwrap_or(0),
            ref_bonus: get_i16(structure, "refbonus").unwrap_or(0),
            will_bonus: get_i16(structure, "willbonus").unwrap_or(0),
            fort_bonus: get_i16(structure, "fortbonus").unwrap_or(0),
            natural_ac: get_u8(structure, "NaturalAC").unwrap_or(0),

            experience: get_u32(structure, "Experience").unwrap_or(0),
            gold: get_u32(structure, "Gold").unwrap_or(0),
            skill_points: get_u16(structure, "SkillPoints").unwrap_or(0),
            multiclass_level_up_in: get_u8(structure, "MClassLevUpIn").unwrap_or(0),
            joining_xp: get_i32(structure, "JoiningXP").unwrap_or(0),
            starting_package: get_u8(structure, "StartingPackage").unwrap_or(0),
            challenge_rating: get_f32(structure, "ChallengeRating").unwrap_or(0.0),
            age: get_i32(structure, "Age").unwrap_or(0),

            race: get_u8(structure, "Race").unwrap_or(0),
            subrace: get_string(structure, "Subrace").unwrap_or_default(),
            subrace_index: get_u8(structure, "SubraceIndex").unwrap_or(0),
            deity: get_string(structure, "Deity").unwrap_or_default(),
            gender: get_u8(structure, "Gender").unwrap_or(0),
            good_evil: get_u8(structure, "GoodEvil").unwrap_or(0),
            faction_id: get_u16(structure, "FactionID").unwrap_or(0),
            sound_set_file: get_u16(structure, "SoundSetFile").unwrap_or(0),

            ai_state: get_i32(structure, "AIState").unwrap_or(0),
            not_reorienting: get_u8(structure, "NotReorienting").unwrap_or(0),
            detect_mode: get_u8(structure, "DetectMode").unwrap_or(0),
            stealth_mode: get_u8(structure, "StealthMode").unwrap_or(0),
            commandable: get_u8(structure, "Commandable").unwrap_or(0),
            listening: get_u8(structure, "Listening").unwrap_or(0),
            party_interact: get_u8(structure, "PartyInteract").unwrap_or(0),
            plot: get_u8(structure, "Plot").unwrap_or(0),
            min1_hp: get_u8(structure, "Min1HP").unwrap_or(0),
            interruptable: get_u8(structure, "Interruptable").unwrap_or(0),
            disarmable: get_u8(structure, "Disarmable").unwrap_or(0),
            is_destroyable: get_u8(structure, "IsDestroyable").unwrap_or(0),
            is_raiseable: get_u8(structure, "IsRaiseable").unwrap_or(0),
            dead_selectable: get_u8(structure, "DeadSelectable").unwrap_or(0),
            is_pc: get_u8(structure, "IsPC").unwrap_or(0),
            creation_script_fired: get_u8(structure, "CreatnScrptFird").unwrap_or(0),
            ambient_anim_state: get_u8(structure, "AmbientAnimState").unwrap_or(0),
            animation: get_i32(structure, "Animation").unwrap_or(0),
            creature_size: get_i32(structure, "CreatureSize").unwrap_or(0),
            movement_rate: get_u8(structure, "MovementRate").unwrap_or(0),

            tail: get_u8(structure, "Tail").unwrap_or(0),
            wings: get_u8(structure, "Wings").unwrap_or(0),

            scripts: SCRIPT_LABELS
                .iter()
                .map(|label| get_resref(structure, label).unwrap_or_default())
                .collect(),
        }
    }

    /// Writes this snapshot into a `Creature List` element.
    ///
    /// Emits exactly the fields this type models; the runtime lists and nested
    /// structs named in the module docs are not written because they are not
    /// read.
    pub fn to_struct(&self, index: usize) -> GffStruct {
        let mut s = GffStruct::new(i32::try_from(index).expect("creature index fits i32"));

        upsert_field(&mut s, "Tag", GffValue::String(self.tag.clone()));
        upsert_field(
            &mut s,
            "FirstName",
            GffValue::LocalizedString(self.first_name.clone()),
        );
        upsert_field(
            &mut s,
            "LastName",
            GffValue::LocalizedString(self.last_name.clone()),
        );
        upsert_field(
            &mut s,
            "Description",
            GffValue::LocalizedString(self.description.clone()),
        );
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id));
        upsert_field(&mut s, "AreaId", GffValue::UInt32(self.area_id));

        upsert_field(&mut s, "XPosition", GffValue::Single(self.x_position));
        upsert_field(&mut s, "YPosition", GffValue::Single(self.y_position));
        upsert_field(&mut s, "ZPosition", GffValue::Single(self.z_position));
        upsert_field(&mut s, "XOrientation", GffValue::Single(self.x_orientation));
        upsert_field(&mut s, "YOrientation", GffValue::Single(self.y_orientation));
        upsert_field(&mut s, "ZOrientation", GffValue::Single(self.z_orientation));

        upsert_field(
            &mut s,
            "Appearance_Type",
            GffValue::UInt16(self.appearance_type),
        );
        upsert_field(
            &mut s,
            "Appearance_Head",
            GffValue::UInt8(self.appearance_head),
        );
        upsert_field(&mut s, "PortraitId", GffValue::UInt16(self.portrait_id));
        upsert_field(&mut s, "Phenotype", GffValue::Int32(self.phenotype));
        upsert_field(&mut s, "Color_Skin", GffValue::UInt8(self.color_skin));
        upsert_field(&mut s, "Color_Hair", GffValue::UInt8(self.color_hair));
        upsert_field(&mut s, "Color_Tattoo1", GffValue::UInt8(self.color_tattoo1));
        upsert_field(&mut s, "Color_Tattoo2", GffValue::UInt8(self.color_tattoo2));
        upsert_field(
            &mut s,
            "DuplicatingHead",
            GffValue::UInt8(self.duplicating_head),
        );
        upsert_field(
            &mut s,
            "UseBackupHead",
            GffValue::UInt8(self.use_backup_head),
        );
        upsert_field(&mut s, "PM_IsDisguised", GffValue::UInt8(self.is_disguised));
        upsert_field(&mut s, "BodyBag", GffValue::UInt8(self.body_bag));

        upsert_field(&mut s, "Str", GffValue::UInt8(self.strength));
        upsert_field(&mut s, "Dex", GffValue::UInt8(self.dexterity));
        upsert_field(&mut s, "Con", GffValue::UInt8(self.constitution));
        upsert_field(&mut s, "Int", GffValue::UInt8(self.intelligence));
        upsert_field(&mut s, "Wis", GffValue::UInt8(self.wisdom));
        upsert_field(&mut s, "Cha", GffValue::UInt8(self.charisma));

        upsert_field(
            &mut s,
            "CurrentHitPoints",
            GffValue::Int16(self.current_hit_points),
        );
        upsert_field(&mut s, "HitPoints", GffValue::Int16(self.hit_points));
        upsert_field(&mut s, "MaxHitPoints", GffValue::Int16(self.max_hit_points));
        upsert_field(
            &mut s,
            "PregameCurrent",
            GffValue::Int16(self.pregame_current),
        );
        upsert_field(&mut s, "ForcePoints", GffValue::Int16(self.force_points));
        upsert_field(&mut s, "CurrentForce", GffValue::Int16(self.current_force));
        upsert_field(
            &mut s,
            "MaxForcePoints",
            GffValue::Int16(self.max_force_points),
        );

        upsert_field(&mut s, "ArmorClass", GffValue::Int16(self.armor_class));
        upsert_field(&mut s, "RefSaveThrow", GffValue::Int8(self.ref_save_throw));
        upsert_field(
            &mut s,
            "WillSaveThrow",
            GffValue::Int8(self.will_save_throw),
        );
        upsert_field(
            &mut s,
            "FortSaveThrow",
            GffValue::Int8(self.fort_save_throw),
        );
        upsert_field(&mut s, "refbonus", GffValue::Int16(self.ref_bonus));
        upsert_field(&mut s, "willbonus", GffValue::Int16(self.will_bonus));
        upsert_field(&mut s, "fortbonus", GffValue::Int16(self.fort_bonus));
        upsert_field(&mut s, "NaturalAC", GffValue::UInt8(self.natural_ac));

        upsert_field(&mut s, "Experience", GffValue::UInt32(self.experience));
        upsert_field(&mut s, "Gold", GffValue::UInt32(self.gold));
        upsert_field(&mut s, "SkillPoints", GffValue::UInt16(self.skill_points));
        upsert_field(
            &mut s,
            "MClassLevUpIn",
            GffValue::UInt8(self.multiclass_level_up_in),
        );
        upsert_field(&mut s, "JoiningXP", GffValue::Int32(self.joining_xp));
        upsert_field(
            &mut s,
            "StartingPackage",
            GffValue::UInt8(self.starting_package),
        );
        upsert_field(
            &mut s,
            "ChallengeRating",
            GffValue::Single(self.challenge_rating),
        );
        upsert_field(&mut s, "Age", GffValue::Int32(self.age));

        upsert_field(&mut s, "Race", GffValue::UInt8(self.race));
        upsert_field(&mut s, "Subrace", GffValue::String(self.subrace.clone()));
        upsert_field(&mut s, "SubraceIndex", GffValue::UInt8(self.subrace_index));
        upsert_field(&mut s, "Deity", GffValue::String(self.deity.clone()));
        upsert_field(&mut s, "Gender", GffValue::UInt8(self.gender));
        upsert_field(&mut s, "GoodEvil", GffValue::UInt8(self.good_evil));
        upsert_field(&mut s, "FactionID", GffValue::UInt16(self.faction_id));
        upsert_field(
            &mut s,
            "SoundSetFile",
            GffValue::UInt16(self.sound_set_file),
        );

        upsert_field(&mut s, "AIState", GffValue::Int32(self.ai_state));
        upsert_field(
            &mut s,
            "NotReorienting",
            GffValue::UInt8(self.not_reorienting),
        );
        upsert_field(&mut s, "DetectMode", GffValue::UInt8(self.detect_mode));
        upsert_field(&mut s, "StealthMode", GffValue::UInt8(self.stealth_mode));
        upsert_field(&mut s, "Commandable", GffValue::UInt8(self.commandable));
        upsert_field(&mut s, "Listening", GffValue::UInt8(self.listening));
        upsert_field(
            &mut s,
            "PartyInteract",
            GffValue::UInt8(self.party_interact),
        );
        upsert_field(&mut s, "Plot", GffValue::UInt8(self.plot));
        upsert_field(&mut s, "Min1HP", GffValue::UInt8(self.min1_hp));
        upsert_field(&mut s, "Interruptable", GffValue::UInt8(self.interruptable));
        upsert_field(&mut s, "Disarmable", GffValue::UInt8(self.disarmable));
        upsert_field(
            &mut s,
            "IsDestroyable",
            GffValue::UInt8(self.is_destroyable),
        );
        upsert_field(&mut s, "IsRaiseable", GffValue::UInt8(self.is_raiseable));
        upsert_field(
            &mut s,
            "DeadSelectable",
            GffValue::UInt8(self.dead_selectable),
        );
        upsert_field(&mut s, "IsPC", GffValue::UInt8(self.is_pc));
        upsert_field(
            &mut s,
            "CreatnScrptFird",
            GffValue::UInt8(self.creation_script_fired),
        );
        upsert_field(
            &mut s,
            "AmbientAnimState",
            GffValue::UInt8(self.ambient_anim_state),
        );
        upsert_field(&mut s, "Animation", GffValue::Int32(self.animation));
        upsert_field(&mut s, "CreatureSize", GffValue::Int32(self.creature_size));
        upsert_field(&mut s, "MovementRate", GffValue::UInt8(self.movement_rate));

        upsert_field(&mut s, "Tail", GffValue::UInt8(self.tail));
        upsert_field(&mut s, "Wings", GffValue::UInt8(self.wings));

        for (label, resref) in SCRIPT_LABELS.iter().zip(self.scripts.iter()) {
            upsert_field(&mut s, label, GffValue::ResRef(*resref));
        }

        s
    }
}

/// Reads a localized string, falling back to an empty one with an invalid
/// string reference.
fn locstring(structure: &GffStruct, label: &str) -> GffLocalizedString {
    get_locstring(structure, label)
        .cloned()
        .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_a_gff_struct() {
        let mut creature = SavedCreature::new();
        creature.tag = "bastila".to_string();
        creature.current_hit_points = 42;
        creature.gold = 1250;
        creature.good_evil = 75;
        creature.ref_bonus = -3;
        creature.scripts = SCRIPT_LABELS
            .iter()
            .map(|_| ResRef::new("k_hen_script").expect("valid resref"))
            .collect();

        let parsed = SavedCreature::from_struct(&creature.to_struct(0));

        assert_eq!(parsed, creature);
    }

    #[test]
    fn an_absent_field_falls_back_to_the_engine_default() {
        // A UseTemplates = 0 element that omits a field gets the engine's
        // hardcoded default, not a blueprint value.
        let empty = SavedCreature::from_struct(&GffStruct::new(0));

        assert_eq!(empty.current_hit_points, 0);
        assert_eq!(empty.gold, 0);
        assert!(empty.tag.is_empty());
    }

    #[test]
    fn scripts_are_addressable_by_their_gff_label() {
        let mut creature = SavedCreature::new();
        creature.scripts = SCRIPT_LABELS
            .iter()
            .map(|label| ResRef::new(&label.to_lowercase()[..8]).expect("valid resref"))
            .collect();

        assert_eq!(
            creature.script("ScriptDeath"),
            Some(ResRef::new("scriptde").expect("valid resref"))
        );
        assert!(creature.script("NotAScript").is_none());
    }

    #[test]
    fn negative_save_bonuses_survive() {
        // refbonus / willbonus / fortbonus are signed inputs the engine reads
        // back, unlike the computed totals beside them.
        let mut creature = SavedCreature::new();
        creature.ref_bonus = -5;
        creature.will_bonus = -1;
        creature.fort_save_throw = -2;

        let parsed = SavedCreature::from_struct(&creature.to_struct(0));

        assert_eq!(parsed.ref_bonus, -5);
        assert_eq!(parsed.will_bonus, -1);
        assert_eq!(parsed.fort_save_throw, -2);
    }
}
