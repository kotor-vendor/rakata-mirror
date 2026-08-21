//! Waypoint placements in a GIT, and the map note one can carry.

use rakata_formats::{
    gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffType, ReaderSubstitute,
    },
    GffLocalizedString, GffStruct, GffValue,
};

use super::object_id_or_invalid;
use crate::shared::ObjectId;
use rakata_formats::gff::{get_bool, get_f32, get_locstring, get_string, upsert_field};
use rakata_formats::gff_label;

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
        upsert_field(
            &mut s,
            gff_label!("Tag"),
            GffValue::String(self.tag.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("ObjectId"),
            GffValue::UInt32(self.object_id.get()),
        );
        upsert_field(
            &mut s,
            gff_label!("LocalizedName"),
            GffValue::LocalizedString(self.localized_name.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("Commandable"),
            GffValue::UInt8(self.commandable.into()),
        );

        upsert_field(
            &mut s,
            gff_label!("HasMapNote"),
            GffValue::UInt8(self.map_note.is_some().into()),
        );
        if let Some(note) = &self.map_note {
            upsert_field(
                &mut s,
                gff_label!("MapNote"),
                GffValue::LocalizedString(note.text.clone()),
            );
            upsert_field(
                &mut s,
                gff_label!("MapNoteEnabled"),
                GffValue::UInt8(note.enabled.into()),
            );
        }

        upsert_field(
            &mut s,
            gff_label!("XPosition"),
            GffValue::Single(self.x_position),
        );
        upsert_field(
            &mut s,
            gff_label!("YPosition"),
            GffValue::Single(self.y_position),
        );
        upsert_field(
            &mut s,
            gff_label!("ZPosition"),
            GffValue::Single(self.z_position),
        );
        upsert_field(
            &mut s,
            gff_label!("XOrientation"),
            GffValue::Single(self.x_orientation),
        );
        upsert_field(
            &mut s,
            gff_label!("YOrientation"),
            GffValue::Single(self.y_orientation),
        );
        upsert_field(
            &mut s,
            gff_label!("ZOrientation"),
            GffValue::Single(self.z_orientation),
        );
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
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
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
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utw.md: both are read with an empty-value literal default and applied unconditionally, LoadWaypoint's own presence flag captured and never inspected, so an absent field overwrites with empty rather than leaving a prior value")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "LocalizedName",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::EmptyLocalizedString, DocCitation::new("utw.md: both are read with an empty-value literal default and applied unconditionally, LoadWaypoint's own presence flag captured and never inspected, so an absent field overwrites with empty rather than leaving a prior value")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Commandable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "HasMapNote",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::UInt8(0),
            DocCitation::new("utw.md: absent MapNote on an otherwise-HasMapNote=1 file discards the whole trio \
silently, leaving the waypoint at its constructed defaults (HasMapNote=0, MapNoteEnabled=0, \
MapNote empty)"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "MapNote",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(
            DefaultValue::EmptyLocalizedString,
            DocCitation::new("utw.md: absent MapNote on an otherwise-HasMapNote=1 file discards the whole trio \
silently, leaving the waypoint at its constructed defaults (HasMapNote=0, MapNoteEnabled=0, \
MapNote empty)"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "MapNoteEnabled",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt8(0),
            DocCitation::new("utw.md: MapNoteEnabled's own default is an unconditional literal 0, not a \
carry-over, and unlike MapNote its own presence is never separately checked"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "XOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("utw.md: below a magnitude of 1e-9 Normalize does not divide at all and snaps to a sentinel facing of (1.0, 0.0, 0.0), so a fully-absent orientation vector lands there rather than on the component's own literal"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "YOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("utw.md: below a magnitude of 1e-9 Normalize does not divide at all and snaps to a sentinel facing of (1.0, 0.0, 0.0), so a fully-absent orientation vector lands there rather than on the component's own literal"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ZOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("utw.md: below a magnitude of 1e-9 Normalize does not divide at all and snaps to a sentinel facing of (1.0, 0.0, 0.0), so a fully-absent orientation vector lands there rather than on the component's own literal"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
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
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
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
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt32(0x7F00_0000),
            DocCitation::new("git.md: every one of the nine area-level list dispatchers uses the identical ObjectId default of 0x7F000000, read once ahead of the static/saved branch, so one default covers every list in both forms"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "XPosition",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("utw.md: LoadWaypoint unconditionally reads all six placement components and applies them before anything else, each falling back to a literal 0.0 if individually absent with no presence check consulted afterward")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "YPosition",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("utw.md: LoadWaypoint unconditionally reads all six placement components and applies them before anything else, each falling back to a literal 0.0 if individually absent with no presence check consulted afterward")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ZPosition",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("utw.md: LoadWaypoint unconditionally reads all six placement components and applies them before anything else, each falling back to a literal 0.0 if individually absent with no presence check consulted afterward")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];
