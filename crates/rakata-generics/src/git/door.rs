//! Door placements in a GIT.

use rakata_core::{ResRef, StrRef};
use rakata_formats::{
    gff_schema::{FieldLife, FieldSchema, GffType},
    GffLocalizedString, GffStruct, GffValue,
};

use super::object_id_or_invalid;
use crate::gff_helpers::{get_f32, get_locstring, get_resref, get_string, get_u8, upsert_field};

/// A door instance placed in the area (struct type 8).
///
/// Doors use `Bearing` for orientation and `X`/`Y`/`Z` for position (not
/// `XPosition`/`YPosition`/`ZPosition`).
///
/// Unlike [`GitWaypoint`](super::GitWaypoint), a static door placement genuinely does resolve its
/// `TemplateResRef` against a `.utd` blueprint, and it carries the same
/// transition group a trigger does. This type modelled neither for a while,
/// which meant round-tripping any vanilla module returned doors with no
/// blueprint to instantiate from and no tag to reference. See
/// `docs/src/formats/gff/utd.md`'s "Save versus Template Load Paths".
///
/// ## `Tag` is dead here, and deliberately unmodelled
///
/// Every door placement in a real install carries a `Tag`, with a real value,
/// and the engine does not read it. A templated door takes its tag from the
/// `.utd` blueprint, and there is no overlay: the placement's copy has no way
/// to win. Same label and same concept as the blueprint's live one, which is
/// exactly why it needs saying. A field being read somewhere is not evidence
/// about this copy.
///
/// That makes it a modder trap rather than a harmless leftover. Set it on a
/// placement expecting that door to answer to the new tag and nothing
/// happens, silently. It belongs in a Phase 1 rule on the raw tree, which is
/// where a dead field can be reported instead of quietly dropped.
///
/// A consequence worth its own rule: two placements sharing a blueprint get
/// the same tag, so a tag-based script reference to either breaks. Vanilla
/// gives every door its own blueprint and never trips it. Filed as #46.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitDoor {
    /// Template resref (`TemplateResRef`), resolved against a `.utd`.
    pub template_resref: ResRef,
    /// Facing angle in radians (`Bearing`).
    pub bearing: f32,
    /// X position (`X`).
    pub x: f32,
    /// Y position (`Y`).
    pub y: f32,
    /// Z position (`Z`).
    pub z: f32,
    /// Destination module for a transition door (`LinkedToModule`).
    pub linked_to_module: ResRef,
    /// Destination object tag within that module (`LinkedTo`).
    pub linked_to: String,
    /// What [`Self::linked_to`] names (`LinkedToFlags`).
    pub linked_to_flags: u8,
    /// Player-facing name of the destination (`TransitionDestin`).
    pub transition_destination: GffLocalizedString,
    /// Runtime object ID (`ObjectId`). Save-game only.
    pub object_id: u32,
}

impl GitDoor {
    pub(crate) fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            template_resref: get_resref(s, "TemplateResRef").unwrap_or_default(),
            bearing: get_f32(s, "Bearing").unwrap_or(0.0),
            x: get_f32(s, "X").unwrap_or(0.0),
            y: get_f32(s, "Y").unwrap_or(0.0),
            z: get_f32(s, "Z").unwrap_or(0.0),
            linked_to_module: get_resref(s, "LinkedToModule").unwrap_or_default(),
            linked_to: get_string(s, "LinkedTo").unwrap_or_default(),
            linked_to_flags: get_u8(s, "LinkedToFlags").unwrap_or(0),
            transition_destination: get_locstring(s, "TransitionDestin")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            object_id: object_id_or_invalid(s),
        }
    }

    pub(crate) fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(8);
        upsert_field(
            &mut s,
            "TemplateResRef",
            GffValue::ResRef(self.template_resref),
        );
        upsert_field(&mut s, "Bearing", GffValue::Single(self.bearing));
        upsert_field(&mut s, "X", GffValue::Single(self.x));
        upsert_field(&mut s, "Y", GffValue::Single(self.y));
        upsert_field(&mut s, "Z", GffValue::Single(self.z));
        upsert_field(
            &mut s,
            "LinkedToModule",
            GffValue::ResRef(self.linked_to_module),
        );
        upsert_field(&mut s, "LinkedTo", GffValue::String(self.linked_to.clone()));
        upsert_field(
            &mut s,
            "LinkedToFlags",
            GffValue::UInt8(self.linked_to_flags),
        );
        upsert_field(
            &mut s,
            "TransitionDestin",
            GffValue::LocalizedString(self.transition_destination.clone()),
        );
        upsert_field(&mut s, "ObjectId", GffValue::UInt32(self.object_id));
        s
    }
}

/// GIT `Door List` entry child schema (struct type 8).
pub(crate) static DOOR_LIST_CHILDREN: &[FieldSchema] = &[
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
    // Legitimate content in every vanilla door placement, and read by
    // nothing: the tag comes from the `.utd` blueprint with no overlay.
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
        label: "LinkedToModule",
        expected_type: GffType::ResRef,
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
        label: "TransitionDestin",
        expected_type: GffType::LocalizedString,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Bearing",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "X",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Y",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
    FieldSchema {
        label: "Z",
        expected_type: GffType::Single,
        life: FieldLife::Live,
        required: false,
        children: None,
        constraint: None,
    },
];
