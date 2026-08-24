//! Waypoint placements in a GIT, and the map note one can carry.

use rakata_core::ResRef;
use rakata_formats::gff::upsert_field;
use rakata_formats::gff_label;
use rakata_formats::{GffLocalizedString, GffModel, GffStruct, GffValue};

use crate::shared::ObjectId;
/// A waypoint placed in the area (struct type 5).
///
/// Waypoints are the one object list with a single form. `LoadWaypoints`
/// ignores `UseTemplates` and always reads inline data, so there is no
/// static / saved split here and [`Git::waypoints`](super::Git::waypoints) is a plain [`Vec`].
///
/// ## Dead fields this type does not model
///
/// `TemplateResRef` and `LinkedTo` are universal in a real install and read by
/// nothing; `docs/src/formats/gff/utw.md` carries both the engine side and the
/// corpus figures. `docs/src/architecture.md`'s projection rule uses this
/// type's `TemplateResRef` as its worked example of prevalence not being a
/// criterion for modelling.
///
/// `Tag`, in contrast, is live and modelled. A waypoint is always inline with
/// no blueprint behind it, so unlike [`GitDoor`](super::GitDoor) there is no second copy for
/// the placement's to lose to.
///
/// ## The map note is one value, not a flag plus two optionals
///
/// The engine gates the note behind `HasMapNote` and then discards the whole
/// trio unless `MapNote` itself was there, so neither half alone produces a
/// note and there is no state to model between them.
///
/// Read the flag, not the text. An earlier version keyed the note off
/// `MapNote` alone because the two never disagree in the fixture saves, which
/// a larger corpus does not support; `docs/src/testing.md` carries that
/// correction as a worked example of a corpus too small to tell a relationship
/// from a constant.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(Appearance, wire = u8, read_only_dead = "a waypoint has no rendered model to select, and no waypoint load path reads the field", unexamined)]
#[gff_entry(Description, wire = GffLocalizedString, read_only_dead = "a waypoint resolves no template, so this value has no source anywhere rather than one that goes unread", unexamined)]
#[gff_entry(HasMapNote, wire = u8, constructed)]
#[gff_entry(LinkedTo, wire = String, read_only_dead = "a waypoint has no transition capability, so there is nothing for a destination tag to name", unexamined)]
#[gff_entry(TemplateResRef, wire = ResRef, read_only_dead = "no waypoint load path reads it, including the script-spawn fallback, where the resref comes from the script call", unexamined)]
pub struct GitWaypoint {
    /// Object tag (`Tag`).
    #[gff(Tag, stamped)]
    pub tag: String,
    /// Displayed name (`LocalizedName`).
    #[gff(LocalizedName, stamped)]
    pub localized_name: GffLocalizedString,
    /// Accepts scripted commands (`Commandable`).
    /// Whether the object takes scripted commands (`Commandable`).
    ///
    /// One of the base-object labels `CSWSObject::LoadObjectState` reads, and
    /// that read runs only on the save-instance branch, so a static placement
    /// never reaches it. `SaveObjectState` writes it whenever anything is
    /// saved, which is why every saved element carries it and no install
    /// element does. A waypoint is the one owner this reaches, because
    /// `WaypointList` has no static arm to keep it off.
    #[gff(Commandable, unexamined, optional = bool)]
    pub commandable: Option<bool>,
    /// Map note, when this waypoint carries one.
    ///
    /// The two labels sit at this level rather than under one of their own,
    /// so the member is flattened. Whether it is there at all is a rule no
    /// attribute states: `git.md` has an absent `MapNote` discarding the
    /// whole `HasMapNote`/`MapNoteEnabled`/`MapNote` trio, and the flag is
    /// derived from this member on write so the two cannot disagree.
    #[gff(flatten = GitMapNote, manual_read, manual_write)]
    pub map_note: Option<GitMapNote>,
    /// X orientation (`XOrientation`).
    #[gff(XOrientation, not_a_constant)]
    pub x_orientation: f32,
    /// Y orientation (`YOrientation`).
    #[gff(YOrientation, not_a_constant)]
    pub y_orientation: f32,
    /// Z orientation (`ZOrientation`).
    /// Z orientation (`ZOrientation`), which only a saved form carries.
    #[gff(ZOrientation, not_a_constant, optional = f32)]
    pub z_orientation: Option<f32>,
    /// Runtime object ID (`ObjectId`).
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
    /// X position (`XPosition`).
    #[gff(XPosition, stamped)]
    pub x_position: f32,
    /// Y position (`YPosition`).
    #[gff(YPosition, stamped)]
    pub y_position: f32,
    /// Z position (`ZPosition`).
    #[gff(ZPosition, stamped)]
    pub z_position: f32,
}

/// The two labels a waypoint's map note carries, at the waypoint's own level.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct GitMapNote {
    /// Note text (`MapNote`).
    #[gff(MapNote, constructed)]
    pub text: GffLocalizedString,
    /// Whether the note shows on the map right now (`MapNoteEnabled`).
    #[gff(MapNoteEnabled, stamped)]
    pub enabled: bool,
}

impl GitWaypoint {
    /// Reads one waypoint, resolving the map-note group.
    pub fn read_element(structure: &GffStruct) -> Self {
        let carried = ["MapNote", "MapNoteEnabled"]
            .iter()
            .all(|label| structure.field(label).is_some());
        Self {
            map_note: carried.then(|| GitMapNote::read_declared(structure)),
            ..Self::read_declared(structure)
        }
    }

    /// Writes one waypoint, deriving the flag from whether the note is there.
    pub fn write_element(&self, structure: &mut GffStruct) {
        self.write_declared(structure);
        upsert_field(
            structure,
            gff_label!("HasMapNote"),
            GffValue::UInt8(u8::from(self.map_note.is_some())),
        );
        if let Some(note) = &self.map_note {
            note.write_declared(structure);
        }
    }
}
