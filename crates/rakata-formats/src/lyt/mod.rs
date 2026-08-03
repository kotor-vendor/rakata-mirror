//! LYT ASCII reader and writer.
//!
//! LYT (layout) resources describe room placement and optional track/obstacle
//! props for a module.
//!
//! ## Shape of the file
//!
//! Four count-led sections between `beginlayout` and `donelayout`: rooms,
//! tracks, obstacles and doorhooks. Each declares its entry count and the
//! entries follow as whitespace-separated fields. Doorhooks are the odd one,
//! carrying a quaternion as well as a position.
//!
//! We read more loosely than the engine: it skips only the preamble before
//! `beginlayout`, while this parser ignores any line it does not recognise as a
//! known count section, wherever it sits. That tolerance is deliberate and one
//! directional -- output is canonical.
//!
//! Text is decoded and encoded as Windows-1252. The grammar and the per-section
//! field lists are in `docs/src/formats/text/lyt.md`, with the engine's own
//! parse sequence and its ordering requirement.

mod reader;
mod writer;

pub use reader::{read_lyt, read_lyt_from_bytes};
pub use writer::{write_lyt, write_lyt_to_vec};

use thiserror::Error;

use rakata_core::{DecodeTextError, EncodeTextError};

use crate::binary::{DecodeBinary, EncodeBinary};

/// In-memory LYT layout.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lyt {
    /// Room entries.
    pub rooms: Vec<LytRoom>,
    /// Track entries.
    pub tracks: Vec<LytTrack>,
    /// Obstacle entries.
    pub obstacles: Vec<LytObstacle>,
    /// Door-hook entries.
    pub doorhooks: Vec<LytDoorHook>,
}

impl Lyt {
    /// Creates an empty layout.
    pub fn new() -> Self {
        Self::default()
    }
}

impl DecodeBinary for Lyt {
    type Error = LytError;

    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error> {
        read_lyt_from_bytes(bytes)
    }
}

impl EncodeBinary for Lyt {
    type Error = LytError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_lyt_to_vec(self)
    }
}

/// One room entry in a LYT layout.
#[derive(Debug, Clone, PartialEq)]
pub struct LytRoom {
    /// Room model name.
    pub model: String,
    /// Room world position.
    pub position: Vec3,
}

/// One track entry in a LYT layout.
#[derive(Debug, Clone, PartialEq)]
pub struct LytTrack {
    /// Track model name.
    pub model: String,
    /// Track world position.
    pub position: Vec3,
}

/// One obstacle entry in a LYT layout.
#[derive(Debug, Clone, PartialEq)]
pub struct LytObstacle {
    /// Obstacle model name.
    pub model: String,
    /// Obstacle world position.
    pub position: Vec3,
}

/// One door-hook entry in a LYT layout.
#[derive(Debug, Clone, PartialEq)]
pub struct LytDoorHook {
    /// Room name associated with this hook.
    pub room: String,
    /// Door identifier within the room.
    pub door: String,
    /// Door world position.
    pub position: Vec3,
    /// Door orientation quaternion.
    pub orientation: Quaternion,
}

/// Three-dimensional vector value used by LYT entries.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    /// X component.
    pub x: f32,
    /// Y component.
    pub y: f32,
    /// Z component.
    pub z: f32,
}

impl Vec3 {
    /// Creates a new 3D vector.
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
}

/// Quaternion value used by LYT door-hook orientation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quaternion {
    /// X component.
    pub x: f32,
    /// Y component.
    pub y: f32,
    /// Z component.
    pub z: f32,
    /// W component.
    pub w: f32,
}

impl Quaternion {
    /// Creates a new quaternion.
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Self {
        Self { x, y, z, w }
    }
}

/// Errors produced while parsing or serializing LYT ASCII data.
#[derive(Debug, Error)]
pub enum LytError {
    /// I/O read/write failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Text content is malformed.
    #[error("invalid LYT data: {0}")]
    InvalidData(String),
    /// Text cannot be represented in Windows-1252 output.
    #[error("LYT text encoding failed for {context}: {source}")]
    TextEncoding {
        /// Value context.
        context: String,
        /// Encoding error details.
        #[source]
        source: EncodeTextError,
    },
    /// Input bytes could not be decoded losslessly as Windows-1252.
    #[error("LYT text decoding failed for {context}: {source}")]
    TextDecoding {
        /// Value context.
        context: String,
        /// Decoding error details.
        #[source]
        source: DecodeTextError,
    },
    /// A name token contains disallowed whitespace.
    #[error("invalid LYT {field} token `{value}` (whitespace is not allowed)")]
    InvalidName {
        /// Field context.
        field: &'static str,
        /// Invalid name value.
        value: String,
    },
}
