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

/// One entry in an encounter's spawn table (`SpawnList[]`).
///
/// Declared and not modelled, like the rest of an encounter's own state. The
/// element labels are named here because the engine's read names them; a list
/// declared with no element schema would leave them reading as unrecognised.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(SpawnResRef, wire = ResRef, live)]
#[gff_entry(SpawnCR, wire = f32, live)]
pub struct GitEncounterSpawn {}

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
// A saved encounter's own field set, declared and not modelled.
//
// `ReadEncounterFromGff` reads all of these unconditionally, from both its
// callers, and there is no branch that skips session state for a templated
// GIT. A static module GIT simply never has the labels written, so they take
// their defaults like any other absent field. That is why they are `Live`
// here rather than being filed under the placement's own flag.
//
// Five are not: `ActionList`, `AreaListSize`, `Commandable`, `SWVarTable` and
// `VarTable`. The read list does not mention them, and a list of what is read
// is not a claim about what is not. They keep the state meaning nobody has
// looked.
//
// The label set was enumerated from the local save backup, which is modded:
// 645 encounter elements spread over the 260 save GITs that carry any. The
// committed fixtures carry none. The liveness is not from that corpus.
#[gff_entry(Active, wire = u8, live)]
#[gff_entry(AreaListMaxSize, wire = i32, live)]
#[gff_entry(AreaListSize, wire = i32, unexamined)]
#[gff_entry(AreaPoints, wire = f32, live)]
#[gff_entry(Commandable, wire = u8, unexamined)]
#[gff_entry(CurrentSpawns, wire = i32, live)]
#[gff_entry(CustomScriptId, wire = i32, live)]
#[gff_entry(Difficulty, wire = i32, live)]
#[gff_entry(DifficultyIndex, wire = i32, live)]
#[gff_entry(Exhausted, wire = u8, live)]
#[gff_entry(Faction, wire = u32, live)]
#[gff_entry(HeartbeatDay, wire = u32, live)]
#[gff_entry(HeartbeatTime, wire = u32, live)]
#[gff_entry(LastEntered, wire = u32, live)]
#[gff_entry(LastLeft, wire = u32, live)]
#[gff_entry(LastSpawnDay, wire = u32, live)]
#[gff_entry(LastSpawnTime, wire = u32, live)]
#[gff_entry(LocalizedName, wire = GffLocalizedString, live)]
#[gff_entry(MaxCreatures, wire = i32, live)]
#[gff_entry(NumberSpawned, wire = i32, live)]
#[gff_entry(OnEntered, wire = ResRef, live)]
#[gff_entry(OnExhausted, wire = ResRef, live)]
#[gff_entry(OnExit, wire = ResRef, live)]
#[gff_entry(OnHeartbeat, wire = ResRef, live)]
#[gff_entry(OnUserDefined, wire = ResRef, live)]
#[gff_entry(PlayerOnly, wire = u8, live)]
#[gff_entry(RecCreatures, wire = i32, live)]
#[gff_entry(Reset, wire = u8, live)]
#[gff_entry(ResetTime, wire = i32, live)]
#[gff_entry(Respawns, wire = i32, live)]
#[gff_entry(SpawnOption, wire = i32, live)]
#[gff_entry(SpawnPoolActive, wire = f32, live)]
#[gff_entry(Started, wire = u8, live)]
#[gff_entry(Tag, wire = String, live)]
#[gff_entry(ActionList, container = list, unexamined)]
#[gff_entry(AreaList, container = list, live)]
#[gff_entry(CreatureList, container = list, live)]
#[gff_entry(VarTable, container = list, unexamined)]
#[gff_entry(SWVarTable, container = nested, unexamined)]
#[gff_entry(SpawnList, list = GitEncounterSpawn, element_id = positional, live)]
pub struct GitEncounter {
    /// The encounter's boundary (`Geometry`).
    #[gff(
        Geometry,
        not_a_constant,
        list = GitEncounterPoint,
        element_id = unenforced(
            1,
            "neither read route asks an element for its type: LoadEncounterGeometry \
             walks the list by position and takes every field by label, and it is \
             reached the same way through ReadEncounterFromGff and through \
             LoadEncounters' override branch. A module's static .git writes 1 here \
             and a savegame writes each element's position, and neither is wrong"
        )
    )]
    pub geometry: Vec<GitEncounterPoint>,
    /// Where its creatures appear (`SpawnPointList`).
    #[gff(
        SpawnPointList,
        not_a_constant,
        list = GitSpawnPoint,
        element_id = unenforced(
            2,
            "LoadEncounterSpawnPoints walks by position and takes every field by \
             label, on both routes into it, so nothing tests an element's id. The \
             two writers spend it differently for the same reason its sibling \
             Geometry does"
        )
    )]
    pub spawn_points: Vec<GitSpawnPoint>,
    /// Runtime object ID (`ObjectId`). Save-game only.
    ///
    /// The label belongs to the area-level list dispatcher on both sides, not
    /// to the per-type encounter functions. `SaveEncounters` writes it off the
    /// live object's id before handing the rest of the element to
    /// `SaveEncounter`, which never touches it, mirroring the read. That is
    /// why it is here despite the per-type save function not writing it, and
    /// why every encounter element in the local save backup carries it with a
    /// non-zero value.
    /// Runtime object id (`ObjectId`), which only a saved form carries.
    ///
    /// The area-level dispatcher reads it once per element ahead of the
    /// static-versus-saved branch, so the engine reads it on both forms and
    /// the liveness below is right. What it does not do is author it: every
    /// element the engine saves carries one and no element the toolset shipped
    /// does. Held as the absence so writing a static placement back does not
    /// invent a runtime id for it.
    #[gff(ObjectId, stamped = ObjectId::INVALID, optional = ObjectId)]
    pub object_id: Option<ObjectId>,
    /// Template resref (`TemplateResRef`), which only a static placement has.
    ///
    /// The mirror image of `ObjectId` above, on the one list with no arms to
    /// keep the two forms apart: every one of the 51 install elements carries
    /// it and none of the 645 saved ones do. A saved encounter is the whole
    /// object rather than a reference to a blueprint, so there is nothing for
    /// it to name.
    #[gff(TemplateResRef, unexamined, optional = ResRef)]
    pub template_resref: Option<ResRef>,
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
