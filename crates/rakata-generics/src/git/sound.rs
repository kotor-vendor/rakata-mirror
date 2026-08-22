//! Sound placements in a GIT.

use rakata_core::ResRef;
use rakata_formats::{
    gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffType, ReaderSubstitute,
    },
    GffStruct, GffValue, GffView,
};

use super::object_id_or_invalid;
use crate::shared::ObjectId;

use rakata_formats::gff::{
    get_bool, get_f32, get_resref, get_string, get_u32, get_u8, upsert_field,
};
use rakata_formats::gff_label;

/// One entry of a placed sound's `Sounds` list.
///
/// A copy of `Uts`'s element while the two vocabularies coexist. The label is
/// recorded identically on both sides -- same type, same absent-value, same
/// substitute -- so this collapses back into one type when GIT moves and its
/// element schema is the new one.
#[derive(Debug, Clone, PartialEq, Eq, GffView)]
pub struct UtsSound {
    /// Sound resref (`Sound`).
    #[gff("Sound", life = unexamined, absent = unexamined(""))]
    pub sound: ResRef,
}

impl UtsSound {
    pub(crate) fn from_struct(structure: &GffStruct) -> Self {
        Self::read_declared_fields(structure)
    }

    pub(crate) fn to_struct(&self, index: usize) -> GffStruct {
        let mut structure =
            GffStruct::new(i32::try_from(index).expect("sound entry index fits i32"));
        self.write_declared_fields(&mut structure);
        structure
    }
}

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
    pub object_id: ObjectId,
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
            gff_label!("TemplateResRef"),
            GffValue::ResRef(self.template_resref),
        );
        upsert_field(
            &mut s,
            gff_label!("GeneratedType"),
            GffValue::UInt32(self.generated_type),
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
            gff_label!("ObjectId"),
            GffValue::UInt32(self.object_id.get()),
        );
        s
    }
}

/// GIT `SoundList` entry child schema (struct type 6).
pub(crate) static SOUND_LIST_CHILDREN: &[FieldSchema] = &[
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
        label: "GeneratedType",
        expected_type: GffType::UInt32,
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
        label: "Active",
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
        label: "Continuous",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "FixedVariance",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Hours",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Interval",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "IntervalVrtn",
        expected_type: GffType::UInt32,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Looping",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "MaxDistance",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "MinDistance",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "PitchVariation",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Positional",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Random",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "RandomPosition",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "RandomRangeX",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "RandomRangeY",
        expected_type: GffType::Single,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Sounds",
        expected_type: GffType::List,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: Some(UtsSound::DECLARED_SCHEMA),
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Tag",
        expected_type: GffType::String,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Times",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "Volume",
        expected_type: GffType::UInt8,
        life: FieldLife::Unexamined,
        required: false,
        absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
        children: None,
        constraint: None,
        omit_at_default: None,
    },
    FieldSchema {
        label: "VolumeVrtn",
        expected_type: GffType::UInt8,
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

// Sound emitters as stored inside a save game.
//
// A static `.git` sound is a placement referencing a `.uts`. A savegame
// sound carries the whole emitter inline: its playlist, its timing, and
// whether it is currently active.
//
// A sound has a position but no orientation, which is the one place the
// saved object types diverge from every other list. The engine writes
// `XPosition` / `YPosition` / `ZPosition` and nothing else.
//
// ## What is not modelled
//
// `ActionList`, `VarTable` and `SWVarTable` are live runtime state whose
// layouts are only partly audited, and they are skipped for the same reason
// [`SavedCreature`](crate::saved_creature::SavedCreature) skips them.

/// A sound emitter as stored inside a save game's module `GIT`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SavedSound {
    /// Object tag (`Tag`).
    pub tag: String,
    /// Runtime object id (`ObjectId`).
    pub object_id: ObjectId,
    /// Accepts scripted commands (`Commandable`).
    pub commandable: bool,

    /// Currently emitting (`Active`).
    pub active: bool,
    /// Restarts the playlist when it ends (`Looping`).
    pub looping: bool,
    /// Plays without gaps between entries (`Continuous`).
    pub continuous: bool,
    /// Shuffles the playlist (`Random`).
    pub random: bool,
    /// Moves the emitter between plays (`RandomPosition`).
    pub random_position: bool,
    /// Attenuates with distance (`Positional`).
    pub positional: bool,

    /// Playlist entries (`Sounds`). The element shape matches a `.uts`
    /// entry, so this reuses [`UtsSound`].
    pub sounds: Vec<UtsSound>,
    /// Repeat count (`Times`).
    pub times: u8,
    /// Hour mask the emitter is awake for (`Hours`).
    pub hours: u32,
    /// Gap between plays, in milliseconds (`Interval`).
    pub interval: u32,
    /// Random variance added to the gap (`IntervalVrtn`).
    pub interval_variation: u32,
    /// Playback source kind (`GeneratedType`).
    pub generated_type: u32,

    /// Volume (`Volume`).
    pub volume: u8,
    /// Random volume variance (`VolumeVrtn`).
    pub volume_variation: u8,
    /// Random pitch variance (`PitchVariation`).
    pub pitch_variation: f32,
    /// Fixed pitch variance (`FixedVariance`).
    pub fixed_variance: f32,
    /// Distance at which attenuation starts (`MinDistance`).
    pub min_distance: f32,
    /// Distance at which the sound is inaudible (`MaxDistance`).
    pub max_distance: f32,
    /// Random reposition range along X (`RandomRangeX`).
    pub random_range_x: f32,
    /// Random reposition range along Y (`RandomRangeY`).
    pub random_range_y: f32,

    /// World X position (`XPosition`).
    pub x_position: f32,
    /// World Y position (`YPosition`).
    pub y_position: f32,
    /// World Z position (`ZPosition`).
    pub z_position: f32,
}

impl SavedSound {
    /// Creates an empty saved sound.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads one saved `SoundList` element.
    pub fn from_struct(structure: &GffStruct) -> Self {
        Self {
            tag: get_string(structure, "Tag").unwrap_or_default(),
            object_id: object_id_or_invalid(structure),
            commandable: get_bool(structure, "Commandable").unwrap_or(false),

            active: get_bool(structure, "Active").unwrap_or(false),
            looping: get_bool(structure, "Looping").unwrap_or(false),
            continuous: get_bool(structure, "Continuous").unwrap_or(false),
            random: get_bool(structure, "Random").unwrap_or(false),
            random_position: get_bool(structure, "RandomPosition").unwrap_or(false),
            positional: get_bool(structure, "Positional").unwrap_or(false),

            sounds: match structure.field("Sounds") {
                Some(GffValue::List(entries)) => {
                    entries.iter().map(UtsSound::from_struct).collect()
                }
                _ => Vec::new(),
            },
            times: get_u8(structure, "Times").unwrap_or(0),
            hours: get_u32(structure, "Hours").unwrap_or(0),
            interval: get_u32(structure, "Interval").unwrap_or(0),
            interval_variation: get_u32(structure, "IntervalVrtn").unwrap_or(0),
            generated_type: get_u32(structure, "GeneratedType").unwrap_or(0),

            volume: get_u8(structure, "Volume").unwrap_or(0),
            volume_variation: get_u8(structure, "VolumeVrtn").unwrap_or(0),
            pitch_variation: get_f32(structure, "PitchVariation").unwrap_or(0.0),
            fixed_variance: get_f32(structure, "FixedVariance").unwrap_or(0.0),
            min_distance: get_f32(structure, "MinDistance").unwrap_or(0.0),
            max_distance: get_f32(structure, "MaxDistance").unwrap_or(0.0),
            random_range_x: get_f32(structure, "RandomRangeX").unwrap_or(0.0),
            random_range_y: get_f32(structure, "RandomRangeY").unwrap_or(0.0),

            x_position: get_f32(structure, "XPosition").unwrap_or(0.0),
            y_position: get_f32(structure, "YPosition").unwrap_or(0.0),
            z_position: get_f32(structure, "ZPosition").unwrap_or(0.0),
        }
    }

    /// Writes this sound back into a `SoundList` element.
    pub fn to_struct(&self, index: usize) -> GffStruct {
        let mut s = GffStruct::new(i32::try_from(index).expect("sound index fits i32"));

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
            gff_label!("Commandable"),
            GffValue::UInt8(self.commandable.into()),
        );

        upsert_field(
            &mut s,
            gff_label!("Active"),
            GffValue::UInt8(self.active.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("Looping"),
            GffValue::UInt8(self.looping.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("Continuous"),
            GffValue::UInt8(self.continuous.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("Random"),
            GffValue::UInt8(self.random.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("RandomPosition"),
            GffValue::UInt8(self.random_position.into()),
        );
        upsert_field(
            &mut s,
            gff_label!("Positional"),
            GffValue::UInt8(self.positional.into()),
        );

        upsert_field(
            &mut s,
            gff_label!("Sounds"),
            GffValue::List(
                self.sounds
                    .iter()
                    .enumerate()
                    .map(|(index, sound)| sound.to_struct(index))
                    .collect(),
            ),
        );
        upsert_field(&mut s, gff_label!("Times"), GffValue::UInt8(self.times));
        upsert_field(&mut s, gff_label!("Hours"), GffValue::UInt32(self.hours));
        upsert_field(
            &mut s,
            gff_label!("Interval"),
            GffValue::UInt32(self.interval),
        );
        upsert_field(
            &mut s,
            gff_label!("IntervalVrtn"),
            GffValue::UInt32(self.interval_variation),
        );
        upsert_field(
            &mut s,
            gff_label!("GeneratedType"),
            GffValue::UInt32(self.generated_type),
        );

        upsert_field(&mut s, gff_label!("Volume"), GffValue::UInt8(self.volume));
        upsert_field(
            &mut s,
            gff_label!("VolumeVrtn"),
            GffValue::UInt8(self.volume_variation),
        );
        upsert_field(
            &mut s,
            gff_label!("PitchVariation"),
            GffValue::Single(self.pitch_variation),
        );
        upsert_field(
            &mut s,
            gff_label!("FixedVariance"),
            GffValue::Single(self.fixed_variance),
        );
        upsert_field(
            &mut s,
            gff_label!("MinDistance"),
            GffValue::Single(self.min_distance),
        );
        upsert_field(
            &mut s,
            gff_label!("MaxDistance"),
            GffValue::Single(self.max_distance),
        );
        upsert_field(
            &mut s,
            gff_label!("RandomRangeX"),
            GffValue::Single(self.random_range_x),
        );
        upsert_field(
            &mut s,
            gff_label!("RandomRangeY"),
            GffValue::Single(self.random_range_y),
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

        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_core::ResRef;

    fn sample() -> SavedSound {
        SavedSound {
            tag: "amb_wind".to_string(),
            object_id: ObjectId::new(0x8000_0004),
            active: true,
            looping: true,
            positional: true,
            sounds: vec![
                UtsSound {
                    sound: ResRef::new("as_wind_01").expect("valid resref"),
                },
                UtsSound {
                    sound: ResRef::new("as_wind_02").expect("valid resref"),
                },
            ],
            interval: 4000,
            volume: 90,
            min_distance: 1.0,
            max_distance: 30.0,
            x_position: 8.0,
            ..SavedSound::default()
        }
    }

    #[test]
    fn round_trips_through_a_list_element() {
        let sound = sample();

        let parsed = SavedSound::from_struct(&sound.to_struct(0));

        assert_eq!(parsed, sound);
    }

    #[test]
    fn carries_a_position_but_no_orientation() {
        // Sounds are the one saved list with no orientation fields at all.
        let written = sample().to_struct(0);

        assert!(written.field("XPosition").is_some());
        assert!(written.field("XOrientation").is_none());
        assert!(written.field("YOrientation").is_none());
        assert!(written.field("ZOrientation").is_none());
    }
}
