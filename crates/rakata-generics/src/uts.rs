//! UTS (`.uts`) typed generic wrapper.
//!
//! Sound objects are positional ambient audio emitters: environmental hums,
//! randomised crowd chatter, localised loops. Spatial coordinates plus
//! randomised pitch, interval and volume.
//!
//! ## Scope of this slice
//! - Typed access for all sound identity/configuration fields.
//! - Typed handling for the `Sounds` list entries.
//!
//! ## Field Layout
//! ```text
//! UTS root struct
//! +-- TemplateResRef / Tag / LocName / Comment
//! +-- Active / Continuous / Looping / Positional / RandomPosition / Random
//! +-- Elevation / MinDistance / MaxDistance
//! +-- RandomRangeX / RandomRangeY
//! +-- Interval / IntervalVrtn / PitchVariation / FixedVariance
//! +-- Priority / Volume / VolumeVrtn
//! +-- Hours / Times / PaletteID
//! +-- Sounds                          (List<Struct>)
//!     `-- Sound
//! ```

use std::io::{Cursor, Read, Write};

use rakata_core::{ResRef, StrRef};
use rakata_formats::gff::get_u32_extended_signed as get_u32;
use rakata_formats::gff::upsert_unless_default;
use rakata_formats::gff::{
    get_bool, get_f32, get_locstring, get_resref, get_string, get_u8, upsert_field,
};
use rakata_formats::{
    gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffSchema, GffType,
        OmitAtDefault, OmitWhen, ReaderSubstitute,
    },
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffStruct,
    GffValue,
};
use thiserror::Error;

/// Typed UTS model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq)]
pub struct Uts {
    /// Sound template resref (`TemplateResRef`). Legacy Odyssey Engine artifact never natively evaluated by the KOTOR engine.
    pub template_resref: ResRef,
    /// Sound tag (`Tag`).
    pub tag: String,
    /// Localized sound name (`LocName`).
    pub name: GffLocalizedString,
    /// Toolset comment (`Comment`).
    pub comment: String,
    /// Active flag (`Active`).
    pub active: bool,
    /// Continuous flag (`Continuous`).
    pub continuous: bool,
    /// Looping flag (`Looping`).
    pub looping: bool,
    /// Positional flag (`Positional`).
    pub positional: bool,
    /// Random-position flag (`RandomPosition`).
    pub random_position: bool,
    /// Random-pick flag (`Random`).
    pub random_pick: bool,
    /// Elevation (`Elevation`). Legacy Odyssey Engine artifact never natively evaluated by the KOTOR engine.
    pub elevation: f32,
    /// Maximum distance (`MaxDistance`).
    pub max_distance: f32,
    /// Minimum distance (`MinDistance`).
    pub min_distance: f32,
    /// Random range on X axis (`RandomRangeX`).
    pub random_range_x: f32,
    /// Random range on Y axis (`RandomRangeY`).
    pub random_range_y: f32,
    /// Interval (`Interval`).
    pub interval: u32,
    /// Interval variation (`IntervalVrtn`).
    pub interval_variation: u32,
    /// Pitch variation (`PitchVariation`).
    pub pitch_variation: f32,
    /// Priority (`Priority`). Legacy Odyssey Engine artifact never natively evaluated by the KOTOR engine.
    pub priority: u8,
    /// Volume (`Volume`). Values above 127 exceed the engine boundary and may cause severe distortion or clipping.
    pub volume: u8,
    /// Volume variation (`VolumeVrtn`).
    pub volume_variation: u8,
    /// Hour restriction (`Hours`).
    pub hours: u32,
    /// Time restriction (`Times`, canonical `UInt8`).
    pub times: u8,
    /// Palette ID (`PaletteID`). Legacy Odyssey Engine artifact never natively evaluated by the KOTOR engine.
    pub palette_id: u8,
    /// Fixed variance (`FixedVariance`).
    pub fixed_variance: f32,
    /// Generated type (`GeneratedType`). Engine stores this as a single byte; values above 255 are aggressively truncated and corrupt behavior.
    pub generated_type: u32,
    /// Sound entries (`Sounds`). If empty, the object is loaded as a completely dead node. Blank resrefs within the list are ignored and not mapped to playable memory.
    pub sounds: Vec<UtsSound>,
}

impl Default for Uts {
    fn default() -> Self {
        Self {
            template_resref: ResRef::blank(),
            tag: String::new(),
            name: GffLocalizedString::new(StrRef::invalid()),
            comment: String::new(),
            active: true,
            continuous: false,
            looping: false,
            positional: true,
            random_position: false,
            random_pick: false,
            elevation: 0.0,
            max_distance: 20.0,
            min_distance: 10.0,
            random_range_x: 0.0,
            random_range_y: 0.0,
            interval: 0,
            interval_variation: 0,
            pitch_variation: 0.0,
            priority: 0,
            volume: 127,
            volume_variation: 0,
            hours: 0,
            times: 3,
            palette_id: 0,
            fixed_variance: 1.0,
            generated_type: 0,
            sounds: Vec::new(),
        }
    }
}

impl Uts {
    /// Creates an empty UTS value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds typed UTS data from a parsed GFF container.
    pub fn from_gff(gff: &Gff) -> Result<Self, UtsError> {
        if gff.file_type != *b"UTS " && gff.file_type != *b"GFF " {
            return Err(UtsError::UnsupportedFileType(gff.file_type));
        }

        let root = &gff.root;

        let sounds = match root.field("Sounds") {
            Some(GffValue::List(sound_structs)) => sound_structs
                .iter()
                .map(UtsSound::from_struct)
                .collect::<Vec<_>>(),
            Some(_) => {
                return Err(UtsError::TypeMismatch {
                    field: "Sounds",
                    expected: "List",
                });
            }
            None => Vec::new(),
        };

        // TODO(rakata-generics/uts): add explicit runtime-evidence coverage for
        // additional CSWSSoundObject loader defaults if parity targets require
        // more than current field-level template mapping.
        Ok(Self {
            template_resref: get_resref(root, "TemplateResRef").unwrap_or_default(),
            tag: get_string(root, "Tag").unwrap_or_default(),
            name: get_locstring(root, "LocName")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            comment: get_string(root, "Comment").unwrap_or_default(),
            active: get_bool(root, "Active").unwrap_or(true),
            continuous: get_bool(root, "Continuous").unwrap_or(false),
            looping: get_bool(root, "Looping").unwrap_or(false),
            positional: get_bool(root, "Positional").unwrap_or(true),
            random_position: get_bool(root, "RandomPosition").unwrap_or(false),
            random_pick: get_bool(root, "Random").unwrap_or(false),
            elevation: get_f32(root, "Elevation").unwrap_or(0.0),
            max_distance: get_f32(root, "MaxDistance").unwrap_or(20.0),
            min_distance: get_f32(root, "MinDistance").unwrap_or(10.0),
            random_range_x: get_f32(root, "RandomRangeX").unwrap_or(0.0),
            random_range_y: get_f32(root, "RandomRangeY").unwrap_or(0.0),
            interval: get_u32(root, "Interval").unwrap_or(0),
            interval_variation: get_u32(root, "IntervalVrtn").unwrap_or(0),
            pitch_variation: get_f32(root, "PitchVariation").unwrap_or(0.0),
            priority: get_u8(root, "Priority").unwrap_or(0),
            volume: get_u8(root, "Volume").unwrap_or(127),
            volume_variation: get_u8(root, "VolumeVrtn").unwrap_or(0),
            hours: get_u32(root, "Hours").unwrap_or(0),
            times: match root.field("Times") {
                Some(GffValue::UInt8(value)) => *value,
                Some(_) => {
                    return Err(UtsError::TypeMismatch {
                        field: "Times",
                        expected: "UInt8",
                    });
                }
                None => 3,
            },
            palette_id: get_u8(root, "PaletteID").unwrap_or(0),
            fixed_variance: get_f32(root, "FixedVariance").unwrap_or(1.0),
            generated_type: get_u32(root, "GeneratedType").unwrap_or(0),
            sounds,
        })
    }

    /// Converts this typed UTS value into a GFF container.
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);

        upsert_field(
            &mut root,
            "TemplateResRef",
            GffValue::ResRef(self.template_resref),
        );
        upsert_field(&mut root, "Tag", GffValue::String(self.tag.clone()));
        upsert_field(
            &mut root,
            "LocName",
            GffValue::LocalizedString(self.name.clone()),
        );
        upsert_field(&mut root, "Comment", GffValue::String(self.comment.clone()));

        upsert_field(&mut root, "Active", GffValue::UInt8(u8::from(self.active)));
        upsert_field(
            &mut root,
            "Continuous",
            GffValue::UInt8(u8::from(self.continuous)),
        );
        upsert_field(
            &mut root,
            "Looping",
            GffValue::UInt8(u8::from(self.looping)),
        );
        upsert_field(
            &mut root,
            "Positional",
            GffValue::UInt8(u8::from(self.positional)),
        );
        upsert_field(
            &mut root,
            "RandomPosition",
            GffValue::UInt8(u8::from(self.random_position)),
        );
        upsert_field(
            &mut root,
            "Random",
            GffValue::UInt8(u8::from(self.random_pick)),
        );

        upsert_field(&mut root, "Elevation", GffValue::Single(self.elevation));
        upsert_field(
            &mut root,
            "MaxDistance",
            GffValue::Single(self.max_distance),
        );
        upsert_field(
            &mut root,
            "MinDistance",
            GffValue::Single(self.min_distance),
        );
        upsert_field(
            &mut root,
            "RandomRangeX",
            GffValue::Single(self.random_range_x),
        );
        upsert_field(
            &mut root,
            "RandomRangeY",
            GffValue::Single(self.random_range_y),
        );

        upsert_field(&mut root, "Interval", GffValue::UInt32(self.interval));
        upsert_field(
            &mut root,
            "IntervalVrtn",
            GffValue::UInt32(self.interval_variation),
        );
        upsert_field(
            &mut root,
            "PitchVariation",
            GffValue::Single(self.pitch_variation),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "FixedVariance",
            GffValue::Single(self.fixed_variance),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "GeneratedType",
            GffValue::UInt32(self.generated_type),
        );

        upsert_field(&mut root, "Priority", GffValue::UInt8(self.priority));
        upsert_field(&mut root, "Volume", GffValue::UInt8(self.volume));
        upsert_field(
            &mut root,
            "VolumeVrtn",
            GffValue::UInt8(self.volume_variation),
        );

        upsert_field(&mut root, "Hours", GffValue::UInt32(self.hours));
        upsert_field(&mut root, "Times", GffValue::UInt8(self.times));
        upsert_field(&mut root, "PaletteID", GffValue::UInt8(self.palette_id));

        let sound_structs = self
            .sounds
            .iter()
            .enumerate()
            .map(|(index, sound)| sound.to_struct(index))
            .collect::<Vec<GffStruct>>();
        upsert_field(&mut root, "Sounds", GffValue::List(sound_structs));

        Gff::new(*b"UTS ", root)
    }
}

/// One UTS sound entry from the `Sounds` list.
#[derive(Debug, Clone, PartialEq)]
pub struct UtsSound {
    /// Sound resref (`Sound`).
    pub sound: ResRef,
}

impl UtsSound {
    pub(crate) fn from_struct(structure: &GffStruct) -> Self {
        Self {
            sound: get_resref(structure, "Sound").unwrap_or_default(),
        }
    }

    pub(crate) fn to_struct(&self, index: usize) -> GffStruct {
        let mut structure =
            GffStruct::new(i32::try_from(index).expect("sound entry index fits i32"));
        upsert_field(&mut structure, "Sound", GffValue::ResRef(self.sound));
        structure
    }
}

/// Errors produced while reading or writing typed UTS data.
#[derive(Debug, Error)]
pub enum UtsError {
    /// Source file type is not supported by this parser.
    #[error("unsupported UTS file type: {0:?}")]
    UnsupportedFileType([u8; 4]),
    /// A required container field had an unexpected runtime type.
    #[error("UTS field `{field}` has incompatible type (expected {expected})")]
    TypeMismatch {
        /// Field label where mismatch occurred.
        field: &'static str,
        /// Expected runtime value kind.
        expected: &'static str,
    },
    /// Underlying GFF parser/writer error.
    #[error(transparent)]
    Gff(#[from] GffBinaryError),
}

/// Reads typed UTS data from a reader at the current stream position.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_uts<R: Read>(reader: &mut R) -> Result<Uts, UtsError> {
    let gff = read_gff(reader)?;
    Uts::from_gff(&gff)
}

/// Reads typed UTS data directly from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_uts_from_bytes(bytes: &[u8]) -> Result<Uts, UtsError> {
    let gff = read_gff_from_bytes(bytes)?;
    Uts::from_gff(&gff)
}

/// Writes typed UTS data to an output writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, uts))
)]
pub fn write_uts<W: Write>(writer: &mut W, uts: &Uts) -> Result<(), UtsError> {
    let gff = uts.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Serializes typed UTS data into a byte vector.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(uts)))]
pub fn write_uts_to_vec(uts: &Uts) -> Result<Vec<u8>, UtsError> {
    let mut cursor = Cursor::new(Vec::new());
    write_uts(&mut cursor, uts)?;
    Ok(cursor.into_inner())
}

/// UTS `Sounds` list entry child schema.
pub(crate) static SOUNDS_CHILDREN: &[FieldSchema] = &[FieldSchema {
    label: "Sound",
    expected_type: GffType::ResRef,
    life: FieldLife::Unexamined,
    required: false,
    absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
    children: None,
    constraint: None,
    omit_at_default: None,
}];

impl GffSchema for Uts {
    fn schema() -> &'static [FieldSchema] {
        static SCHEMA: &[FieldSchema] = &[
            // --- Engine-read scalars (23) ---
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
                label: "Active",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(1), DocCitation::new("uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Positional",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(1), DocCitation::new("uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Looping",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Volume",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(127), DocCitation::new("uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "VolumeVrtn",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Times",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(3), DocCitation::new("uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "PitchVariation",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Single(0.0), DocCitation::new("uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Hours",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt32(0), DocCitation::new("uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "GeneratedType",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt32(0), DocCitation::new("uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 635,
            }),
            },
            FieldSchema {
                label: "Interval",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt32(0), DocCitation::new("uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "IntervalVrtn",
                expected_type: GffType::UInt32,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt32(0), DocCitation::new("uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "MinDistance",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Single(10.0), DocCitation::new("uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "MaxDistance",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Single(20.0), DocCitation::new("uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Continuous",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Random",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "FixedVariance",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Single(1.0), DocCitation::new("uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 635,
            }),
            },
            FieldSchema {
                label: "RandomPosition",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "RandomRangeX",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Single(0.0), DocCitation::new("uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "RandomRangeY",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::Single(0.0), DocCitation::new("uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "XPosition",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("uts.md: XPosition, YPosition and ZPosition are the one trio in Load that falls back to a fixed literal of 0.0 each rather than the constructor's carried-over value")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "YPosition",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("uts.md: XPosition, YPosition and ZPosition are the one trio in Load that falls back to a fixed literal of 0.0 each rather than the constructor's carried-over value")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ZPosition",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("uts.md: XPosition, YPosition and ZPosition are the one trio in Load that falls back to a fixed literal of 0.0 each rather than the constructor's carried-over value")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            // --- Engine-read list ---
            FieldSchema {
                label: "Sounds",
                expected_type: GffType::List,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: Some(SOUNDS_CHILDREN),
                constraint: None,
                omit_at_default: None,
            },
            // --- Toolset-only fields (6) ---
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
                label: "LocName",
                expected_type: GffType::LocalizedString,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Comment",
                expected_type: GffType::String,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Elevation",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Priority",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "PaletteID",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
        ];
        SCHEMA
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_UTS: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.uts"
    ));
    const K1_UTS: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test_k1.uts"
    ));

    #[test]
    fn reads_core_uts_fields_from_fixture() {
        let uts = read_uts_from_bytes(TEST_UTS).expect("fixture must parse");

        assert_eq!(uts.tag, "3Csounds");
        assert_eq!(uts.template_resref, "3csounds");
        assert_eq!(uts.name.string_ref.raw(), 128_551);
        assert_eq!(uts.comment, "comment");

        assert!(uts.active);
        assert!(uts.continuous);
        assert!(uts.looping);
        assert!(uts.positional);
        assert!(uts.random_position);
        assert!(uts.random_pick);

        assert_eq!(uts.elevation, 1.5);
        assert_eq!(uts.min_distance, 5.0);
        assert_eq!(uts.max_distance, 8.0);
        assert_eq!(uts.random_range_x, 0.1);
        assert_eq!(uts.random_range_y, 0.2);
        assert_eq!(uts.interval, 4_000);
        assert_eq!(uts.interval_variation, 100);
        assert_eq!(uts.pitch_variation, 0.1);
        assert_eq!(uts.priority, 22);
        assert_eq!(uts.hours, 0);
        assert_eq!(uts.times, 3);
        assert_eq!(uts.volume, 120);
        assert_eq!(uts.volume_variation, 7);
        assert_eq!(uts.palette_id, 6);
        assert_eq!(uts.generated_type, 0);

        assert_eq!(uts.sounds.len(), 4);
        assert_eq!(uts.sounds[0].sound, "c_drdastro_dead");
        assert_eq!(uts.sounds[1].sound, "c_drdastro_atk1");
        assert_eq!(uts.sounds[2].sound, "p_t3-m4_dead");
        assert_eq!(uts.sounds[3].sound, "c_drdastro_atk2");
    }

    #[test]
    fn reads_k1_fixture_variant() {
        let uts = read_uts_from_bytes(K1_UTS).expect("fixture must parse");

        assert_eq!(uts.tag, "computersoundsrnd");
        assert_eq!(uts.template_resref, "computersoundsrn");
        assert_eq!(uts.name.string_ref.raw(), 45_774);
        assert_eq!(uts.comment, "");

        assert!(uts.active);
        assert!(uts.continuous);
        assert!(!uts.looping);
        assert!(uts.positional);
        assert!(!uts.random_position);
        assert!(uts.random_pick);

        assert_eq!(uts.min_distance, 3.0);
        assert_eq!(uts.max_distance, 10.0);
        assert_eq!(uts.interval, 7_000);
        assert_eq!(uts.interval_variation, 4_000);
        assert_eq!(uts.volume, 70);
        assert_eq!(uts.volume_variation, 0);
        assert_eq!(uts.generated_type, 0);

        assert_eq!(uts.sounds.len(), 3);
        assert_eq!(uts.sounds[2].sound, "as_el_compsnd_04");
    }

    #[test]
    fn all_fields_survive_typed_roundtrip() {
        let uts = read_uts_from_bytes(TEST_UTS).expect("fixture must parse");
        let bytes = write_uts_to_vec(&uts).expect("write succeeds");
        let reparsed = read_uts_from_bytes(&bytes).expect("reparse succeeds");
        assert_eq!(reparsed, uts);
    }

    #[test]
    fn writes_times_as_canonical_u8() {
        let mut gff = read_gff_from_bytes(TEST_UTS).expect("fixture must parse");
        gff.root.fields.retain(|field| field.label != "Times");
        gff.root.push_field("Times", GffValue::UInt8(3));

        let mut uts = Uts::from_gff(&gff).expect("typed parse");
        uts.times = 42;

        let rebuilt = uts.to_gff();
        assert_eq!(rebuilt.root.field("Times"), Some(&GffValue::UInt8(42)));
    }

    #[test]
    fn rejects_non_canonical_times_width() {
        let mut gff = read_gff_from_bytes(TEST_UTS).expect("fixture must parse");
        gff.root.fields.retain(|field| field.label != "Times");
        gff.root.push_field("Times", GffValue::UInt32(3));

        let err = Uts::from_gff(&gff).expect_err("non-canonical Times width must be rejected");
        assert!(matches!(
            err,
            UtsError::TypeMismatch {
                field: "Times",
                expected: "UInt8",
            }
        ));
    }

    #[test]
    fn typed_edits_roundtrip_through_gff_writer() {
        let mut uts = read_uts_from_bytes(TEST_UTS).expect("fixture must parse");
        uts.tag = "3Csounds_rust".into();
        uts.sounds[0].sound = ResRef::new("rust_sound").expect("valid test resref");
        uts.volume = 90;

        let bytes = write_uts_to_vec(&uts).expect("write succeeds");
        let reparsed = read_uts_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(reparsed.tag, "3Csounds_rust");
        assert_eq!(reparsed.sounds[0].sound, "rust_sound");
        assert_eq!(reparsed.volume, 90);
    }

    #[test]
    fn read_uts_from_reader_matches_bytes_path() {
        let mut cursor = Cursor::new(TEST_UTS);
        let via_reader = read_uts(&mut cursor).expect("reader parse succeeds");
        let via_bytes = read_uts_from_bytes(TEST_UTS).expect("bytes parse succeeds");

        assert_eq!(via_reader, via_bytes);
    }

    #[test]
    fn rejects_non_uts_file_type() {
        let mut gff = read_gff_from_bytes(TEST_UTS).expect("fixture must parse");
        gff.file_type = *b"UTP ";

        let err = Uts::from_gff(&gff).expect_err("UTP must be rejected as UTS input");
        assert!(matches!(
            err,
            UtsError::UnsupportedFileType(file_type) if file_type == *b"UTP "
        ));
    }

    #[test]
    fn type_mismatch_on_sounds_list_is_error() {
        let mut gff = read_gff_from_bytes(TEST_UTS).expect("fixture must parse");
        gff.root.fields.retain(|field| field.label != "Sounds");
        gff.root.push_field("Sounds", GffValue::UInt32(123));

        let err = Uts::from_gff(&gff).expect_err("type mismatch must be rejected");
        assert!(matches!(
            err,
            UtsError::TypeMismatch {
                field: "Sounds",
                expected: "List",
            }
        ));
    }

    #[test]
    fn write_uts_matches_direct_gff_writer() {
        let uts = read_uts_from_bytes(TEST_UTS).expect("fixture must parse");

        let via_typed = write_uts_to_vec(&uts).expect("typed write succeeds");

        let mut direct = Cursor::new(Vec::new());
        write_gff(&mut direct, &uts.to_gff()).expect("direct write succeeds");

        assert_eq!(via_typed, direct.into_inner());
    }

    #[test]
    fn schema_field_count() {
        assert_eq!(Uts::schema().len(), 30); // 23 engine + 1 list + 6 toolset
    }

    #[test]
    fn schema_no_duplicate_labels() {
        let schema = Uts::schema();
        let mut labels: Vec<&str> = schema.iter().map(|f| f.label).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in UTS schema");
    }

    #[test]
    fn schema_sounds_has_children() {
        let sounds = Uts::schema()
            .iter()
            .find(|f| f.label == "Sounds")
            .expect("test fixture must be valid");
        assert!(sounds.children.is_some());
        assert_eq!(
            sounds.children.expect("test fixture must be valid").len(),
            1
        );
    }
}
