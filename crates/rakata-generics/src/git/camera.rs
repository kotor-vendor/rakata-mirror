//! Static camera entries in a GIT.

use rakata_formats::{
    gff_schema::{AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffType},
    GffStruct, GffValue,
};

use rakata_formats::gff::{get_f32, get_i32, upsert_field};
use rakata_formats::gff_label;

/// A static camera entry in the area.
///
/// `Position` is a GFF Vector3 and `Orientation` is a GFF Quaternion (Vector4).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitCamera {
    /// Camera ID (`CameraID`).
    pub camera_id: i32,
    /// Position as GFF Vector3 (`Position`).
    pub position: [f32; 3],
    /// Orientation as GFF Quaternion (`Orientation`).
    pub orientation: [f32; 4],
    /// Pitch angle (`Pitch`).
    pub pitch: f32,
    /// Height offset (`Height`).
    pub height: f32,
    /// Field of view (`FieldOfView`, engine default 55.0).
    pub field_of_view: f32,
    /// Microphone range (`MicRange`).
    pub mic_range: f32,
}

impl GitCamera {
    pub(crate) fn from_gff_struct(s: &GffStruct) -> Self {
        let position = match s.field("Position") {
            Some(GffValue::Vector3(v)) => *v,
            _ => [0.0, 0.0, 0.0],
        };
        let orientation = match s.field("Orientation") {
            Some(GffValue::Vector4(v)) => *v,
            // Slot 0 is w. This fallback was [0, 0, 0, 1], which under that
            // order is a half-turn about z rather than the identity the
            // engine substitutes. Nothing read the components positionally,
            // so it round-tripped invisibly and stayed wrong.
            _ => [1.0, 0.0, 0.0, 0.0],
        };

        Self {
            camera_id: get_i32(s, "CameraID").unwrap_or(-1),
            position,
            orientation,
            pitch: get_f32(s, "Pitch").unwrap_or(0.0),
            height: get_f32(s, "Height").unwrap_or(0.0),
            field_of_view: get_f32(s, "FieldOfView").unwrap_or(55.0),
            mic_range: get_f32(s, "MicRange").unwrap_or(0.0),
        }
    }

    pub(crate) fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        upsert_field(
            &mut s,
            gff_label!("CameraID"),
            GffValue::Int32(self.camera_id),
        );
        upsert_field(
            &mut s,
            gff_label!("Position"),
            GffValue::Vector3(self.position),
        );
        upsert_field(
            &mut s,
            gff_label!("Orientation"),
            GffValue::Vector4(self.orientation),
        );
        upsert_field(&mut s, gff_label!("Pitch"), GffValue::Single(self.pitch));
        upsert_field(&mut s, gff_label!("Height"), GffValue::Single(self.height));
        upsert_field(
            &mut s,
            gff_label!("FieldOfView"),
            GffValue::Single(self.field_of_view),
        );
        upsert_field(
            &mut s,
            gff_label!("MicRange"),
            GffValue::Single(self.mic_range),
        );
        s
    }
}

/// GIT `CameraList` entry child schema. Client-side only. Max 50 entries.
pub(crate) static CAMERA_LIST_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "CameraID",
        expected_type: GffType::Int32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::Int32(-1),
            DocCitation::new("git.md: CameraID defaults to -1, confirmed directly against the read call; an entry left there is unreachable by the script-side camera-id lookup rather than treated as a sentinel"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Position",
        expected_type: GffType::Vector3,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::Vector3([0.0, 0.0, 0.0]),
            DocCitation::new("git.md: Position defaults to the literal zero vector, unconditional"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Orientation",
        expected_type: GffType::Vector4,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::Vector4([1.0, 0.0, 0.0, 0.0]),
            DocCitation::new("git.md: Orientation defaults to the literal identity quaternion (w=1, x=0, y=0, \
z=0), unconditional, with w in slot 0 of a GFF Vector4"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Pitch",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::Single(0.0),
            DocCitation::new("git.md: Pitch, Height and MicRange each default to 0.0, each independently defaulted at its own read site with no carry-over"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Height",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::Single(0.0),
            DocCitation::new("git.md: Pitch, Height and MicRange each default to 0.0, each independently defaulted at its own read site with no carry-over"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "FieldOfView",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::Single(55.0),
            DocCitation::new("git.md: FieldOfView defaults to 55.0, confirmed directly against the binary"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "MicRange",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Stamped(
            DefaultValue::Single(0.0),
            DocCitation::new("git.md: Pitch, Height and MicRange each default to 0.0, each independently defaulted at its own read site with no carry-over"),
        ),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];
