//! LIP binary reader and writer.
//!
//! LIP files store lip-sync animation keyframes for voiced dialogue. Each
//! keyframe maps a timestamp to a viseme (mouth shape) index.
//!
//! ## Format Layout
//! ```text
//! +------------------------------+ 0x0000
//! | Header (16 bytes)            |
//! +------------------------------+ 0x0010
//! | Keyframe table               |
//! | 5 bytes * entry_count        |
//! +------------------------------+
//! ```
//!
//! ## Header (16 bytes)
//! ```text
//! 0x00..0x04  magic        "LIP "
//! 0x04..0x08  version      "V1.0"
//! 0x08..0x0C  length       (f32)
//! 0x0C..0x10  entry_count  (u32)
//! ```
//!
//! ## Keyframe Entry (5 bytes)
//! ```text
//! 0x00..0x04  time         (f32)
//! 0x04..0x05  shape        (u8)
//! ```

use std::fmt::{Display, Formatter};
use std::io::{Cursor, Read, Write};

use crate::binary::{self, DecodeBinary, EncodeBinary};

/// LIP binary header size.
const FILE_HEADER_SIZE: usize = 16;
/// LIP keyframe entry size.
const KEYFRAME_ENTRY_SIZE: usize = 5;
/// LIP file signature.
const LIP_MAGIC: [u8; 4] = *b"LIP ";
/// LIP version used by KotOR.
const LIP_VERSION_V10: [u8; 4] = *b"V1.0";

/// Known LIP viseme (mouth shape) IDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LipShape {
    /// Neutral/rest position.
    Neutral = 0,
    /// Wide "ee" mouth.
    Ee = 1,
    /// Relaxed "eh" mouth.
    Eh = 2,
    /// Open "ah" mouth.
    Ah = 3,
    /// Rounded "oh" mouth.
    Oh = 4,
    /// Pursed "oo" mouth.
    Ooh = 5,
    /// Slight smile "y" mouth.
    Y = 6,
    /// Teeth-together "s/ts" mouth.
    Sts = 7,
    /// Lower-lip/teeth "f/v" mouth.
    Fv = 8,
    /// Tongue-raised "n/ng" mouth.
    Ng = 9,
    /// Tongue-between-teeth "th" mouth.
    Th = 10,
    /// Closed-lips "m/p/b" mouth.
    Mpb = 11,
    /// Tongue-up "t/d" mouth.
    Td = 12,
    /// Rounded-relaxed "sh/ch/j" mouth.
    Sh = 13,
    /// Tongue-forward "l/r" mouth.
    L = 14,
    /// Back-tongue "k/g/h" mouth.
    Kg = 15,
}

impl LipShape {
    /// Returns the known shape for a raw ID, if defined.
    pub const fn from_raw_id(raw_id: u8) -> Option<Self> {
        match raw_id {
            0 => Some(Self::Neutral),
            1 => Some(Self::Ee),
            2 => Some(Self::Eh),
            3 => Some(Self::Ah),
            4 => Some(Self::Oh),
            5 => Some(Self::Ooh),
            6 => Some(Self::Y),
            7 => Some(Self::Sts),
            8 => Some(Self::Fv),
            9 => Some(Self::Ng),
            10 => Some(Self::Th),
            11 => Some(Self::Mpb),
            12 => Some(Self::Td),
            13 => Some(Self::Sh),
            14 => Some(Self::L),
            15 => Some(Self::Kg),
            _ => None,
        }
    }

    /// Returns the raw viseme ID stored in binary files.
    pub const fn raw_id(self) -> u8 {
        self as u8
    }
}

/// Lossless LIP shape code wrapper.
///
/// This preserves unknown IDs during parse/write roundtrips while still
/// exposing known viseme values where possible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LipShapeCode(u8);

impl LipShapeCode {
    /// Creates a shape code from raw on-disk value.
    pub const fn from_raw_id(raw_id: u8) -> Self {
        Self(raw_id)
    }

    /// Returns the raw on-disk value.
    pub const fn raw_id(self) -> u8 {
        self.0
    }

    /// Returns the known shape when this code maps to one.
    pub const fn known_shape(self) -> Option<LipShape> {
        LipShape::from_raw_id(self.0)
    }

    /// Returns `true` when this code maps to a known shape.
    pub const fn is_known(self) -> bool {
        self.known_shape().is_some()
    }
}

impl From<LipShape> for LipShapeCode {
    fn from(value: LipShape) -> Self {
        Self(value.raw_id())
    }
}

impl From<u8> for LipShapeCode {
    fn from(value: u8) -> Self {
        Self::from_raw_id(value)
    }
}

/// One LIP keyframe entry.
#[derive(Debug, Clone, PartialEq)]
pub struct LipKeyframe {
    /// Timestamp in seconds from animation start.
    pub time: f32,
    /// Viseme shape code.
    pub shape: LipShapeCode,
}

/// In-memory LIP container.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lip {
    /// Total lip-sync duration in seconds.
    pub length: f32,
    /// Ordered keyframe entries.
    pub keyframes: Vec<LipKeyframe>,
}

impl Lip {
    /// Creates an empty LIP file.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a keyframe with raw shape ID.
    pub fn push_keyframe(&mut self, time: f32, shape_id: u8) {
        self.push_keyframe_with_shape(time, LipShapeCode::from_raw_id(shape_id));
    }

    /// Appends a keyframe with explicit shape wrapper.
    pub fn push_keyframe_with_shape(&mut self, time: f32, shape: LipShapeCode) {
        self.keyframes.push(LipKeyframe { time, shape });
    }
}

impl DecodeBinary for Lip {
    type Error = LipBinaryError;

    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error> {
        read_lip_from_bytes(bytes)
    }
}

impl EncodeBinary for Lip {
    type Error = LipBinaryError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_lip_to_vec(self)
    }
}

/// Errors produced while parsing or serializing LIP binary data.
#[derive(Debug)]
pub enum LipBinaryError {
    /// I/O read/write failure.
    Io(std::io::Error),
    /// Header signature is not `LIP `.
    InvalidMagic([u8; 4]),
    /// Header version is unsupported.
    InvalidVersion([u8; 4]),
    /// Header/body layout is invalid or truncated.
    InvalidHeader(String),
    /// LIP content is structurally invalid.
    InvalidData(String),
    /// Value cannot fit on-disk integer width.
    ValueOverflow(&'static str),
}

impl Display for LipBinaryError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(err) => write!(f, "{err}"),
            Self::InvalidMagic(magic) => write!(f, "invalid LIP magic: {magic:?}"),
            Self::InvalidVersion(version) => write!(f, "invalid LIP version: {version:?}"),
            Self::InvalidHeader(msg) => write!(f, "invalid LIP header: {msg}"),
            Self::InvalidData(msg) => write!(f, "invalid LIP data: {msg}"),
            Self::ValueOverflow(field) => write!(f, "value overflow while writing field `{field}`"),
        }
    }
}

impl std::error::Error for LipBinaryError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<std::io::Error> for LipBinaryError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

/// Reads a LIP file from a reader.
///
/// The stream is consumed from its current position.
pub fn read_lip<R: Read>(reader: &mut R) -> Result<Lip, LipBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_lip_from_bytes(&bytes)
}

/// Reads a LIP file directly from bytes.
pub fn read_lip_from_bytes(bytes: &[u8]) -> Result<Lip, LipBinaryError> {
    if bytes.len() < FILE_HEADER_SIZE {
        return Err(LipBinaryError::InvalidHeader(
            "file smaller than LIP header".into(),
        ));
    }

    let magic = read_fourcc(bytes, 0)?;
    if magic != LIP_MAGIC {
        return Err(LipBinaryError::InvalidMagic(magic));
    }

    let version = read_fourcc(bytes, 4)?;
    if version != LIP_VERSION_V10 {
        return Err(LipBinaryError::InvalidVersion(version));
    }

    let length = read_f32(bytes, 8)?;
    let entry_count = to_usize(read_u32(bytes, 12)?, "entry_count")?;
    let keyframes_table_size = entry_count
        .checked_mul(KEYFRAME_ENTRY_SIZE)
        .ok_or_else(|| LipBinaryError::InvalidHeader("keyframe table size overflow".into()))?;
    check_header_slice_in_bounds(
        bytes,
        FILE_HEADER_SIZE,
        keyframes_table_size,
        "keyframe table",
    )?;

    let mut keyframes = Vec::with_capacity(entry_count);
    for entry_index in 0..entry_count {
        let base = FILE_HEADER_SIZE + entry_index * KEYFRAME_ENTRY_SIZE;
        let time = read_f32(bytes, base)?;
        let shape = *bytes
            .get(base + 4)
            .ok_or_else(|| LipBinaryError::InvalidData("shape byte missing".into()))?;

        keyframes.push(LipKeyframe {
            time,
            shape: LipShapeCode::from_raw_id(shape),
        });
    }

    Ok(Lip { length, keyframes })
}

/// Writes a LIP file to a writer.
pub fn write_lip<W: Write>(writer: &mut W, lip: &Lip) -> Result<(), LipBinaryError> {
    let entry_count = u32::try_from(lip.keyframes.len())
        .map_err(|_| LipBinaryError::ValueOverflow("entry_count"))?;

    writer.write_all(&LIP_MAGIC)?;
    writer.write_all(&LIP_VERSION_V10)?;
    writer.write_all(&lip.length.to_le_bytes())?;
    writer.write_all(&entry_count.to_le_bytes())?;

    for keyframe in &lip.keyframes {
        writer.write_all(&keyframe.time.to_le_bytes())?;
        writer.write_all(&[keyframe.shape.raw_id()])?;
    }

    Ok(())
}

/// Serializes a LIP file into bytes.
pub fn write_lip_to_vec(lip: &Lip) -> Result<Vec<u8>, LipBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_lip(&mut cursor, lip)?;
    Ok(cursor.into_inner())
}

fn check_header_slice_in_bounds(
    bytes: &[u8],
    offset: usize,
    size: usize,
    label: &str,
) -> Result<(), LipBinaryError> {
    binary::check_slice_in_bounds(bytes, offset, size, label).map_err(layout_to_header_error)
}

fn to_usize(value: u32, field: &'static str) -> Result<usize, LipBinaryError> {
    binary::checked_to_usize(value, field).map_err(layout_to_header_error)
}

fn read_fourcc(bytes: &[u8], offset: usize) -> Result<[u8; 4], LipBinaryError> {
    binary::read_fourcc(bytes, offset).map_err(layout_to_header_error)
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, LipBinaryError> {
    binary::read_u32(bytes, offset).map_err(layout_to_header_error)
}

fn read_f32(bytes: &[u8], offset: usize) -> Result<f32, LipBinaryError> {
    binary::read_f32(bytes, offset).map_err(layout_to_header_error)
}

fn layout_to_header_error(error: binary::BinaryLayoutError) -> LipBinaryError {
    LipBinaryError::InvalidHeader(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PYKOTOR_TEST_LIP: &[u8] =
        include_bytes!("../../PyKotor/Libraries/PyKotor/tests/test_files/test.lip");
    const PYKOTOR_CORRUPTED_LIP: &[u8] =
        include_bytes!("../../PyKotor/Libraries/PyKotor/tests/test_files/test_corrupted.lip");

    #[test]
    fn parses_pykotor_lip_fixture() {
        let lip = read_lip_from_bytes(PYKOTOR_TEST_LIP).expect("fixture should parse");
        assert!((lip.length - 1.5).abs() < f32::EPSILON);
        assert_eq!(lip.keyframes.len(), 3);

        assert_eq!(lip.keyframes[0].shape.raw_id(), 0);
        assert_eq!(lip.keyframes[1].shape.raw_id(), 5);
        assert_eq!(lip.keyframes[2].shape.raw_id(), 10);

        assert!((lip.keyframes[0].time - 0.0).abs() < 0.0001);
        assert!((lip.keyframes[1].time - 0.7777).abs() < 0.0001);
        assert!((lip.keyframes[2].time - 1.25).abs() < 0.0001);
    }

    #[test]
    fn roundtrip_synthetic_lip() {
        let mut lip = Lip::new();
        lip.length = 2.75;
        lip.push_keyframe_with_shape(0.0, LipShapeCode::from(LipShape::Neutral));
        lip.push_keyframe_with_shape(1.0, LipShapeCode::from(LipShape::Th));
        lip.push_keyframe(2.5, 200);

        let bytes = write_lip_to_vec(&lip).expect("write should succeed");
        let parsed = read_lip_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed, lip);
        assert!(!parsed.keyframes[2].shape.is_known());
    }

    #[test]
    fn read_write_roundtrip_preserves_fixture_semantics() {
        let parsed = read_lip_from_bytes(PYKOTOR_TEST_LIP).expect("fixture should parse");
        let bytes = write_lip_to_vec(&parsed).expect("write should succeed");
        let reparsed = read_lip_from_bytes(&bytes).expect("re-read should succeed");
        assert_eq!(reparsed, parsed);
    }

    #[test]
    fn rejects_invalid_magic() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(b"NOPE");
        bytes[4..8].copy_from_slice(&LIP_VERSION_V10);

        let err = read_lip_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, LipBinaryError::InvalidMagic(_)));
    }

    #[test]
    fn rejects_invalid_version() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(&LIP_MAGIC);
        bytes[4..8].copy_from_slice(b"V9.9");

        let err = read_lip_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, LipBinaryError::InvalidVersion(_)));
    }

    #[test]
    fn rejects_truncated_or_corrupted_fixture() {
        let err = read_lip_from_bytes(PYKOTOR_CORRUPTED_LIP).expect_err("must fail");
        assert!(matches!(
            err,
            LipBinaryError::InvalidHeader(_) | LipBinaryError::InvalidData(_)
        ));
    }

    #[test]
    fn shape_wrapper_maps_known_and_unknown_values() {
        assert_eq!(
            LipShapeCode::from_raw_id(0).known_shape(),
            Some(LipShape::Neutral)
        );
        assert_eq!(
            LipShapeCode::from_raw_id(15).known_shape(),
            Some(LipShape::Kg)
        );
        assert_eq!(LipShapeCode::from_raw_id(16).known_shape(), None);
    }
}
