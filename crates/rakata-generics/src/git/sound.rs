//! Sound placements in a GIT.

use rakata_core::ResRef;
use rakata_formats::{
    gff_schema::{FieldLife, FieldSchema, GffType},
    GffStruct, GffValue,
};

use super::object_id_or_invalid;
use crate::gff_helpers::{get_f32, get_resref, get_u32, upsert_field};

/// A sound instance placed in the area (struct type 6).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitSound {
    /// Template resref (`TemplateResRef`).
    pub template_resref: ResRef,
    /// Generated type (`GeneratedType`). Values > 255 are truncated and wrapped to an 8-bit byte on save by the engine.
    pub generated_type: u32,
    /// X position (`XPosition`).
    pub x_position: f32,
    /// Y position (`YPosition`).
    pub y_position: f32,
    /// Z position (`ZPosition`).
    pub z_position: f32,
    /// Runtime object ID (`ObjectId`). Save-game only.
    pub object_id: u32,
}

impl GitSound {
    pub(crate) fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            template_resref: get_resref(s, "TemplateResRef").unwrap_or_default(),
            generated_type: get_u32(s, "GeneratedType").unwrap_or(0),
            x_position: get_f32(s, "XPosition").unwrap_or(0.0),
            y_position: get_f32(s, "YPosition").unwrap_or(0.0),
            z_position: get_f32(s, "ZPosition").unwrap_or(0.0),
            object_id: object_id_or_invalid(s),
        }
    }

    pub(crate) fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(6);
        upsert_field(
            &mut s,
            "TemplateResRef",
            GffValue::ResRef(self.template_resref),
        );
        upsert_field(
            &mut s,
            "GeneratedType",
            GffValue::UInt32(self.generated_type),
        );
        upsert_field(&mut s, "XPosition", GffValue::Single(self.x_position));
        upsert_field(&mut s, "YPosition", GffValue::Single(self.y_position));
        upsert_field(&mut s, "ZPosition", GffValue::Single(self.z_position));
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id));
        s
    }
}

/// GIT `SoundList` entry child schema (struct type 6).
pub(crate) static SOUND_LIST_CHILDREN: &[FieldSchema] = &[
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
        label: "GeneratedType",
        expected_type: GffType::UInt32,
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
];
