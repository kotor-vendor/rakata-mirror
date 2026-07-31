//! Waypoint placements in a GIT, and the map note one can carry.

use rakata_formats::{
    gff_schema::{AbsentDefault, DefaultValue, FieldLife, FieldSchema, GffType},
    GffLocalizedString, GffStruct, GffValue,
};

use super::object_id_or_invalid;
use crate::gff_helpers::{get_bool, get_f32, get_locstring, get_string, upsert_field};
use crate::shared::ObjectId;

/// A waypoint placed in the area (struct type 5).
///
/// Waypoints are the one object list with a single form. `LoadWaypoints`
/// ignores `UseTemplates` and always reads inline data, so there is no
/// static / saved split here and [`Git::waypoints`](super::Git::waypoints) is a plain [`Vec`].
///
/// ## `TemplateResRef` is dead here, and deliberately unmodelled
///
/// Every waypoint in a real install carries a `TemplateResRef`, and nothing
/// reads it. No waypoint load path looks the label up under any name,
/// including the script-spawn fallback, where the resref comes from the
/// script's own `CreateObject` argument rather than from the file. Unlike
/// [`GitDoor`](super::GitDoor), a waypoint placement never resolves a blueprint.
///
/// Present in every file is not a reason to model it. The projection rule has
/// no prevalence threshold: a field the engine ignores is one the typed view
/// can drop however common it is, and callers needing byte fidelity work with
/// the raw [`Gff`](rakata_formats::Gff) tree. Modelling it would also invite a resref-existence
/// check on a name nothing opens, which is the concrete cost of treating
/// prevalence as significance.
///
/// ## `LinkedTo` is dead here too
///
/// The transition group belongs to doors and triggers. A waypoint cannot
/// carry the player anywhere, so a destination tag on one names a target for
/// a transition that will never fire. Every waypoint in a real install
/// carries the label and every one of them leaves it empty, which is what a
/// field the toolset writes and nothing consumes looks like.
///
/// `Tag`, in contrast, is live and modelled. A waypoint is always inline with
/// no blueprint behind it, so unlike [`GitDoor`](super::GitDoor) there is no second copy for
/// the placement's to lose to.
///
/// A map note is one value rather than a flag plus two optionals, because the
/// engine gates the note behind `HasMapNote` and then discards the whole trio
/// unless `MapNote` itself was there. Neither half alone produces a note, so
/// there is no state to model between them.
///
/// An earlier version keyed the note off `MapNote` alone, on the grounds that
/// the two never disagree in the fixture saves. That reasoning does not
/// survive a larger corpus: `HasMapNote` is present on all 43140 waypoints
/// across 104 saves while `MapNote` is present on 8.9% of them, so what the
/// fixtures showed was the flag always being written, not the two tracking
/// each other. Reading the flag is what the engine does regardless.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitWaypoint {
    /// Object tag (`Tag`).
    pub tag: String,
    /// Runtime object ID (`ObjectId`).
    pub object_id: ObjectId,
    /// Displayed name (`LocalizedName`).
    pub localized_name: GffLocalizedString,
    /// Accepts scripted commands (`Commandable`).
    pub commandable: bool,
    /// Map note, when this waypoint carries one.
    pub map_note: Option<GitMapNote>,

    /// X position (`XPosition`).
    pub x_position: f32,
    /// Y position (`YPosition`).
    pub y_position: f32,
    /// Z position (`ZPosition`).
    pub z_position: f32,
    /// X orientation (`XOrientation`).
    pub x_orientation: f32,
    /// Y orientation (`YOrientation`).
    pub y_orientation: f32,
    /// Z orientation (`ZOrientation`).
    pub z_orientation: f32,
}

/// The map note a waypoint carries, if it carries one.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitMapNote {
    /// Note text (`MapNote`).
    pub text: GffLocalizedString,
    /// Whether the note shows on the map right now (`MapNoteEnabled`).
    pub enabled: bool,
}

impl GitWaypoint {
    /// Reads one `WaypointList` element.
    pub fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            tag: get_string(s, "Tag").unwrap_or_default(),
            object_id: object_id_or_invalid(s),
            localized_name: get_locstring(s, "LocalizedName")
                .cloned()
                .unwrap_or_default(),
            commandable: get_bool(s, "Commandable").unwrap_or(false),
            // Both gates, in the engine's order. An unset or absent
            // HasMapNote means the engine never issues the MapNote read at
            // all, so a note in the file has no effect; a set flag with no
            // MapNote discards the trio just the same.
            map_note: get_bool(s, "HasMapNote")
                .unwrap_or(false)
                .then(|| {
                    get_locstring(s, "MapNote").cloned().map(|text| GitMapNote {
                        text,
                        enabled: get_bool(s, "MapNoteEnabled").unwrap_or(false),
                    })
                })
                .flatten(),

            x_position: get_f32(s, "XPosition").unwrap_or(0.0),
            y_position: get_f32(s, "YPosition").unwrap_or(0.0),
            z_position: get_f32(s, "ZPosition").unwrap_or(0.0),
            x_orientation: get_f32(s, "XOrientation").unwrap_or(0.0),
            y_orientation: get_f32(s, "YOrientation").unwrap_or(0.0),
            z_orientation: get_f32(s, "ZOrientation").unwrap_or(0.0),
        }
    }

    /// Writes this waypoint back into a `WaypointList` element.
    pub fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(5);
        upsert_field(&mut s, "Tag", GffValue::String(self.tag.clone()));
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id.get()));
        upsert_field(
            &mut s,
            "LocalizedName",
            GffValue::LocalizedString(self.localized_name.clone()),
        );
        upsert_field(
            &mut s,
            "Commandable",
            GffValue::UInt8(self.commandable.into()),
        );

        upsert_field(
            &mut s,
            "HasMapNote",
            GffValue::UInt8(self.map_note.is_some().into()),
        );
        if let Some(note) = &self.map_note {
            upsert_field(
                &mut s,
                "MapNote",
                GffValue::LocalizedString(note.text.clone()),
            );
            upsert_field(
                &mut s,
                "MapNoteEnabled",
                GffValue::UInt8(note.enabled.into()),
            );
        }

        upsert_field(&mut s, "XPosition", GffValue::Single(self.x_position));
        upsert_field(&mut s, "YPosition", GffValue::Single(self.y_position));
        upsert_field(&mut s, "ZPosition", GffValue::Single(self.z_position));
        upsert_field(&mut s, "XOrientation", GffValue::Single(self.x_orientation));
        upsert_field(&mut s, "YOrientation", GffValue::Single(self.y_orientation));
        upsert_field(&mut s, "ZOrientation", GffValue::Single(self.z_orientation));
        s
    }
}

/// GIT `WaypointList` entry child schema (struct type 5).
pub(crate) static WAYPOINT_LIST_CHILDREN: &[FieldSchema] = &[
    // Dead: `LoadWaypoint`'s field list has no room for it, and a waypoint
    // has no rendered model to select in the first place. Unrelated to the
    // `Appearance` on a door or placeable despite the shared label.
    FieldSchema {
        label: "Appearance",
        expected_type: GffType::UInt8,
        life: FieldLife::ReadOnlyDead(
            "a waypoint has no rendered model to select, and no waypoint load path reads the field",
        ),
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    // Dead, and not for the reason a door's or placeable's is. Those have a
    // blueprint that carries the real value and an instance copy that goes
    // unread. A waypoint resolves no `TemplateResRef` at all, so this value
    // has no source anywhere rather than a source that loses.
    FieldSchema {
        label: "Description",
        expected_type: GffType::LocalizedString,
        life: FieldLife::ReadOnlyDead(
            "a waypoint resolves no template, so this value has no source anywhere rather than one that goes unread",
        ),
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), "utw.md: both are read with an empty-value literal default and applied unconditionally, LoadWaypoint's own presence flag captured and never inspected, so an absent field overwrites with empty rather than leaving a prior value"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LocalizedName",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::EmptyLocalizedString, "utw.md: both are read with an empty-value literal default and applied unconditionally, LoadWaypoint's own presence flag captured and never inspected, so an absent field overwrites with empty rather than leaving a prior value"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Commandable",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "HasMapNote",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::UInt8(0),
            "utw.md: absent MapNote on an otherwise-HasMapNote=1 file discards the whole trio \
silently, leaving the waypoint at its constructed defaults (HasMapNote=0, MapNoteEnabled=0, \
MapNote empty)",
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "MapNote",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::EmptyLocalizedString,
            "utw.md: absent MapNote on an otherwise-HasMapNote=1 file discards the whole trio \
silently, leaving the waypoint at its constructed defaults (HasMapNote=0, MapNoteEnabled=0, \
MapNote empty)",
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "MapNoteEnabled",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt8(0),
            "utw.md: MapNoteEnabled's own default is an unconditional literal 0, not a \
carry-over, and unlike MapNote its own presence is never separately checked",
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "XOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::NotAConstant("utw.md: below a magnitude of 1e-9 Normalize does not divide at all and snaps to a sentinel facing of (1.0, 0.0, 0.0), so a fully-absent orientation vector lands there rather than on the component's own literal"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "YOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::NotAConstant("utw.md: below a magnitude of 1e-9 Normalize does not divide at all and snaps to a sentinel facing of (1.0, 0.0, 0.0), so a fully-absent orientation vector lands there rather than on the component's own literal"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ZOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::NotAConstant("utw.md: below a magnitude of 1e-9 Normalize does not divide at all and snaps to a sentinel facing of (1.0, 0.0, 0.0), so a fully-absent orientation vector lands there rather than on the component's own literal"),
        children: None,
        constraint: None,
    },
    // Legitimate content, and meaningless here: waypoints have no transition
    // capability, so a destination tag on one names a target for a transition
    // that cannot fire. Empty in every vanilla waypoint.
    FieldSchema {
        label: "LinkedTo",
        expected_type: GffType::String,
        life: FieldLife::ReadOnlyDead(
            "a waypoint has no transition capability, so there is nothing for a destination tag to name",
        ),
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    // Present in every vanilla waypoint and read by no load path, including
    // the script-spawn fallback, where the resref comes from the script's own
    // CreateObject argument rather than from the file.
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        life: FieldLife::ReadOnlyDead(
            "no waypoint load path reads it, including the script-spawn fallback, where the resref comes from the script call",
        ),
        required: false,
        absent: AbsentDefault::Unexamined,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt32(0x7F00_0000),
            "git.md: every one of the nine area-level list dispatchers uses the identical ObjectId default of 0x7F000000, read once ahead of the static/saved branch, so one default covers every list in both forms",
        ),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "XPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), "utw.md: LoadWaypoint unconditionally reads all six placement components and applies them before anything else, each falling back to a literal 0.0 if individually absent with no presence check consulted afterward"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "YPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), "utw.md: LoadWaypoint unconditionally reads all six placement components and applies them before anything else, each falling back to a literal 0.0 if individually absent with no presence check consulted afterward"),
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ZPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), "utw.md: LoadWaypoint unconditionally reads all six placement components and applies them before anything else, each falling back to a literal 0.0 if individually absent with no presence check consulted afterward"),
        children: None,
        constraint: None,
    },
];
