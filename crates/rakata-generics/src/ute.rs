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
use rakata_formats::{
    gff_schema::{FieldSchema, GffSchema},
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffStruct,
    GffValue, GffView,
};
use thiserror::Error;

// ---------------------------------------------------------------------------
// Sub-struct types
// ---------------------------------------------------------------------------

/// A single vertex in the encounter's boundary geometry (`Geometry` list).
#[derive(Debug, Clone, PartialEq, GffView)]
pub struct UteGeometryVertex {
    /// X coordinate.
    #[gff("X", life = unexamined, absent = unexamined(0.0))]
    pub x: f32,
    /// Y coordinate.
    #[gff("Y", life = unexamined, absent = unexamined(0.0))]
    pub y: f32,
    /// Z coordinate.
    #[gff("Z", life = unexamined, absent = unexamined(0.0))]
    pub z: f32,
}

/// A spawn point in the encounter (`SpawnPointList` list).
#[derive(Debug, Clone, PartialEq, GffView)]
pub struct UteSpawnPoint {
    /// X coordinate.
    #[gff("X", life = unexamined, absent = unexamined(0.0))]
    pub x: f32,
    /// Y coordinate.
    #[gff("Y", life = unexamined, absent = unexamined(0.0))]
    pub y: f32,
    /// Z coordinate.
    #[gff("Z", life = unexamined, absent = unexamined(0.0))]
    pub z: f32,
    /// Facing orientation in radians.
    #[gff("Orientation", life = unexamined, absent = unexamined(0.0))]
    pub orientation: f32,
}

/// An entry in the encounter's area tracking list (`AreaList` list).
#[derive(Debug, Clone, PartialEq, GffView)]
pub struct UteAreaEntry {
    /// Area object identifier (`AreaObject`).
    #[gff("AreaObject", life = unexamined, absent = unexamined(0))]
    pub area_object: u32,
}

/// An entry in the encounter's spawn resource list (`SpawnList` list).
#[derive(Debug, Clone, PartialEq, GffView)]
pub struct UteSpawnEntry {
    /// Spawn creature resref (`SpawnResRef`).
    #[gff("SpawnResRef", life = unexamined, absent = unexamined(""))]
    pub spawn_resref: ResRef,
    /// Spawn challenge rating (`SpawnCR`).
    #[gff("SpawnCR", life = unexamined, absent = unexamined(0.0))]
    pub spawn_cr: f32,
}

// ---------------------------------------------------------------------------
// UteCreature
// ---------------------------------------------------------------------------

/// A single entry in the encounter's creature table.
#[derive(Debug, Clone, PartialEq, GffView)]
pub struct UteCreature {
    /// Creature template resref (`ResRef`).
    #[gff("ResRef", life = unexamined, absent = unexamined(""))]
    pub resref: ResRef,
    /// Challenge rating (`CR`).
    #[gff("CR", life = unexamined, absent = unexamined(0.0))]
    pub cr: f32,
    /// Single-spawn flag (`SingleSpawn`).
    #[gff("SingleSpawn", life = unexamined, absent = unexamined(false))]
    pub single_spawn: bool,
}

// ---------------------------------------------------------------------------
// Ute
// ---------------------------------------------------------------------------

/// Typed UTE model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq, GffView)]
pub struct Ute {
    // --- Identity ---
    /// Encounter template resref (`TemplateResRef`). Legacy artifact completely ignored by the engine.
    #[gff("TemplateResRef", life = unexamined, absent = unexamined(""))]
    pub template_resref: ResRef,
    /// Encounter tag (`Tag`).
    #[gff("Tag", life = unexamined, absent = unanswered("", why = "ute.md#absent-field-defaults: Tag is not among the fields the constructor table names, and the page's carry-over statement covers the scalars it tabulates rather than this one"))]
    pub tag: String,
    /// Localized encounter name (`LocalizedName`).
    #[gff("LocalizedName", life = unexamined, absent = constructed(why = "ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held"))]
    pub name: GffLocalizedString,
    /// Toolset comment (`Comment`). Legacy artifact completely ignored by the engine.
    #[gff("Comment", life = unexamined, absent = unexamined(""))]
    pub comment: String,
    /// Palette ID (`PaletteID`). Legacy artifact completely ignored by the engine.
    #[gff("PaletteID", life = unexamined, absent = unexamined(0))]
    pub palette_id: u8,

    // --- Spawn configuration ---
    /// Whether the encounter is active (`Active`). Encounter must contain at least one creature if active.
    #[gff("Active", life = unexamined, absent = constructed(true, why = "ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held; Active is the one boolean on this struct that constructs to nonzero"))]
    pub active: bool,
    /// Whether the encounter resets (`Reset`).
    #[gff("Reset", life = unexamined, absent = constructed(false, why = "ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held"))]
    pub reset: bool,
    /// Reset time in seconds (`ResetTime`).
    #[gff("ResetTime", life = unexamined, absent = constructed(60, why = "ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held"))]
    pub reset_time: i32,
    /// Number of respawns (`Respawns`).
    #[gff("Respawns", life = unexamined, absent = constructed(0, why = "ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held"))]
    pub respawns: i32,
    /// Spawn option flag (`SpawnOption`).
    #[gff("SpawnOption", life = unexamined, absent = constructed(0, why = "ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held"))]
    pub spawn_option: i32,
    /// Maximum creatures (`MaxCreatures`).
    #[gff("MaxCreatures", life = unexamined, absent = constructed(8, why = "ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held"))]
    pub max_creatures: i32,
    /// Recommended creatures (`RecCreatures`).
    #[gff("RecCreatures", life = unexamined, absent = constructed(2, why = "ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held"))]
    pub rec_creatures: i32,
    /// Player-only flag (`PlayerOnly`).
    #[gff("PlayerOnly", life = unexamined, absent = constructed(false, why = "ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held"))]
    pub player_only: bool,
    /// Faction identifier (`Faction`).
    #[gff("Faction", life = unexamined, absent = constructed(1, why = "ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held"))]
    pub faction_id: u32,

    // --- Difficulty ---
    /// Difficulty index (`DifficultyIndex`).
    #[gff("DifficultyIndex", life = unexamined, absent = unanswered(0, why = "ute.md#absent-field-defaults: shares the reader's carry-over idiom, so the value is whatever the constructor left; the page names the constructed value for the fields it tabulates and not for this one"))]
    pub difficulty_index: i32,
    /// Difficulty value (`Difficulty`). Ignored by the engine in favor of `difficulty_index` when statically defined.
    #[gff("Difficulty", life = unexamined, absent = unanswered(0, why = "ute.md#absent-field-defaults: shares the reader's carry-over idiom, so the value is whatever the constructor left; the page names the constructed value for the fields it tabulates and not for this one"))]
    pub difficulty: i32,

    // --- Position ---
    /// X position in area (`XPosition`).
    #[gff("XPosition", life = unexamined, absent = constructed(0.0, why = "ute.md: each coordinate is read against its own current value and the assembled vector is passed through SetPosition again, so an absent position carries over the origin and is then re-stamped onto it"), omit = audited_constant(133))]
    pub x_position: f32,
    /// Y position in area (`YPosition`).
    #[gff("YPosition", life = unexamined, absent = constructed(0.0, why = "ute.md: each coordinate is read against its own current value and the assembled vector is passed through SetPosition again, so an absent position carries over the origin and is then re-stamped onto it"), omit = audited_constant(133))]
    pub y_position: f32,
    /// Z position in area (`ZPosition`).
    #[gff("ZPosition", life = unexamined, absent = constructed(0.0, why = "ute.md: each coordinate is read against its own current value and the assembled vector is passed through SetPosition again, so an absent position carries over the origin and is then re-stamped onto it"), omit = audited_constant(133))]
    pub z_position: f32,

    // --- Scripts ---
    /// On-entered script (`OnEntered`).
    #[gff("OnEntered", life = unexamined, absent = constructed("", why = "ute.md: the five script slots are read in order with the identical carry-over mechanism, all from an empty constructed resref"))]
    pub on_entered: ResRef,
    /// On-exit script (`OnExit`).
    #[gff("OnExit", life = unexamined, absent = constructed("", why = "ute.md: the five script slots are read in order with the identical carry-over mechanism, all from an empty constructed resref"))]
    pub on_exit: ResRef,
    /// On-heartbeat script (`OnHeartbeat`).
    #[gff("OnHeartbeat", life = unexamined, absent = constructed("", why = "ute.md: the five script slots are read in order with the identical carry-over mechanism, all from an empty constructed resref"))]
    pub on_heartbeat: ResRef,
    /// On-exhausted script (`OnExhausted`).
    #[gff("OnExhausted", life = unexamined, absent = constructed("", why = "ute.md: the five script slots are read in order with the identical carry-over mechanism, all from an empty constructed resref"))]
    pub on_exhausted: ResRef,
    /// On-user-defined script (`OnUserDefined`).
    #[gff("OnUserDefined", life = unexamined, absent = constructed("", why = "ute.md: the five script slots are read in order with the identical carry-over mechanism, all from an empty constructed resref"))]
    pub on_user_defined: ResRef,

    // --- Runtime state ---
    /// Number of creatures spawned so far (`NumberSpawned`).
    #[gff("NumberSpawned", life = unexamined, absent = constructed(0, why = "ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on"), omit = audited_constant(133))]
    pub number_spawned: i32,
    /// Heartbeat day counter (`HeartbeatDay`).
    #[gff("HeartbeatDay", life = unexamined, absent = constructed(0, why = "ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on"), omit = audited_constant(133))]
    pub heartbeat_day: u32,
    /// Heartbeat time counter (`HeartbeatTime`).
    #[gff("HeartbeatTime", life = unexamined, absent = constructed(0, why = "ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on"), omit = audited_constant(133))]
    pub heartbeat_time: u32,
    /// Day of last spawn (`LastSpawnDay`).
    #[gff("LastSpawnDay", life = unexamined, absent = constructed(0, why = "ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on"), omit = audited_constant(133))]
    pub last_spawn_day: u32,
    /// Time of last spawn (`LastSpawnTime`).
    #[gff("LastSpawnTime", life = unexamined, absent = constructed(0, why = "ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on"), omit = audited_constant(133))]
    pub last_spawn_time: u32,
    /// Last-entered object ID (`LastEntered`).
    #[gff("LastEntered", life = unexamined, absent = constructed(0x7F00_0000, why = "ute.md: LastEntered and LastLeft are genuine object references despite sitting beside the calendar integers; the constructor writes 0x7F000000 literally, not 0"), omit = audited_constant(133))]
    pub last_entered: u32,
    /// Last-left object ID (`LastLeft`).
    #[gff("LastLeft", life = unexamined, absent = constructed(0x7F00_0000, why = "ute.md: LastEntered and LastLeft are genuine object references despite sitting beside the calendar integers; the constructor writes 0x7F000000 literally, not 0"), omit = audited_constant(133))]
    pub last_left: u32,
    /// Whether the encounter has started (`Started`).
    #[gff("Started", life = unexamined, absent = constructed(false, why = "ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held; Started and Exhausted both construct to false"), omit = audited_constant(133))]
    pub started: bool,
    /// Whether the encounter is exhausted (`Exhausted`).
    #[gff("Exhausted", life = unexamined, absent = constructed(false, why = "ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held; Started and Exhausted both construct to false"), omit = audited_constant(133))]
    pub exhausted: bool,
    /// Current live spawn count (`CurrentSpawns`).
    #[gff("CurrentSpawns", life = unexamined, absent = constructed(0, why = "ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on"), omit = audited_constant(133))]
    pub current_spawns: i32,
    /// Custom script identifier (`CustomScriptId`).
    #[gff("CustomScriptId", life = unexamined, absent = undefined(0, why = "ute.md: the constructor never assigns this member and the object is allocated unzeroed with no memset, so an absent field carries over whatever heap garbage was there rather than a stable value"))]
    pub custom_script_id: i32,

    // --- Area tracking ---
    /// Maximum size of the area list (`AreaListMaxSize`).
    #[gff("AreaListMaxSize", life = unexamined, absent = constructed(16, why = "ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on"), omit = audited_constant(133))]
    pub area_list_max_size: i32,
    /// Active spawn pool value (`SpawnPoolActive`).
    #[gff("SpawnPoolActive", life = unexamined, absent = constructed(0.0, why = "ute.md: SpawnPoolActive is a float, confirmed against both the struct layout and the ReadFieldFLOAT call, not the integer its neighbours suggest"), omit = audited_constant(133))]
    pub spawn_pool_active: f32,
    /// Area points value (`AreaPoints`).
    #[gff("AreaPoints", life = unexamined, absent = undefined(0.0, why = "ute.md: the constructor never assigns this member and the object is allocated unzeroed with no memset, so an absent field carries over whatever heap garbage was there rather than a stable value"))]
    pub area_points: f32,

    // --- Creature list ---
    /// Creatures that can spawn in this encounter (`CreatureList`).
    #[gff("CreatureList", life = unexamined, absent = not_a_constant(why = "ute.md: each list is only reloaded if present and non-empty, so omitting it leaves that list exactly as already built, empty on a fresh encounter"))]
    pub creatures: Vec<UteCreature>,

    // --- Geometry ---
    /// Boundary geometry vertices (`Geometry`). If an empty list is explicitly present in the data, the engine will crash on load.
    #[gff("Geometry", life = unexamined, absent = not_a_constant(why = "ute.md: the geometry fallback that synthesises a four-vertex box only fires under a spawn-position-override mode the encounter loader's sole caller never enables, so no real load path reaches it and an omitted list stays as already built"), manual(List), element = UteGeometryVertex, default = Vec::new())]
    pub geometry: Vec<UteGeometryVertex>,

    // --- Spawn points ---
    /// Spawn point positions (`SpawnPointList`).
    #[gff("SpawnPointList", life = unexamined, absent = not_a_constant(why = "ute.md: each list is only reloaded if present and non-empty, so omitting it leaves that list exactly as already built, empty on a fresh encounter"), omit = empty(133))]
    pub spawn_points: Vec<UteSpawnPoint>,

    // --- Area list ---
    /// Area tracking entries (`AreaList`).
    #[gff("AreaList", life = unexamined, absent = not_a_constant(why = "ute.md: each list is only reloaded if present and non-empty, so omitting it leaves that list exactly as already built, empty on a fresh encounter"), omit = empty(133))]
    pub area_list: Vec<UteAreaEntry>,

    // --- Spawn list ---
    /// Spawn resource entries (`SpawnList`).
    #[gff("SpawnList", life = unexamined, absent = not_a_constant(why = "ute.md: each list is only reloaded if present and non-empty, so omitting it leaves that list exactly as already built, empty on a fresh encounter"), omit = empty(133))]
    pub spawn_list: Vec<UteSpawnEntry>,
}

impl Ute {
    /// Creates an empty UTE value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds typed UTE data from a parsed GFF container.
    pub fn from_gff(gff: &Gff) -> Result<Self, UteError> {
        if gff.file_type != *b"UTE " && gff.file_type != *b"GFF " {
            return Err(UteError::UnsupportedFileType(gff.file_type));
        }
        let root = &gff.root;

        // The `locstring` width reads a mistyped field as absent, which is
        // more tolerant than this reader has been. Kept as a guard rather
        // than dropped: the ruling that relaxed the typed-list error covered
        // lists, and this is not one.

        let mut encounter = Self::read_declared_fields(root);
        encounter.geometry = match root.field("Geometry") {
            Some(GffValue::List(vertices)) => vertices
                .iter()
                .map(UteGeometryVertex::read_declared_fields)
                .collect(),
            _ => ::std::vec::Vec::new(),
        };
        Ok(encounter)
    }

    /// Converts this typed UTE value into a GFF container.
    ///
    /// All fields are written from scratch - no source template is retained.
    pub fn to_gff(&self) -> Gff {
        let mut root = GffStruct::new(-1);
        self.write_declared_fields(&mut root);

        // A present `Geometry` holding zero vertices makes the engine log
        // "has geometry, but no vertices" and abort the encounter's load
        // outright; omitting the field skips the read instead. Writing the
        // empty list turned a loadable encounter into an unloadable one, and
        // no vanilla `.ute` carries the field at all.
        //
        // Deliberately not on the omit list, whose rows mean "no real file
        // carries this and the value is redundant". This one is a crash to
        // avoid, and filing it under redundancy would lose that.
        if !self.geometry.is_empty() {
            let geometry_structs: Vec<GffStruct> = self
                .geometry
                .iter()
                .map(|vertex| {
                    let mut element = GffStruct::new(0);
                    vertex.write_declared_fields(&mut element);
                    element
                })
                .collect();
            upsert_field(
                &mut root,
                gff_label!("Geometry"),
                GffValue::List(geometry_structs),
            );
        }

        Gff::new(*b"UTE ", root)
    }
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
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_ute<R: Read>(reader: &mut R) -> Result<Ute, UteError> {
    let gff = read_gff(reader)?;
    Ute::from_gff(&gff)
}

/// Reads typed UTE data directly from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_ute_from_bytes(bytes: &[u8]) -> Result<Ute, UteError> {
    let gff = read_gff_from_bytes(bytes)?;
    Ute::from_gff(&gff)
}

/// Writes typed UTE data to an output writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, ute))
)]
pub fn write_ute<W: Write>(writer: &mut W, ute: &Ute) -> Result<(), UteError> {
    let gff = ute.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Serializes typed UTE data into a byte vector.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(ute)))]
pub fn write_ute_to_vec(ute: &Ute) -> Result<Vec<u8>, UteError> {
    let mut cursor = Cursor::new(Vec::new());
    write_ute(&mut cursor, ute)?;
    Ok(cursor.into_inner())
}

/// UTE `Geometry` list entry child schema.
/// UTE `CreatureList` list entry child schema.
/// UTE `SpawnPointList` list entry child schema.
/// UTE `AreaList` list entry child schema.
impl GffSchema for Ute {
    fn schema() -> &'static [FieldSchema] {
        Self::DECLARED_SCHEMA
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_core::StrRef;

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
        let bytes = write_ute_to_vec(&ute).expect("write succeeds");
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

        let bytes = write_ute_to_vec(&ute).expect("write succeeds");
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

        let via_typed = write_ute_to_vec(&ute).expect("typed write succeeds");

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
        let schema = Ute::schema();
        let mut labels: Vec<&str> = schema.iter().map(|f| f.label).collect();
        labels.sort();
        let before = labels.len();
        labels.dedup();
        assert_eq!(before, labels.len(), "duplicate labels in UTE schema");
    }

    #[test]
    fn schema_lists_have_children() {
        let schema = Ute::schema();
        let geometry = schema
            .iter()
            .find(|f| f.label == "Geometry")
            .expect("test fixture must be valid");
        assert_eq!(
            geometry.children.expect("test fixture must be valid").len(),
            3
        );
        let creatures = schema
            .iter()
            .find(|f| f.label == "CreatureList")
            .expect("test fixture must be valid");
        assert_eq!(
            creatures
                .children
                .expect("test fixture must be valid")
                .len(),
            3
        );
        let spawn_points = schema
            .iter()
            .find(|f| f.label == "SpawnPointList")
            .expect("test fixture must be valid");
        assert_eq!(
            spawn_points
                .children
                .expect("test fixture must be valid")
                .len(),
            4
        );
        let area_list = schema
            .iter()
            .find(|f| f.label == "AreaList")
            .expect("test fixture must be valid");
        assert_eq!(
            area_list
                .children
                .expect("test fixture must be valid")
                .len(),
            1
        );
        let spawn_list = schema
            .iter()
            .find(|f| f.label == "SpawnList")
            .expect("test fixture must be valid");
        assert_eq!(
            spawn_list
                .children
                .expect("test fixture must be valid")
                .len(),
            2
        );
    }
}
