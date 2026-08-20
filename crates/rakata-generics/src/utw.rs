//! UTW (`.utw`) typed generic wrapper.
//!
//! Waypoints are invisible logic markers: named static coordinates in an area
//! that patrol routes, spawn points, camera focal points and the player's map
//! pins refer to. Nothing renders them.
//!
//! ## Field Layout
//! ```text
//! UTW root struct
//! +-- TemplateResRef / Tag / LocalizedName
//! +-- Appearance / PaletteID / Comment
//! +-- HasMapNote / MapNoteEnabled / MapNote
//! +-- Description / LinkedTo
//! +-- XPosition / YPosition / ZPosition
//! +-- XOrientation / YOrientation / ZOrientation
//! ```

use std::io::{Cursor, Read, Write};

use rakata_core::{ResRef, StrRef};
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

/// Typed UTW model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq)]
pub struct Utw {
    /// Waypoint template resref (`TemplateResRef`).
    pub template_resref: ResRef,
    /// Waypoint tag (`Tag`).
    pub tag: String,
    /// Localized waypoint name (`LocalizedName`).
    pub name: GffLocalizedString,
    /// Waypoint appearance id (`Appearance`).
    pub appearance_id: u8,
    /// Has-map-note flag (`HasMapNote`).
    pub has_map_note: bool,
    /// Map-note-enabled flag (`MapNoteEnabled`). Engine ignores this if `has_map_note` is false.
    pub map_note_enabled: bool,
    /// Localized map note (`MapNote`). Engine ignores this if `has_map_note` is false.
    pub map_note: GffLocalizedString,
    /// Palette id (`PaletteID`).
    pub palette_id: u8,
    /// Toolset comment (`Comment`).
    pub comment: String,
    /// Deprecated linked target (`LinkedTo`).
    pub linked_to: String,
    /// Deprecated localized description (`Description`).
    pub description: GffLocalizedString,
    /// World X position (`XPosition`).
    pub x_position: f32,
    /// World Y position (`YPosition`).
    pub y_position: f32,
    /// World Z position (`ZPosition`).
    pub z_position: f32,
    /// Facing X component (`XOrientation`). Engine will normalize the orientation vector at runtime if its magnitude is not 1.0.
    pub x_orientation: f32,
    /// Facing Y component (`YOrientation`). Engine will normalize the orientation vector at runtime if its magnitude is not 1.0.
    pub y_orientation: f32,
    /// Facing Z component (`ZOrientation`). Engine will normalize the orientation vector at runtime if its magnitude is not 1.0.
    pub z_orientation: f32,
}

impl Default for Utw {
    fn default() -> Self {
        Self {
            template_resref: ResRef::blank(),
            tag: String::new(),
            name: GffLocalizedString::new(StrRef::invalid()),
            appearance_id: 0,
            has_map_note: false,
            map_note_enabled: false,
            map_note: GffLocalizedString::new(StrRef::invalid()),
            palette_id: 0,
            comment: String::new(),
            linked_to: String::new(),
            description: GffLocalizedString::new(StrRef::invalid()),
            x_position: 0.0,
            y_position: 0.0,
            z_position: 0.0,
            x_orientation: 0.0,
            y_orientation: 0.0,
            z_orientation: 0.0,
        }
    }
}

impl Utw {
    /// Creates an empty UTW value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds typed UTW data from a parsed GFF container.
    pub fn from_gff(gff: &Gff) -> Result<Self, UtwError> {
        if gff.file_type != *b"UTW " && gff.file_type != *b"GFF " {
            return Err(UtwError::UnsupportedFileType(gff.file_type));
        }

        let root = &gff.root;

        if matches!(root.field("LocalizedName"), Some(value) if !matches!(value, GffValue::LocalizedString(_)))
        {
            return Err(UtwError::TypeMismatch {
                field: "LocalizedName",
                expected: "LocalizedString",
            });
        }
        if matches!(root.field("Description"), Some(value) if !matches!(value, GffValue::LocalizedString(_)))
        {
            return Err(UtwError::TypeMismatch {
                field: "Description",
                expected: "LocalizedString",
            });
        }
        if matches!(root.field("MapNote"), Some(value) if !matches!(value, GffValue::LocalizedString(_)))
        {
            return Err(UtwError::TypeMismatch {
                field: "MapNote",
                expected: "LocalizedString",
            });
        }

        Ok(Self {
            appearance_id: get_u8(root, "Appearance").unwrap_or(0),
            linked_to: get_string(root, "LinkedTo").unwrap_or_default(),
            template_resref: get_resref(root, "TemplateResRef").unwrap_or_default(),
            tag: get_string(root, "Tag").unwrap_or_default(),
            name: get_locstring(root, "LocalizedName")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            description: get_locstring(root, "Description")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            has_map_note: get_bool(root, "HasMapNote").unwrap_or(false),
            map_note: get_locstring(root, "MapNote")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            map_note_enabled: get_bool(root, "MapNoteEnabled").unwrap_or(false),
            palette_id: get_u8(root, "PaletteID").unwrap_or(0),
            comment: get_string(root, "Comment").unwrap_or_default(),
            x_position: get_f32(root, "XPosition").unwrap_or(0.0),
            y_position: get_f32(root, "YPosition").unwrap_or(0.0),
            z_position: get_f32(root, "ZPosition").unwrap_or(0.0),
            x_orientation: get_f32(root, "XOrientation").unwrap_or(0.0),
            y_orientation: get_f32(root, "YOrientation").unwrap_or(0.0),
            z_orientation: get_f32(root, "ZOrientation").unwrap_or(0.0),
        })
    }

    /// Converts this typed UTW value into a GFF container.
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
            "LocalizedName",
            GffValue::LocalizedString(self.name.clone()),
        );
        upsert_field(&mut root, "Appearance", GffValue::UInt8(self.appearance_id));
        upsert_field(
            &mut root,
            "HasMapNote",
            GffValue::UInt8(u8::from(self.has_map_note)),
        );
        upsert_field(
            &mut root,
            "MapNoteEnabled",
            GffValue::UInt8(u8::from(self.map_note_enabled)),
        );
        upsert_field(
            &mut root,
            "MapNote",
            GffValue::LocalizedString(self.map_note.clone()),
        );
        upsert_field(&mut root, "PaletteID", GffValue::UInt8(self.palette_id));
        upsert_field(&mut root, "Comment", GffValue::String(self.comment.clone()));
        upsert_field(
            &mut root,
            "LinkedTo",
            GffValue::String(self.linked_to.clone()),
        );
        upsert_field(
            &mut root,
            "Description",
            GffValue::LocalizedString(self.description.clone()),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "XPosition",
            GffValue::Single(self.x_position),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "YPosition",
            GffValue::Single(self.y_position),
        );
        upsert_unless_default(
            &mut root,
            Self::schema(),
            "ZPosition",
            GffValue::Single(self.z_position),
        );
        // Omitted as a group or not at all. No vanilla waypoint carries any
        // of the three, and `utw.md` records the fallback as a property of
        // the vector rather than of any component: with all three absent the
        // engine reads a zero vector, and `Vector::Normalize` refuses to
        // divide below a magnitude of 1e-9 and snaps to a sentinel facing of
        // (1, 0, 0). Dropping one component of a real orientation would
        // change the magnitude and normalize somewhere else, so the condition
        // has to be the whole vector.
        //
        // The condition is the zero vector rather than the (1, 0, 0) sentinel
        // the engine ends up with. That sentinel is what normalization
        // produces after the read, and this view projects the file: an
        // omitted component reads back as 0.0, so omitting at zero
        // round-trips and omitting at the sentinel would not.
        //
        // Not on the omit list, which is keyed one label at a time and cannot
        // say "these three together".
        let facing_unset =
            self.x_orientation == 0.0 && self.y_orientation == 0.0 && self.z_orientation == 0.0;
        if !facing_unset {
            upsert_field(
                &mut root,
                "XOrientation",
                GffValue::Single(self.x_orientation),
            );
            upsert_field(
                &mut root,
                "YOrientation",
                GffValue::Single(self.y_orientation),
            );
            upsert_field(
                &mut root,
                "ZOrientation",
                GffValue::Single(self.z_orientation),
            );
        }

        Gff::new(*b"UTW ", root)
    }
}

/// Errors produced while reading or writing typed UTW data.
#[derive(Debug, Error)]
pub enum UtwError {
    /// Source file type is not supported by this parser.
    #[error("unsupported UTW file type: {0:?}")]
    UnsupportedFileType([u8; 4]),
    /// A required container field had an unexpected runtime type.
    #[error("UTW field `{field}` has incompatible type (expected {expected})")]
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

/// Reads typed UTW data from a reader at the current stream position.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_utw<R: Read>(reader: &mut R) -> Result<Utw, UtwError> {
    let gff = read_gff(reader)?;
    Utw::from_gff(&gff)
}

/// Reads typed UTW data directly from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_utw_from_bytes(bytes: &[u8]) -> Result<Utw, UtwError> {
    let gff = read_gff_from_bytes(bytes)?;
    Utw::from_gff(&gff)
}

/// Writes typed UTW data to an output writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, utw))
)]
pub fn write_utw<W: Write>(writer: &mut W, utw: &Utw) -> Result<(), UtwError> {
    let gff = utw.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Serializes typed UTW data into a byte vector.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(utw)))]
pub fn write_utw_to_vec(utw: &Utw) -> Result<Vec<u8>, UtwError> {
    let mut cursor = Cursor::new(Vec::new());
    write_utw(&mut cursor, utw)?;
    Ok(cursor.into_inner())
}

impl GffSchema for Utw {
    fn schema() -> &'static [FieldSchema] {
        static SCHEMA: &[FieldSchema] = &[
            // --- Engine-read fields (11) ---
            FieldSchema {
                label: "Tag",
                expected_type: GffType::String,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Text(""), DocCitation::new("utw.md: both are read with an empty-value literal default and applied unconditionally, LoadWaypoint's own presence flag captured and never inspected, so an absent field overwrites with empty rather than leaving a prior value")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "LocalizedName",
                expected_type: GffType::LocalizedString,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::EmptyLocalizedString, DocCitation::new("utw.md: both are read with an empty-value literal default and applied unconditionally, LoadWaypoint's own presence flag captured and never inspected, so an absent field overwrites with empty rather than leaving a prior value")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "HasMapNote",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::UInt8(0), DocCitation::new("utw.md: an absent MapNote on an otherwise-HasMapNote=1 file discards the whole trio silently, leaving the waypoint at its constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "MapNoteEnabled",
                expected_type: GffType::UInt8,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::UInt8(0), DocCitation::new("utw.md: MapNoteEnabled's own default is an unconditional literal 0, not a carry-over, and unlike MapNote its own presence is never separately checked")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "MapNote",
                expected_type: GffType::LocalizedString,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Constructed(DefaultValue::EmptyLocalizedString, DocCitation::new("utw.md: an absent MapNote on an otherwise-HasMapNote=1 file discards the whole trio silently, leaving the waypoint at its constructed defaults")),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "XPosition",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("utw.md: LoadWaypoint unconditionally reads all six placement components and applies them before anything else, each falling back to a literal 0.0 if individually absent with no presence check consulted afterward")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 2058,
            }),
            },
            FieldSchema {
                label: "YPosition",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("utw.md: LoadWaypoint unconditionally reads all six placement components and applies them before anything else, each falling back to a literal 0.0 if individually absent with no presence check consulted afterward")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 2058,
            }),
            },
            FieldSchema {
                label: "ZPosition",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Stamped(DefaultValue::Single(0.0), DocCitation::new("utw.md: LoadWaypoint unconditionally reads all six placement components and applies them before anything else, each falling back to a literal 0.0 if individually absent with no presence check consulted afterward")),
                children: None,
                constraint: None,
                omit_at_default: Some(OmitAtDefault {
                when: OmitWhen::AuditedConstant,
                files: 2058,
            }),
            },
            FieldSchema {
                label: "XOrientation",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utw.md: below a magnitude of 1e-9 Normalize does not divide at all and snaps to a sentinel facing of (1.0, 0.0, 0.0), so a fully-absent orientation vector lands there rather than on the component's own literal"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "YOrientation",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utw.md: below a magnitude of 1e-9 Normalize does not divide at all and snaps to a sentinel facing of (1.0, 0.0, 0.0), so a fully-absent orientation vector lands there rather than on the component's own literal"), ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "ZOrientation",
                expected_type: GffType::Single,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::NotAConstant(DocCitation::new("utw.md: below a magnitude of 1e-9 Normalize does not divide at all and snaps to a sentinel facing of (1.0, 0.0, 0.0), so a fully-absent orientation vector lands there rather than on the component's own literal"), ReaderSubstitute::NotDerived),
                children: None,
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
                label: "Appearance",
                expected_type: GffType::UInt8,
                life: FieldLife::ReadOnlyDead(
                    "utw.md: a placed waypoint has no rendered model to select, and LoadWaypoint's fully-decompiled field list has no room for it",
                ),
                required: false,
                absent: AbsentDefault::NotAConstant(
                    DocCitation::new("utw.md: nothing reads this, so there is no absent-value for a reader to hold"), ReaderSubstitute::NotDerived),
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
                label: "LinkedTo",
                expected_type: GffType::String,
                life: FieldLife::Unexamined,
                required: false,
                absent: AbsentDefault::Unexamined(ReaderSubstitute::NotDerived),
                children: None,
                constraint: None,
                omit_at_default: None,
            },
            FieldSchema {
                label: "Description",
                expected_type: GffType::LocalizedString,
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

    #[test]
    fn orientation_is_omitted_as_a_group_or_written_as_a_group() {
        // Both directions, because a joint condition that half-fires is the
        // failure worth catching: dropping one component of a real facing
        // changes the vector's magnitude and normalizes it somewhere else.
        let labels = ["XOrientation", "YOrientation", "ZOrientation"];

        let unset = Utw::default();
        assert_eq!(
            (
                unset.x_orientation,
                unset.y_orientation,
                unset.z_orientation
            ),
            (0.0, 0.0, 0.0)
        );
        let written = unset.to_gff();
        for label in labels {
            assert!(
                written.root.field(label).is_none(),
                "{label} must be omitted when the whole vector is unset"
            );
        }

        // One component set is enough to write all three. The zeroes are
        // meaningful here: they are two thirds of a real facing.
        let facing = Utw {
            x_orientation: 1.0,
            ..Utw::default()
        };
        let written = facing.to_gff();
        for label in labels {
            assert!(
                written.root.field(label).is_some(),
                "{label} must be written when any component is set"
            );
        }

        // And the round trip holds in both states, which is what makes
        // omitting at the zero vector rather than at the (1, 0, 0) sentinel
        // the correct condition for a projection.
        for view in [Utw::default(), facing] {
            let back = Utw::from_gff(&view.to_gff()).expect("a UTW round-trips");
            assert_eq!(back.x_orientation, view.x_orientation);
            assert_eq!(back.y_orientation, view.y_orientation);
            assert_eq!(back.z_orientation, view.z_orientation);
        }
    }

    const TEST_UTW: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.utw"
    ));
    const TAR05_UTW: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/tar05_sw05aa10.utw"
    ));

    #[test]
    fn reads_core_utw_fields_from_fixture() {
        let utw = read_utw_from_bytes(TEST_UTW).expect("fixture must parse");

        assert_eq!(utw.appearance_id, 1);
        assert_eq!(utw.linked_to, "");
        assert_eq!(utw.template_resref, "sw_mapnote011");
        assert_eq!(utw.tag, "MN_106PER2");
        assert_eq!(utw.name.string_ref.raw(), 76_857);
        assert_eq!(utw.description.string_ref.raw(), -1);
        assert!(utw.has_map_note);
        assert_eq!(utw.map_note.string_ref.raw(), 76_858);
        assert!(utw.map_note_enabled);
        assert_eq!(utw.palette_id, 5);
        assert_eq!(utw.comment, "comment");
    }

    #[test]
    fn reads_tar05_fixture_variant() {
        let utw = read_utw_from_bytes(TAR05_UTW).expect("fixture must parse");

        assert_eq!(utw.appearance_id, 0);
        assert_eq!(utw.linked_to, "");
        assert_eq!(utw.template_resref, "");
        assert_eq!(utw.tag, "");
        assert_eq!(utw.name.string_ref.raw(), -1);
        assert_eq!(utw.description.string_ref.raw(), -1);
        assert!(!utw.has_map_note);
        assert_eq!(utw.map_note.string_ref.raw(), -1);
        assert!(!utw.map_note_enabled);
        assert_eq!(utw.palette_id, 0);
        assert_eq!(utw.comment, "");
    }

    #[test]
    fn all_fields_survive_typed_roundtrip() {
        let utw = read_utw_from_bytes(TEST_UTW).expect("fixture must parse");
        let bytes = write_utw_to_vec(&utw).expect("write succeeds");
        let reparsed = read_utw_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(reparsed, utw);
    }

    #[test]
    fn typed_edits_roundtrip_through_gff_writer() {
        let mut utw = read_utw_from_bytes(TEST_UTW).expect("fixture must parse");
        utw.tag = "MN_106PER2_Rust".into();
        utw.has_map_note = false;
        utw.map_note_enabled = false;

        let bytes = write_utw_to_vec(&utw).expect("write succeeds");
        let reparsed = read_utw_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(reparsed.tag, "MN_106PER2_Rust");
        assert!(!reparsed.has_map_note);
        assert!(!reparsed.map_note_enabled);
    }

    #[test]
    fn read_utw_from_reader_matches_bytes_path() {
        let mut cursor = Cursor::new(TEST_UTW);
        let via_reader = read_utw(&mut cursor).expect("reader parse succeeds");
        let via_bytes = read_utw_from_bytes(TEST_UTW).expect("bytes parse succeeds");

        assert_eq!(via_reader, via_bytes);
    }

    #[test]
    fn rejects_non_utw_file_type() {
        let mut gff = read_gff_from_bytes(TEST_UTW).expect("fixture must parse");
        gff.file_type = *b"UTT ";

        let err = Utw::from_gff(&gff).expect_err("UTT must be rejected as UTW input");
        assert!(matches!(
            err,
            UtwError::UnsupportedFileType(file_type) if file_type == *b"UTT "
        ));
    }

    #[test]
    fn type_mismatch_on_map_note_is_error() {
        let mut gff = read_gff_from_bytes(TEST_UTW).expect("fixture must parse");
        gff.root.fields.retain(|field| field.label != "MapNote");
        gff.root.push_field("MapNote", GffValue::UInt32(123));

        let err = Utw::from_gff(&gff).expect_err("type mismatch must be rejected");
        assert!(matches!(
            err,
            UtwError::TypeMismatch {
                field: "MapNote",
                expected: "LocalizedString",
            }
        ));
    }

    #[test]
    fn write_utw_matches_direct_gff_writer() {
        let utw = read_utw_from_bytes(TEST_UTW).expect("fixture must parse");

        let via_typed = write_utw_to_vec(&utw).expect("typed write succeeds");

        let mut direct = Cursor::new(Vec::new());
        write_gff(&mut direct, &utw.to_gff()).expect("direct write succeeds");

        assert_eq!(via_typed, direct.into_inner());
    }

    #[test]
    fn schema_field_count() {
        assert_eq!(Utw::schema().len(), 17); // 11 engine + 6 toolset
    }

    #[test]
    fn schema_no_duplicate_labels() {
        let schema = Utw::schema();
        let mut labels: Vec<&str> = schema.iter().map(|f| f.label).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in UTW schema");
    }
}
