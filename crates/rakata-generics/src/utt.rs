//! UTT (`.utt`) typed generic wrapper.
//!
//! Triggers are invisible zones that act as tripwires, firing scripts, serving
//! as loading zones into another area, or springing traps when a character
//! crosses them.
//!
//! ## Field Layout (simplified)
//! ```text
//! UTT root struct
//! +-- TemplateResRef / Tag / LocalizedName / Comment
//! +-- Cursor / Type / Faction / HighlightHeight
//! +-- AutoRemoveKey / KeyName
//! +-- TrapDetectable / TrapDetectDC / TrapDisarmable / DisarmDC / TrapFlag / TrapOneShot / TrapType
//! +-- Script hooks (OnDisarm/OnTrapTriggered/OnClick/ScriptHeartbeat/ScriptOnEnter/ScriptOnExit/ScriptUserDefine)
//! +-- LinkedTo / LinkedToFlags / LinkedToModule / PartyRequired / SetByPlayerParty
//! +-- TransitionDestin (localized destination text)
//! +-- PortraitId / Portrait / LoadScreenID / PaletteID
//! ```

use std::io::{Cursor, Read, Write};

use rakata_core::ResRef;
use rakata_formats::schema::FromGff;
use rakata_formats::GENERIC_FILE_TYPE;
use rakata_formats::{
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffModel,
    GffStruct,
};
use thiserror::Error;

/// Typed UTT model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq, GffModel)]
#[gff_entry(CreatorId, wire = u32, stamped = 2130706432)]
#[gff_entry(XPosition, wire = f32, not_a_constant)]
#[gff_entry(YPosition, wire = f32, not_a_constant)]
#[gff_entry(ZPosition, wire = f32, not_a_constant)]
#[gff_entry(XOrientation, wire = f32, not_a_constant)]
#[gff_entry(YOrientation, wire = f32, not_a_constant)]
#[gff_entry(ZOrientation, wire = f32, not_a_constant)]
pub struct Utt {
    /// Trigger tag (`Tag`).
    #[gff(Tag, constructed)]
    pub tag: String,
    /// Localized trigger name (`LocalizedName`).
    #[gff(LocalizedName, stamped)]
    pub name: GffLocalizedString,
    /// Faction identifier (`Faction`).
    #[gff(Faction, constructed)]
    pub faction_id: u32,
    /// Cursor identifier (`Cursor`).
    #[gff(Cursor, stamped)]
    pub cursor_id: u8,
    /// Key name (`KeyName`).
    #[gff(KeyName, stamped)]
    pub key_name: String,
    /// Portrait ID (`PortraitId`). If `< 0xFFFE`, the engine completely shadows and ignores the string `Portrait` resref field.
    #[gff(PortraitId, stamped = 65535)]
    pub portrait_id: u16,
    /// Portrait resref (`Portrait`). Ignored by the engine if `portrait_id` is `< 0xFFFE`.
    #[gff(Portrait, stamped)]
    pub portrait: ResRef,
    /// On-heartbeat script (`ScriptHeartbeat`).
    #[gff(ScriptHeartbeat, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_heartbeat: ResRef,
    /// On-enter script (`ScriptOnEnter`).
    #[gff(ScriptOnEnter, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_enter: ResRef,
    /// On-exit script (`ScriptOnExit`).
    #[gff(ScriptOnExit, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_exit: ResRef,
    /// On-user-defined script (`ScriptUserDefine`).
    #[gff(ScriptUserDefine, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_user_defined: ResRef,
    /// On-trap-triggered script (`OnTrapTriggered`).
    #[gff(OnTrapTriggered, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_trap_triggered: ResRef,
    /// On-disarm script (`OnDisarm`).
    #[gff(OnDisarm, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_disarm: ResRef,
    /// On-click script (`OnClick`). Only fires for Transition triggers (Type 1). Ignored on Generic triggers.
    #[gff(OnClick, constructed = ResRef::const_new("default").expect("a literal short enough for a resref"))]
    pub on_click: ResRef,
    /// Trap type (`TrapType`).
    #[gff(TrapType, constructed = 255)]
    pub trap_type: u8,
    /// Trap one-shot flag (`TrapOneShot`).
    #[gff(TrapOneShot, constructed = true)]
    pub trap_one_shot: bool,
    /// Trap-disarmable flag (`TrapDisarmable`).
    #[gff(TrapDisarmable, stamped)]
    pub trap_disarmable: bool,
    /// Trap-detectable flag (`TrapDetectable`).
    #[gff(TrapDetectable, stamped)]
    pub trap_detectable: bool,
    /// Linked target tag (`LinkedTo`).
    #[gff(
        LinkedTo,
        read_only_dead = "LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch",
        unexamined
    )]
    pub linked_to: String,
    /// Linked target flags (`LinkedToFlags`).
    #[gff(
        LinkedToFlags,
        read_only_dead = "LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch",
        unexamined
    )]
    pub linked_to_flags: u8,
    /// Linked target module resref (`LinkedToModule`).
    #[gff(
        LinkedToModule,
        read_only_dead = "LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch",
        unexamined
    )]
    pub linked_to_module: ResRef,
    /// Auto-remove-key flag (`AutoRemoveKey`).
    #[gff(AutoRemoveKey, constructed)]
    pub auto_remove_key: bool,
    /// Localized transition destination text (`TransitionDestin`).
    #[gff(
        TransitionDestin,
        read_only_dead = "LoadTriggers re-reads this straight off the .git instance struct after the template load, with no found-flag check at the overlay site unlike Geometry beside it, and a .utt blueprint only ever reaches LoadTrigger through that branch",
        unexamined
    )]
    pub transition_destination: GffLocalizedString,
    /// Trigger type id (`Type`). Type 1 (Transition) requires a linked destination. Type 2 (Trap) is required for trap flags to function.
    #[gff(Type, stamped)]
    pub type_id: i32,
    /// Highlight height (`HighlightHeight`). Values <= 0.0 are ignored and default to 0.1.
    #[gff(HighlightHeight, unexamined)]
    pub highlight_height: f32,
    /// Loadscreen ID (`LoadScreenID`).
    #[gff(LoadScreenID, stamped)]
    pub loadscreen_id: u16,
    /// Set-by-player-party flag (`SetByPlayerParty`).
    #[gff(SetByPlayerParty, stamped, omit = audited_constant(1121))]
    pub set_by_player_party: bool,
    /// Geometry polygon vertices (`Geometry`). Engine requires at least 3 vertices to form a valid polygon.
    #[gff(Geometry, not_a_constant, omit = empty(1121), list = UttGeometryPoint, element_id = 0)]
    pub geometry: Vec<UttGeometryPoint>,
    /// Trigger template resref (`TemplateResRef`).
    #[gff(TemplateResRef, unexamined)]
    pub template_resref: ResRef,
    /// Toolset comment (`Comment`).
    #[gff(Comment, unexamined)]
    pub comment: String,
    /// Palette ID (`PaletteID`).
    #[gff(PaletteID, unexamined)]
    pub palette_id: u8,
    /// Trap detect DC (`TrapDetectDC`). Ignored by the engine; trap DCs are derived dynamically from traps.2da.
    #[gff(TrapDetectDC, stamped)]
    pub trap_detect_dc: u8,
    /// Trap disarm DC (`DisarmDC`). Ignored by the engine; trap DCs are derived dynamically from traps.2da.
    #[gff(DisarmDC, stamped)]
    pub trap_disarm_dc: u8,
    /// Trap enabled flag (`TrapFlag`). Engine ignores this if `type_id` is not 2 (Trap).
    #[gff(TrapFlag, stamped)]
    pub is_trap: bool,
    /// Party-required flag (`PartyRequired`). Legacy NWN data never read by the K1 engine.
    #[gff(
        PartyRequired,
        read_only_dead = "read by nothing on the trigger path",
        not_a_constant
    )]
    pub party_required: bool,
}

/// One vertex of a trigger's `Geometry`.
///
/// A copy of the shared block while the two vocabularies coexist. All three
/// labels are recorded identically for `Utt` and `Git` -- type, required,
/// constraint, omission, liveness, absent-value and substitute -- so the two
/// collapse back into one type when GIT moves. `Ute`'s geometry is a
/// different three labels and shares nothing with either.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct UttGeometryPoint {
    /// X coordinate (`PointX`).
    #[gff(PointX, unexamined)]
    pub point_x: f32,
    /// Y coordinate (`PointY`).
    #[gff(PointY, unexamined)]
    pub point_y: f32,
    /// Z coordinate (`PointZ`).
    #[gff(PointZ, unexamined)]
    pub point_z: f32,
}

impl Utt {
    /// Creates an empty UTT value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds typed UTT data from a parsed GFF container.
    ///
    /// # Errors
    ///
    /// Returns [`UttError::UnsupportedFileType`] for a container that is
    /// neither `UTT ` nor the generic `GFF ` form.
    pub fn from_gff(gff: &Gff) -> Result<Self, UttError> {
        if gff.file_type != <Utt as FromGff>::MAGIC && gff.file_type != GENERIC_FILE_TYPE {
            return Err(UttError::UnsupportedFileType(gff.file_type));
        }

        Ok(Self::read_declared(&gff.root))
    }

    /// Converts this typed UTT value into a GFF container.
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);
        self.write_declared(&mut root);
        Gff::new(*b"UTT ", root)
    }
}

/// Errors produced while reading or writing typed UTT data.
#[derive(Debug, Error)]
pub enum UttError {
    /// Source file type is not supported by this parser.
    #[error("unsupported UTT file type: {0:?}")]
    UnsupportedFileType([u8; 4]),
    /// Underlying GFF parser/writer error.
    #[error(transparent)]
    Gff(#[from] GffBinaryError),
}

/// Reads typed UTT data from a reader at the current stream position.
///
/// # Errors
///
/// [`UttError::Gff`] when the stream is not a readable GFF, and
/// [`UttError::UnsupportedFileType`] when it is a GFF of some other format,
/// carrying the fourcc that was found.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_utt<R: Read>(reader: &mut R) -> Result<Utt, UttError> {
    let gff = read_gff(reader)?;
    Utt::from_gff(&gff)
}

/// Reads typed UTT data directly from bytes.
///
/// # Errors
///
/// [`UttError::Gff`] when `bytes` are not a readable GFF, and
/// [`UttError::UnsupportedFileType`] when they are a GFF of some other format,
/// carrying the fourcc that was found.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_utt_from_bytes(bytes: &[u8]) -> Result<Utt, UttError> {
    let gff = read_gff_from_bytes(bytes)?;
    Utt::from_gff(&gff)
}

/// Authors the UTT file the typed view describes, into a writer.
///
/// # Errors
///
/// [`UttError::Gff`] when the writer fails or a value will not encode. The
/// typed view fixes the file type, so `UnsupportedFileType` cannot arise on
/// this side.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, utt))
)]
pub fn author_utt<W: Write>(writer: &mut W, utt: &Utt) -> Result<(), UttError> {
    let gff = utt.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Authors the UTT file the typed view describes, as bytes.
///
/// # Errors
///
/// [`UttError::Gff`] when a value will not encode. Writing into a `Vec` has no
/// I/O to fail at.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(utt)))]
pub fn author_utt_to_vec(utt: &Utt) -> Result<Vec<u8>, UttError> {
    let mut cursor = Cursor::new(Vec::new());
    author_utt(&mut cursor, utt)?;
    Ok(cursor.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_formats::schema::{HasSchema, Shape};
    use rakata_formats::{gff_label, GffValue};

    const TEST_UTT: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.utt"
    ));
    const NEWTRANSITION_UTT: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/newtransition9.utt"
    ));

    #[test]
    fn reads_core_utt_fields_from_fixture() {
        let utt = read_utt_from_bytes(TEST_UTT).expect("fixture must parse");

        assert_eq!(utt.tag, "GenericTrigger001");
        assert_eq!(utt.template_resref, "generictrigge001");
        assert_eq!(utt.name.string_ref.raw(), 42_968);
        assert_eq!(utt.comment, "comment");
        assert!(utt.auto_remove_key);
        assert_eq!(utt.faction_id, 1);
        assert_eq!(utt.cursor_id, 1);
        assert_eq!(utt.highlight_height, 3.0);
        assert_eq!(utt.key_name, "somekey");
        assert_eq!(utt.type_id, 1);
        assert!(utt.trap_detectable);
        assert_eq!(utt.trap_detect_dc, 10);
        assert!(utt.trap_disarmable);
        assert_eq!(utt.trap_disarm_dc, 10);
        assert!(utt.is_trap);
        assert!(utt.trap_one_shot);
        assert_eq!(utt.trap_type, 1);
        assert_eq!(utt.on_disarm, "ondisarm");
        assert_eq!(utt.on_trap_triggered, "ontraptriggered");
        assert_eq!(utt.on_click, "onclick");
        assert_eq!(utt.on_heartbeat, "onheartbeat");
        assert_eq!(utt.on_enter, "onenter");
        assert_eq!(utt.on_exit, "onexit");
        assert_eq!(utt.on_user_defined, "onuserdefined");
        assert_eq!(utt.palette_id, 6);
        assert_eq!(utt.portrait_id, 0);
        assert_eq!(utt.loadscreen_id, 0);
    }

    #[test]
    fn reads_transition_fixture_variant() {
        let utt = read_utt_from_bytes(NEWTRANSITION_UTT).expect("fixture must parse");

        assert_eq!(utt.tag, "AreaTransition");
        assert_eq!(utt.template_resref, "newtransition9");
        assert_eq!(utt.name.string_ref.raw(), -1);
        assert_eq!(utt.cursor_id, 1);
        assert_eq!(utt.faction_id, 1);
        assert_eq!(utt.type_id, 1);
        assert!(!utt.auto_remove_key);
        assert!(!utt.is_trap);
        assert_eq!(utt.on_enter, "ebon_11");
        assert_eq!(utt.palette_id, 5);
        assert_eq!(utt.linked_to, "");
        assert_eq!(utt.linked_to_flags, 0);
        assert!(!utt.party_required);
    }

    #[test]
    fn all_fields_survive_typed_roundtrip() {
        let utt = read_utt_from_bytes(TEST_UTT).expect("fixture must parse");
        let bytes = author_utt_to_vec(&utt).expect("write succeeds");
        let reparsed = read_utt_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(reparsed, utt);
    }

    #[test]
    fn typed_edits_roundtrip_through_gff_writer() {
        let mut utt = read_utt_from_bytes(TEST_UTT).expect("fixture must parse");
        utt.tag = "GenericTrigger001_Rust".into();
        utt.on_enter = ResRef::new("rust_on_enter").expect("valid test resref");
        utt.is_trap = false;

        let bytes = author_utt_to_vec(&utt).expect("write succeeds");
        let reparsed = read_utt_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(reparsed.tag, "GenericTrigger001_Rust");
        assert_eq!(reparsed.on_enter, "rust_on_enter");
        assert!(!reparsed.is_trap);
    }

    #[test]
    fn read_utt_from_reader_matches_bytes_path() {
        let mut cursor = Cursor::new(TEST_UTT);
        let via_reader = read_utt(&mut cursor).expect("reader parse succeeds");
        let via_bytes = read_utt_from_bytes(TEST_UTT).expect("bytes parse succeeds");

        assert_eq!(via_reader, via_bytes);
    }

    #[test]
    fn rejects_non_utt_file_type() {
        let mut gff = read_gff_from_bytes(TEST_UTT).expect("fixture must parse");
        gff.file_type = *b"UTD ";

        let err = Utt::from_gff(&gff).expect_err("UTD must be rejected as UTT input");
        assert!(matches!(
            err,
            UttError::UnsupportedFileType(file_type) if file_type == *b"UTD "
        ));
    }

    #[test]
    fn a_mistyped_localized_name_reads_as_absent() {
        let mut gff = read_gff_from_bytes(TEST_UTT).expect("fixture must parse");
        gff.root
            .fields
            .retain(|field| field.label != "LocalizedName");
        gff.root
            .push_field(gff_label!("LocalizedName"), GffValue::UInt32(5));

        let utt = Utt::from_gff(&gff).expect("a mistyped field is not a read failure");

        assert_eq!(utt.name, GffLocalizedString::default());
    }

    #[test]
    fn write_utt_matches_direct_gff_writer() {
        let utt = read_utt_from_bytes(TEST_UTT).expect("fixture must parse");

        let via_typed = author_utt_to_vec(&utt).expect("typed write succeeds");

        let mut direct = Cursor::new(Vec::new());
        write_gff(&mut direct, &utt.to_gff()).expect("direct write succeeds");

        assert_eq!(via_typed, direct.into_inner());
    }

    #[test]
    fn schema_field_count() {
        assert_eq!(Utt::schema().len(), 42);
    }

    #[test]
    fn schema_no_duplicate_labels() {
        let mut labels: Vec<&str> = Utt::schema().iter().map(|f| f.label.as_str()).collect();
        labels.sort_unstable();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in UTT schema");
    }

    #[test]
    fn schema_geometry_carries_its_element() {
        let geometry = Utt::schema()
            .iter()
            .find(|f| f.label.as_str() == "Geometry")
            .expect("Geometry is declared");
        let Shape::List { element, .. } = geometry.shape else {
            panic!("Geometry is a list");
        };
        assert_eq!(element.iter().map(|p| p.len()).sum::<usize>(), 3);
    }
}
