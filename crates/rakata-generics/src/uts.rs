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

use rakata_core::ResRef;
use rakata_formats::gff::get_u32_extended_signed;
use rakata_formats::schema::FromGff;
use rakata_formats::GENERIC_FILE_TYPE;
use rakata_formats::{
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffModel,
    GffStruct, GffValue,
};
use thiserror::Error;

/// Typed UTS model built from/to [`Gff`] data.
///
/// The three position labels are declared without members. A sound's placement
/// is carried by the `.git` instance that spawns it, so the blueprint's copy
/// is read and discarded.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(XPosition, wire = f32, stamped)]
#[gff_entry(YPosition, wire = f32, stamped)]
#[gff_entry(ZPosition, wire = f32, stamped)]
pub struct Uts {
    /// Sound template resref (`TemplateResRef`). Legacy Odyssey Engine artifact never natively evaluated by the KOTOR engine.
    #[gff(TemplateResRef, unexamined)]
    pub template_resref: ResRef,
    /// Sound tag (`Tag`).
    #[gff(Tag, unexamined)]
    pub tag: String,
    /// Localized sound name (`LocName`).
    #[gff(LocName, unexamined)]
    pub name: GffLocalizedString,
    /// Toolset comment (`Comment`).
    #[gff(Comment, unexamined)]
    pub comment: String,
    /// Active flag (`Active`).
    #[gff(Active, constructed = true)]
    pub active: bool,
    /// Continuous flag (`Continuous`).
    #[gff(Continuous, constructed)]
    pub continuous: bool,
    /// Looping flag (`Looping`).
    #[gff(Looping, constructed)]
    pub looping: bool,
    /// Positional flag (`Positional`).
    #[gff(Positional, constructed = true)]
    pub positional: bool,
    /// Random-position flag (`RandomPosition`).
    #[gff(RandomPosition, constructed)]
    pub random_position: bool,
    /// Random-pick flag (`Random`).
    #[gff(Random, constructed)]
    pub random_pick: bool,
    /// Elevation (`Elevation`). Legacy Odyssey Engine artifact never natively evaluated by the KOTOR engine.
    #[gff(Elevation, unexamined)]
    pub elevation: f32,
    /// Maximum distance (`MaxDistance`).
    #[gff(MaxDistance, constructed = 20.0)]
    pub max_distance: f32,
    /// Minimum distance (`MinDistance`).
    #[gff(MinDistance, constructed = 10.0)]
    pub min_distance: f32,
    /// Random range on X axis (`RandomRangeX`).
    #[gff(RandomRangeX, constructed)]
    pub random_range_x: f32,
    /// Random range on Y axis (`RandomRangeY`).
    #[gff(RandomRangeY, constructed)]
    pub random_range_y: f32,
    /// Interval (`Interval`).
    #[gff(Interval, manual_read, constructed)]
    pub interval: u32,
    /// Interval variation (`IntervalVrtn`).
    #[gff(IntervalVrtn, manual_read, constructed)]
    pub interval_variation: u32,
    /// Pitch variation (`PitchVariation`).
    #[gff(PitchVariation, constructed)]
    pub pitch_variation: f32,
    /// Priority (`Priority`). Legacy Odyssey Engine artifact never natively evaluated by the KOTOR engine.
    #[gff(Priority, unexamined)]
    pub priority: u8,
    /// Volume (`Volume`). Values above 127 exceed the engine boundary and may cause severe distortion or clipping.
    #[gff(Volume, constructed = 127)]
    pub volume: u8,
    /// Volume variation (`VolumeVrtn`).
    #[gff(VolumeVrtn, constructed)]
    pub volume_variation: u8,
    /// Hour restriction (`Hours`).
    #[gff(Hours, manual_read, constructed)]
    pub hours: u32,
    /// Time restriction (`Times`, canonical `UInt8`).
    #[gff(Times, manual_read, constructed = 3)]
    pub times: u8,
    /// Palette ID (`PaletteID`). Legacy Odyssey Engine artifact never natively evaluated by the KOTOR engine.
    #[gff(PaletteID, unexamined)]
    pub palette_id: u8,
    /// Fixed variance (`FixedVariance`).
    #[gff(FixedVariance, constructed = 1.0, omit = audited_constant(635))]
    pub fixed_variance: f32,
    /// Generated type (`GeneratedType`). Engine stores this as a single byte; values above 255 are aggressively truncated and corrupt behavior.
    #[gff(GeneratedType, manual_read, constructed, omit = audited_constant(635))]
    pub generated_type: u32,
    /// Sound entries (`Sounds`). If empty, the object is loaded as a completely dead node. Blank resrefs within the list are ignored and not mapped to playable memory.
    /// Every element is struct id `0` rather than its index.
    #[gff(Sounds, unexamined, list = UtsSound, element_id = 0)]
    pub sounds: Vec<UtsSound>,
}

impl Uts {
    /// Creates an empty UTS value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds typed UTS data from a parsed GFF container.
    ///
    /// # Errors
    ///
    /// Returns [`UtsError::UnsupportedFileType`] for a container that is
    /// neither `UTS ` nor the generic `GFF ` form, and
    /// [`UtsError::TypeMismatch`] for a `Times` of another width.
    pub fn from_gff(gff: &Gff) -> Result<Self, UtsError> {
        if gff.file_type != <Uts as FromGff>::MAGIC && gff.file_type != GENERIC_FILE_TYPE {
            return Err(UtsError::UnsupportedFileType(gff.file_type));
        }

        let root = &gff.root;
        let mut sound = Self::read_declared(root);

        // The four DWORD fields read through a wider ladder than the type's
        // own, accepting `Int16` and `Int8` as well. That tolerance belongs to
        // these fields rather than to `u32`, which is why it is here and not
        // in the impl. No vanilla file carries either width, so nothing
        // measured over the install would notice; the tolerance is the point.
        sound.hours = get_u32_extended_signed(root, "Hours").unwrap_or(0);
        sound.interval = get_u32_extended_signed(root, "Interval").unwrap_or(0);
        sound.interval_variation = get_u32_extended_signed(root, "IntervalVrtn").unwrap_or(0);
        sound.generated_type = get_u32_extended_signed(root, "GeneratedType").unwrap_or(0);

        // Read strictly rather than through the coercion ladder, so a
        // caller handing us a `Times` of another width learns about it.
        // The generated reader would have taken the fallback instead.
        sound.times = match root.field("Times") {
            Some(GffValue::UInt8(value)) => *value,
            Some(_) => {
                return Err(UtsError::TypeMismatch {
                    field: "Times",
                    expected: "UInt8",
                });
            }
            None => 3,
        };

        Ok(sound)
    }

    /// Converts this typed UTS value into a GFF container.
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);
        self.write_declared(&mut root);
        Gff::new(*b"UTS ", root)
    }
}

/// One entry of the `Sounds` list.
#[derive(Debug, Clone, PartialEq, Eq, GffModel)]
pub struct UtsSound {
    /// Sound resref (`Sound`).
    #[gff(Sound, unexamined)]
    pub sound: ResRef,
}

/// Errors produced while reading or writing typed UTS data.
#[derive(Debug, Error)]
pub enum UtsError {
    /// Source file type is not supported by this parser.
    #[error("unsupported UTS file type: {0:?}")]
    UnsupportedFileType([u8; 4]),
    /// A field is present at a width this parser does not accept.
    #[error("{field} must be {expected}")]
    TypeMismatch {
        /// The label that was the wrong width.
        field: &'static str,
        /// The width it has to be.
        expected: &'static str,
    },
    /// Underlying GFF parser/writer error.
    #[error(transparent)]
    Gff(#[from] GffBinaryError),
}

/// Reads typed UTS data from a reader at the current stream position.
///
/// # Errors
///
/// [`UtsError::Gff`] when the stream is not a readable GFF, and
/// [`UtsError::UnsupportedFileType`] when it is a GFF of some other format,
/// carrying the fourcc that was found.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_uts<R: Read>(reader: &mut R) -> Result<Uts, UtsError> {
    let gff = read_gff(reader)?;
    Uts::from_gff(&gff)
}

/// Reads typed UTS data directly from bytes.
///
/// # Errors
///
/// [`UtsError::Gff`] when `bytes` are not a readable GFF, and
/// [`UtsError::UnsupportedFileType`] when they are a GFF of some other format,
/// carrying the fourcc that was found.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_uts_from_bytes(bytes: &[u8]) -> Result<Uts, UtsError> {
    let gff = read_gff_from_bytes(bytes)?;
    Uts::from_gff(&gff)
}

/// Authors the UTS file the typed view describes, into a writer.
///
/// # Errors
///
/// [`UtsError::Gff`] when the writer fails or a value will not encode. The
/// typed view fixes the file type, so `UnsupportedFileType` cannot arise on
/// this side.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, uts))
)]
pub fn author_uts<W: Write>(writer: &mut W, uts: &Uts) -> Result<(), UtsError> {
    let gff = uts.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Authors the UTS file the typed view describes, as bytes.
///
/// # Errors
///
/// [`UtsError::Gff`] when a value will not encode. Writing into a `Vec` has no
/// I/O to fail at.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(uts)))]
pub fn author_uts_to_vec(uts: &Uts) -> Result<Vec<u8>, UtsError> {
    let mut cursor = Cursor::new(Vec::new());
    author_uts(&mut cursor, uts)?;
    Ok(cursor.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_formats::gff_label;
    use rakata_formats::schema::{HasSchema, Shape};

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
        let bytes = author_uts_to_vec(&uts).expect("write succeeds");
        let reparsed = read_uts_from_bytes(&bytes).expect("reparse succeeds");
        assert_eq!(reparsed, uts);
    }

    #[test]
    fn writes_times_as_canonical_u8() {
        let mut gff = read_gff_from_bytes(TEST_UTS).expect("fixture must parse");
        gff.root.fields.retain(|field| field.label != "Times");
        gff.root.push_field(gff_label!("Times"), GffValue::UInt8(3));

        let mut uts = Uts::from_gff(&gff).expect("typed parse");
        uts.times = 42;

        let rebuilt = uts.to_gff();
        assert_eq!(rebuilt.root.field("Times"), Some(&GffValue::UInt8(42)));
    }

    #[test]
    fn rejects_non_canonical_times_width() {
        let mut gff = read_gff_from_bytes(TEST_UTS).expect("fixture must parse");
        gff.root.fields.retain(|field| field.label != "Times");
        gff.root
            .push_field(gff_label!("Times"), GffValue::UInt32(3));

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

        let bytes = author_uts_to_vec(&uts).expect("write succeeds");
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
    fn a_mistyped_sounds_list_reads_as_empty() {
        let mut gff = read_gff_from_bytes(TEST_UTS).expect("fixture must parse");
        gff.root.fields.retain(|field| field.label != "Sounds");
        gff.root
            .push_field(gff_label!("Sounds"), GffValue::UInt32(123));

        let uts = Uts::from_gff(&gff).expect("a mistyped list is not a read failure");

        assert!(uts.sounds.is_empty());
    }

    #[test]
    fn write_uts_matches_direct_gff_writer() {
        let uts = read_uts_from_bytes(TEST_UTS).expect("fixture must parse");

        let via_typed = author_uts_to_vec(&uts).expect("typed write succeeds");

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
        let mut labels: Vec<&str> = schema.iter().map(|f| f.label.as_str()).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in UTS schema");
    }

    #[test]
    fn schema_sounds_carries_its_element() {
        let sounds = Uts::schema()
            .iter()
            .find(|f| f.label.as_str() == "Sounds")
            .expect("Sounds is declared");
        let Shape::List { element, .. } = sounds.shape else {
            panic!("Sounds is a list");
        };
        assert_eq!(element.iter().map(|p| p.len()).sum::<usize>(), 1);
    }
}
