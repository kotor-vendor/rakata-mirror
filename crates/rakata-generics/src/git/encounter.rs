//! Encounter placements in a GIT, with their geometry and spawn points.

use rakata_core::ResRef;
use rakata_formats::{GffLocalizedString, GffModel};

use crate::shared::ObjectId;
/// A vertex in an encounter geometry polygon (`X`/`Y`/`Z`).
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct GitEncounterPoint {
    /// X coordinate (`X`).
    #[gff(X, unexamined)]
    pub x: f32,
    /// Y coordinate (`Y`).
    #[gff(Y, unexamined)]
    pub y: f32,
    /// Z coordinate (`Z`).
    #[gff(Z, unexamined)]
    pub z: f32,
}

/// A spawn point within an encounter (`X`/`Y`/`Z`/`Orientation`).
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct GitSpawnPoint {
    /// X coordinate (`X`).
    #[gff(X, unexamined)]
    pub x: f32,
    /// Y coordinate (`Y`).
    #[gff(Y, unexamined)]
    pub y: f32,
    /// Z coordinate (`Z`).
    #[gff(Z, unexamined)]
    pub z: f32,
    /// Facing angle (`Orientation`).
    #[gff(Orientation, unexamined)]
    pub orientation: f32,
}

/// An encounter instance placed in the area (struct type 7).
#[derive(Debug, Clone, PartialEq, GffModel)]
// A saved encounter's own field set. The view models the static placement
// and nothing else, and these are the labels a saved GIT carries beside it:
// declared so a legitimate file does not read as carrying unrecognised
// fields, `Unexamined` because `git.md` says what the loader does read and
// does not enumerate, per label, what it does not.
//
// Enumerated from 260 encounter elements in the local save corpus, which is
// modded. The committed fixtures carry none, so nothing here is attested
// against vanilla content.
#[gff_entry(Active, wire = u8, unexamined)]
#[gff_entry(AreaListMaxSize, wire = i32, unexamined)]
#[gff_entry(AreaListSize, wire = i32, unexamined)]
#[gff_entry(AreaPoints, wire = f32, unexamined)]
#[gff_entry(Commandable, wire = u8, unexamined)]
#[gff_entry(CurrentSpawns, wire = i32, unexamined)]
#[gff_entry(CustomScriptId, wire = i32, unexamined)]
#[gff_entry(Difficulty, wire = i32, unexamined)]
#[gff_entry(DifficultyIndex, wire = i32, unexamined)]
#[gff_entry(Exhausted, wire = u8, unexamined)]
#[gff_entry(Faction, wire = u32, unexamined)]
#[gff_entry(HeartbeatDay, wire = u32, unexamined)]
#[gff_entry(HeartbeatTime, wire = u32, unexamined)]
#[gff_entry(LastEntered, wire = u32, unexamined)]
#[gff_entry(LastLeft, wire = u32, unexamined)]
#[gff_entry(LastSpawnDay, wire = u32, unexamined)]
#[gff_entry(LastSpawnTime, wire = u32, unexamined)]
#[gff_entry(LocalizedName, wire = GffLocalizedString, unexamined)]
#[gff_entry(MaxCreatures, wire = i32, unexamined)]
#[gff_entry(NumberSpawned, wire = i32, unexamined)]
#[gff_entry(OnEntered, wire = ResRef, unexamined)]
#[gff_entry(OnExhausted, wire = ResRef, unexamined)]
#[gff_entry(OnExit, wire = ResRef, unexamined)]
#[gff_entry(OnHeartbeat, wire = ResRef, unexamined)]
#[gff_entry(OnUserDefined, wire = ResRef, unexamined)]
#[gff_entry(PlayerOnly, wire = u8, unexamined)]
#[gff_entry(RecCreatures, wire = i32, unexamined)]
#[gff_entry(Reset, wire = u8, unexamined)]
#[gff_entry(ResetTime, wire = i32, unexamined)]
#[gff_entry(Respawns, wire = i32, unexamined)]
#[gff_entry(SpawnOption, wire = i32, unexamined)]
#[gff_entry(SpawnPoolActive, wire = f32, unexamined)]
#[gff_entry(Started, wire = u8, unexamined)]
#[gff_entry(Tag, wire = String, unexamined)]
#[gff_entry(ActionList, container = list, unexamined)]
#[gff_entry(AreaList, container = list, unexamined)]
#[gff_entry(CreatureList, container = list, unexamined)]
#[gff_entry(VarTable, container = list, unexamined)]
#[gff_entry(SWVarTable, container = nested, unexamined)]
pub struct GitEncounter {
    /// The encounter's boundary (`Geometry`).
    #[gff(Geometry, not_a_constant, list = GitEncounterPoint, element_id = 1)]
    pub geometry: Vec<GitEncounterPoint>,
    /// Where its creatures appear (`SpawnPointList`).
    #[gff(SpawnPointList, not_a_constant, list = GitSpawnPoint, element_id = 2)]
    pub spawn_points: Vec<GitSpawnPoint>,
    /// Runtime object ID (`ObjectId`). Save-game only.
    #[gff(ObjectId, stamped = ObjectId::INVALID)]
    pub object_id: ObjectId,
    /// Template resref (`TemplateResRef`).
    #[gff(TemplateResRef, unexamined)]
    pub template_resref: ResRef,
    /// X position (`XPosition`).
    #[gff(XPosition, constructed)]
    pub x_position: f32,
    /// Y position (`YPosition`).
    #[gff(YPosition, constructed)]
    pub y_position: f32,
    /// Z position (`ZPosition`).
    #[gff(ZPosition, constructed)]
    pub z_position: f32,
}
