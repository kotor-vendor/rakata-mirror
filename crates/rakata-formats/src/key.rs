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

use std::io::{Cursor, Read, Write};
use thiserror::Error;

use rakata_core::{
    decode_text_strict, encode_text, DecodeTextError, EncodeTextError, TextEncoding,
};
use rakata_core::{ResourceId, ResourceIdError, ResourceTypeCode};

use crate::binary::{self, write_u16, write_u32, DecodeBinary, EncodeBinary};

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
    /// confirmed by Ghidra — see `docs/notes/archive_formats.md`).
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

/// Reads a KEY index from a reader.
///
/// The stream is consumed from its current position.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_key<R: Read>(reader: &mut R) -> Result<Key, KeyBinaryError> {
    read_key_with_options(reader, KeyReadOptions::default())
}

/// Reads a KEY index from a reader with explicit options.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_key_with_options<R: Read>(
    reader: &mut R,
    options: KeyReadOptions,
) -> Result<Key, KeyBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    crate::trace_debug!(bytes_len = bytes.len(), "read key bytes from reader");
    read_key_from_bytes_with_options(&bytes, options)
}

/// Reads a KEY index from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_key_from_bytes(bytes: &[u8]) -> Result<Key, KeyBinaryError> {
    read_key_from_bytes_with_options(bytes, KeyReadOptions::default())
}

/// Reads a KEY index from bytes with explicit options.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_key_from_bytes_with_options(
    bytes: &[u8],
    options: KeyReadOptions,
) -> Result<Key, KeyBinaryError> {
    if bytes.len() < FILE_HEADER_SIZE {
        return Err(KeyBinaryError::InvalidHeader(
            "file smaller than KEY header".into(),
        ));
    }

    let magic = binary::read_fourcc(bytes, 0)?;
    binary::expect_fourcc(magic, KEY_MAGIC).map_err(KeyBinaryError::InvalidMagic)?;

    let version = binary::read_fourcc(bytes, 4)?;
    match options.input {
        KeyReadMode::CanonicalK1 => binary::expect_fourcc(version, KEY_VERSION_V10)
            .map_err(KeyBinaryError::InvalidVersion)?,
        KeyReadMode::CompatibilityAurora => {
            binary::expect_any_fourcc(version, &[KEY_VERSION_V10, KEY_VERSION_V11])
                .map_err(KeyBinaryError::InvalidVersion)?
        }
    }

    let bif_count = binary::checked_to_usize(binary::read_u32(bytes, 8)?, "bif_count")?;
    let key_count = binary::checked_to_usize(binary::read_u32(bytes, 12)?, "key_count")?;
    let file_table_offset =
        binary::checked_to_usize(binary::read_u32(bytes, 16)?, "file_table_offset")?;
    let key_table_offset =
        binary::checked_to_usize(binary::read_u32(bytes, 20)?, "key_table_offset")?;
    let build_year = binary::read_u32(bytes, 24)?;
    let build_day = binary::read_u32(bytes, 28)?;
    let mut reserved = [0u8; 32];
    if let Some(slice) = bytes.get(32..64) {
        reserved.copy_from_slice(slice);
    }

    let file_table_size = bif_count
        .checked_mul(FILE_ENTRY_SIZE)
        .ok_or_else(|| KeyBinaryError::InvalidHeader("file table size overflow".into()))?;
    binary::check_slice_in_bounds(bytes, file_table_offset, file_table_size, "file table")?;

    let mut bif_entries = Vec::with_capacity(bif_count);
    for bif_index in 0..bif_count {
        let base = file_table_offset + bif_index * FILE_ENTRY_SIZE;
        let file_size = binary::read_u32(bytes, base)?;
        let filename_offset =
            binary::checked_to_usize(binary::read_u32(bytes, base + 4)?, "filename_offset")?;
        let filename_size = usize::from(binary::read_u16(bytes, base + 8)?);
        let drives = binary::read_u16(bytes, base + 10)?;

        binary::check_slice_in_bounds(
            bytes,
            filename_offset,
            filename_size,
            &format!("filename[{bif_index}]"),
        )?;

        let raw_filename = bytes
            .get(filename_offset..filename_offset + filename_size)
            .ok_or_else(|| {
                KeyBinaryError::InvalidHeader(format!(
                    "filename bytes missing for entry {bif_index}"
                ))
            })?;
        let filename_end = raw_filename
            .iter()
            .rposition(|byte| *byte != 0)
            .map_or(0, |pos| pos + 1);
        let filename = decode_text_strict(&raw_filename[..filename_end], KEY_TEXT_ENCODING)
            .map_err(|source| KeyBinaryError::TextDecoding {
                context: format!("bif_entries[{bif_index}].filename"),
                source,
            })?;

        bif_entries.push(KeyBifEntry {
            filename,
            file_size,
            drives,
        });
    }

    let key_table_size = key_count
        .checked_mul(KEY_ENTRY_SIZE)
        .ok_or_else(|| KeyBinaryError::InvalidHeader("key table size overflow".into()))?;
    binary::check_slice_in_bounds(bytes, key_table_offset, key_table_size, "key table")?;

    let mut resources = Vec::with_capacity(key_count);
    for key_index in 0..key_count {
        let base = key_table_offset + key_index * KEY_ENTRY_SIZE;
        let raw_resref = bytes
            .get(base..base + 16)
            .ok_or_else(|| KeyBinaryError::InvalidData("resref bytes missing".into()))?;
        let resref_end = raw_resref.iter().position(|byte| *byte == 0).unwrap_or(16);
        let resref =
            decode_text_strict(&raw_resref[..resref_end], KEY_TEXT_ENCODING).map_err(|source| {
                KeyBinaryError::TextDecoding {
                    context: format!("resources[{key_index}].resref"),
                    source,
                }
            })?;
        let resource_type = ResourceTypeCode::from_raw_id(binary::read_u16(bytes, base + 16)?);
        let resource_id = ResourceId::from_raw(binary::read_u32(bytes, base + 18)?);

        resources.push(KeyResourceEntry {
            resref,
            resource_type,
            resource_id,
        });
    }

    let key = Key {
        build_year,
        build_day,
        bif_entries,
        resources,
        reserved,
    };
    crate::trace_debug!(
        bif_count = key.bif_entries.len(),
        resource_count = key.resources.len(),
        "parsed key from bytes"
    );
    Ok(key)
}

/// Writes a KEY index to a writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, key))
)]
pub fn write_key<W: Write>(writer: &mut W, key: &Key) -> Result<(), KeyBinaryError> {
    let bif_count = u32::try_from(key.bif_entries.len())
        .map_err(|_| KeyBinaryError::ValueOverflow("bif_count"))?;
    let key_count = u32::try_from(key.resources.len())
        .map_err(|_| KeyBinaryError::ValueOverflow("key_count"))?;

    let file_table_offset = u32::try_from(FILE_HEADER_SIZE)
        .map_err(|_| KeyBinaryError::ValueOverflow("file_table_offset"))?;
    let file_table_size = key
        .bif_entries
        .len()
        .checked_mul(FILE_ENTRY_SIZE)
        .ok_or(KeyBinaryError::ValueOverflow("file_table_size"))?;

    let mut encoded_filenames = Vec::with_capacity(key.bif_entries.len());
    let mut filenames_table_size = 0usize;
    for (index, bif_entry) in key.bif_entries.iter().enumerate() {
        if bif_entry.filename.contains('\0') {
            return Err(KeyBinaryError::FilenameContainsNul {
                filename: bif_entry.filename.clone(),
            });
        }
        let encoded = encode_text(&bif_entry.filename, KEY_TEXT_ENCODING).map_err(|source| {
            KeyBinaryError::TextEncoding {
                context: format!("bif_entries[{index}].filename"),
                source,
            }
        })?;

        let disk_len = encoded
            .len()
            .checked_add(1)
            .ok_or(KeyBinaryError::ValueOverflow("filename_size"))?;
        if disk_len > usize::from(u16::MAX) {
            return Err(KeyBinaryError::FilenameTooLong {
                filename: bif_entry.filename.clone(),
                len: disk_len,
                max: usize::from(u16::MAX),
            });
        }

        filenames_table_size = filenames_table_size
            .checked_add(disk_len)
            .ok_or(KeyBinaryError::ValueOverflow("filenames_table_size"))?;
        encoded_filenames.push(encoded);
    }

    let key_table_offset_usize = FILE_HEADER_SIZE
        .checked_add(file_table_size)
        .and_then(|offset| offset.checked_add(filenames_table_size))
        .ok_or(KeyBinaryError::ValueOverflow("key_table_offset"))?;
    let key_table_offset = u32::try_from(key_table_offset_usize)
        .map_err(|_| KeyBinaryError::ValueOverflow("key_table_offset"))?;

    writer.write_all(&KEY_MAGIC)?;
    writer.write_all(&KEY_VERSION_V10)?;
    write_u32(writer, bif_count)?;
    write_u32(writer, key_count)?;
    write_u32(writer, file_table_offset)?;
    write_u32(writer, key_table_offset)?;
    write_u32(writer, key.build_year)?;
    write_u32(writer, key.build_day)?;
    writer.write_all(&key.reserved)?;

    let mut next_filename_offset = file_table_offset
        .checked_add(
            u32::try_from(file_table_size)
                .map_err(|_| KeyBinaryError::ValueOverflow("file_table_size"))?,
        )
        .ok_or(KeyBinaryError::ValueOverflow("filename_offset"))?;

    for (bif_entry, encoded_filename) in key.bif_entries.iter().zip(encoded_filenames.iter()) {
        let disk_len = encoded_filename
            .len()
            .checked_add(1)
            .ok_or(KeyBinaryError::ValueOverflow("filename_size"))?;
        write_u32(writer, bif_entry.file_size)?;
        write_u32(writer, next_filename_offset)?;
        write_u16(
            writer,
            u16::try_from(disk_len).map_err(|_| KeyBinaryError::ValueOverflow("filename_size"))?,
        )?;
        write_u16(writer, bif_entry.drives)?;

        next_filename_offset = next_filename_offset
            .checked_add(
                u32::try_from(disk_len)
                    .map_err(|_| KeyBinaryError::ValueOverflow("filename_size"))?,
            )
            .ok_or(KeyBinaryError::ValueOverflow("filename_offset"))?;
    }

    for encoded_filename in &encoded_filenames {
        writer.write_all(encoded_filename)?;
        writer.write_all(&[0_u8])?;
    }

    for (index, resource) in key.resources.iter().enumerate() {
        if resource.resref.contains('\0') {
            return Err(KeyBinaryError::ResRefContainsNul {
                resref: resource.resref.clone(),
            });
        }

        let encoded_resref =
            encode_text(&resource.resref, KEY_TEXT_ENCODING).map_err(|source| {
                KeyBinaryError::TextEncoding {
                    context: format!("resources[{index}].resref"),
                    source,
                }
            })?;
        if encoded_resref.len() > 16 {
            return Err(KeyBinaryError::ResRefTooLong {
                resref: resource.resref.clone(),
                len: encoded_resref.len(),
                max: 16,
            });
        }

        let mut key_resref = [0_u8; 16];
        key_resref[..encoded_resref.len()].copy_from_slice(&encoded_resref);
        writer.write_all(&key_resref)?;
        write_u16(writer, resource.resource_type.raw_id())?;
        write_u32(writer, resource.resource_id.raw())?;
    }

    crate::trace_debug!(
        bif_count = key.bif_entries.len(),
        resource_count = key.resources.len(),
        "wrote key to writer"
    );
    Ok(())
}

/// Serializes a KEY index to bytes.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(key)))]
pub fn write_key_to_vec(key: &Key) -> Result<Vec<u8>, KeyBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_key(&mut cursor, key)?;
    let bytes = cursor.into_inner();
    crate::trace_debug!(bytes_len = bytes.len(), "serialized key to vec");
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_synthetic_key() {
        let mut key = Key::new();
        key.build_year = 123;
        key.build_day = 45;
        key.push_bif_entry("data/models.bif", 111_222, 1);
        key.push_bif_entry("data/textures.bif", 333_444, 1);
        key.push_resource("m13aa", 2014, pack_resource_id(0, 1).expect("pack id"));
        key.push_resource("m13ab", 2016, pack_resource_id(0, 2).expect("pack id"));
        key.push_resource("lbl_map", 2017, pack_resource_id(1, 7).expect("pack id"));

        let bytes = write_key_to_vec(&key).expect("write should succeed");
        let parsed = read_key_from_bytes(&bytes).expect("read should succeed");

        assert_eq!(parsed, key);
    }

    #[test]
    fn writer_is_deterministic_for_synthetic_key() {
        let mut key = Key::new();
        key.build_year = 123;
        key.build_day = 45;
        key.push_bif_entry("data/models.bif", 111_222, 1);
        key.push_bif_entry("data/textures.bif", 333_444, 1);
        key.push_resource("m13aa", 2014, pack_resource_id(0, 1).expect("pack id"));
        key.push_resource("m13ab", 2016, pack_resource_id(0, 2).expect("pack id"));
        key.push_resource("lbl_map", 2017, pack_resource_id(1, 7).expect("pack id"));

        let first = write_key_to_vec(&key).expect("first write should succeed");
        let second = write_key_to_vec(&key).expect("second write should succeed");
        assert_eq!(first, second, "canonical KEY writer output drifted");
    }

    #[test]
    fn roundtrip_preserves_unknown_resource_type_ids() {
        let mut key = Key::new();
        key.push_bif_entry("data/custom.bif", 42, 0);
        key.push_resource_with_type(
            "mystery",
            ResourceTypeCode::from_raw_id(42424),
            pack_resource_id(0, 5).expect("pack id"),
        );

        let bytes = write_key_to_vec(&key).expect("write should succeed");
        let parsed = read_key_from_bytes(&bytes).expect("read should succeed");

        assert_eq!(parsed.resources.len(), 1);
        assert_eq!(parsed.resources[0].resource_type.raw_id(), 42424);
        assert_eq!(parsed.resources[0].resource_type.known_type(), None);
    }

    #[test]
    fn resource_id_helpers_work() {
        let entry = KeyResourceEntry::from_indices(
            "alpha",
            ResourceTypeCode::from_raw_id(2017),
            0xabc,
            0x54321,
        )
        .expect("indices should fit");

        assert_eq!(entry.bif_index(), 0xabc);
        assert_eq!(entry.resource_index(), 0x54321);
    }

    #[test]
    fn rejects_invalid_resource_id_parts() {
        let err = pack_resource_id(0x1000, 0).expect_err("must fail");
        assert!(matches!(err, KeyBinaryError::InvalidResourceIdParts { .. }));

        let err = pack_resource_id(0, 0x10_0000).expect_err("must fail");
        assert!(matches!(err, KeyBinaryError::InvalidResourceIdParts { .. }));
    }

    #[test]
    fn compatibility_reader_accepts_v11_key_version() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(&KEY_MAGIC);
        bytes[4..8].copy_from_slice(&KEY_VERSION_V11);
        bytes[16..20].copy_from_slice(&(FILE_HEADER_SIZE as u32).to_le_bytes());
        bytes[20..24].copy_from_slice(&(FILE_HEADER_SIZE as u32).to_le_bytes());

        let key = read_key_from_bytes_with_options(
            &bytes,
            KeyReadOptions {
                input: KeyReadMode::CompatibilityAurora,
            },
        )
        .expect("v1.1 should parse");
        assert_eq!(key.bif_entries.len(), 0);
        assert_eq!(key.resources.len(), 0);
    }

    #[test]
    fn canonical_reader_rejects_v11_key_version() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(&KEY_MAGIC);
        bytes[4..8].copy_from_slice(&KEY_VERSION_V11);
        bytes[16..20].copy_from_slice(&(FILE_HEADER_SIZE as u32).to_le_bytes());
        bytes[20..24].copy_from_slice(&(FILE_HEADER_SIZE as u32).to_le_bytes());

        let err = read_key_from_bytes(&bytes).expect_err("canonical mode must fail");
        assert!(matches!(err, KeyBinaryError::InvalidVersion(_)));
    }

    #[test]
    fn rejects_invalid_magic() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(b"NOPE");
        bytes[4..8].copy_from_slice(&KEY_VERSION_V10);
        let err = read_key_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, KeyBinaryError::InvalidMagic(_)));
    }

    #[test]
    fn rejects_invalid_version() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(&KEY_MAGIC);
        bytes[4..8].copy_from_slice(b"V9.9");
        let err = read_key_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, KeyBinaryError::InvalidVersion(_)));
    }

    #[test]
    fn rejects_truncated_header() {
        let bytes = vec![0_u8; FILE_HEADER_SIZE - 1];
        let err = read_key_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, KeyBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn rejects_out_of_bounds_filename_offset() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE + FILE_ENTRY_SIZE];
        bytes[0..4].copy_from_slice(&KEY_MAGIC);
        bytes[4..8].copy_from_slice(&KEY_VERSION_V10);
        bytes[8..12].copy_from_slice(&1_u32.to_le_bytes());
        bytes[16..20].copy_from_slice(&(FILE_HEADER_SIZE as u32).to_le_bytes());
        bytes[20..24].copy_from_slice(&((FILE_HEADER_SIZE + FILE_ENTRY_SIZE) as u32).to_le_bytes());

        // File entry 0.
        let base = FILE_HEADER_SIZE;
        bytes[base + 4..base + 8].copy_from_slice(&999_u32.to_le_bytes());
        bytes[base + 8..base + 10].copy_from_slice(&10_u16.to_le_bytes());

        let err = read_key_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, KeyBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn writer_rejects_long_resref() {
        let mut key = Key::new();
        key.push_bif_entry("data/test.bif", 10, 0);
        key.push_resource("resref_is_way_too_long", 2017, 0);

        let err = write_key_to_vec(&key).expect_err("must fail");
        assert!(matches!(err, KeyBinaryError::ResRefTooLong { .. }));
    }

    #[test]
    fn resource_lookup_by_packed_id_accepts_raw_and_typed_values() {
        let mut key = Key::new();
        let packed = ResourceId::from_parts(2, 7).expect("valid packed id");
        key.push_resource("alpha", 2017, packed);

        assert!(key.resource_by_id(packed).is_some());
        assert!(key.resource_by_id(packed.raw()).is_some());
    }

    #[test]
    fn pack_resource_id_accepts_boundary_values() {
        let packed = pack_resource_id(0x0fff, 0x0f_ffff).expect("max parts should pack");
        let resource_id = ResourceId::from_raw(packed);

        assert_eq!(resource_id.bif_index(), 0x0fff);
        assert_eq!(resource_id.resource_index(), 0x0f_ffff);
    }

    #[test]
    fn duplicate_key_entries_keep_order_and_first_lookup() {
        let mut key = Key::new();
        key.push_bif_entry("data/test.bif", 10, 0);
        let first_id = ResourceId::from_parts(0, 1).expect("valid id");
        let second_id = ResourceId::from_parts(0, 2).expect("valid id");
        key.push_resource("dup_res", 2017, first_id);
        key.push_resource("dup_res", 2017, second_id);

        let bytes = write_key_to_vec(&key).expect("write should succeed");
        let parsed = read_key_from_bytes(&bytes).expect("read should succeed");

        assert_eq!(parsed.resources.len(), 2);
        assert_eq!(parsed.resources[0].resource_id, first_id);
        assert_eq!(parsed.resources[1].resource_id, second_id);
        assert_eq!(
            parsed
                .resource_with_type("dup_res", ResourceTypeCode::from_raw_id(2017))
                .expect("duplicate key should resolve"),
            &parsed.resources[0]
        );
    }

    #[test]
    fn reserved_bytes_survive_roundtrip() {
        let mut key = Key::new();
        key.reserved[0] = 0xAB;
        key.reserved[15] = 0xCD;
        key.reserved[31] = 0xEF;

        let bytes = write_key_to_vec(&key).expect("write should succeed");
        let parsed = read_key_from_bytes(&bytes).expect("read should succeed");

        assert_eq!(parsed.reserved[0], 0xAB);
        assert_eq!(parsed.reserved[15], 0xCD);
        assert_eq!(parsed.reserved[31], 0xEF);
    }
}
