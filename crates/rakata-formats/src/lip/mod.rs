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

mod reader;
mod writer;

pub use reader::{read_lip, read_lip_from_bytes};
pub use writer::{write_lip, write_lip_to_vec};

use num_enum::{IntoPrimitive, TryFromPrimitive};
use thiserror::Error;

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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, IntoPrimitive, TryFromPrimitive)]
#[repr(u8)]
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
    pub fn from_raw_id(raw_id: u8) -> Option<Self> {
        Self::try_from(raw_id).ok()
    }

    /// Returns the raw viseme ID stored in binary files.
    pub fn raw_id(self) -> u8 {
        u8::from(self)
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
    pub fn known_shape(self) -> Option<LipShape> {
        LipShape::from_raw_id(self.0)
    }

    /// Returns `true` when this code maps to a known shape.
    pub fn is_known(self) -> bool {
        self.known_shape().is_some()
    }
}

impl From<LipShape> for LipShapeCode {
    fn from(value: LipShape) -> Self {
        Self(u8::from(value))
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
#[derive(Debug, Error)]
pub enum LipBinaryError {
    /// I/O read/write failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Header signature is not `LIP `.
    #[error("invalid LIP magic: {0:?}")]
    InvalidMagic([u8; 4]),
    /// Header version is unsupported.
    #[error("invalid LIP version: {0:?}")]
    InvalidVersion([u8; 4]),
    /// Header/body layout is invalid or truncated.
    #[error("invalid LIP header: {0}")]
    InvalidHeader(String),
    /// LIP content is structurally invalid.
    #[error("invalid LIP data: {0}")]
    InvalidData(String),
    /// Value cannot fit on-disk integer width.
    #[error("value overflow while writing field `{0}`")]
    ValueOverflow(&'static str),
}

impl From<binary::BinaryLayoutError> for LipBinaryError {
    fn from(error: binary::BinaryLayoutError) -> Self {
        Self::InvalidHeader(error.to_string())
    }
}
