//! Creature placements in a GIT.

use rakata_core::ResRef;
use rakata_formats::{
    gff_schema::{FieldLife, FieldSchema, GffType},
    GffStruct, GffValue,
};

use super::object_id_or_invalid;
use crate::gff_helpers::{get_f32, get_resref, upsert_field};

/// A creature instance placed in the area (struct type 4).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitCreature {
    /// Template resref (`TemplateResRef`).
    pub template_resref: ResRef,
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
    /// Runtime object ID (`ObjectId`). Save-game only.
    pub object_id: u32,
}

impl GitCreature {
    pub(crate) fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            template_resref: get_resref(s, "TemplateResRef").unwrap_or_default(),
            x_position: get_f32(s, "XPosition").unwrap_or(0.0),
            y_position: get_f32(s, "YPosition").unwrap_or(0.0),
            z_position: get_f32(s, "ZPosition").unwrap_or(0.0),
            x_orientation: get_f32(s, "XOrientation").unwrap_or(0.0),
            y_orientation: get_f32(s, "YOrientation").unwrap_or(0.0),
            z_orientation: get_f32(s, "ZOrientation").unwrap_or(0.0),
            object_id: object_id_or_invalid(s),
        }
    }

    pub(crate) fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(4);
        upsert_field(
            &mut s,
            "TemplateResRef",
            GffValue::ResRef(self.template_resref),
        );
        upsert_field(&mut s, "XPosition", GffValue::Single(self.x_position));
        upsert_field(&mut s, "YPosition", GffValue::Single(self.y_position));
        upsert_field(&mut s, "ZPosition", GffValue::Single(self.z_position));
        upsert_field(&mut s, "XOrientation", GffValue::Single(self.x_orientation));
        upsert_field(&mut s, "YOrientation", GffValue::Single(self.y_orientation));
        upsert_field(&mut s, "ZOrientation", GffValue::Single(self.z_orientation));
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id));
        s
    }
}

/// GIT `Creature List` entry child schema (struct type 4).
pub(crate) static CREATURE_LIST_CHILDREN: &[FieldSchema] = &[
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
];
