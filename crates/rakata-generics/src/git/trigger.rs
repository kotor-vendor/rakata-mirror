//! Trigger placements in a GIT.

use rakata_core::{ResRef, StrRef};
use rakata_formats::{
    gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffType, ReaderSubstitute,
    },
    GffLocalizedString, GffStruct, GffValue,
};

use super::object_id_or_invalid;
use crate::shared::{
    GitTriggerPoint, ObjectId, SavedPortrait, TrapCore, TrapDefaults, PORTRAIT_ID_USE_RESREF,
    SCRIPT_SLOT_SEED,
};
use rakata_formats::gff::{
    get_bool, get_f32, get_i32, get_locstring, get_resref, get_string, get_u16, get_u32, get_u8,
    upsert_field,
};
use rakata_formats::gff_label;

/// A trigger instance placed in the area (struct type 1).
///
/// Triggers carry geometry (vertex polygon) and optional area-transition
/// fields (`LinkedToModule`, `LinkedTo`, `LinkedToFlags`,
/// `TransitionDestination`).
///
/// ## `Tag` is dead here, and deliberately unmodelled
///
/// Every trigger placement that carries a `Tag` carries a real value, and the
/// engine does not read it at this path: a templated trigger takes its tag
/// from the `.utt` blueprint, with no overlay from the placement. Same
/// situation as [`GitDoor`](super::GitDoor), and the same trap. Setting it on a placement
/// looks like renaming that trigger and changes nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct GitTrigger {
    /// Template resref (`TemplateResRef`).
    pub template_resref: ResRef,
    /// Linked module resref (`LinkedToModule`). Area transition target.
    pub linked_to_module: ResRef,
    /// Transition destination text (`TransitionDestin`, truncated from
    /// `TransitionDestination` by the 16-byte GFF label limit).
    pub transition_destination: GffLocalizedString,
    /// Linked-to tag (`LinkedTo`). Waypoint tag in the target module.
    pub linked_to: String,
    /// Linked-to flags (`LinkedToFlags`).
    pub linked_to_flags: u8,
    /// X position (`XPosition`).
    pub x_position: f32,
    /// Y position (`YPosition`).
    pub y_position: f32,
    /// Z position (`ZPosition`).
    pub z_position: f32,
    /// X orientation (`XOrientation`).
    ///
    /// Every trigger in a retail install leaves the three orientation fields
    /// at zero, which is why they went unnoticed while the other object types
    /// got theirs. A trigger's shape comes from [`Self::geometry`], so
    /// rotating one is not something vanilla content ever needed. That says
    /// nothing about a mod that does.
    pub x_orientation: f32,
    /// Y orientation (`YOrientation`).
    pub y_orientation: f32,
    /// Z orientation (`ZOrientation`).
    pub z_orientation: f32,
    /// Geometry polygon vertices (`Geometry`).
    pub geometry: Vec<GitTriggerPoint>,
    /// Runtime object ID (`ObjectId`). Save-game only.
    pub object_id: ObjectId,
}

impl Default for GitTrigger {
    fn default() -> Self {
        Self {
            template_resref: ResRef::blank(),
            linked_to_module: ResRef::blank(),
            transition_destination: GffLocalizedString::new(StrRef::invalid()),
            linked_to: String::new(),
            linked_to_flags: 0,
            x_position: 0.0,
            y_position: 0.0,
            z_position: 0.0,
            x_orientation: 0.0,
            y_orientation: 0.0,
            z_orientation: 0.0,
            geometry: Vec::new(),
            object_id: ObjectId::new(0),
        }
    }
}

impl GitTrigger {
    pub(crate) fn from_gff_struct(s: &GffStruct) -> Self {
        let geometry = match s.field("Geometry") {
            Some(GffValue::List(elements)) => elements
                .iter()
                .map(GitTriggerPoint::from_gff_struct)
                .collect(),
            _ => Vec::new(),
        };

        Self {
            template_resref: get_resref(s, "TemplateResRef").unwrap_or_default(),
            linked_to_module: get_resref(s, "LinkedToModule").unwrap_or_default(),
            transition_destination: get_locstring(s, "TransitionDestin")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            linked_to: get_string(s, "LinkedTo").unwrap_or_default(),
            linked_to_flags: get_u8(s, "LinkedToFlags").unwrap_or(0),
            x_position: get_f32(s, "XPosition").unwrap_or(0.0),
            y_position: get_f32(s, "YPosition").unwrap_or(0.0),
            z_position: get_f32(s, "ZPosition").unwrap_or(0.0),
            x_orientation: get_f32(s, "XOrientation").unwrap_or(0.0),
            y_orientation: get_f32(s, "YOrientation").unwrap_or(0.0),
            z_orientation: get_f32(s, "ZOrientation").unwrap_or(0.0),
            geometry,
            object_id: object_id_or_invalid(s),
        }
    }

    pub(crate) fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(1);
        upsert_field(
            &mut s,
            gff_label!("TemplateResRef"),
            GffValue::ResRef(self.template_resref),
        );
        upsert_field(
            &mut s,
            gff_label!("LinkedToModule"),
            GffValue::ResRef(self.linked_to_module),
        );
        upsert_field(
            &mut s,
            gff_label!("TransitionDestin"),
            GffValue::LocalizedString(self.transition_destination.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("LinkedTo"),
            GffValue::String(self.linked_to.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("LinkedToFlags"),
            GffValue::UInt8(self.linked_to_flags),
        );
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
        let geom_structs: Vec<GffStruct> =
            self.geometry.iter().map(|p| p.to_gff_struct()).collect();
        upsert_field(&mut s, gff_label!("Geometry"), GffValue::List(geom_structs));
        upsert_field(
            &mut s,
            gff_label!("ObjectId"),
            GffValue::UInt32(self.object_id.get()),
        );
        s
    }
}

/// GIT `TriggerList` geometry entry child schema (PointX/PointY/PointZ).
pub(crate) static TRIGGER_GEOMETRY_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "PointX",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "PointY",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "PointZ",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

/// GIT `TriggerList` entry child schema (struct type 1).
pub(crate) static TRIGGER_LIST_CHILDREN: &[FieldSchema] = &[
    // Legitimate content, and read by nothing: a templated trigger takes its
    // tag from the `.utt` blueprint with no overlay, same as a door.
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        life: FieldLife::ReadOnlyDead(
            "a templated placement takes its tag from the blueprint, which the placement cannot override",
        ),
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "XOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "YOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ZOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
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
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "LinkedToModule",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("utt.md: falls back to a genuine constant while reading, but that constant only populates a temporary; the found flag decides whether it reaches the object, so an absent field leaves the prior value in place"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TransitionDestin",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::EmptyLocalizedString, DocCitation::new("utt.md: TransitionDestin reads unconditionally regardless of source struct and carries over the object's own current value, an empty localized string from construction")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "LinkedTo",
        expected_type: GffType::String,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("utt.md: falls back to a genuine constant while reading, but that constant only populates a temporary; the found flag decides whether it reaches the object, so an absent field leaves the prior value in place"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "LinkedToFlags",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("utt.md: falls back to a genuine constant while reading, but that constant only populates a temporary; the found flag decides whether it reaches the object, so an absent field leaves the prior value in place"), ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "XPosition",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "YPosition",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ZPosition",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Geometry",
        expected_type: GffType::List,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("utt.md: the Geometry read is gated only on whether the struct it was handed contains a Geometry list at all, unlike the found-flag family beside it"), ReaderSubstitute::NotDerived),
        children: Some(TRIGGER_GEOMETRY_CHILDREN),
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "AutoRemoveKey",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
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
        label: "CreatorId",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Cursor",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Faction",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "HighlightHeight",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "KeyName",
        expected_type: GffType::String,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "LoadScreenID",
        expected_type: GffType::UInt16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "LocalizedName",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnClick",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnDisarm",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "OnTrapTriggered",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Portrait",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utt.md: Portrait defaults to an empty resref, and LoadTrigger reads it a second time unconditionally so that second read determines the final value")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "PortraitId",
        expected_type: GffType::UInt16,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::UInt16(PORTRAIT_ID_USE_RESREF),
            DocCitation::new("utt.md: PortraitId is an unconditional literal 0xFFFF on absence, which lands squarely in the already-documented >= 0xFFFE use string Portrait range"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ScriptHeartbeat",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ScriptOnEnter",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ScriptOnExit",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ScriptUserDefine",
        expected_type: GffType::ResRef,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Text("default"), DocCitation::new("utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "SetByPlayerParty",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TrapDetectable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TrapDisarmable",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TrapOneShot",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(1), DocCitation::new("utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "TrapType",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::UInt8(255), DocCitation::new("utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Type",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

// =========================================================================
// The saved form
// =========================================================================

// Triggers as stored inside a save game.
//
// A savegame trigger carries the whole object inline rather than referencing a
// `.utt`, including the polygon that defines where it fires. See
// `docs/src/formats/save/index.md` for the template-versus-snapshot rule.
//
// ## Trap fields are a subset of a door's
//
// A saved trigger writes `TrapDetectable`, `TrapDisarmable`, `TrapOneShot`
// and `TrapType`, and none of `TrapDetectDC`, `DisarmDC` or `TrapFlag`. That
// is why the four live here as plain fields rather than reusing the shared
// [`TrapSettings`](crate::shared::TrapSettings) block doors and placeables
// share: writing that block back would put three fields on a trigger the
// engine never puts there.
//
// ## What is not modelled
//
// `ActionList`, `VarTable` and `SWVarTable` are live runtime state whose
// layouts are only partly audited, and they are skipped for the same reason
// [`SavedCreature`](crate::saved_creature::SavedCreature) skips them.

/// A trigger as stored inside a save game's module `GIT`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SavedTrigger {
    /// Object tag (`Tag`).
    pub tag: String,
    /// Runtime object id (`ObjectId`).
    pub object_id: ObjectId,
    /// Object that created this trigger at runtime (`CreatorId`).
    pub creator_id: u32,

    /// Trigger kind (`Type`): generic, area transition, or trap.
    pub trigger_type: i32,
    /// Displayed name (`LocalizedName`).
    pub localized_name: GffLocalizedString,
    /// Portrait, in whichever of its two forms the object uses.
    pub portrait: SavedPortrait,
    /// Faction id (`Faction`).
    pub faction: u32,
    /// Cursor shown over the trigger (`Cursor`).
    pub cursor: u8,
    /// Highlight rendering height (`HighlightHeight`).
    pub highlight_height: f32,
    /// Accepts scripted commands (`Commandable`).
    pub commandable: bool,
    /// Placed by the player party at runtime (`SetByPlayerParty`).
    pub set_by_player_party: bool,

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
    /// Polygon defining the trigger area (`Geometry`).
    pub geometry: Vec<GitTriggerPoint>,

    /// Area transition target tag (`LinkedTo`).
    pub linked_to: String,
    /// Transition kind (`LinkedToFlags`).
    pub linked_to_flags: u8,
    /// Target module for a cross-module transition (`LinkedToModule`).
    pub linked_to_module: ResRef,
    /// Transition tooltip text (`TransitionDestin`).
    pub transition_destin: GffLocalizedString,
    /// Load screen shown across the transition (`LoadScreenID`).
    pub load_screen_id: u16,

    /// Key tag that disarms this trigger (`KeyName`).
    pub key_name: String,
    /// Consume the key on use (`AutoRemoveKey`).
    pub auto_remove_key: bool,

    /// The four trap fields a trigger writes.
    ///
    /// [`TrapCore`] rather than [`TrapSettings`](crate::shared::TrapSettings)
    /// because a trigger writes none of `TrapDetectDC`, `DisarmDC` or
    /// `TrapFlag`, which is what the core was split out for.
    pub trap: TrapCore,

    /// `OnClick`.
    pub on_click: ResRef,
    /// `OnDisarm`.
    pub on_disarm: ResRef,
    /// `OnTrapTriggered`.
    pub on_trap_triggered: ResRef,
    /// `ScriptHeartbeat`.
    pub script_heartbeat: ResRef,
    /// `ScriptOnEnter`.
    pub script_on_enter: ResRef,
    /// `ScriptOnExit`.
    pub script_on_exit: ResRef,
    /// `ScriptUserDefine`.
    pub script_user_define: ResRef,
}

impl SavedTrigger {
    /// Creates an empty saved trigger.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads one saved `TriggerList` element.
    pub fn from_struct(structure: &GffStruct) -> Self {
        Self {
            tag: get_string(structure, "Tag").unwrap_or_default(),
            object_id: object_id_or_invalid(structure),
            creator_id: get_u32(structure, "CreatorId").unwrap_or(0),

            trigger_type: get_i32(structure, "Type").unwrap_or(0),
            localized_name: get_locstring(structure, "LocalizedName")
                .cloned()
                .unwrap_or_default(),
            portrait: SavedPortrait::read(
                |label| get_resref(structure, label),
                |label| get_u16(structure, label),
            ),
            faction: get_u32(structure, "Faction").unwrap_or(0),
            cursor: get_u8(structure, "Cursor").unwrap_or(0),
            highlight_height: get_f32(structure, "HighlightHeight").unwrap_or(0.0),
            commandable: get_bool(structure, "Commandable").unwrap_or(false),
            set_by_player_party: get_bool(structure, "SetByPlayerParty").unwrap_or(false),

            x_position: get_f32(structure, "XPosition").unwrap_or(0.0),
            y_position: get_f32(structure, "YPosition").unwrap_or(0.0),
            z_position: get_f32(structure, "ZPosition").unwrap_or(0.0),
            x_orientation: get_f32(structure, "XOrientation").unwrap_or(0.0),
            y_orientation: get_f32(structure, "YOrientation").unwrap_or(0.0),
            z_orientation: get_f32(structure, "ZOrientation").unwrap_or(0.0),
            geometry: match structure.field("Geometry") {
                Some(GffValue::List(points)) => points
                    .iter()
                    .map(GitTriggerPoint::from_gff_struct)
                    .collect(),
                _ => Vec::new(),
            },

            linked_to: get_string(structure, "LinkedTo").unwrap_or_default(),
            linked_to_flags: get_u8(structure, "LinkedToFlags").unwrap_or(0),
            linked_to_module: get_resref(structure, "LinkedToModule").unwrap_or_default(),
            transition_destin: get_locstring(structure, "TransitionDestin")
                .cloned()
                .unwrap_or_default(),
            load_screen_id: get_u16(structure, "LoadScreenID").unwrap_or(0),

            key_name: get_string(structure, "KeyName").unwrap_or_default(),
            auto_remove_key: get_bool(structure, "AutoRemoveKey").unwrap_or(false),

            trap: TrapCore::read(
                TrapDefaults::TRIGGER,
                |label| get_bool(structure, label),
                |label| get_u8(structure, label),
            ),

            // Seeded, not empty, and armed, not zero. `CSWSArea::LoadTriggers`
            // constructs every placed trigger before it looks at whether a
            // template applies, and `LoadTrigger` takes no caller-context
            // parameter, so the save-instance path resolves these to the same
            // constructed values the blueprint path does. `TrapDetectable` and
            // `TrapDisarmable` stay `false`: the constructor arms them and each
            // read stamps `0` over it, on both paths alike.
            on_click: get_resref(structure, "OnClick").unwrap_or(SCRIPT_SLOT_SEED),
            on_disarm: get_resref(structure, "OnDisarm").unwrap_or(SCRIPT_SLOT_SEED),
            on_trap_triggered: get_resref(structure, "OnTrapTriggered").unwrap_or(SCRIPT_SLOT_SEED),
            script_heartbeat: get_resref(structure, "ScriptHeartbeat").unwrap_or(SCRIPT_SLOT_SEED),
            script_on_enter: get_resref(structure, "ScriptOnEnter").unwrap_or(SCRIPT_SLOT_SEED),
            script_on_exit: get_resref(structure, "ScriptOnExit").unwrap_or(SCRIPT_SLOT_SEED),
            script_user_define: get_resref(structure, "ScriptUserDefine")
                .unwrap_or(SCRIPT_SLOT_SEED),
        }
    }

    /// Writes this trigger back into a `TriggerList` element.
    pub fn to_struct(&self, index: usize) -> GffStruct {
        let mut s = GffStruct::new(i32::try_from(index).expect("trigger index fits i32"));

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
            gff_label!("CreatorId"),
            GffValue::UInt32(self.creator_id),
        );

        upsert_field(
            &mut s,
            gff_label!("Type"),
            GffValue::Int32(self.trigger_type),
        );
        upsert_field(
            &mut s,
            gff_label!("LocalizedName"),
            GffValue::LocalizedString(self.localized_name.clone()),
        );
        self.portrait
            .write(|label, value| upsert_field(&mut s, label, value));
        upsert_field(
            &mut s,
            gff_label!("Faction"),
            GffValue::UInt32(self.faction),
        );
        upsert_field(&mut s, gff_label!("Cursor"), GffValue::UInt8(self.cursor));
        upsert_field(
            &mut s,
            gff_label!("HighlightHeight"),
            GffValue::Single(self.highlight_height),
        );
        upsert_field(
            &mut s,
            gff_label!("Commandable"),
            GffValue::UInt8(self.commandable.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("SetByPlayerParty"),
            GffValue::UInt8(self.set_by_player_party.into()),
        );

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
        upsert_field(
            &mut s,
            gff_label!("Geometry"),
            GffValue::List(
                self.geometry
                    .iter()
                    .map(GitTriggerPoint::to_gff_struct)
                    .collect(),
            ),
        );

        upsert_field(
            &mut s,
            gff_label!("LinkedTo"),
            GffValue::String(self.linked_to.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("LinkedToFlags"),
            GffValue::UInt8(self.linked_to_flags),
        );
        upsert_field(
            &mut s,
            gff_label!("LinkedToModule"),
            GffValue::ResRef(self.linked_to_module),
        );
        upsert_field(
            &mut s,
            gff_label!("TransitionDestin"),
            GffValue::LocalizedString(self.transition_destin.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("LoadScreenID"),
            GffValue::UInt16(self.load_screen_id),
        );

        upsert_field(
            &mut s,
            gff_label!("KeyName"),
            GffValue::String(self.key_name.clone()),
        );
        upsert_field(
            &mut s,
            gff_label!("AutoRemoveKey"),
            GffValue::UInt8(self.auto_remove_key.into()),
        );

        self.trap
            .write(|label, value| upsert_field(&mut s, label, value));

        upsert_field(
            &mut s,
            gff_label!("OnClick"),
            GffValue::ResRef(self.on_click),
        );
        upsert_field(
            &mut s,
            gff_label!("OnDisarm"),
            GffValue::ResRef(self.on_disarm),
        );
        upsert_field(
            &mut s,
            gff_label!("OnTrapTriggered"),
            GffValue::ResRef(self.on_trap_triggered),
        );
        upsert_field(
            &mut s,
            gff_label!("ScriptHeartbeat"),
            GffValue::ResRef(self.script_heartbeat),
        );
        upsert_field(
            &mut s,
            gff_label!("ScriptOnEnter"),
            GffValue::ResRef(self.script_on_enter),
        );
        upsert_field(
            &mut s,
            gff_label!("ScriptOnExit"),
            GffValue::ResRef(self.script_on_exit),
        );
        upsert_field(
            &mut s,
            gff_label!("ScriptUserDefine"),
            GffValue::ResRef(self.script_user_define),
        );

        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> SavedTrigger {
        SavedTrigger {
            tag: "tr_transition".to_string(),
            object_id: ObjectId::new(0x8000_0012),
            trigger_type: 1,
            portrait: SavedPortrait::Id(0),
            geometry: vec![
                GitTriggerPoint {
                    point_x: 0.0,
                    point_y: 0.0,
                    point_z: 0.0,
                },
                GitTriggerPoint {
                    point_x: 5.0,
                    point_y: 0.0,
                    point_z: 0.0,
                },
            ],
            linked_to: "wp_arrive".to_string(),
            load_screen_id: 3,
            trap: TrapCore {
                detectable: true,
                trap_type: 9,
                ..TrapCore::default()
            },
            script_on_enter: ResRef::new("k_trg_enter").expect("valid resref"),
            ..SavedTrigger::default()
        }
    }

    #[test]
    fn round_trips_through_a_list_element() {
        let trigger = sample();

        let parsed = SavedTrigger::from_struct(&trigger.to_struct(0));

        assert_eq!(parsed, trigger);
    }

    #[test]
    fn does_not_gain_the_trap_dcs_a_door_carries() {
        // A saved trigger has no TrapDetectDC, DisarmDC or TrapFlag. Reusing
        // the shared trap block would write all three.
        let written = sample().to_struct(0);

        assert!(written.field("TrapDetectDC").is_none());
        assert!(written.field("DisarmDC").is_none());
        assert!(written.field("TrapFlag").is_none());
        assert!(written.field("TrapType").is_some());
    }
}
