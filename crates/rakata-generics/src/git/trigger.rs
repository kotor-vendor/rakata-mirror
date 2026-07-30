//! Trigger placements in a GIT.

use rakata_core::{ResRef, StrRef};
use rakata_formats::{
    gff_schema::{FieldLife, FieldSchema, GffType},
    GffLocalizedString, GffStruct, GffValue,
};

use super::object_id_or_invalid;
use crate::gff_helpers::{get_f32, get_locstring, get_resref, get_string, get_u8, upsert_field};
use crate::shared::GitTriggerPoint;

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
    pub object_id: u32,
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
            object_id: 0,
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
            "TemplateResRef",
            GffValue::ResRef(self.template_resref),
        );
        upsert_field(
            &mut s,
            "LinkedToModule",
            GffValue::ResRef(self.linked_to_module),
        );
        upsert_field(
            &mut s,
            "TransitionDestin",
            GffValue::LocalizedString(self.transition_destination.clone()),
        );
        upsert_field(&mut s, "LinkedTo", GffValue::String(self.linked_to.clone()));
        upsert_field(
            &mut s,
            "LinkedToFlags",
            GffValue::UInt8(self.linked_to_flags),
        );
        upsert_field(&mut s, "XPosition", GffValue::Single(self.x_position));
        upsert_field(&mut s, "YPosition", GffValue::Single(self.y_position));
        upsert_field(&mut s, "ZPosition", GffValue::Single(self.z_position));
        upsert_field(&mut s, "XOrientation", GffValue::Single(self.x_orientation));
        upsert_field(&mut s, "YOrientation", GffValue::Single(self.y_orientation));
        upsert_field(&mut s, "ZOrientation", GffValue::Single(self.z_orientation));
        let geom_structs: Vec<GffStruct> =
            self.geometry.iter().map(|p| p.to_gff_struct()).collect();
        upsert_field(&mut s, "Geometry", GffValue::List(geom_structs));
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id));
        s
    }
}

/// GIT `TriggerList` geometry entry child schema (PointX/PointY/PointZ).
pub(crate) static TRIGGER_GEOMETRY_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "PointX",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "PointY",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "PointZ",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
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
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "XOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "YOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ZOrientation",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ObjectId",
        expected_type: GffType::UInt32,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TemplateResRef",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LinkedToModule",
        expected_type: GffType::ResRef,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "TransitionDestin",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LinkedTo",
        expected_type: GffType::String,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "LinkedToFlags",
        expected_type: GffType::UInt8,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "XPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "YPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "ZPosition",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Geometry",
        expected_type: GffType::List,
        life: FieldLife::Live,
        required: false,
        children: Some(TRIGGER_GEOMETRY_CHILDREN),
        constraint: None,
    },
];
