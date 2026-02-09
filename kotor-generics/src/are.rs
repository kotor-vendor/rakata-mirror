//! ARE (`.are`) typed generic wrapper.
//!
//! ARE resources are GFF-backed area metadata containers.
//!
//! ## Scope of this first slice
//! - Typed access for high-value area fields (identity, scripts, map, core flags).
//! - Loss-aware conversion by preserving unmodeled fields through source templates.
//! - Deterministic conversion back to `Gff`.
//!
//! ## Field Layout (simplified)
//! ```text
//! ARE root struct
//! +-- Tag              (CExoString)
//! +-- Name             (CExoLocString)
//! +-- Comments         (CExoString)
//! +-- AlphaTest        (FLOAT)
//! +-- CameraStyle      (INT)
//! +-- DefaultEnvMap    (CResRef)
//! +-- OnEnter/Exit/... (CResRef)
//! +-- Flags            (DWORD)
//! +-- Version          (DWORD)
//! +-- LoadScreenID     (WORD)
//! +-- ChanceRain/...   (INT, K2)
//! +-- Map              (Struct)
//! |   +-- NorthAxis / MapZoom / MapResX
//! |   +-- MapPt{1,2}{X,Y} / WorldPt{1,2}{X,Y}
//! +-- Rooms            (List<Struct>)
//!     +-- RoomName / AmbientScale / EnvAudio / ForceRating / DisableWeather
//! ```

use std::fmt::{Display, Formatter};
use std::io::{Cursor, Read, Write};

use kotor_core::StrRef;
use kotor_formats::{
    read_gff, read_gff_from_bytes, write_gff, Gff, GffBinaryError, GffLocalizedString, GffStruct,
    GffValue,
};

/// Typed ARE model built from/to [`Gff`] data.
#[derive(Debug, Clone, PartialEq)]
pub struct Are {
    /// Area format version (`Version`).
    pub version: u32,
    /// Area tag (`Tag`).
    pub tag: String,
    /// Localized area name (`Name`).
    pub name: GffLocalizedString,
    /// Toolset/comment field (`Comments`).
    pub comment: String,
    /// Alpha test threshold (`AlphaTest`).
    pub alpha_test: f32,
    /// Camera style ID (`CameraStyle`).
    pub camera_style: i32,
    /// Default environment map resref (`DefaultEnvMap`).
    pub default_envmap: String,
    /// Enter script resref (`OnEnter`).
    pub on_enter: String,
    /// Exit script resref (`OnExit`).
    pub on_exit: String,
    /// Heartbeat script resref (`OnHeartbeat`).
    pub on_heartbeat: String,
    /// User-defined event script resref (`OnUserDefined`).
    pub on_user_defined: String,
    /// Area flags (`Flags`).
    pub flags: u32,
    /// Load screen ID (`LoadScreenID`).
    pub loadscreen_id: u16,
    /// Chance of rain (`ChanceRain`, K2).
    pub chance_rain: i32,
    /// Chance of snow (`ChanceSnow`, K2).
    pub chance_snow: i32,
    /// Chance of lightning (`ChanceLightning`, K2).
    pub chance_lightning: i32,
    /// Embedded map metadata (`Map` struct).
    pub map: AreMap,
    /// Embedded room metadata (`Rooms` list).
    pub rooms: Vec<AreRoom>,
    source_root: Option<GffStruct>,
}

impl Default for Are {
    fn default() -> Self {
        Self {
            version: 0,
            tag: String::new(),
            name: GffLocalizedString::new(StrRef::invalid()),
            comment: String::new(),
            alpha_test: 0.0,
            camera_style: 0,
            default_envmap: String::new(),
            on_enter: String::new(),
            on_exit: String::new(),
            on_heartbeat: String::new(),
            on_user_defined: String::new(),
            flags: 0,
            loadscreen_id: 0,
            chance_rain: 0,
            chance_snow: 0,
            chance_lightning: 0,
            map: AreMap::default(),
            rooms: Vec::new(),
            source_root: None,
        }
    }
}

impl Are {
    /// Creates an empty ARE value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds typed ARE data from a parsed GFF container.
    pub fn from_gff(gff: &Gff) -> Result<Self, AreError> {
        if gff.file_type != *b"ARE " && gff.file_type != *b"GFF " {
            return Err(AreError::UnsupportedFileType(gff.file_type));
        }

        let root = &gff.root;

        let map = match root.field("Map") {
            Some(GffValue::Struct(map_struct)) => AreMap::from_struct(map_struct),
            Some(_) => {
                return Err(AreError::TypeMismatch {
                    field: "Map",
                    expected: "Struct",
                });
            }
            None => AreMap::default(),
        };

        let rooms = match root.field("Rooms") {
            Some(GffValue::List(room_structs)) => room_structs
                .iter()
                .map(AreRoom::from_struct)
                .collect::<Vec<_>>(),
            Some(_) => {
                return Err(AreError::TypeMismatch {
                    field: "Rooms",
                    expected: "List",
                });
            }
            None => Vec::new(),
        };

        // TODO(kotor-generics/are): Extend typed ARE coverage to the remaining
        // root/map/room fields once `UTC`/`UTI` baseline is complete.
        Ok(Self {
            version: get_u32(root, "Version").unwrap_or(0),
            tag: get_string(root, "Tag").unwrap_or_default(),
            name: get_locstring(root, "Name")
                .cloned()
                .unwrap_or_else(|| GffLocalizedString::new(StrRef::invalid())),
            comment: get_string(root, "Comments").unwrap_or_default(),
            alpha_test: get_f32(root, "AlphaTest").unwrap_or(0.0),
            camera_style: get_i32(root, "CameraStyle").unwrap_or(0),
            default_envmap: get_resref(root, "DefaultEnvMap").unwrap_or_default(),
            on_enter: get_resref(root, "OnEnter").unwrap_or_default(),
            on_exit: get_resref(root, "OnExit").unwrap_or_default(),
            on_heartbeat: get_resref(root, "OnHeartbeat").unwrap_or_default(),
            on_user_defined: get_resref(root, "OnUserDefined").unwrap_or_default(),
            flags: get_u32(root, "Flags").unwrap_or(0),
            loadscreen_id: get_u16(root, "LoadScreenID").unwrap_or(0),
            chance_rain: get_i32(root, "ChanceRain").unwrap_or(0),
            chance_snow: get_i32(root, "ChanceSnow").unwrap_or(0),
            chance_lightning: get_i32(root, "ChanceLightning").unwrap_or(0),
            map,
            rooms,
            source_root: Some(root.clone()),
        })
    }

    /// Converts this typed ARE value into a GFF container.
    ///
    /// If this value originated from [`Self::from_gff`], unmodeled fields are
    /// preserved by mutating a cloned source template.
    pub fn to_gff(&self) -> Gff {
        let mut root = self
            .source_root
            .clone()
            .unwrap_or_else(|| GffStruct::new(-1));

        upsert_field(&mut root, "Version", GffValue::UInt32(self.version));
        upsert_field(&mut root, "Tag", GffValue::String(self.tag.clone()));
        upsert_field(
            &mut root,
            "Name",
            GffValue::LocalizedString(self.name.clone()),
        );
        upsert_field(
            &mut root,
            "Comments",
            GffValue::String(self.comment.clone()),
        );
        upsert_field(&mut root, "AlphaTest", GffValue::Single(self.alpha_test));
        upsert_field(&mut root, "CameraStyle", GffValue::Int32(self.camera_style));
        upsert_field(
            &mut root,
            "DefaultEnvMap",
            GffValue::ResRef(self.default_envmap.clone()),
        );
        upsert_field(
            &mut root,
            "OnEnter",
            GffValue::ResRef(self.on_enter.clone()),
        );
        upsert_field(&mut root, "OnExit", GffValue::ResRef(self.on_exit.clone()));
        upsert_field(
            &mut root,
            "OnHeartbeat",
            GffValue::ResRef(self.on_heartbeat.clone()),
        );
        upsert_field(
            &mut root,
            "OnUserDefined",
            GffValue::ResRef(self.on_user_defined.clone()),
        );
        upsert_field(&mut root, "Flags", GffValue::UInt32(self.flags));
        upsert_field(
            &mut root,
            "LoadScreenID",
            GffValue::UInt16(self.loadscreen_id),
        );
        upsert_field(&mut root, "ChanceRain", GffValue::Int32(self.chance_rain));
        upsert_field(&mut root, "ChanceSnow", GffValue::Int32(self.chance_snow));
        upsert_field(
            &mut root,
            "ChanceLightning",
            GffValue::Int32(self.chance_lightning),
        );

        let map_struct = self.map.to_struct();
        upsert_field(&mut root, "Map", GffValue::Struct(Box::new(map_struct)));

        let room_structs = self
            .rooms
            .iter()
            .map(AreRoom::to_struct)
            .collect::<Vec<GffStruct>>();
        upsert_field(&mut root, "Rooms", GffValue::List(room_structs));

        Gff::new(*b"ARE ", root)
    }
}

/// Typed view over the ARE `Map` nested struct.
#[derive(Debug, Clone, PartialEq)]
pub struct AreMap {
    /// Map north-axis selection (`NorthAxis`).
    pub north_axis: i32,
    /// Map zoom level (`MapZoom`).
    pub map_zoom: i32,
    /// Horizontal map resolution (`MapResX`).
    pub map_res_x: i32,
    /// UI map point 1 (`MapPt1X`, `MapPt1Y`).
    pub map_point_1: [f32; 2],
    /// UI map point 2 (`MapPt2X`, `MapPt2Y`).
    pub map_point_2: [f32; 2],
    /// World point 1 (`WorldPt1X`, `WorldPt1Y`).
    pub world_point_1: [f32; 2],
    /// World point 2 (`WorldPt2X`, `WorldPt2Y`).
    pub world_point_2: [f32; 2],
    source_struct: Option<GffStruct>,
}

impl Default for AreMap {
    fn default() -> Self {
        Self {
            north_axis: 0,
            map_zoom: 0,
            map_res_x: 0,
            map_point_1: [0.0, 0.0],
            map_point_2: [0.0, 0.0],
            world_point_1: [0.0, 0.0],
            world_point_2: [0.0, 0.0],
            source_struct: None,
        }
    }
}

impl AreMap {
    fn from_struct(structure: &GffStruct) -> Self {
        Self {
            north_axis: get_i32(structure, "NorthAxis").unwrap_or(0),
            map_zoom: get_i32(structure, "MapZoom").unwrap_or(0),
            map_res_x: get_i32(structure, "MapResX").unwrap_or(0),
            map_point_1: [
                get_f32(structure, "MapPt1X").unwrap_or(0.0),
                get_f32(structure, "MapPt1Y").unwrap_or(0.0),
            ],
            map_point_2: [
                get_f32(structure, "MapPt2X").unwrap_or(0.0),
                get_f32(structure, "MapPt2Y").unwrap_or(0.0),
            ],
            world_point_1: [
                get_f32(structure, "WorldPt1X").unwrap_or(0.0),
                get_f32(structure, "WorldPt1Y").unwrap_or(0.0),
            ],
            world_point_2: [
                get_f32(structure, "WorldPt2X").unwrap_or(0.0),
                get_f32(structure, "WorldPt2Y").unwrap_or(0.0),
            ],
            source_struct: Some(structure.clone()),
        }
    }

    fn to_struct(&self) -> GffStruct {
        let mut structure = self
            .source_struct
            .clone()
            .unwrap_or_else(|| GffStruct::new(0));
        upsert_field(
            &mut structure,
            "NorthAxis",
            GffValue::Int32(self.north_axis),
        );
        upsert_field(&mut structure, "MapZoom", GffValue::Int32(self.map_zoom));
        upsert_field(&mut structure, "MapResX", GffValue::Int32(self.map_res_x));
        upsert_field(
            &mut structure,
            "MapPt1X",
            GffValue::Single(self.map_point_1[0]),
        );
        upsert_field(
            &mut structure,
            "MapPt1Y",
            GffValue::Single(self.map_point_1[1]),
        );
        upsert_field(
            &mut structure,
            "MapPt2X",
            GffValue::Single(self.map_point_2[0]),
        );
        upsert_field(
            &mut structure,
            "MapPt2Y",
            GffValue::Single(self.map_point_2[1]),
        );
        upsert_field(
            &mut structure,
            "WorldPt1X",
            GffValue::Single(self.world_point_1[0]),
        );
        upsert_field(
            &mut structure,
            "WorldPt1Y",
            GffValue::Single(self.world_point_1[1]),
        );
        upsert_field(
            &mut structure,
            "WorldPt2X",
            GffValue::Single(self.world_point_2[0]),
        );
        upsert_field(
            &mut structure,
            "WorldPt2Y",
            GffValue::Single(self.world_point_2[1]),
        );
        structure
    }
}

/// Typed view over one ARE room entry in the `Rooms` list.
#[derive(Debug, Clone, PartialEq)]
pub struct AreRoom {
    /// Room name (`RoomName`).
    pub room_name: String,
    /// Ambient scale (`AmbientScale`).
    pub ambient_scale: f32,
    /// Environment audio ID (`EnvAudio`).
    pub env_audio: i32,
    /// Force-rating value (`ForceRating`, K2).
    pub force_rating: i32,
    /// Weather-disable flag (`DisableWeather`, K2).
    pub disable_weather: bool,
    source_struct: Option<GffStruct>,
}

impl AreRoom {
    fn from_struct(structure: &GffStruct) -> Self {
        Self {
            room_name: get_string(structure, "RoomName").unwrap_or_default(),
            ambient_scale: get_f32(structure, "AmbientScale").unwrap_or(0.0),
            env_audio: get_i32(structure, "EnvAudio").unwrap_or(0),
            force_rating: get_i32(structure, "ForceRating").unwrap_or(0),
            disable_weather: get_bool(structure, "DisableWeather").unwrap_or(false),
            source_struct: Some(structure.clone()),
        }
    }

    fn to_struct(&self) -> GffStruct {
        let mut structure = self
            .source_struct
            .clone()
            .unwrap_or_else(|| GffStruct::new(0));
        upsert_field(
            &mut structure,
            "RoomName",
            GffValue::String(self.room_name.clone()),
        );
        upsert_field(
            &mut structure,
            "AmbientScale",
            GffValue::Single(self.ambient_scale),
        );
        upsert_field(&mut structure, "EnvAudio", GffValue::Int32(self.env_audio));
        upsert_field(
            &mut structure,
            "ForceRating",
            GffValue::Int32(self.force_rating),
        );
        upsert_field(
            &mut structure,
            "DisableWeather",
            GffValue::UInt8(u8::from(self.disable_weather)),
        );
        structure
    }
}

/// Errors produced while reading or writing typed ARE data.
#[derive(Debug)]
pub enum AreError {
    /// Source file type is not supported by this parser.
    UnsupportedFileType([u8; 4]),
    /// A required container field had an unexpected runtime type.
    TypeMismatch {
        /// Field label where mismatch occurred.
        field: &'static str,
        /// Expected runtime value kind.
        expected: &'static str,
    },
    /// Underlying GFF parser/writer error.
    Gff(GffBinaryError),
}

impl Display for AreError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedFileType(file_type) => {
                write!(f, "unsupported ARE file type: {file_type:?}")
            }
            Self::TypeMismatch { field, expected } => {
                write!(
                    f,
                    "ARE field `{field}` has incompatible type (expected {expected})"
                )
            }
            Self::Gff(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for AreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Gff(err) => Some(err),
            _ => None,
        }
    }
}

impl From<GffBinaryError> for AreError {
    fn from(value: GffBinaryError) -> Self {
        Self::Gff(value)
    }
}

/// Reads typed ARE data from a reader at the current stream position.
pub fn read_are<R: Read>(reader: &mut R) -> Result<Are, AreError> {
    let gff = read_gff(reader)?;
    Are::from_gff(&gff)
}

/// Reads typed ARE data directly from bytes.
pub fn read_are_from_bytes(bytes: &[u8]) -> Result<Are, AreError> {
    let gff = read_gff_from_bytes(bytes)?;
    Are::from_gff(&gff)
}

/// Writes typed ARE data to an output writer.
pub fn write_are<W: Write>(writer: &mut W, are: &Are) -> Result<(), AreError> {
    let gff = are.to_gff();
    write_gff(writer, &gff)?;
    Ok(())
}

/// Serializes typed ARE data into a byte vector.
pub fn write_are_to_vec(are: &Are) -> Result<Vec<u8>, AreError> {
    let mut cursor = Cursor::new(Vec::new());
    write_are(&mut cursor, are)?;
    Ok(cursor.into_inner())
}

fn upsert_field(structure: &mut GffStruct, label: &str, value: GffValue) {
    if let Some(field) = structure
        .fields
        .iter_mut()
        .find(|field| field.label == label)
    {
        field.value = value;
    } else {
        structure.push_field(label.to_string(), value);
    }
}

fn get_string(structure: &GffStruct, label: &str) -> Option<String> {
    match structure.field(label) {
        Some(GffValue::String(value)) => Some(value.clone()),
        _ => None,
    }
}

fn get_resref(structure: &GffStruct, label: &str) -> Option<String> {
    match structure.field(label) {
        Some(GffValue::ResRef(value)) => Some(value.clone()),
        Some(GffValue::String(value)) => Some(value.clone()),
        _ => None,
    }
}

fn get_locstring<'a>(structure: &'a GffStruct, label: &str) -> Option<&'a GffLocalizedString> {
    match structure.field(label) {
        Some(GffValue::LocalizedString(value)) => Some(value),
        _ => None,
    }
}

fn get_f32(structure: &GffStruct, label: &str) -> Option<f32> {
    match structure.field(label) {
        Some(GffValue::Single(value)) => Some(*value),
        Some(GffValue::Double(value)) => Some(*value as f32),
        _ => None,
    }
}

fn get_i32(structure: &GffStruct, label: &str) -> Option<i32> {
    match structure.field(label) {
        Some(GffValue::Int32(value)) => Some(*value),
        Some(GffValue::UInt32(value)) => i32::try_from(*value).ok(),
        Some(GffValue::Int16(value)) => Some(i32::from(*value)),
        Some(GffValue::UInt16(value)) => Some(i32::from(*value)),
        Some(GffValue::Int8(value)) => Some(i32::from(*value)),
        Some(GffValue::UInt8(value)) => Some(i32::from(*value)),
        _ => None,
    }
}

fn get_u32(structure: &GffStruct, label: &str) -> Option<u32> {
    match structure.field(label) {
        Some(GffValue::UInt32(value)) => Some(*value),
        Some(GffValue::Int32(value)) => u32::try_from(*value).ok(),
        Some(GffValue::UInt16(value)) => Some(u32::from(*value)),
        Some(GffValue::UInt8(value)) => Some(u32::from(*value)),
        _ => None,
    }
}

fn get_u16(structure: &GffStruct, label: &str) -> Option<u16> {
    match structure.field(label) {
        Some(GffValue::UInt16(value)) => Some(*value),
        Some(GffValue::UInt32(value)) => u16::try_from(*value).ok(),
        Some(GffValue::Int32(value)) => u16::try_from(*value).ok(),
        Some(GffValue::UInt8(value)) => Some(u16::from(*value)),
        _ => None,
    }
}

fn get_bool(structure: &GffStruct, label: &str) -> Option<bool> {
    match structure.field(label) {
        Some(GffValue::UInt8(value)) => Some(*value != 0),
        Some(GffValue::Int8(value)) => Some(*value != 0),
        Some(GffValue::UInt16(value)) => Some(*value != 0),
        Some(GffValue::Int16(value)) => Some(*value != 0),
        Some(GffValue::UInt32(value)) => Some(*value != 0),
        Some(GffValue::Int32(value)) => Some(*value != 0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PYKOTOR_TEST_ARE: &[u8] =
        include_bytes!("../../PyKotor/Libraries/PyKotor/tests/test_files/test.are");

    #[test]
    fn reads_core_are_fields_from_fixture() {
        let are = read_are_from_bytes(PYKOTOR_TEST_ARE).expect("fixture must parse");

        assert_eq!(are.tag, "Untitled");
        assert_eq!(are.version, 88);
        assert_eq!(are.flags, 0);
        assert_eq!(are.camera_style, 1);
        assert_eq!(are.default_envmap, "defaultenvmap");
        assert_eq!(are.on_enter, "k_on_enter");
        assert_eq!(are.on_exit, "onexit");
        assert_eq!(are.on_heartbeat, "onheartbeat");
        assert_eq!(are.on_user_defined, "onuserdefined");
        assert!((are.alpha_test - 0.2).abs() < f32::EPSILON);
        assert_eq!(are.chance_rain, 99);
        assert_eq!(are.chance_snow, 99);
        assert_eq!(are.chance_lightning, 99);
        assert_eq!(are.map.map_zoom, 1);
        assert_eq!(are.map.map_res_x, 18);
        assert_eq!(are.rooms.len(), 2);
        assert_eq!(are.rooms[0].room_name, "002ebo");
        assert!(are.rooms[0].disable_weather);
    }

    #[test]
    fn preserves_unmodeled_fields_when_rebuilding_gff() {
        let are = read_are_from_bytes(PYKOTOR_TEST_ARE).expect("fixture must parse");
        let rebuilt = are.to_gff();

        // Not currently modeled in `Are`, should be preserved via source template.
        let dirty_formula = rebuilt
            .root
            .field("DirtyFormulaThre")
            .expect("unmodeled root field must remain");
        assert_eq!(dirty_formula, &GffValue::Int32(1));

        let dirty_argb = rebuilt
            .root
            .field("DirtyARGBOne")
            .expect("unmodeled root field must remain");
        assert_eq!(dirty_argb, &GffValue::Int32(123));
    }

    #[test]
    fn typed_edits_roundtrip_through_gff_writer() {
        let mut are = read_are_from_bytes(PYKOTOR_TEST_ARE).expect("fixture must parse");
        are.tag = "m01aa".to_string();
        are.on_enter = "k_on_newenter".to_string();
        are.map.map_zoom = 7;
        are.rooms[0].ambient_scale = 0.5;

        let encoded = write_are_to_vec(&are).expect("encode");
        let reparsed = read_are_from_bytes(&encoded).expect("decode");

        assert_eq!(reparsed.tag, "m01aa");
        assert_eq!(reparsed.on_enter, "k_on_newenter");
        assert_eq!(reparsed.map.map_zoom, 7);
        assert_eq!(reparsed.rooms[0].ambient_scale, 0.5);
        assert_eq!(reparsed.rooms.len(), 2);
    }

    #[test]
    fn rejects_non_are_file_type() {
        let gff = Gff::new(*b"DLG ", GffStruct::new(-1));
        let err = Are::from_gff(&gff).expect_err("must fail");
        assert!(matches!(err, AreError::UnsupportedFileType(file_type) if file_type == *b"DLG "));
    }

    #[test]
    fn read_are_from_reader_matches_bytes_path() {
        let mut cursor = Cursor::new(PYKOTOR_TEST_ARE);
        let via_reader = read_are(&mut cursor).expect("reader parse");
        let via_bytes = read_are_from_bytes(PYKOTOR_TEST_ARE).expect("bytes parse");
        assert_eq!(via_reader.tag, via_bytes.tag);
        assert_eq!(via_reader.rooms.len(), via_bytes.rooms.len());
    }

    #[test]
    fn type_mismatch_on_rooms_field_is_error() {
        let mut root = GffStruct::new(-1);
        root.push_field("Rooms", GffValue::UInt32(7));
        let gff = Gff::new(*b"ARE ", root);
        let err = Are::from_gff(&gff).expect_err("must fail");
        assert!(matches!(
            err,
            AreError::TypeMismatch {
                field: "Rooms",
                expected: "List"
            }
        ));
    }

    #[test]
    fn write_are_matches_direct_gff_writer() {
        let are = read_are_from_bytes(PYKOTOR_TEST_ARE).expect("fixture parse");
        let from_are = write_are_to_vec(&are).expect("are encode");

        let gff = are.to_gff();
        let from_gff = kotor_formats::write_gff_to_vec(&gff).expect("gff encode");
        assert_eq!(from_are, from_gff);
    }
}
