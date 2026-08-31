//! UTE (`.ute`) typed generic wrapper.
//!
//! UTE resources are GFF-backed encounter templates that define what creatures
//! spawn, how many, and under what conditions.
//!
//! ## Scope
//! - Typed access for encounter identity, spawn config, difficulty, and scripts.
//! - Typed creature list (`CreatureList`) with per-entry template, CR, and
//!   single-spawn flag.
//! - Position, runtime state, area tracking, geometry, spawn points, area list,
//!   and spawn list are all fully modeled.
//!
//! ## Field Layout
//! ```text
//! UTE root struct
//! +-- TemplateResRef / Tag / LocalizedName / Comment / PaletteID
//! +-- Active / Reset / ResetTime / Respawns / SpawnOption
//! +-- MaxCreatures / RecCreatures / PlayerOnly / Faction
//! +-- DifficultyIndex / Difficulty
//! +-- XPosition / YPosition / ZPosition
//! +-- OnEntered / OnExit / OnHeartbeat / OnExhausted / OnUserDefined
//! +-- NumberSpawned / HeartbeatDay / HeartbeatTime / LastSpawnDay
//! +-- LastSpawnTime / LastEntered / LastLeft / Started / Exhausted
//! +-- CurrentSpawns / CustomScriptId
//! +-- AreaListMaxSize / SpawnPoolActive / AreaPoints
//! +-- CreatureList[]
//! |   +-- ResRef / CR / SingleSpawn
//! +-- Geometry[]
//! |   +-- X / Y / Z
//! +-- SpawnPointList[]
//! |   +-- X / Y / Z / Orientation
//! +-- AreaList[]
//! |   +-- AreaObject
//! +-- SpawnList[]
//!     +-- SpawnResRef / SpawnCR
//! ```

use std::io::{Cursor, Read, Write};

use rakata_core::ResRef;
use rakata_formats::gff::upsert_field;
use rakata_formats::gff_label;
use rakata_formats::schema::FromGff;
use rakata_formats::GENERIC_FILE_TYPE;
use rakata_formats::{
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffModel,
    GffStruct, GffValue,
};
use thiserror::Error;

/// Typed UTE model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct Ute {
    /// Encounter template resref (`TemplateResRef`). Legacy artifact completely ignored by the engine.
    #[gff(TemplateResRef, unexamined)]
    pub template_resref: ResRef,
    /// Encounter tag (`Tag`).
    #[gff(Tag, unanswered)]
    pub tag: String,
    /// Localized encounter name (`LocalizedName`).
    #[gff(LocalizedName, constructed)]
    pub name: GffLocalizedString,
    /// Toolset comment (`Comment`). Legacy artifact completely ignored by the engine.
    #[gff(Comment, unexamined)]
    pub comment: String,
    /// Palette ID (`PaletteID`). Legacy artifact completely ignored by the engine.
    #[gff(PaletteID, unexamined)]
    pub palette_id: u8,
    /// Whether the encounter is active (`Active`). Encounter must contain at least one creature if active.
    #[gff(Active, constructed = true)]
    pub active: bool,
    /// Whether the encounter resets (`Reset`).
    #[gff(Reset, constructed)]
    pub reset: bool,
    /// Reset time in seconds (`ResetTime`).
    #[gff(ResetTime, constructed = 60)]
    pub reset_time: i32,
    /// Number of respawns (`Respawns`).
    #[gff(Respawns, constructed)]
    pub respawns: i32,
    /// Spawn option flag (`SpawnOption`).
    #[gff(SpawnOption, constructed)]
    pub spawn_option: i32,
    /// Maximum creatures (`MaxCreatures`).
    #[gff(MaxCreatures, constructed = 8)]
    pub max_creatures: i32,
    /// Recommended creatures (`RecCreatures`).
    #[gff(RecCreatures, constructed = 2)]
    pub rec_creatures: i32,
    /// Player-only flag (`PlayerOnly`).
    #[gff(PlayerOnly, constructed)]
    pub player_only: bool,
    /// Faction identifier (`Faction`).
    #[gff(Faction, constructed = 1)]
    pub faction_id: u32,
    /// Difficulty index (`DifficultyIndex`).
    #[gff(DifficultyIndex, unanswered)]
    pub difficulty_index: i32,
    /// Difficulty value (`Difficulty`). Ignored by the engine in favor of `difficulty_index` when statically defined.
    #[gff(Difficulty, unanswered)]
    pub difficulty: i32,
    /// X position in area (`XPosition`).
    #[gff(XPosition, constructed, omit = audited_constant(133))]
    pub x_position: f32,
    /// Y position in area (`YPosition`).
    #[gff(YPosition, constructed, omit = audited_constant(133))]
    pub y_position: f32,
    /// Z position in area (`ZPosition`).
    #[gff(ZPosition, constructed, omit = audited_constant(133))]
    pub z_position: f32,
    /// On-entered script (`OnEntered`).
    #[gff(OnEntered, constructed)]
    pub on_entered: ResRef,
    /// On-exit script (`OnExit`).
    #[gff(OnExit, constructed)]
    pub on_exit: ResRef,
    /// On-heartbeat script (`OnHeartbeat`).
    #[gff(OnHeartbeat, constructed)]
    pub on_heartbeat: ResRef,
    /// On-exhausted script (`OnExhausted`).
    #[gff(OnExhausted, constructed)]
    pub on_exhausted: ResRef,
    /// On-user-defined script (`OnUserDefined`).
    #[gff(OnUserDefined, constructed)]
    pub on_user_defined: ResRef,
    /// Number of creatures spawned so far (`NumberSpawned`).
    #[gff(NumberSpawned, constructed, omit = audited_constant(133))]
    pub number_spawned: i32,
    /// Heartbeat day counter (`HeartbeatDay`).
    #[gff(HeartbeatDay, constructed, omit = audited_constant(133))]
    pub heartbeat_day: u32,
    /// Heartbeat time counter (`HeartbeatTime`).
    #[gff(HeartbeatTime, constructed, omit = audited_constant(133))]
    pub heartbeat_time: u32,
    /// Day of last spawn (`LastSpawnDay`).
    #[gff(LastSpawnDay, constructed, omit = audited_constant(133))]
    pub last_spawn_day: u32,
    /// Time of last spawn (`LastSpawnTime`).
    #[gff(LastSpawnTime, constructed, omit = audited_constant(133))]
    pub last_spawn_time: u32,
    /// Last-entered object ID (`LastEntered`).
    #[gff(LastEntered, constructed = 2130706432, omit = audited_constant(133))]
    pub last_entered: u32,
    /// Last-left object ID (`LastLeft`).
    #[gff(LastLeft, constructed = 2130706432, omit = audited_constant(133))]
    pub last_left: u32,
    /// Whether the encounter has started (`Started`).
    #[gff(Started, constructed, omit = audited_constant(133))]
    pub started: bool,
    /// Whether the encounter is exhausted (`Exhausted`).
    #[gff(Exhausted, constructed, omit = audited_constant(133))]
    pub exhausted: bool,
    /// Current live spawn count (`CurrentSpawns`).
    #[gff(CurrentSpawns, constructed, omit = audited_constant(133))]
    pub current_spawns: i32,
    /// Custom script identifier (`CustomScriptId`).
    #[gff(CustomScriptId, undefined)]
    pub custom_script_id: i32,
    /// Maximum size of the area list (`AreaListMaxSize`).
    #[gff(AreaListMaxSize, constructed = 16, omit = audited_constant(133))]
    pub area_list_max_size: i32,
    /// Active spawn pool value (`SpawnPoolActive`).
    #[gff(SpawnPoolActive, constructed, omit = audited_constant(133))]
    pub spawn_pool_active: f32,
    /// Area points value (`AreaPoints`).
    #[gff(AreaPoints, undefined)]
    pub area_points: f32,
    /// Creatures that can spawn in this encounter (`CreatureList`).
    #[gff(CreatureList, not_a_constant, list = UteCreature, element_id = 0)]
    pub creatures: Vec<UteCreature>,
    /// Boundary geometry vertices (`Geometry`). If an empty list is explicitly present in the data, the engine will crash on load.
    #[gff(Geometry, manual_write, not_a_constant, list = UteGeometryVertex, element_id = 0)]
    pub geometry: Vec<UteGeometryVertex>,
    /// Spawn point positions (`SpawnPointList`).
    #[gff(SpawnPointList, not_a_constant, omit = empty(133), list = UteSpawnPoint, element_id = 0)]
    pub spawn_points: Vec<UteSpawnPoint>,
    /// Area tracking entries (`AreaList`).
    #[gff(AreaList, not_a_constant, omit = empty(133), list = UteAreaEntry, element_id = 0)]
    pub area_list: Vec<UteAreaEntry>,
    /// Spawn resource entries (`SpawnList`).
    #[gff(SpawnList, not_a_constant, omit = empty(133), list = UteSpawnEntry, element_id = 0)]
    pub spawn_list: Vec<UteSpawnEntry>,
}

impl Ute {
    /// Creates an empty UTE value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds typed UTE data from a parsed GFF container.
    ///
    /// # Errors
    ///
    /// Returns [`UteError::UnsupportedFileType`] for a container that is
    /// neither `UTE ` nor the generic `GFF ` form.
    pub fn from_gff(gff: &Gff) -> Result<Self, UteError> {
        if gff.file_type != <Ute as FromGff>::MAGIC && gff.file_type != GENERIC_FILE_TYPE {
            return Err(UteError::UnsupportedFileType(gff.file_type));
        }

        Ok(Self::read_declared(&gff.root))
    }

    /// Converts this typed UTE value into a GFF container.
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);
        self.write_declared(&mut root);

        // An empty `Geometry` present in the file crashes the engine on load,
        // so it is left out entirely rather than written empty. That is a
        // property of the reader rather than of the engine's own writer, which
        // is why it is here and not an omission on the entry.
        if !self.geometry.is_empty() {
            upsert_field(
                &mut root,
                gff_label!("Geometry"),
                GffValue::List(
                    self.geometry
                        .iter()
                        .map(|vertex| {
                            let mut element = GffStruct::new(0);
                            vertex.write_element(&mut element);
                            element
                        })
                        .collect(),
                ),
            );
        }

        Gff::new(*b"UTE ", root)
    }
}

/// Typed UTE one entry of `CreatureList`.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct UteCreature {
    /// Creature template resref (`ResRef`).
    #[gff(ResRef, unexamined)]
    pub resref: ResRef,
    /// Challenge rating (`CR`).
    #[gff(CR, unexamined)]
    pub cr: f32,
    /// Single-spawn flag (`SingleSpawn`).
    #[gff(SingleSpawn, unexamined)]
    pub single_spawn: bool,
}

/// Typed UTE one vertex of `Geometry`.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct UteGeometryVertex {
    /// X coordinate.
    #[gff(X, unexamined)]
    pub x: f32,
    /// Y coordinate.
    #[gff(Y, unexamined)]
    pub y: f32,
    /// Z coordinate.
    #[gff(Z, unexamined)]
    pub z: f32,
}

/// Typed UTE one entry of `SpawnPointList`.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct UteSpawnPoint {
    /// X coordinate.
    #[gff(X, unexamined)]
    pub x: f32,
    /// Y coordinate.
    #[gff(Y, unexamined)]
    pub y: f32,
    /// Z coordinate.
    #[gff(Z, unexamined)]
    pub z: f32,
    /// Facing orientation in radians.
    #[gff(Orientation, unexamined)]
    pub orientation: f32,
}

/// Typed UTE one entry of `AreaList`.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct UteAreaEntry {
    /// Area object identifier (`AreaObject`).
    #[gff(AreaObject, unexamined)]
    pub area_object: u32,
}

/// Typed UTE one entry of `SpawnList`.
#[derive(Debug, Clone, PartialEq, GffModel)]
pub struct UteSpawnEntry {
    /// Spawn creature resref (`SpawnResRef`).
    #[gff(SpawnResRef, unexamined)]
    pub spawn_resref: ResRef,
    /// Spawn challenge rating (`SpawnCR`).
    #[gff(SpawnCR, unexamined)]
    pub spawn_cr: f32,
}

/// Errors produced while reading or writing typed UTE data.
#[derive(Debug, Error)]
pub enum UteError {
    /// Source file type is not supported by this parser.
    #[error("unsupported UTE file type: {0:?}")]
    UnsupportedFileType([u8; 4]),
    /// Underlying GFF parser/writer error.
    #[error(transparent)]
    Gff(#[from] GffBinaryError),
}

/// Reads typed UTE data from a reader at the current stream position.
///
/// # Errors
///
/// [`UteError::Gff`] when the stream is not a readable GFF, and
/// [`UteError::UnsupportedFileType`] when it is a GFF of some other format,
/// carrying the fourcc that was found.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_ute<R: Read>(reader: &mut R) -> Result<Ute, UteError> {
    let gff = read_gff(reader)?;
    Ute::from_gff(&gff)
}

/// Reads typed UTE data directly from bytes.
///
/// # Errors
///
/// [`UteError::Gff`] when `bytes` are not a readable GFF, and
/// [`UteError::UnsupportedFileType`] when they are a GFF of some other format,
/// carrying the fourcc that was found.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_ute_from_bytes(bytes: &[u8]) -> Result<Ute, UteError> {
    let gff = read_gff_from_bytes(bytes)?;
    Ute::from_gff(&gff)
}

/// Authors the UTE file the typed view describes, into a writer.
///
/// # Errors
///
/// [`UteError::Gff`] when the writer fails or a value will not encode. The
/// typed view fixes the file type, so `UnsupportedFileType` cannot arise on
/// this side.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, ute))
)]
pub fn author_ute<W: Write>(writer: &mut W, ute: &Ute) -> Result<(), UteError> {
    let gff = ute.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Authors the UTE file the typed view describes, as bytes.
///
/// # Errors
///
/// [`UteError::Gff`] when a value will not encode. Writing into a `Vec` has no
/// I/O to fail at.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(ute)))]
pub fn author_ute_to_vec(ute: &Ute) -> Result<Vec<u8>, UteError> {
    let mut cursor = Cursor::new(Vec::new());
    author_ute(&mut cursor, ute)?;
    Ok(cursor.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_core::StrRef;
    use rakata_formats::schema::{HasSchema, Shape};

    #[test]
    fn empty_geometry_is_omitted_and_a_real_boundary_is_written() {
        // The only guard on this. A write-site conditional has nothing
        // covering it the way a schema entry's omit opt-in does,
        // and the corpus measurement that would catch a regression only runs
        // by hand against a real install.
        //
        // Both directions, because each failure is different. Writing the
        // empty list puts a field on the file that aborts the encounter's
        // load; dropping a real boundary loses the encounter's shape.
        let empty = Ute::default();
        assert!(empty.geometry.is_empty());
        assert!(empty.to_gff().root.field("Geometry").is_none());

        let bounded = Ute {
            geometry: vec![UteGeometryVertex {
                x: 1.0,
                y: 2.0,
                z: 3.0,
            }],
            ..Ute::default()
        };
        let written = bounded.to_gff();
        let Some(GffValue::List(vertices)) = written.root.field("Geometry") else {
            panic!("a non-empty boundary must be written");
        };
        assert_eq!(vertices.len(), 1);
    }

    /// Build a minimal UTE GFF for testing.
    fn make_test_ute_gff() -> Gff {
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("Tag"), GffValue::String("TestEncounter".into()));
        root.push_field(
            gff_label!("TemplateResRef"),
            GffValue::resref_lit("enc_test001"),
        );
        root.push_field(
            gff_label!("LocalizedName"),
            GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(12345))),
        );
        root.push_field(
            gff_label!("Comment"),
            GffValue::String("test comment".into()),
        );
        root.push_field(gff_label!("PaletteID"), GffValue::UInt8(3));
        root.push_field(gff_label!("Active"), GffValue::UInt8(1));
        root.push_field(gff_label!("Reset"), GffValue::UInt8(1));
        root.push_field(gff_label!("ResetTime"), GffValue::Int32(120));
        root.push_field(gff_label!("Respawns"), GffValue::Int32(-1));
        root.push_field(gff_label!("SpawnOption"), GffValue::Int32(1));
        root.push_field(gff_label!("MaxCreatures"), GffValue::Int32(4));
        root.push_field(gff_label!("RecCreatures"), GffValue::Int32(2));
        root.push_field(gff_label!("PlayerOnly"), GffValue::UInt8(0));
        root.push_field(gff_label!("Faction"), GffValue::UInt32(1));
        root.push_field(gff_label!("DifficultyIndex"), GffValue::Int32(3));
        root.push_field(gff_label!("Difficulty"), GffValue::Int32(2));
        root.push_field(gff_label!("OnEntered"), GffValue::resref_lit("k_enc_enter"));
        root.push_field(gff_label!("OnExit"), GffValue::resref_lit("k_enc_exit"));
        root.push_field(gff_label!("OnHeartbeat"), GffValue::resref_lit(""));
        root.push_field(
            gff_label!("OnExhausted"),
            GffValue::resref_lit("k_enc_exhaust"),
        );
        root.push_field(gff_label!("OnUserDefined"), GffValue::resref_lit(""));

        // Creature list with two entries.
        let mut c1 = GffStruct::new(0);
        c1.push_field(gff_label!("ResRef"), GffValue::resref_lit("k_def_yourpaty"));
        c1.push_field(gff_label!("CR"), GffValue::Single(3.0));
        c1.push_field(gff_label!("SingleSpawn"), GffValue::UInt8(0));

        let mut c2 = GffStruct::new(0);
        c2.push_field(gff_label!("ResRef"), GffValue::resref_lit("k_def_darkjedi"));
        c2.push_field(gff_label!("CR"), GffValue::Single(5.5));
        c2.push_field(gff_label!("SingleSpawn"), GffValue::UInt8(1));

        root.push_field(gff_label!("CreatureList"), GffValue::List(vec![c1, c2]));

        Gff::new(*b"UTE ", root)
    }

    /// Build a fully-populated UTE GFF with all typed fields for roundtrip testing.
    fn make_full_ute_gff() -> Gff {
        let mut root = GffStruct::new(-1);

        // Identity
        root.push_field(gff_label!("Tag"), GffValue::String("FullEncounter".into()));
        root.push_field(
            gff_label!("TemplateResRef"),
            GffValue::resref_lit("enc_full001"),
        );
        root.push_field(
            gff_label!("LocalizedName"),
            GffValue::LocalizedString(GffLocalizedString::new(StrRef::from_raw(99999))),
        );
        root.push_field(gff_label!("Comment"), GffValue::String("full test".into()));
        root.push_field(gff_label!("PaletteID"), GffValue::UInt8(7));

        // Spawn config
        root.push_field(gff_label!("Active"), GffValue::UInt8(1));
        root.push_field(gff_label!("Reset"), GffValue::UInt8(0));
        root.push_field(gff_label!("ResetTime"), GffValue::Int32(60));
        root.push_field(gff_label!("Respawns"), GffValue::Int32(3));
        root.push_field(gff_label!("SpawnOption"), GffValue::Int32(2));
        root.push_field(gff_label!("MaxCreatures"), GffValue::Int32(6));
        root.push_field(gff_label!("RecCreatures"), GffValue::Int32(3));
        root.push_field(gff_label!("PlayerOnly"), GffValue::UInt8(1));
        root.push_field(gff_label!("Faction"), GffValue::UInt32(42));

        // Difficulty
        root.push_field(gff_label!("DifficultyIndex"), GffValue::Int32(5));
        root.push_field(gff_label!("Difficulty"), GffValue::Int32(4));

        // Position
        root.push_field(gff_label!("XPosition"), GffValue::Single(10.5));
        root.push_field(gff_label!("YPosition"), GffValue::Single(20.25));
        root.push_field(gff_label!("ZPosition"), GffValue::Single(-3.0));

        // Scripts
        root.push_field(gff_label!("OnEntered"), GffValue::resref_lit("s_enter"));
        root.push_field(gff_label!("OnExit"), GffValue::resref_lit("s_exit"));
        root.push_field(gff_label!("OnHeartbeat"), GffValue::resref_lit("s_hb"));
        root.push_field(gff_label!("OnExhausted"), GffValue::resref_lit("s_exhaust"));
        root.push_field(gff_label!("OnUserDefined"), GffValue::resref_lit("s_ud"));

        // Runtime state
        root.push_field(gff_label!("NumberSpawned"), GffValue::Int32(12));
        root.push_field(gff_label!("HeartbeatDay"), GffValue::UInt32(100));
        root.push_field(gff_label!("HeartbeatTime"), GffValue::UInt32(200));
        root.push_field(gff_label!("LastSpawnDay"), GffValue::UInt32(101));
        root.push_field(gff_label!("LastSpawnTime"), GffValue::UInt32(201));
        root.push_field(gff_label!("LastEntered"), GffValue::UInt32(555));
        root.push_field(gff_label!("LastLeft"), GffValue::UInt32(444));
        root.push_field(gff_label!("Started"), GffValue::UInt8(1));
        root.push_field(gff_label!("Exhausted"), GffValue::UInt8(0));
        root.push_field(gff_label!("CurrentSpawns"), GffValue::Int32(3));
        root.push_field(gff_label!("CustomScriptId"), GffValue::Int32(77));

        // Area tracking
        root.push_field(gff_label!("AreaListMaxSize"), GffValue::Int32(10));
        root.push_field(gff_label!("SpawnPoolActive"), GffValue::Single(1.5));
        root.push_field(gff_label!("AreaPoints"), GffValue::Single(2.75));

        // Creature list
        let mut c1 = GffStruct::new(0);
        c1.push_field(gff_label!("ResRef"), GffValue::resref_lit("cr_sith01"));
        c1.push_field(gff_label!("CR"), GffValue::Single(4.0));
        c1.push_field(gff_label!("SingleSpawn"), GffValue::UInt8(1));
        root.push_field(gff_label!("CreatureList"), GffValue::List(vec![c1]));

        // Geometry
        let mut g1 = GffStruct::new(0);
        g1.push_field(gff_label!("X"), GffValue::Single(1.0));
        g1.push_field(gff_label!("Y"), GffValue::Single(2.0));
        g1.push_field(gff_label!("Z"), GffValue::Single(3.0));
        let mut g2 = GffStruct::new(0);
        g2.push_field(gff_label!("X"), GffValue::Single(4.0));
        g2.push_field(gff_label!("Y"), GffValue::Single(5.0));
        g2.push_field(gff_label!("Z"), GffValue::Single(6.0));
        root.push_field(gff_label!("Geometry"), GffValue::List(vec![g1, g2]));

        // SpawnPointList
        let mut sp = GffStruct::new(0);
        sp.push_field(gff_label!("X"), GffValue::Single(11.0));
        sp.push_field(gff_label!("Y"), GffValue::Single(22.0));
        sp.push_field(gff_label!("Z"), GffValue::Single(33.0));
        sp.push_field(gff_label!("Orientation"), GffValue::Single(1.57));
        root.push_field(gff_label!("SpawnPointList"), GffValue::List(vec![sp]));

        // AreaList
        let mut ae = GffStruct::new(0);
        ae.push_field(gff_label!("AreaObject"), GffValue::UInt32(9001));
        root.push_field(gff_label!("AreaList"), GffValue::List(vec![ae]));

        // SpawnList
        let mut se = GffStruct::new(0);
        se.push_field(gff_label!("SpawnResRef"), GffValue::resref_lit("sp_ref01"));
        se.push_field(gff_label!("SpawnCR"), GffValue::Single(2.5));
        root.push_field(gff_label!("SpawnList"), GffValue::List(vec![se]));

        Gff::new(*b"UTE ", root)
    }

    #[test]
    fn reads_core_ute_fields() {
        let gff = make_test_ute_gff();
        let ute = Ute::from_gff(&gff).expect("must parse");

        assert_eq!(ute.tag, "TestEncounter");
        assert_eq!(ute.template_resref, "enc_test001");
        assert_eq!(ute.name.string_ref.raw(), 12345);
        assert_eq!(ute.comment, "test comment");
        assert_eq!(ute.palette_id, 3);
        assert!(ute.active);
        assert!(ute.reset);
        assert_eq!(ute.reset_time, 120);
        assert_eq!(ute.respawns, -1);
        assert_eq!(ute.spawn_option, 1);
        assert_eq!(ute.max_creatures, 4);
        assert_eq!(ute.rec_creatures, 2);
        assert!(!ute.player_only);
        assert_eq!(ute.faction_id, 1);
        assert_eq!(ute.difficulty_index, 3);
        assert_eq!(ute.difficulty, 2);
        assert_eq!(ute.on_entered, "k_enc_enter");
        assert_eq!(ute.on_exit, "k_enc_exit");
        assert_eq!(ute.on_heartbeat, "");
        assert_eq!(ute.on_exhausted, "k_enc_exhaust");
        assert_eq!(ute.on_user_defined, "");
    }

    #[test]
    fn reads_creature_list() {
        let gff = make_test_ute_gff();
        let ute = Ute::from_gff(&gff).expect("must parse");

        assert_eq!(ute.creatures.len(), 2);
        assert_eq!(ute.creatures[0].resref, "k_def_yourpaty");
        assert_eq!(ute.creatures[0].cr, 3.0);
        assert!(!ute.creatures[0].single_spawn);
        assert_eq!(ute.creatures[1].resref, "k_def_darkjedi");
        assert_eq!(ute.creatures[1].cr, 5.5);
        assert!(ute.creatures[1].single_spawn);
    }

    #[test]
    fn all_fields_survive_typed_roundtrip() {
        let gff = make_full_ute_gff();
        let ute = Ute::from_gff(&gff).expect("must parse full GFF");

        // Verify all scalar fields read correctly.
        assert_eq!(ute.tag, "FullEncounter");
        assert_eq!(ute.template_resref, "enc_full001");
        assert_eq!(ute.name.string_ref.raw(), 99999);
        assert_eq!(ute.comment, "full test");
        assert_eq!(ute.palette_id, 7);
        assert!(ute.active);
        assert!(!ute.reset);
        assert_eq!(ute.reset_time, 60);
        assert_eq!(ute.respawns, 3);
        assert_eq!(ute.spawn_option, 2);
        assert_eq!(ute.max_creatures, 6);
        assert_eq!(ute.rec_creatures, 3);
        assert!(ute.player_only);
        assert_eq!(ute.faction_id, 42);
        assert_eq!(ute.difficulty_index, 5);
        assert_eq!(ute.difficulty, 4);
        assert_eq!(ute.x_position, 10.5);
        assert_eq!(ute.y_position, 20.25);
        assert_eq!(ute.z_position, -3.0);
        assert_eq!(ute.on_entered, "s_enter");
        assert_eq!(ute.on_exit, "s_exit");
        assert_eq!(ute.on_heartbeat, "s_hb");
        assert_eq!(ute.on_exhausted, "s_exhaust");
        assert_eq!(ute.on_user_defined, "s_ud");
        assert_eq!(ute.number_spawned, 12);
        assert_eq!(ute.heartbeat_day, 100);
        assert_eq!(ute.heartbeat_time, 200);
        assert_eq!(ute.last_spawn_day, 101);
        assert_eq!(ute.last_spawn_time, 201);
        assert_eq!(ute.last_entered, 555);
        assert_eq!(ute.last_left, 444);
        assert!(ute.started);
        assert!(!ute.exhausted);
        assert_eq!(ute.current_spawns, 3);
        assert_eq!(ute.custom_script_id, 77);
        assert_eq!(ute.area_list_max_size, 10);
        assert_eq!(ute.spawn_pool_active, 1.5);
        assert_eq!(ute.area_points, 2.75);

        // Verify lists.
        assert_eq!(ute.creatures.len(), 1);
        assert_eq!(ute.creatures[0].resref, "cr_sith01");
        assert_eq!(ute.creatures[0].cr, 4.0);
        assert!(ute.creatures[0].single_spawn);

        assert_eq!(ute.geometry.len(), 2);
        assert_eq!(ute.geometry[0].x, 1.0);
        assert_eq!(ute.geometry[1].y, 5.0);

        assert_eq!(ute.spawn_points.len(), 1);
        assert_eq!(ute.spawn_points[0].x, 11.0);
        assert_eq!(ute.spawn_points[0].orientation, 1.57);

        assert_eq!(ute.area_list.len(), 1);
        assert_eq!(ute.area_list[0].area_object, 9001);

        assert_eq!(ute.spawn_list.len(), 1);
        assert_eq!(ute.spawn_list[0].spawn_resref, "sp_ref01");
        assert_eq!(ute.spawn_list[0].spawn_cr, 2.5);

        // Write and re-read - all typed fields must survive.
        let bytes = author_ute_to_vec(&ute).expect("write succeeds");
        let reparsed = read_ute_from_bytes(&bytes).expect("reparse succeeds");
        assert_eq!(ute, reparsed);
    }

    #[test]
    fn typed_edits_roundtrip_through_gff_writer() {
        let gff = make_test_ute_gff();
        let mut ute = Ute::from_gff(&gff).expect("must parse");
        ute.tag = "EditedEncounter".into();
        ute.max_creatures = 8;
        ute.on_entered = ResRef::new("rust_on_enter").expect("valid test resref");
        ute.creatures[0].resref = ResRef::new("k_new_creature").expect("valid test resref");

        let bytes = author_ute_to_vec(&ute).expect("write succeeds");
        let reparsed = read_ute_from_bytes(&bytes).expect("reparse succeeds");

        assert_eq!(reparsed.tag, "EditedEncounter");
        assert_eq!(reparsed.max_creatures, 8);
        assert_eq!(reparsed.on_entered, "rust_on_enter");
        assert_eq!(reparsed.creatures[0].resref, "k_new_creature");
    }

    #[test]
    fn read_ute_from_reader_matches_bytes_path() {
        let gff = make_test_ute_gff();
        let bytes = {
            let mut c = Cursor::new(Vec::new());
            write_gff(&mut c, &gff).expect("test fixture must be valid");
            c.into_inner()
        };

        let mut cursor = Cursor::new(&bytes);
        let via_reader = read_ute(&mut cursor).expect("reader parse succeeds");
        let via_bytes = read_ute_from_bytes(&bytes).expect("bytes parse succeeds");

        assert_eq!(via_reader, via_bytes);
    }

    #[test]
    fn rejects_non_ute_file_type() {
        let mut gff = make_test_ute_gff();
        gff.file_type = *b"UTT ";

        let err = Ute::from_gff(&gff).expect_err("UTT must be rejected as UTE input");
        assert!(matches!(
            err,
            UteError::UnsupportedFileType(file_type) if file_type == *b"UTT "
        ));
    }

    #[test]
    fn a_mistyped_localized_name_reads_as_absent() {
        let mut gff = make_test_ute_gff();
        gff.root
            .fields
            .retain(|field| field.label != "LocalizedName");
        gff.root
            .push_field(gff_label!("LocalizedName"), GffValue::UInt32(5));

        let ute = Ute::from_gff(&gff).expect("a mistyped field is not a read failure");

        assert_eq!(ute.name, GffLocalizedString::default());
    }

    #[test]
    fn write_ute_matches_direct_gff_writer() {
        let gff = make_test_ute_gff();
        let ute = Ute::from_gff(&gff).expect("must parse");

        let via_typed = author_ute_to_vec(&ute).expect("typed write succeeds");

        let mut direct = Cursor::new(Vec::new());
        write_gff(&mut direct, &ute.to_gff()).expect("direct write succeeds");

        assert_eq!(via_typed, direct.into_inner());
    }

    #[test]
    fn empty_creature_list_ok() {
        let mut gff = make_test_ute_gff();
        gff.root.fields.retain(|f| f.label != "CreatureList");

        let ute = Ute::from_gff(&gff).expect("must parse");
        assert!(ute.creatures.is_empty());
    }

    #[test]
    fn schema_field_count() {
        assert_eq!(Ute::schema().len(), 43);
    }

    #[test]
    fn schema_no_duplicate_labels() {
        let mut labels: Vec<&str> = Ute::schema().iter().map(|f| f.label.as_str()).collect();
        labels.sort_unstable();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in UTE schema");
    }

    #[test]
    fn schema_lists_carry_their_elements() {
        let element_count = |label: &str| {
            let field = Ute::schema()
                .iter()
                .find(|f| f.label.as_str() == label)
                .expect("declared");
            match field.shape {
                // Summed across parts: a schema is a sequence so a shared part
                // can be referenced rather than copied.
                Shape::List { element, .. } => element.iter().map(|p| p.len()).sum::<usize>(),
                other => panic!("{label} is a list, got {other:?}"),
            }
        };
        assert_eq!(element_count("CreatureList"), 3);
        assert_eq!(element_count("Geometry"), 3);
        assert_eq!(element_count("SpawnPointList"), 4);
        assert_eq!(element_count("AreaList"), 1);
        assert_eq!(element_count("SpawnList"), 2);
    }
}
