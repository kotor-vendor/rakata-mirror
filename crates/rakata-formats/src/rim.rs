//! RIM binary reader and writer.
//!
//! RIM is a compact resource archive format used by KotOR module assets.
//! This module implements strict parsing plus deterministic serialization.
//!
//! ## Format Layout
//! ```text
//! +------------------------------+ 0x0000
//! | Header (120 bytes)           |
//! +------------------------------+ keys_offset
//! | Key table                    |
//! | 32 bytes * entry_count       |
//! +------------------------------+ offsets from key entries
//! | Resource payload blob        |
//! | (concatenated file data)     |
//! +------------------------------+
//! ```
//!
//! ## Header (120 bytes)
//! ```text
//! 0x00..0x04  magic          ("RIM ")
//! 0x04..0x08  version        ("V1.0")
//! 0x08..0x0C  reserved_0x08  (u32, preserved verbatim)
//! 0x0C..0x10  entry_count    (u32)
//! 0x10..0x14  keys_offset    (u32)
//! 0x14..0x18  reserved_0x14  (u32, preserved verbatim)
//! 0x18..0x78  reserved_0x18  (96 bytes, preserved verbatim)
//! ```
//!
//! ## Key Entry (32 bytes)
//! ```text
//! 0x00..0x10  resref[16]   (null padded)
//! 0x10..0x14  type_id      (u32; validated to u16 range)
//! 0x14..0x18  resource_id  (u32)
//! 0x18..0x1C  data_offset  (u32)
//! 0x1C..0x20  data_size    (u32)
//! ```

use std::io::{Cursor, Read, Write};
use thiserror::Error;

use rakata_core::ResourceTypeCode;
use rakata_core::{
    decode_text_strict, encode_text, DecodeTextError, EncodeTextError, TextEncoding,
};

use crate::binary::{self, write_u32, DecodeBinary, EncodeBinary};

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
    pub resref: String,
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
    /// Reserved 96-byte block at header offsets 0x18–0x77.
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
        resref: impl Into<String>,
        resource_type_id: u16,
        data: Vec<u8>,
    ) {
        self.push_resource_with_type(
            resref,
            ResourceTypeCode::from_raw_id(resource_type_id),
            data,
        );
    }

    /// Appends one resource entry with explicit type wrapper.
    pub fn push_resource_with_type(
        &mut self,
        resref: impl Into<String>,
        resource_type: ResourceTypeCode,
        data: Vec<u8>,
    ) {
        self.resources.push(RimResource {
            resref: resref.into(),
            resource_type,
            data,
        });
    }

    /// Returns the first matching resource payload.
    pub fn resource(&self, resref: &str, resource_type_id: u16) -> Option<&[u8]> {
        self.resource_with_type(resref, ResourceTypeCode::from_raw_id(resource_type_id))
    }

    /// Returns the first matching resource payload for explicit type wrapper.
    pub fn resource_with_type(
        &self,
        resref: &str,
        resource_type: ResourceTypeCode,
    ) -> Option<&[u8]> {
        self.resources
            .iter()
            .find(|resource| {
                binary::matches_resource_key(
                    &resource.resref,
                    resource.resource_type,
                    resref,
                    resource_type,
                )
            })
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
    /// Resource name cannot fit in 16-byte RIM key field.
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

/// Reads a RIM archive from a reader.
///
/// The stream is consumed from its current position.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_rim<R: Read>(reader: &mut R) -> Result<Rim, RimBinaryError> {
    read_rim_with_options(reader, RimReadOptions::default())
}

/// Reads a RIM archive from a reader with explicit read options.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_rim_with_options<R: Read>(
    reader: &mut R,
    options: RimReadOptions,
) -> Result<Rim, RimBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    crate::trace_debug!(bytes_len = bytes.len(), "read rim bytes from reader");
    read_rim_from_bytes_with_options(&bytes, options)
}

/// Reads a RIM archive from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_rim_from_bytes(bytes: &[u8]) -> Result<Rim, RimBinaryError> {
    read_rim_from_bytes_with_options(bytes, RimReadOptions::default())
}

/// Reads a RIM archive from bytes with explicit read options.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(
        level = "debug",
        skip(bytes),
        fields(bytes_len = bytes.len(), input_mode = ?options.input)
    )
)]
pub fn read_rim_from_bytes_with_options(
    bytes: &[u8],
    options: RimReadOptions,
) -> Result<Rim, RimBinaryError> {
    if bytes.len() < FILE_HEADER_SIZE {
        return Err(RimBinaryError::InvalidHeader(
            "file smaller than RIM header".into(),
        ));
    }

    let magic = binary::read_fourcc(bytes, 0)?;
    if magic != RIM_MAGIC {
        return Err(RimBinaryError::InvalidMagic(magic));
    }
    let version = binary::read_fourcc(bytes, 4)?;
    if version != RIM_VERSION_V10 {
        return Err(RimBinaryError::InvalidVersion(version));
    }

    let reserved_0x08 = binary::read_u32(bytes, 8)?;
    let entry_count = binary::checked_to_usize(binary::read_u32(bytes, 12)?, "entry_count")?;
    let mut keys_offset = binary::checked_to_usize(binary::read_u32(bytes, 16)?, "keys_offset")?;
    let reserved_0x14 = binary::read_u32(bytes, 20)?;
    let mut reserved_0x18 = [0u8; 96];
    if let Some(slice) = bytes.get(24..24 + 96) {
        reserved_0x18.copy_from_slice(slice);
    }
    if keys_offset == 0 {
        keys_offset = match options.input {
            RimReadMode::StrictExplicitOffsets => {
                return Err(RimBinaryError::InvalidHeader(
                    "keys_offset is zero (strict mode requires explicit key table offset)".into(),
                ));
            }
            RimReadMode::CanonicalK1 => FILE_HEADER_SIZE,
        };
    }

    let keys_table_size =
        entry_count
            .checked_mul(KEY_ENTRY_SIZE)
            .ok_or(RimBinaryError::InvalidHeader(
                "keys table size overflow".into(),
            ))?;
    binary::check_slice_in_bounds(bytes, keys_offset, keys_table_size, "keys table")?;

    let mut resources = Vec::with_capacity(entry_count);
    for key_index in 0..entry_count {
        let base = keys_offset + key_index * KEY_ENTRY_SIZE;
        let raw_resref = bytes
            .get(base..base + 16)
            .ok_or_else(|| RimBinaryError::InvalidData("resref key bytes missing".into()))?;
        let end = raw_resref.iter().position(|byte| *byte == 0).unwrap_or(16);
        let resref =
            decode_text_strict(&raw_resref[..end], RIM_TEXT_ENCODING).map_err(|source| {
                RimBinaryError::TextDecoding {
                    context: format!("keys[{key_index}].resref"),
                    source,
                }
            })?;
        let resource_type_u32 = binary::read_u32(bytes, base + 16)?;
        let resource_type_id = u16::try_from(resource_type_u32).map_err(|_| {
            RimBinaryError::InvalidData(format!(
                "keys[{key_index}] resource_type_id {resource_type_u32} exceeds u16 range"
            ))
        })?;
        let data_offset =
            binary::checked_to_usize(binary::read_u32(bytes, base + 24)?, "resource_data_offset")?;
        let data_size =
            binary::checked_to_usize(binary::read_u32(bytes, base + 28)?, "resource_data_size")?;
        binary::check_slice_in_bounds(
            bytes,
            data_offset,
            data_size,
            &format!("resource data[{key_index}]"),
        )?;
        let data = bytes
            .get(data_offset..(data_offset + data_size))
            .ok_or_else(|| {
                RimBinaryError::InvalidData(format!(
                    "resource data slice missing for keys[{key_index}]"
                ))
            })?
            .to_vec();
        resources.push(RimResource {
            resref,
            resource_type: ResourceTypeCode::from_raw_id(resource_type_id),
            data,
        });
    }

    let rim = Rim {
        reserved_0x08,
        reserved_0x14,
        reserved_0x18,
        resources,
    };
    crate::trace_debug!(
        resource_count = rim.resources.len(),
        "parsed rim from bytes"
    );
    Ok(rim)
}

/// Writes a RIM archive to a writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, rim))
)]
pub fn write_rim<W: Write>(writer: &mut W, rim: &Rim) -> Result<(), RimBinaryError> {
    let entry_count = u32::try_from(rim.resources.len())
        .map_err(|_| RimBinaryError::ValueOverflow("entry_count"))?;
    let keys_offset = u32::try_from(FILE_HEADER_SIZE)
        .map_err(|_| RimBinaryError::ValueOverflow("keys_offset"))?;
    let mut next_data_offset = keys_offset
        .checked_add(
            entry_count
                .checked_mul(KEY_ENTRY_SIZE as u32)
                .ok_or(RimBinaryError::ValueOverflow("data_offset"))?,
        )
        .ok_or(RimBinaryError::ValueOverflow("data_offset"))?;

    writer.write_all(&RIM_MAGIC)?;
    writer.write_all(&RIM_VERSION_V10)?;
    write_u32(writer, rim.reserved_0x08)?;
    write_u32(writer, entry_count)?;
    write_u32(writer, keys_offset)?;
    write_u32(writer, rim.reserved_0x14)?;
    writer.write_all(&rim.reserved_0x18)?;

    for (index, resource) in rim.resources.iter().enumerate() {
        let encoded_resref =
            encode_text(&resource.resref, RIM_TEXT_ENCODING).map_err(|source| {
                RimBinaryError::TextEncoding {
                    context: format!("resources[{index}].resref"),
                    source,
                }
            })?;
        if resource.resref.contains('\0') {
            return Err(RimBinaryError::ResRefContainsNul {
                resref: resource.resref.clone(),
            });
        }
        if encoded_resref.len() > 16 {
            return Err(RimBinaryError::ResRefTooLong {
                resref: resource.resref.clone(),
                len: encoded_resref.len(),
                max: 16,
            });
        }
        let mut key_resref = [0_u8; 16];
        key_resref[..encoded_resref.len()].copy_from_slice(&encoded_resref);
        writer.write_all(&key_resref)?;
        write_u32(writer, u32::from(resource.resource_type.raw_id()))?;
        write_u32(
            writer,
            u32::try_from(index).map_err(|_| RimBinaryError::ValueOverflow("resource_id"))?,
        )?;
        write_u32(writer, next_data_offset)?;
        let data_len = u32::try_from(resource.data.len())
            .map_err(|_| RimBinaryError::ValueOverflow("resource_size"))?;
        write_u32(writer, data_len)?;
        next_data_offset = next_data_offset
            .checked_add(data_len)
            .ok_or(RimBinaryError::ValueOverflow("data_offset"))?;
    }

    for resource in &rim.resources {
        writer.write_all(&resource.data)?;
    }

    crate::trace_debug!(resource_count = rim.resources.len(), "wrote rim to writer");
    Ok(())
}

/// Serializes a RIM archive to bytes.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(rim)))]
pub fn write_rim_to_vec(rim: &Rim) -> Result<Vec<u8>, RimBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_rim(&mut cursor, rim)?;
    let bytes = cursor.into_inner();
    crate::trace_debug!(bytes_len = bytes.len(), "serialized rim to vec");
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PYKOTOR_TEST_RIM: &[u8] = include_bytes!("../../../fixtures/test.rim");
    const PYKOTOR_CAPSULE_RIM: &[u8] = include_bytes!("../../../fixtures/capsule.rim");
    const PYKOTOR_CORRUPTED_RIM: &[u8] = include_bytes!("../../../fixtures/test_corrupted.rim");

    #[test]
    fn parses_pykotor_rim_fixture() {
        let rim = read_rim_from_bytes(PYKOTOR_TEST_RIM).expect("fixture should parse");
        assert_eq!(rim.resources.len(), 3);
        assert_eq!(rim.resource("1", 10), Some(b"abc".as_slice()));
        assert_eq!(rim.resource("2", 10), Some(b"def".as_slice()));
        assert_eq!(rim.resource("3", 10), Some(b"ghi".as_slice()));
    }

    #[test]
    fn parses_real_rim_fixture() {
        let rim = read_rim_from_bytes(PYKOTOR_CAPSULE_RIM).expect("fixture should parse");
        assert_eq!(rim.resources.len(), 3);
        assert_eq!(rim.resources[0].resref, "m13aa");
        assert!(!rim.resources[0].data.is_empty());
    }

    #[test]
    fn roundtrip_synthetic_rim() {
        let mut rim = Rim::new();
        rim.push_resource("alpha", 2017, b"abc".to_vec());
        rim.push_resource("beta", 2018, b"defghi".to_vec());

        let bytes = write_rim_to_vec(&rim).expect("write should succeed");
        let parsed = read_rim_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed, rim);
    }

    #[test]
    fn roundtrip_preserves_unknown_resource_type_ids() {
        let mut rim = Rim::new();
        rim.push_resource_with_type(
            "mystery",
            ResourceTypeCode::from_raw_id(42424),
            vec![1, 2, 3],
        );

        let bytes = write_rim_to_vec(&rim).expect("write should succeed");
        let parsed = read_rim_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed.resources.len(), 1);
        assert_eq!(parsed.resources[0].resource_type.raw_id(), 42424);
        assert_eq!(parsed.resources[0].resource_type.known_type(), None);
    }

    #[test]
    fn read_write_roundtrip_preserves_fixture_semantics() {
        let parsed = read_rim_from_bytes(PYKOTOR_TEST_RIM).expect("fixture should parse");
        let bytes = write_rim_to_vec(&parsed).expect("write should succeed");
        let reparsed = read_rim_from_bytes(&bytes).expect("re-read should succeed");
        assert_eq!(reparsed, parsed);
    }

    #[test]
    fn writer_is_deterministic_for_parsed_fixture() {
        let parsed = read_rim_from_bytes(PYKOTOR_TEST_RIM).expect("fixture should parse");
        let first = write_rim_to_vec(&parsed).expect("first write should succeed");
        let second = write_rim_to_vec(&parsed).expect("second write should succeed");
        assert_eq!(first, second, "canonical RIM writer output drifted");
    }

    #[test]
    fn rejects_invalid_magic() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(b"NOPE");
        bytes[4..8].copy_from_slice(&RIM_VERSION_V10);
        let err = read_rim_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, RimBinaryError::InvalidMagic(_)));
    }

    #[test]
    fn rejects_invalid_version() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(&RIM_MAGIC);
        bytes[4..8].copy_from_slice(b"V9.9");
        let err = read_rim_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, RimBinaryError::InvalidVersion(_)));
    }

    #[test]
    fn rejects_truncated_header() {
        let bytes = vec![0_u8; FILE_HEADER_SIZE - 1];
        let err = read_rim_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, RimBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn canonical_mode_falls_back_when_keys_offset_is_zero() {
        let mut bytes = PYKOTOR_TEST_RIM.to_vec();
        bytes[16..20].copy_from_slice(&0_u32.to_le_bytes());

        let rim = read_rim_from_bytes_with_options(
            &bytes,
            RimReadOptions {
                input: RimReadMode::CanonicalK1,
            },
        )
        .expect("canonical mode should parse with fallback offsets");
        assert_eq!(rim.resources.len(), 3);
        assert_eq!(rim.resource("1", 10), Some(b"abc".as_slice()));
    }

    #[test]
    fn strict_mode_rejects_zero_keys_offset() {
        let mut bytes = PYKOTOR_TEST_RIM.to_vec();
        bytes[16..20].copy_from_slice(&0_u32.to_le_bytes());

        let err = read_rim_from_bytes_with_options(
            &bytes,
            RimReadOptions {
                input: RimReadMode::StrictExplicitOffsets,
            },
        )
        .expect_err("strict mode should reject");
        assert!(matches!(err, RimBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn rejects_malformed_fixture_with_invalid_key_offset() {
        let err = read_rim_from_bytes(PYKOTOR_CORRUPTED_RIM).expect_err("must fail");
        assert!(matches!(
            err,
            RimBinaryError::InvalidHeader(_) | RimBinaryError::InvalidData(_)
        ));
    }

    #[test]
    fn writer_rejects_long_resref() {
        let mut rim = Rim::new();
        rim.push_resource("this_name_is_too_long", 2017, b"abc".to_vec());
        let err = write_rim_to_vec(&rim).expect_err("must fail");
        assert!(matches!(err, RimBinaryError::ResRefTooLong { .. }));
    }

    #[test]
    fn reserved_fields_survive_roundtrip() {
        let mut rim = Rim::new();
        rim.reserved_0x08 = 0xDEADBEEF;
        rim.reserved_0x14 = 0x12345678;
        rim.reserved_0x18[0] = 0xAB;
        rim.reserved_0x18[47] = 0xCD;
        rim.reserved_0x18[95] = 0xEF;
        rim.push_resource("a", 10, b"test".to_vec());

        let bytes = write_rim_to_vec(&rim).expect("write should succeed");
        let parsed = read_rim_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed.reserved_0x08, 0xDEADBEEF);
        assert_eq!(parsed.reserved_0x14, 0x12345678);
        assert_eq!(parsed.reserved_0x18[0], 0xAB);
        assert_eq!(parsed.reserved_0x18[47], 0xCD);
        assert_eq!(parsed.reserved_0x18[95], 0xEF);
    }
}
