//! RIM binary reader and writer.
//!
//! RIM is a compact resource archive format used by KotOR module assets.
//! This module implements strict parsing plus deterministic serialization.
//!
//! ## Shape of the container
//!
//! A fixed 120-byte header, one key table located by `keys_offset`, and the
//! payload. Each key entry carries its own `data_offset` and `data_size`, so
//! the payload is addressed per entry rather than as a block.
//!
//! The single table is what makes a RIM leaner than an [`ERF`](crate::erf): an
//! ERF splits the same bookkeeping across two parallel tables, one naming each
//! resource and one locating it, while a RIM entry does both at once. There is
//! no localized string block and no description either.
//!
//! Three reserved regions round-trip verbatim, the largest being 96 bytes at
//! the tail of the header. Byte-level field maps for the header and the key
//! entry live in `docs/src/formats/archives/rim.md`, with the engine's own
//! load sequence.

mod index;
mod layout;
mod reader;
mod writer;

pub use index::{RimIndex, RimIndexEntry};
pub use reader::{
    read_rim, read_rim_from_bytes, read_rim_from_bytes_with_options, read_rim_with_options,
};
pub use writer::{write_rim, write_rim_to_vec};

use thiserror::Error;

use rakata_core::{
    DecodeTextError, EncodeTextError, ResRef, ResRefError, ResourceTypeCode, TextEncoding,
};

use crate::binary::{self, DecodeBinary, EncodeBinary};

/// RIM binary header size.
const FILE_HEADER_SIZE: usize = 120;
/// RIM resource key entry size.
const KEY_ENTRY_SIZE: usize = 32;
/// RIM container signature used by KotOR.
const RIM_MAGIC: [u8; 4] = *b"RIM ";
/// RIM container version used by KotOR.
const RIM_VERSION_V10: [u8; 4] = *b"V1.0";
/// RIM resref text encoding.
const RIM_TEXT_ENCODING: TextEncoding = TextEncoding::Windows1252;

/// Reader options for RIM parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RimReadOptions {
    /// Input-profile behavior for tolerance rules.
    pub input: RimReadMode,
}

impl Default for RimReadOptions {
    fn default() -> Self {
        Self {
            input: RimReadMode::CanonicalK1,
        }
    }
}

/// Input-profile behavior for RIM readers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RimReadMode {
    /// Canonical KotOR profile:
    /// - tolerates `keys_offset == 0` by falling back to 120-byte header size.
    ///   Some files rely on this implicit layout convention.
    #[default]
    CanonicalK1,
    /// Strict profile:
    /// - requires nonzero `keys_offset` and rejects implicit-offset files.
    StrictExplicitOffsets,
}

/// One resource entry stored in a RIM archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RimResource {
    /// Resource name (up to 16 bytes on disk).
    pub resref: ResRef,
    /// Resource type code from the key table.
    ///
    /// Unknown numeric IDs are preserved as raw values.
    pub resource_type: ResourceTypeCode,
    /// Resource payload bytes.
    pub data: Vec<u8>,
}

/// In-memory RIM archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rim {
    /// Reserved u32 at header offset 0x08.
    ///
    /// Confirmed structurally inert by Ghidra analysis of `AddResourceImageContents`
    /// (0x0040f990): the field is not accessed by the K1 key-table loading path.
    /// Preserved verbatim for lossless roundtrip; new files initialize to zero.
    pub reserved_0x08: u32,
    /// Reserved u32 at header offset 0x14.
    ///
    /// Vanilla tools write 0 here (implicit resources offset). Not accessed by the
    /// K1 key-table loader. Preserved verbatim for lossless roundtrip; new files
    /// initialize to zero.
    pub reserved_0x14: u32,
    /// Reserved 96-byte block at header offsets 0x18-0x77.
    ///
    /// Never accessed by the engine. Preserved verbatim for lossless roundtrip;
    /// new files initialize to zero.
    pub reserved_0x18: [u8; 96],
    /// Ordered archive resources.
    pub resources: Vec<RimResource>,
}

impl Default for Rim {
    fn default() -> Self {
        Self {
            reserved_0x08: 0,
            reserved_0x14: 0,
            reserved_0x18: [0u8; 96],
            resources: Vec::new(),
        }
    }
}

impl Rim {
    /// Creates an empty RIM archive.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends one resource entry.
    pub fn push_resource(
        &mut self,
        resref: ResRef,
        resource_type: ResourceTypeCode,
        data: Vec<u8>,
    ) {
        self.resources.push(RimResource {
            resref,
            resource_type,
            data,
        });
    }

    /// Returns the first matching resource payload.
    pub fn resource(&self, resref: &ResRef, resource_type: ResourceTypeCode) -> Option<&[u8]> {
        self.resources
            .iter()
            .find(|resource| resource.resref == *resref && resource.resource_type == resource_type)
            .map(|resource| resource.data.as_slice())
    }
}

impl DecodeBinary for Rim {
    type Error = RimBinaryError;

    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error> {
        read_rim_from_bytes(bytes)
    }
}

impl EncodeBinary for Rim {
    type Error = RimBinaryError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_rim_to_vec(self)
    }
}

/// Errors produced while parsing or serializing RIM binary data.
#[derive(Debug, Error)]
pub enum RimBinaryError {
    /// I/O read/write failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Header signature is not `RIM `.
    #[error("invalid RIM magic: {0:?}")]
    InvalidMagic([u8; 4]),
    /// Header version is unsupported.
    #[error("invalid RIM version: {0:?}")]
    InvalidVersion([u8; 4]),
    /// Header/body layout is invalid or truncated.
    #[error("invalid RIM header: {0}")]
    InvalidHeader(String),
    /// Archive content is structurally invalid.
    #[error("invalid RIM data: {0}")]
    InvalidData(String),
    /// Value cannot fit on-disk integer width.
    #[error("value overflow while writing field `{0}`")]
    ValueOverflow(&'static str),
    /// Resource name validation failed during read.
    #[error("invalid resref at {context}: {source}")]
    InvalidResRef {
        /// Field context.
        context: String,
        /// Validation error details.
        #[source]
        source: ResRefError,
    },
    /// Text cannot be represented as RIM encoding.
    #[error("RIM text encoding failed for {context}: {source}")]
    TextEncoding {
        /// Value context.
        context: String,
        /// Encoding error details.
        #[source]
        source: EncodeTextError,
    },
    /// Text bytes cannot be decoded as RIM encoding.
    #[error("RIM text decoding failed for {context}: {source}")]
    TextDecoding {
        /// Value context.
        context: String,
        /// Decoding error details.
        #[source]
        source: DecodeTextError,
    },
}

impl From<binary::BinaryLayoutError> for RimBinaryError {
    fn from(error: binary::BinaryLayoutError) -> Self {
        Self::InvalidHeader(error.to_string())
    }
}
