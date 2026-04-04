//! KEY binary reader and writer.
//!
//! KEY files are global resource indexes that map `(resref, type)` pairs to a
//! packed `resource_id` that identifies both:
//! - which BIF file contains the resource, and
//! - which entry inside that BIF file to load.
//!
//! ## Format Layout
//! ```text
//! +------------------------------+ 0x0000
//! | Header (64 bytes)            |
//! +------------------------------+ file_table_offset
//! | BIF file table               |
//! | 12 bytes * bif_count         |
//! +------------------------------+ filename table (from file entries)
//! | BIF filenames                |
//! | variable-size strings        |
//! +------------------------------+ key_table_offset
//! | Resource key table           |
//! | 22 bytes * key_count         |
//! +------------------------------+
//! ```
//!
//! ## BIF File Entry (12 bytes)
//! ```text
//! 0x00..0x04  file_size       (u32)
//! 0x04..0x08  filename_offset (u32)
//! 0x08..0x0A  filename_size   (u16)
//! 0x0A..0x0C  drives          (u16)
//! ```
//!
//! ## Key Entry (22 bytes)
//! ```text
//! 0x00..0x10  resref[16]      (null padded)
//! 0x10..0x12  type_id         (u16)
//! 0x12..0x16  resource_id     (u32)
//! ```
//!
//! ## Header (64 bytes)
//! ```text
//! 0x00..0x04  magic             ("KEY ")
//! 0x04..0x08  version           ("V1  " or "V1.1")
//! 0x08..0x0C  bif_count         (u32)
//! 0x0C..0x10  key_count         (u32)
//! 0x10..0x14  file_table_offset (u32)
//! 0x14..0x18  key_table_offset  (u32)
//! 0x18..0x1C  build_year        (u32, years since 1900)
//! 0x1C..0x20  build_day         (u32, day of year)
//! 0x20..0x40  reserved          (32 bytes, preserved verbatim)
//! ```
//!
//! `resource_id` bit layout:
//! - bits 31..20: BIF index
//! - bits 19..0: resource index within that BIF

mod reader;
mod writer;

pub use reader::{
    read_key, read_key_from_bytes, read_key_from_bytes_with_options, read_key_with_options,
};
pub use writer::{write_key, write_key_to_vec};

use thiserror::Error;

use rakata_core::{DecodeTextError, EncodeTextError, TextEncoding};
use rakata_core::{ResourceId, ResourceIdError, ResourceTypeCode};

use crate::binary::{self, DecodeBinary, EncodeBinary};

/// KEY header size in bytes.
const FILE_HEADER_SIZE: usize = 64;
/// BIF file-table entry size.
const FILE_ENTRY_SIZE: usize = 12;
/// Resource key-table entry size.
const KEY_ENTRY_SIZE: usize = 22;
/// KEY file signature.
const KEY_MAGIC: [u8; 4] = *b"KEY ";
/// KotOR KEY version.
const KEY_VERSION_V10: [u8; 4] = *b"V1  ";
/// Alternate KEY version accepted by some tooling.
const KEY_VERSION_V11: [u8; 4] = *b"V1.1";
/// KEY filename/resref text encoding.
const KEY_TEXT_ENCODING: TextEncoding = TextEncoding::Windows1252;

/// One BIF file-table entry in a KEY index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyBifEntry {
    /// Relative path to the BIF file.
    pub filename: String,
    /// BIF file size in bytes.
    pub file_size: u32,
    /// Legacy drive-location bit flags.
    pub drives: u16,
}

/// One resource entry in the KEY key table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyResourceEntry {
    /// Resource name (up to 16 bytes on disk).
    pub resref: String,
    /// Resource type code used by archive tables.
    ///
    /// Unknown IDs are preserved losslessly.
    pub resource_type: ResourceTypeCode,
    /// Packed resource identifier.
    ///
    /// High 12 bits encode BIF index and low 20 bits encode resource index.
    pub resource_id: ResourceId,
}

/// KEY reader option set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyReadOptions {
    /// Input policy for accepted source variants.
    pub input: KeyReadMode,
}

impl Default for KeyReadOptions {
    fn default() -> Self {
        Self {
            input: KeyReadMode::CanonicalK1,
        }
    }
}

/// KEY reader input policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyReadMode {
    /// Accept only canonical vanilla K1 KEY variants (`V1  `).
    CanonicalK1,
    /// Accept broader Aurora-family KEY variants (`V1  ` and `V1.1`).
    CompatibilityAurora,
}

impl KeyResourceEntry {
    /// Returns BIF index encoded in [`Self::resource_id`].
    pub const fn bif_index(&self) -> u32 {
        self.resource_id.bif_index()
    }

    /// Returns resource index encoded in [`Self::resource_id`].
    pub const fn resource_index(&self) -> u32 {
        self.resource_id.resource_index()
    }

    /// Constructs an entry from explicit BIF/resource indexes.
    pub fn from_indices(
        resref: impl Into<String>,
        resource_type: ResourceTypeCode,
        bif_index: u32,
        resource_index: u32,
    ) -> Result<Self, KeyBinaryError> {
        let resource_id = ResourceId::from_parts(bif_index, resource_index).map_err(
            |ResourceIdError::InvalidParts {
                 bif_index,
                 resource_index,
             }| KeyBinaryError::InvalidResourceIdParts {
                bif_index,
                resource_index,
            },
        )?;
        Ok(Self {
            resref: resref.into(),
            resource_type,
            resource_id,
        })
    }
}

/// In-memory KEY container.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Key {
    /// Build year (`years since 1900`).
    pub build_year: u32,
    /// Build day of year (`1..=366`).
    pub build_day: u32,
    /// Ordered BIF file entries.
    pub bif_entries: Vec<KeyBifEntry>,
    /// Ordered resource key entries.
    pub resources: Vec<KeyResourceEntry>,
    /// Header bytes 0x20..0x40 (32-byte reserved block).
    ///
    /// Not accessed by the K1 engine loader (`CExoKeyTable::AddKeyTableContents`
    /// confirmed by Ghidra -- see `docs/notes/archive_formats.md`).
    /// New files should write zeros; roundtrips preserve whatever was read.
    pub reserved: [u8; 32],
}

impl Key {
    /// Creates an empty KEY index.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends one BIF file-table entry.
    pub fn push_bif_entry(&mut self, filename: impl Into<String>, file_size: u32, drives: u16) {
        self.bif_entries.push(KeyBifEntry {
            filename: filename.into(),
            file_size,
            drives,
        });
    }

    /// Appends one resource entry with pre-packed `resource_id`.
    ///
    /// Accepts either a typed [`ResourceId`] or raw `u32`.
    pub fn push_resource(
        &mut self,
        resref: impl Into<String>,
        resource_type_id: u16,
        resource_id: impl Into<ResourceId>,
    ) {
        self.push_resource_with_type(
            resref,
            ResourceTypeCode::from_raw_id(resource_type_id),
            resource_id,
        );
    }

    /// Appends one resource entry with explicit type wrapper.
    pub fn push_resource_with_type(
        &mut self,
        resref: impl Into<String>,
        resource_type: ResourceTypeCode,
        resource_id: impl Into<ResourceId>,
    ) {
        self.resources.push(KeyResourceEntry {
            resref: resref.into(),
            resource_type,
            resource_id: resource_id.into(),
        });
    }

    /// Returns the first matching resource entry.
    pub fn resource(&self, resref: &str, resource_type_id: u16) -> Option<&KeyResourceEntry> {
        self.resource_with_type(resref, ResourceTypeCode::from_raw_id(resource_type_id))
    }

    /// Returns the first matching resource entry for explicit type wrapper.
    pub fn resource_with_type(
        &self,
        resref: &str,
        resource_type: ResourceTypeCode,
    ) -> Option<&KeyResourceEntry> {
        self.resources.iter().find(|entry| {
            binary::matches_resource_key(&entry.resref, entry.resource_type, resref, resource_type)
        })
    }

    /// Returns the first matching resource entry by packed resource ID.
    pub fn resource_by_id(&self, resource_id: impl Into<ResourceId>) -> Option<&KeyResourceEntry> {
        let resource_id = resource_id.into();
        self.resources
            .iter()
            .find(|entry| entry.resource_id == resource_id)
    }
}

impl DecodeBinary for Key {
    type Error = KeyBinaryError;

    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error> {
        read_key_from_bytes(bytes)
    }
}

impl EncodeBinary for Key {
    type Error = KeyBinaryError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_key_to_vec(self)
    }
}

/// Errors produced while parsing or serializing KEY binary data.
#[derive(Debug, Error)]
pub enum KeyBinaryError {
    /// I/O read/write failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Header signature is not `KEY `.
    #[error("invalid KEY magic: {0:?}")]
    InvalidMagic([u8; 4]),
    /// Header version is unsupported.
    #[error("invalid KEY version: {0:?}")]
    InvalidVersion([u8; 4]),
    /// Header/body layout is invalid or truncated.
    #[error("invalid KEY header: {0}")]
    InvalidHeader(String),
    /// KEY content is structurally invalid.
    #[error("invalid KEY data: {0}")]
    InvalidData(String),
    /// Value cannot fit on-disk integer width.
    #[error("value overflow while writing field `{0}`")]
    ValueOverflow(&'static str),
    /// Resource name cannot fit in 16-byte key-table field.
    #[error("resref `{resref}` has encoded length {len} (max {max})")]
    ResRefTooLong {
        /// Resource name.
        resref: String,
        /// Encoded byte length.
        len: usize,
        /// Maximum allowed length.
        max: usize,
    },
    /// Resource name contains an embedded NUL byte.
    #[error("resref `{resref}` contains NUL byte")]
    ResRefContainsNul {
        /// Resource name.
        resref: String,
    },
    /// BIF filename cannot fit in 16-bit length field.
    #[error("filename `{filename}` has encoded length {len} (max {max})")]
    FilenameTooLong {
        /// BIF filename.
        filename: String,
        /// Encoded byte length including trailing NUL.
        len: usize,
        /// Maximum allowed length.
        max: usize,
    },
    /// BIF filename contains an embedded NUL byte.
    #[error("filename `{filename}` contains NUL byte")]
    FilenameContainsNul {
        /// BIF filename.
        filename: String,
    },
    /// BIF/resource indexes do not fit packed `resource_id` layout.
    #[error(
        "resource id parts out of range (bif_index={bif_index}, resource_index={resource_index})"
    )]
    InvalidResourceIdParts {
        /// BIF index (must be `<= 0xFFF`).
        bif_index: u32,
        /// Resource index (must be `<= 0xFFFFF`).
        resource_index: u32,
    },
    /// Text cannot be represented as KEY encoding.
    #[error("KEY text encoding failed for {context}: {source}")]
    TextEncoding {
        /// Value context.
        context: String,
        /// Encoding error details.
        #[source]
        source: EncodeTextError,
    },
    /// Text bytes cannot be decoded as KEY encoding.
    #[error("KEY text decoding failed for {context}: {source}")]
    TextDecoding {
        /// Value context.
        context: String,
        /// Decoding error details.
        #[source]
        source: DecodeTextError,
    },
}

impl From<binary::BinaryLayoutError> for KeyBinaryError {
    fn from(error: binary::BinaryLayoutError) -> Self {
        Self::InvalidHeader(error.to_string())
    }
}

/// Packs `(bif_index, resource_index)` into KEY `resource_id` format.
pub fn pack_resource_id(bif_index: u32, resource_index: u32) -> Result<u32, KeyBinaryError> {
    ResourceId::from_parts(bif_index, resource_index)
        .map(|resource_id| resource_id.raw())
        .map_err(
            |ResourceIdError::InvalidParts {
                 bif_index,
                 resource_index,
             }| KeyBinaryError::InvalidResourceIdParts {
                bif_index,
                resource_index,
            },
        )
}
