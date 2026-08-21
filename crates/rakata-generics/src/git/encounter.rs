//! Encounter placements in a GIT, with their geometry and spawn points.

use rakata_core::ResRef;
use rakata_formats::{
    gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffType, ReaderSubstitute,
    },
    GffStruct, GffValue,
};

use super::object_id_or_invalid;
use crate::shared::ObjectId;
use rakata_formats::gff::{get_f32, get_resref, upsert_field};
use rakata_formats::gff_label;

/// A vertex in an encounter geometry polygon (`X`/`Y`/`Z`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitEncounterPoint {
    /// X coordinate (`X`).
    pub x: f32,
    /// Y coordinate (`Y`).
    pub y: f32,
    /// Z coordinate (`Z`).
    pub z: f32,
}

impl GitEncounterPoint {
    pub(crate) fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            x: get_f32(s, "X").unwrap_or(0.0),
            y: get_f32(s, "Y").unwrap_or(0.0),
            z: get_f32(s, "Z").unwrap_or(0.0),
        }
    }

    pub(crate) fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        upsert_field(&mut s, gff_label!("X"), GffValue::Single(self.x));
        upsert_field(&mut s, gff_label!("Y"), GffValue::Single(self.y));
        upsert_field(&mut s, gff_label!("Z"), GffValue::Single(self.z));
        s
    }
}

/// A spawn point within an encounter (`X`/`Y`/`Z`/`Orientation`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitSpawnPoint {
    /// X coordinate (`X`).
    pub x: f32,
    /// Y coordinate (`Y`).
    pub y: f32,
    /// Z coordinate (`Z`).
    pub z: f32,
    /// Facing angle (`Orientation`).
    pub orientation: f32,
}

impl GitSpawnPoint {
    pub(crate) fn from_gff_struct(s: &GffStruct) -> Self {
        Self {
            x: get_f32(s, "X").unwrap_or(0.0),
            y: get_f32(s, "Y").unwrap_or(0.0),
            z: get_f32(s, "Z").unwrap_or(0.0),
            orientation: get_f32(s, "Orientation").unwrap_or(0.0),
        }
    }

    pub(crate) fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(0);
        upsert_field(&mut s, gff_label!("X"), GffValue::Single(self.x));
        upsert_field(&mut s, gff_label!("Y"), GffValue::Single(self.y));
        upsert_field(&mut s, gff_label!("Z"), GffValue::Single(self.z));
        upsert_field(
            &mut s,
            gff_label!("Orientation"),
            GffValue::Single(self.orientation),
        );
        s
    }
}

/// An encounter instance placed in the area (struct type 7).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GitEncounter {
    /// Template resref (`TemplateResRef`).
    pub template_resref: ResRef,
    /// X position (`XPosition`).
    pub x_position: f32,
    /// Y position (`YPosition`).
    pub y_position: f32,
    /// Z position (`ZPosition`).
    pub z_position: f32,
    /// Geometry polygon vertices (`Geometry`).
    pub geometry: Vec<GitEncounterPoint>,
    /// Spawn point list (`SpawnPointList`).
    pub spawn_points: Vec<GitSpawnPoint>,
    /// Runtime object ID (`ObjectId`). Save-game only.
    pub object_id: ObjectId,
}

impl GitEncounter {
    pub(crate) fn from_gff_struct(s: &GffStruct) -> Self {
        let geometry = match s.field("Geometry") {
            Some(GffValue::List(elements)) => elements
                .iter()
                .map(GitEncounterPoint::from_gff_struct)
                .collect(),
            _ => Vec::new(),
        };

        let spawn_points = match s.field("SpawnPointList") {
            Some(GffValue::List(elements)) => elements
                .iter()
                .map(GitSpawnPoint::from_gff_struct)
                .collect(),
            _ => Vec::new(),
        };

        Self {
            template_resref: get_resref(s, "TemplateResRef").unwrap_or_default(),
            x_position: get_f32(s, "XPosition").unwrap_or(0.0),
            y_position: get_f32(s, "YPosition").unwrap_or(0.0),
            z_position: get_f32(s, "ZPosition").unwrap_or(0.0),
            geometry,
            spawn_points,
            object_id: object_id_or_invalid(s),
        }
    }

    pub(crate) fn to_gff_struct(&self) -> GffStruct {
        let mut s = GffStruct::new(7);
        upsert_field(
            &mut s,
            gff_label!("TemplateResRef"),
            GffValue::ResRef(self.template_resref),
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
        let geom_structs: Vec<GffStruct> =
            self.geometry.iter().map(|p| p.to_gff_struct()).collect();
        upsert_field(&mut s, gff_label!("Geometry"), GffValue::List(geom_structs));
        let spawn_structs: Vec<GffStruct> = self
            .spawn_points
            .iter()
            .map(|sp| sp.to_gff_struct())
            .collect();
        upsert_field(
            &mut s,
            gff_label!("SpawnPointList"),
            GffValue::List(spawn_structs),
        );
        upsert_field(
            &mut s,
            gff_label!("ObjectId"),
            GffValue::UInt32(self.object_id.get()),
        );
        s
    }
}

/// GIT `Encounter List` geometry entry child schema (X/Y/Z).
pub(crate) static ENCOUNTER_GEOMETRY_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "X",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Y",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Z",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

/// GIT `Encounter List` spawn point entry child schema (X/Y/Z/Orientation).
pub(crate) static ENCOUNTER_SPAWN_POINT_CHILDREN: &[FieldSchema] = &[
    FieldSchema {
        label: "X",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Y",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Z",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Orientation",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
];

/// GIT `Encounter List` entry child schema (struct type 7).
pub(crate) static ENCOUNTER_LIST_CHILDREN: &[FieldSchema] = &[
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
        label: "XPosition",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Single(0.0), DocCitation::new("ute.md: ReadEncounterFromGff is shared verbatim between the save-game and template callers with no branch inside the field readers, so a GIT instance carries over the same constructed origin a blueprint does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "YPosition",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Single(0.0), DocCitation::new("ute.md: ReadEncounterFromGff is shared verbatim between the save-game and template callers with no branch inside the field readers, so a GIT instance carries over the same constructed origin a blueprint does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "ZPosition",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Constructed(DefaultValue::Single(0.0), DocCitation::new("ute.md: ReadEncounterFromGff is shared verbatim between the save-game and template callers with no branch inside the field readers, so a GIT instance carries over the same constructed origin a blueprint does")),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Geometry",
        expected_type: GffType::List,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(DocCitation::new("ute.md: the geometry fallback that synthesises a four-vertex box only fires under a spawn-position-override mode the encounter loader's sole caller never enables, so no real load path reaches it and an omitted list stays as already built"), ReaderSubstitute::NotDerived),
        children: Some(ENCOUNTER_GEOMETRY_CHILDREN),
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "SpawnPointList",
        expected_type: GffType::List,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::NotAConstant(
            DocCitation::new("ute.md: only reloaded if present and non-empty; omitting it leaves that list \
exactly as it already was, empty on a freshly built encounter"), ReaderSubstitute::NotDerived),
        children: Some(ENCOUNTER_SPAWN_POINT_CHILDREN),
        constraint: None,
        omit_at_default: None,
    },
];
