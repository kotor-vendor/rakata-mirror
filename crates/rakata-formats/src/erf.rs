//! ERF/MOD/HAK binary reader and writer.
//!
//! This module provides a strict, roundtrip-safe implementation of the KotOR
//! ERF family container format. Compatibility mode can also parse legacy
//! non-canonical variants (for example `SAV ` headers).
//!
//! ## Format Layout
//! ```text
//! +------------------------------+ 0x0000
//! | Header (160 bytes)           |
//! +------------------------------+ localized_strings_offset
//! | Localized string block       |
//! | (variable size)              |
//! +------------------------------+ keys_offset
//! | Key table                    |
//! | 24 bytes * entry_count       |
//! +------------------------------+ resources_offset
//! | Resource table               |
//! | 8 bytes * entry_count        |
//! +------------------------------+ data offsets from resource table
//! | Resource payload blob        |
//! | (concatenated file data)     |
//! +------------------------------+
//! ```
//!
//! MOD archives may include an optional legacy blank block between key and
//! resource tables. This implementation supports both tight and blank-block
//! variants for compatibility.
//!
//! ## Header (160 bytes)
//! ```text
//! 0x00..0x04  file_type                (fourcc: "ERF ", "MOD ", "HAK ", "SAV ")
//! 0x04..0x08  version                  (fourcc: "V1.0" or "V1.1")
//! 0x08..0x0C  localized_string_count   (u32)
//! 0x0C..0x10  localized_string_size    (u32, total byte length of string block)
//! 0x10..0x14  entry_count              (u32)
//! 0x14..0x18  localized_strings_offset (u32)
//! 0x18..0x1C  keys_offset              (u32)
//! 0x1C..0x20  resources_offset         (u32)
//! 0x20..0x24  build_year               (u32, years since 1900)
//! 0x24..0x28  build_day                (u32, day of year)
//! 0x28..0x2C  description_strref       (i32)
//! 0x2C..0xA0  reserved                 (116 bytes, preserved verbatim)
//! ```
//!
//! ## Key Entry (24 bytes)
//! ```text
//! 0x00..0x10  resref[16]  (null padded)
//! 0x10..0x14  resource_id (u32)
//! 0x14..0x16  type_id     (u16)
//! 0x16..0x18  unused      (u16)
//! ```
//!
//! ## Resource Entry (8 bytes)
//! ```text
//! 0x00..0x04  data_offset (u32)
//! 0x04..0x08  data_size   (u32)
//! ```

use std::io::{Cursor, Read, Write};
use thiserror::Error;

use rakata_core::ResourceTypeCode;
use rakata_core::{
    decode_text_strict, encode_text, DecodeTextError, EncodeTextError, LanguageId, StrRef,
    TextEncoding,
};

use crate::binary::{self, write_u16, write_u32, DecodeBinary, EncodeBinary};

/// ERF-family binary header size.
const FILE_HEADER_SIZE: usize = 160;
/// Key table element size.
const KEY_ENTRY_SIZE: usize = 24;
/// Resource table element size.
const RESOURCE_ENTRY_SIZE: usize = 8;
/// Legacy MOD archives reserve an additional blank block between key and
/// resource tables.
const MOD_BLANK_BLOCK_ENTRY_SIZE: usize = 8;
/// ERF container version used by KotOR.
const ERF_VERSION_V10: [u8; 4] = *b"V1.0";
/// Compatibility-only ERF-family version accepted by some Aurora variants.
const ERF_VERSION_V11: [u8; 4] = *b"V1.1";
/// ERF localized-string and resref text encoding.
const ERF_TEXT_ENCODING: TextEncoding = TextEncoding::Windows1252;

/// Supported ERF-family container signatures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErfFileType {
    /// Generic ERF archive (`ERF `).
    Erf,
    /// Module archive (`MOD `).
    Mod,
    /// Save archive (`SAV `).
    ///
    /// This signature is not canonical for KotOR; the canonical save-game
    /// archive signature is `MOD `.
    Sav,
    /// Hak pack archive (`HAK `).
    Hak,
}

impl ErfFileType {
    fn from_fourcc(fourcc: [u8; 4]) -> Option<Self> {
        match &fourcc {
            b"ERF " => Some(Self::Erf),
            b"MOD " => Some(Self::Mod),
            b"SAV " => Some(Self::Sav),
            b"HAK " => Some(Self::Hak),
            _ => None,
        }
    }

    fn from_fourcc_with_mode(fourcc: [u8; 4], mode: ErfReadMode) -> Option<Self> {
        match mode {
            ErfReadMode::CanonicalK1 => match &fourcc {
                b"ERF " => Some(Self::Erf),
                b"MOD " => Some(Self::Mod),
                b"HAK " => Some(Self::Hak),
                _ => None,
            },
            ErfReadMode::CompatibilityAurora => Self::from_fourcc(fourcc),
        }
    }

    fn fourcc(self) -> [u8; 4] {
        match self {
            Self::Erf => *b"ERF ",
            Self::Mod => *b"MOD ",
            Self::Sav => *b"SAV ",
            Self::Hak => *b"HAK ",
        }
    }
}

/// Reader options for ERF/MOD/HAK parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ErfReadOptions {
    /// Input-profile behavior for signature/version acceptance.
    pub input: ErfReadMode,
}

impl Default for ErfReadOptions {
    fn default() -> Self {
        Self {
            input: ErfReadMode::CanonicalK1,
        }
    }
}

/// Input-profile behavior for ERF-family readers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ErfReadMode {
    /// Canonical KotOR profile:
    /// - accepted signatures: `ERF `, `MOD `, `HAK `
    /// - accepted version: `V1.0`
    #[default]
    CanonicalK1,
    /// Compatibility profile for broader Aurora-style archives:
    /// - accepted signatures: `ERF `, `MOD `, `SAV `, `HAK `
    /// - accepted versions: `V1.0`, `V1.1`
    CompatibilityAurora,
}

/// Layout mode for MOD key/resource table spacing during writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ModLayout {
    /// Write tightly packed MOD archives (keys immediately followed by resource table).
    #[default]
    Tight,
    /// Write legacy MOD archives with an 8-byte-per-entry zero block between
    /// key and resource tables.
    WithBlankBlock,
}

/// Writer options for ERF-family serialization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ErfWriteOptions {
    /// Layout policy used when writing `MOD ` archives.
    pub mod_layout: ModLayout,
    /// Output-profile behavior for serialized header signatures.
    pub output: ErfWriteMode,
}

impl Default for ErfWriteOptions {
    fn default() -> Self {
        Self {
            mod_layout: ModLayout::default(),
            output: ErfWriteMode::CanonicalK1,
        }
    }
}

/// Output-profile behavior for ERF-family writers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ErfWriteMode {
    /// Canonical KotOR profile:
    /// - save archives serialize with `MOD ` header magic.
    #[default]
    CanonicalK1,
    /// Compatibility profile:
    /// - preserves/emits `SAV ` header magic when selected by caller.
    CompatibilityAurora,
}

/// One localized ERF description entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErfLocalizedString {
    /// Language ID.
    pub language_id: LanguageId,
    /// Localized text.
    pub text: String,
}

/// One resource entry stored in an ERF-family archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErfResource {
    /// Resource name (up to 16 bytes on disk).
    pub resref: String,
    /// Resource type code from the key table.
    ///
    /// Unknown numeric IDs are preserved as raw values.
    pub resource_type: ResourceTypeCode,
    /// Resource payload bytes.
    pub data: Vec<u8>,
}

/// In-memory ERF-family container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Erf {
    /// Container signature.
    pub file_type: ErfFileType,
    /// Build year (`years since 1900`).
    pub build_year: u32,
    /// Build day of year (`1..=366`).
    pub build_day: u32,
    /// Description TLK string reference (`StrRef::invalid()` when absent).
    pub description_strref: StrRef,
    /// Reserved 116-byte block at header offset 0x2C–0x9F.
    ///
    /// Confirmed engine-dead by Ghidra analysis of `AddEncapsulatedContents`
    /// (0x0040f3c0): the full 160-byte header is read into a stack buffer but
    /// only offsets 0x00, 0x04, 0x10, and 0x18 are subsequently accessed.
    /// Preserved verbatim for lossless roundtrip; new files initialize to zero.
    pub reserved: [u8; 116],
    /// Localized description entries.
    pub localized_strings: Vec<ErfLocalizedString>,
    /// Ordered archive resources.
    pub resources: Vec<ErfResource>,
}

impl Erf {
    /// Creates an empty archive for `file_type`.
    pub fn new(file_type: ErfFileType) -> Self {
        Self {
            file_type,
            build_year: 0,
            build_day: 0,
            description_strref: StrRef::invalid(),
            reserved: [0u8; 116],
            localized_strings: Vec::new(),
            resources: Vec::new(),
        }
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
        self.resources.push(ErfResource {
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

impl DecodeBinary for Erf {
    type Error = ErfBinaryError;

    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error> {
        read_erf_from_bytes(bytes)
    }
}

impl EncodeBinary for Erf {
    type Error = ErfBinaryError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_erf_to_vec(self)
    }
}

/// Errors produced while parsing or serializing ERF binary data.
#[derive(Debug, Error)]
pub enum ErfBinaryError {
    /// I/O read/write failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Header signature is not a supported ERF family type.
    #[error("invalid ERF magic: {0:?}")]
    InvalidMagic([u8; 4]),
    /// Header version is unsupported.
    #[error("invalid ERF version: {0:?}")]
    InvalidVersion([u8; 4]),
    /// Header/body layout is invalid or truncated.
    #[error("invalid ERF header: {0}")]
    InvalidHeader(String),
    /// Archive content is structurally invalid.
    #[error("invalid ERF data: {0}")]
    InvalidData(String),
    /// Value cannot fit on-disk integer width.
    #[error("value overflow while writing field `{0}`")]
    ValueOverflow(&'static str),
    /// Resource name cannot fit in 16-byte ERF key field.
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
    /// Text cannot be represented as ERF encoding.
    #[error("ERF text encoding failed for {context}: {source}")]
    TextEncoding {
        /// Value context.
        context: String,
        /// Encoding error details.
        #[source]
        source: EncodeTextError,
    },
    /// Text bytes cannot be decoded as ERF encoding.
    #[error("ERF text decoding failed for {context}: {source}")]
    TextDecoding {
        /// Value context.
        context: String,
        /// Decoding error details.
        #[source]
        source: DecodeTextError,
    },
}

impl From<binary::BinaryLayoutError> for ErfBinaryError {
    fn from(error: binary::BinaryLayoutError) -> Self {
        Self::InvalidHeader(error.to_string())
    }
}

/// Reads an ERF/MOD/HAK archive from a reader.
///
/// The stream is consumed from its current position.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_erf<R: Read>(reader: &mut R) -> Result<Erf, ErfBinaryError> {
    read_erf_with_options(reader, ErfReadOptions::default())
}

/// Reads an ERF-family archive from a reader with explicit read options.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_erf_with_options<R: Read>(
    reader: &mut R,
    options: ErfReadOptions,
) -> Result<Erf, ErfBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    crate::trace_debug!(bytes_len = bytes.len(), "read erf-family bytes from reader");
    read_erf_from_bytes_with_options(&bytes, options)
}

/// Reads an ERF/MOD/HAK archive from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_erf_from_bytes(bytes: &[u8]) -> Result<Erf, ErfBinaryError> {
    read_erf_from_bytes_with_options(bytes, ErfReadOptions::default())
}

/// Reads an ERF-family archive from bytes with explicit read options.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(
        level = "debug",
        skip(bytes),
        fields(bytes_len = bytes.len(), input_mode = ?options.input)
    )
)]
pub fn read_erf_from_bytes_with_options(
    bytes: &[u8],
    options: ErfReadOptions,
) -> Result<Erf, ErfBinaryError> {
    if bytes.len() < FILE_HEADER_SIZE {
        return Err(ErfBinaryError::InvalidHeader(
            "file smaller than ERF header".into(),
        ));
    }

    let magic = binary::read_fourcc(bytes, 0)?;
    let file_type = ErfFileType::from_fourcc_with_mode(magic, options.input)
        .ok_or(ErfBinaryError::InvalidMagic(magic))?;
    let version = binary::read_fourcc(bytes, 4)?;
    match options.input {
        ErfReadMode::CanonicalK1 => {
            binary::expect_fourcc(version, ERF_VERSION_V10).map_err(ErfBinaryError::InvalidVersion)
        }
        ErfReadMode::CompatibilityAurora => {
            if version == ERF_VERSION_V10 || version == ERF_VERSION_V11 {
                Ok(())
            } else {
                Err(ErfBinaryError::InvalidVersion(version))
            }
        }
    }?;

    let language_count = binary::checked_to_usize(binary::read_u32(bytes, 8)?, "language_count")?;
    let localized_string_size =
        binary::checked_to_usize(binary::read_u32(bytes, 12)?, "localized_string_size")?;
    let entry_count = binary::checked_to_usize(binary::read_u32(bytes, 16)?, "entry_count")?;
    let localized_strings_offset =
        binary::checked_to_usize(binary::read_u32(bytes, 20)?, "localized_strings_offset")?;
    let mut keys_offset = binary::checked_to_usize(binary::read_u32(bytes, 24)?, "keys_offset")?;
    let mut resources_offset =
        binary::checked_to_usize(binary::read_u32(bytes, 28)?, "resources_offset")?;
    let build_year = binary::read_u32(bytes, 32)?;
    let build_day = binary::read_u32(bytes, 36)?;
    let description_strref = StrRef::from_raw(i32::from_le_bytes(
        binary::read_u32(bytes, 40)?.to_le_bytes(),
    ));
    let mut reserved = [0u8; 116];
    if let Some(slice) = bytes.get(44..44 + 116) {
        reserved.copy_from_slice(slice);
    }

    // Some files use implicit offsets when these values are zero.
    if keys_offset == 0 {
        keys_offset = FILE_HEADER_SIZE;
    }
    if resources_offset == 0 {
        resources_offset = keys_offset
            .checked_add(entry_count.checked_mul(KEY_ENTRY_SIZE).ok_or(
                ErfBinaryError::InvalidHeader("keys table size overflow".into()),
            )?)
            .ok_or(ErfBinaryError::InvalidHeader(
                "resources offset overflow".into(),
            ))?;
    }

    let mut localized_strings = Vec::new();
    if language_count > 0 {
        if localized_string_size < 8 {
            return Err(ErfBinaryError::InvalidHeader(
                "localized string block too small".into(),
            ));
        }
        binary::check_slice_in_bounds(
            bytes,
            localized_strings_offset,
            localized_string_size,
            "localized string block",
        )?;
        let block_end = localized_strings_offset + localized_string_size;
        let mut cursor = localized_strings_offset;
        for index in 0..language_count {
            if cursor.checked_add(8).is_none_or(|end| end > block_end) {
                return Err(ErfBinaryError::InvalidData(format!(
                    "localized string entry {index} header out of bounds"
                )));
            }
            let language_id = LanguageId::from_raw(binary::read_u32(bytes, cursor)?);
            let text_len = binary::checked_to_usize(
                binary::read_u32(bytes, cursor + 4)?,
                "localized_string_len",
            )?;
            cursor += 8;
            if cursor
                .checked_add(text_len)
                .is_none_or(|end| end > block_end)
            {
                return Err(ErfBinaryError::InvalidData(format!(
                    "localized string entry {index} text out of bounds"
                )));
            }
            let text_bytes = bytes.get(cursor..cursor + text_len).ok_or_else(|| {
                ErfBinaryError::InvalidData(format!(
                    "localized string entry {index} bytes are missing"
                ))
            })?;
            let text = decode_text_strict(text_bytes, ERF_TEXT_ENCODING).map_err(|source| {
                ErfBinaryError::TextDecoding {
                    context: format!("localized_strings[{index}]"),
                    source,
                }
            })?;
            localized_strings.push(ErfLocalizedString { language_id, text });
            cursor += text_len;
        }
    }

    let keys_table_size =
        entry_count
            .checked_mul(KEY_ENTRY_SIZE)
            .ok_or(ErfBinaryError::InvalidHeader(
                "keys table size overflow".into(),
            ))?;
    let resources_table_size =
        entry_count
            .checked_mul(RESOURCE_ENTRY_SIZE)
            .ok_or(ErfBinaryError::InvalidHeader(
                "resources table size overflow".into(),
            ))?;
    binary::check_slice_in_bounds(bytes, keys_offset, keys_table_size, "keys table")?;
    binary::check_slice_in_bounds(
        bytes,
        resources_offset,
        resources_table_size,
        "resources table",
    )?;

    let mut keys = Vec::with_capacity(entry_count);
    for key_index in 0..entry_count {
        let base = keys_offset + key_index * KEY_ENTRY_SIZE;
        let raw_resref = bytes
            .get(base..base + 16)
            .ok_or_else(|| ErfBinaryError::InvalidData("resref key bytes missing".into()))?;
        let end = raw_resref.iter().position(|byte| *byte == 0).unwrap_or(16);
        let resref =
            decode_text_strict(&raw_resref[..end], ERF_TEXT_ENCODING).map_err(|source| {
                ErfBinaryError::TextDecoding {
                    context: format!("keys[{key_index}].resref"),
                    source,
                }
            })?;
        let resource_id =
            binary::checked_to_usize(binary::read_u32(bytes, base + 16)?, "resource_id")?;
        let resource_type_id = binary::read_u16(bytes, base + 20)?;
        keys.push((resref, resource_id, resource_type_id));
    }

    let mut resources_meta = Vec::with_capacity(entry_count);
    for resource_index in 0..entry_count {
        let base = resources_offset + resource_index * RESOURCE_ENTRY_SIZE;
        let data_offset =
            binary::checked_to_usize(binary::read_u32(bytes, base)?, "resource_data_offset")?;
        let data_size =
            binary::checked_to_usize(binary::read_u32(bytes, base + 4)?, "resource_data_size")?;
        binary::check_slice_in_bounds(
            bytes,
            data_offset,
            data_size,
            &format!("resource data[{resource_index}]"),
        )?;
        resources_meta.push((data_offset, data_size));
    }

    let mut resources = Vec::with_capacity(entry_count);
    for (key_index, (resref, resource_id, resource_type_id)) in keys.into_iter().enumerate() {
        let (data_offset, data_size) = resources_meta.get(resource_id).ok_or_else(|| {
            ErfBinaryError::InvalidData(format!(
                "keys[{key_index}] references missing resource id {resource_id}"
            ))
        })?;
        let data = bytes
            .get(*data_offset..(*data_offset + *data_size))
            .ok_or_else(|| {
                ErfBinaryError::InvalidData(format!(
                    "resource data slice missing for keys[{key_index}]"
                ))
            })?
            .to_vec();
        resources.push(ErfResource {
            resref,
            resource_type: ResourceTypeCode::from_raw_id(resource_type_id),
            data,
        });
    }

    let erf = Erf {
        file_type,
        build_year,
        build_day,
        description_strref,
        reserved,
        localized_strings,
        resources,
    };
    crate::trace_debug!(
        file_type = ?erf.file_type,
        localized_string_count = erf.localized_strings.len(),
        resource_count = erf.resources.len(),
        "parsed erf-family archive from bytes"
    );
    Ok(erf)
}

/// Reads a save archive from a reader.
///
/// This helper accepts both `MOD ` (canonical KotOR) and `SAV ` (compatibility)
/// signatures on input, then normalizes the in-memory [`ErfFileType`] to
/// [`ErfFileType::Mod`].
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_save_archive<R: Read>(reader: &mut R) -> Result<Erf, ErfBinaryError> {
    let mut erf = read_erf_with_options(
        reader,
        ErfReadOptions {
            input: ErfReadMode::CompatibilityAurora,
        },
    )?;
    match erf.file_type {
        ErfFileType::Mod | ErfFileType::Sav => {
            erf.file_type = ErfFileType::Mod;
            Ok(erf)
        }
        _ => Err(ErfBinaryError::InvalidData(
            "save archive must use MOD/SAV signature".into(),
        )),
    }
}

/// Reads a save archive directly from bytes.
///
/// This helper accepts both `MOD ` and `SAV ` signatures on input and
/// normalizes the in-memory [`ErfFileType`] to [`ErfFileType::Mod`].
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_save_archive_from_bytes(bytes: &[u8]) -> Result<Erf, ErfBinaryError> {
    let mut cursor = Cursor::new(bytes);
    read_save_archive(&mut cursor)
}

/// Writes an ERF/MOD/HAK archive to a writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, erf))
)]
pub fn write_erf<W: Write>(writer: &mut W, erf: &Erf) -> Result<(), ErfBinaryError> {
    write_erf_with_options(writer, erf, ErfWriteOptions::default())
}

/// Writes an ERF/MOD/HAK archive to a writer with explicit layout options.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, erf), fields(file_type = ?erf.file_type, mod_layout = ?options.mod_layout))
)]
pub fn write_erf_with_options<W: Write>(
    writer: &mut W,
    erf: &Erf,
    options: ErfWriteOptions,
) -> Result<(), ErfBinaryError> {
    let entry_count = u32::try_from(erf.resources.len())
        .map_err(|_| ErfBinaryError::ValueOverflow("entry_count"))?;

    let mut localized_bytes = Vec::new();
    for (index, entry) in erf.localized_strings.iter().enumerate() {
        push_u32(&mut localized_bytes, entry.language_id.raw());
        let encoded = encode_text(&entry.text, ERF_TEXT_ENCODING).map_err(|source| {
            ErfBinaryError::TextEncoding {
                context: format!("localized_strings[{index}]"),
                source,
            }
        })?;
        let encoded_len = u32::try_from(encoded.len())
            .map_err(|_| ErfBinaryError::ValueOverflow("localized_string_len"))?;
        push_u32(&mut localized_bytes, encoded_len);
        localized_bytes.extend_from_slice(&encoded);
    }
    let language_count = u32::try_from(erf.localized_strings.len())
        .map_err(|_| ErfBinaryError::ValueOverflow("language_count"))?;
    let localized_size = u32::try_from(localized_bytes.len())
        .map_err(|_| ErfBinaryError::ValueOverflow("localized_string_size"))?;

    let localized_offset = u32::try_from(FILE_HEADER_SIZE)
        .map_err(|_| ErfBinaryError::ValueOverflow("localized_offset"))?;
    let keys_offset = localized_offset
        .checked_add(localized_size)
        .ok_or(ErfBinaryError::ValueOverflow("keys_offset"))?;
    let mod_blank_block_size =
        if erf.file_type == ErfFileType::Mod && options.mod_layout == ModLayout::WithBlankBlock {
            entry_count
                .checked_mul(MOD_BLANK_BLOCK_ENTRY_SIZE as u32)
                .ok_or(ErfBinaryError::ValueOverflow("mod_blank_block_size"))?
        } else {
            0
        };
    let resources_offset = keys_offset
        .checked_add(
            entry_count
                .checked_mul(KEY_ENTRY_SIZE as u32)
                .ok_or(ErfBinaryError::ValueOverflow("resources_offset"))?,
        )
        .and_then(|offset| offset.checked_add(mod_blank_block_size))
        .ok_or(ErfBinaryError::ValueOverflow("resources_offset"))?;

    let serialized_file_type = match options.output {
        ErfWriteMode::CanonicalK1 if erf.file_type == ErfFileType::Sav => ErfFileType::Mod,
        _ => erf.file_type,
    };

    writer.write_all(&serialized_file_type.fourcc())?;
    writer.write_all(&ERF_VERSION_V10)?;
    write_u32(writer, language_count)?;
    write_u32(writer, localized_size)?;
    write_u32(writer, entry_count)?;
    write_u32(writer, localized_offset)?;
    write_u32(writer, keys_offset)?;
    write_u32(writer, resources_offset)?;
    write_u32(writer, erf.build_year)?;
    write_u32(writer, erf.build_day)?;
    write_u32(
        writer,
        u32::from_le_bytes(erf.description_strref.raw().to_le_bytes()),
    )?;
    writer.write_all(&erf.reserved)?;

    writer.write_all(&localized_bytes)?;

    for (index, resource) in erf.resources.iter().enumerate() {
        let encoded_resref =
            encode_text(&resource.resref, ERF_TEXT_ENCODING).map_err(|source| {
                ErfBinaryError::TextEncoding {
                    context: format!("resources[{index}].resref"),
                    source,
                }
            })?;
        if resource.resref.contains('\0') {
            return Err(ErfBinaryError::ResRefContainsNul {
                resref: resource.resref.clone(),
            });
        }
        if encoded_resref.len() > 16 {
            return Err(ErfBinaryError::ResRefTooLong {
                resref: resource.resref.clone(),
                len: encoded_resref.len(),
                max: 16,
            });
        }
        let mut key_resref = [0_u8; 16];
        key_resref[..encoded_resref.len()].copy_from_slice(&encoded_resref);
        writer.write_all(&key_resref)?;
        write_u32(
            writer,
            u32::try_from(index).map_err(|_| ErfBinaryError::ValueOverflow("resource_id"))?,
        )?;
        write_u16(writer, resource.resource_type.raw_id())?;
        write_u16(writer, 0)?;
    }

    if mod_blank_block_size > 0 {
        writer.write_all(&vec![
            0_u8;
            usize::try_from(mod_blank_block_size).map_err(
                |_| { ErfBinaryError::ValueOverflow("mod_blank_block_size") }
            )?
        ])?;
    }

    let mut next_data_offset = resources_offset
        .checked_add(
            entry_count
                .checked_mul(RESOURCE_ENTRY_SIZE as u32)
                .ok_or(ErfBinaryError::ValueOverflow("data_offset"))?,
        )
        .ok_or(ErfBinaryError::ValueOverflow("data_offset"))?;
    for resource in &erf.resources {
        write_u32(writer, next_data_offset)?;
        let data_len = u32::try_from(resource.data.len())
            .map_err(|_| ErfBinaryError::ValueOverflow("resource_size"))?;
        write_u32(writer, data_len)?;
        next_data_offset = next_data_offset
            .checked_add(data_len)
            .ok_or(ErfBinaryError::ValueOverflow("data_offset"))?;
    }

    for resource in &erf.resources {
        writer.write_all(&resource.data)?;
    }
    crate::trace_debug!(
        file_type = ?erf.file_type,
        localized_string_count = erf.localized_strings.len(),
        resource_count = erf.resources.len(),
        "wrote erf-family archive to writer"
    );
    Ok(())
}

/// Writes a save archive to a writer.
///
/// Output is canonicalized to the KotOR `MOD ` header signature.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, erf))
)]
pub fn write_save_archive<W: Write>(writer: &mut W, erf: &Erf) -> Result<(), ErfBinaryError> {
    let mut archive = erf.clone();
    archive.file_type = ErfFileType::Mod;
    write_erf(writer, &archive)
}

/// Serializes an ERF/MOD/HAK archive to bytes.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(erf)))]
pub fn write_erf_to_vec(erf: &Erf) -> Result<Vec<u8>, ErfBinaryError> {
    write_erf_to_vec_with_options(erf, ErfWriteOptions::default())
}

/// Serializes an ERF/MOD/HAK archive to bytes with explicit layout options.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(erf), fields(file_type = ?erf.file_type, mod_layout = ?options.mod_layout))
)]
pub fn write_erf_to_vec_with_options(
    erf: &Erf,
    options: ErfWriteOptions,
) -> Result<Vec<u8>, ErfBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_erf_with_options(&mut cursor, erf, options)?;
    let bytes = cursor.into_inner();
    crate::trace_debug!(
        bytes_len = bytes.len(),
        "serialized erf-family archive to vec"
    );
    Ok(bytes)
}

/// Serializes a save archive to bytes.
///
/// Output is canonicalized to the KotOR `MOD ` header signature.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(erf)))]
pub fn write_save_archive_to_vec(erf: &Erf) -> Result<Vec<u8>, ErfBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_save_archive(&mut cursor, erf)?;
    let bytes = cursor.into_inner();
    crate::trace_debug!(bytes_len = bytes.len(), "serialized save archive to vec");
    Ok(bytes)
}

fn push_u32(bytes: &mut Vec<u8>, value: u32) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    const PYKOTOR_TEST_ERF: &[u8] = include_bytes!("../../../fixtures/test.erf");
    const PYKOTOR_CAPSULE_MOD: &[u8] = include_bytes!("../../../fixtures/capsule.mod");

    #[test]
    fn parses_pykotor_erf_fixture() {
        let erf = read_erf_from_bytes(PYKOTOR_TEST_ERF).expect("fixture should parse");
        assert_eq!(erf.file_type, ErfFileType::Erf);
        assert_eq!(erf.resources.len(), 3);
        assert_eq!(erf.resource("1", 10), Some(b"abc".as_slice()));
        assert_eq!(erf.resource("2", 10), Some(b"def".as_slice()));
        assert_eq!(erf.resource("3", 10), Some(b"ghi".as_slice()));
    }

    #[test]
    fn parses_real_mod_fixture() {
        let erf = read_erf_from_bytes(PYKOTOR_CAPSULE_MOD).expect("fixture should parse");
        assert_eq!(erf.file_type, ErfFileType::Mod);
        assert_eq!(erf.resources.len(), 3);
        assert_eq!(erf.resources[0].resref, "001ebo");
        assert!(!erf.resources[0].data.is_empty());
    }

    #[test]
    fn roundtrip_synthetic_erf_with_localized_strings() {
        let mut erf = Erf::new(ErfFileType::Erf);
        erf.build_year = 123;
        erf.build_day = 42;
        erf.description_strref = StrRef::invalid();
        erf.localized_strings.push(ErfLocalizedString {
            language_id: LanguageId::from_raw(0),
            text: "Test Module".into(),
        });
        erf.localized_strings.push(ErfLocalizedString {
            language_id: LanguageId::from_raw(3),
            text: "Modulo".into(),
        });
        erf.push_resource("alpha", 2017, b"abc".to_vec());
        erf.push_resource("beta", 2018, b"defghi".to_vec());

        let bytes = write_erf_to_vec(&erf).expect("write should succeed");
        let parsed = read_erf_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed, erf);
    }

    #[test]
    fn roundtrip_preserves_unknown_resource_type_ids() {
        let mut erf = Erf::new(ErfFileType::Erf);
        erf.push_resource_with_type(
            "mystery",
            ResourceTypeCode::from_raw_id(42424),
            vec![1, 2, 3],
        );

        let bytes = write_erf_to_vec(&erf).expect("write should succeed");
        let parsed = read_erf_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed.resources.len(), 1);
        assert_eq!(parsed.resources[0].resource_type.raw_id(), 42424);
        assert_eq!(parsed.resources[0].resource_type.known_type(), None);
    }

    #[test]
    fn read_write_roundtrip_preserves_fixture_semantics() {
        let parsed = read_erf_from_bytes(PYKOTOR_TEST_ERF).expect("fixture should parse");
        let bytes = write_erf_to_vec(&parsed).expect("write should succeed");
        let reparsed = read_erf_from_bytes(&bytes).expect("re-read should succeed");
        assert_eq!(reparsed, parsed);
    }

    #[test]
    fn byte_exact_roundtrip_pykotor_erf_fixture() {
        let parsed = read_erf_from_bytes(PYKOTOR_TEST_ERF).expect("fixture should parse");
        let bytes = write_erf_to_vec(&parsed).expect("write should succeed");
        assert_eq!(
            bytes.as_slice(),
            PYKOTOR_TEST_ERF,
            "ERF roundtrip is not byte-exact"
        );
    }

    #[test]
    fn reserved_bytes_survive_roundtrip() {
        let mut erf = Erf::new(ErfFileType::Erf);
        erf.reserved[0] = 0xAB;
        erf.reserved[57] = 0xCD;
        erf.reserved[115] = 0xEF;
        erf.push_resource("a", 10, b"test".to_vec());

        let bytes = write_erf_to_vec(&erf).expect("write should succeed");
        let parsed = read_erf_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed.reserved[0], 0xAB);
        assert_eq!(parsed.reserved[57], 0xCD);
        assert_eq!(parsed.reserved[115], 0xEF);
    }

    #[test]
    fn writer_is_deterministic_for_parsed_fixture() {
        let parsed = read_erf_from_bytes(PYKOTOR_TEST_ERF).expect("fixture should parse");
        let first = write_erf_to_vec(&parsed).expect("first write should succeed");
        let second = write_erf_to_vec(&parsed).expect("second write should succeed");
        assert_eq!(first, second, "canonical ERF writer output drifted");
    }

    #[test]
    fn rejects_invalid_version() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(b"ERF ");
        bytes[4..8].copy_from_slice(b"V9.9");
        let err = read_erf_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, ErfBinaryError::InvalidVersion(_)));
    }

    #[test]
    fn canonical_reader_rejects_v11_erf_version() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(b"ERF ");
        bytes[4..8].copy_from_slice(b"V1.1");
        let err = read_erf_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, ErfBinaryError::InvalidVersion(_)));
    }

    #[test]
    fn compatibility_reader_accepts_v11_erf_version() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(b"ERF ");
        bytes[4..8].copy_from_slice(b"V1.1");
        let erf = read_erf_from_bytes_with_options(
            &bytes,
            ErfReadOptions {
                input: ErfReadMode::CompatibilityAurora,
            },
        )
        .expect("compatibility mode should accept V1.1");
        assert_eq!(erf.file_type, ErfFileType::Erf);
    }

    #[test]
    fn rejects_truncated_header() {
        let bytes = vec![0_u8; FILE_HEADER_SIZE - 1];
        let err = read_erf_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, ErfBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn rejects_out_of_range_resource_id() {
        let mut bytes = PYKOTOR_TEST_ERF.to_vec();
        let key_offset = u32::from_le_bytes(bytes[24..28].try_into().expect("key offset")) as usize;
        bytes[key_offset + 16..key_offset + 20].copy_from_slice(&9_u32.to_le_bytes());

        let err = read_erf_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, ErfBinaryError::InvalidData(_)));
    }

    #[test]
    fn fallback_offsets_handle_zero_header_offsets() {
        let mut bytes = PYKOTOR_TEST_ERF.to_vec();
        bytes[24..28].copy_from_slice(&0_u32.to_le_bytes());
        bytes[28..32].copy_from_slice(&0_u32.to_le_bytes());

        let erf = read_erf_from_bytes(&bytes).expect("should parse with fallback offsets");
        assert_eq!(erf.resources.len(), 3);
        assert_eq!(erf.resource("1", 10), Some(b"abc".as_slice()));
    }

    #[test]
    fn writer_rejects_long_resref() {
        let mut erf = Erf::new(ErfFileType::Erf);
        erf.push_resource("this_name_is_too_long", 2017, b"abc".to_vec());
        let err = write_erf_to_vec(&erf).expect_err("must fail");
        assert!(matches!(err, ErfBinaryError::ResRefTooLong { .. }));
    }

    #[test]
    fn canonical_writer_normalizes_sav_signature_to_mod() {
        let mut erf = Erf::new(ErfFileType::Sav);
        erf.description_strref = StrRef::from_raw(0);
        erf.push_resource("save001", 2017, vec![1, 2, 3, 4]);

        let bytes = write_erf_to_vec(&erf).expect("write should succeed");
        assert_eq!(&bytes[0..4], b"MOD ");
        let parsed = read_erf_from_bytes(&bytes).expect("canonical read should succeed");
        assert_eq!(parsed.file_type, ErfFileType::Mod);
    }

    #[test]
    fn writer_supports_sav_signature_in_compatibility_mode() {
        let mut erf = Erf::new(ErfFileType::Sav);
        erf.description_strref = StrRef::from_raw(0);
        erf.push_resource("save001", 2017, vec![1, 2, 3, 4]);

        let bytes = write_erf_to_vec_with_options(
            &erf,
            ErfWriteOptions {
                output: ErfWriteMode::CompatibilityAurora,
                ..ErfWriteOptions::default()
            },
        )
        .expect("write should succeed");
        assert_eq!(&bytes[0..4], b"SAV ");
        let parsed = read_erf_from_bytes_with_options(
            &bytes,
            ErfReadOptions {
                input: ErfReadMode::CompatibilityAurora,
            },
        )
        .expect("compatibility read should succeed");
        assert_eq!(parsed.file_type, ErfFileType::Sav);
    }

    #[test]
    fn canonical_reader_rejects_sav_signature() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(b"SAV ");
        bytes[4..8].copy_from_slice(b"V1.0");
        let err = read_erf_from_bytes(&bytes).expect_err("canonical mode should reject SAV");
        assert!(matches!(err, ErfBinaryError::InvalidMagic(_)));
    }

    #[test]
    fn canonical_reader_accepts_hak_signature() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(b"HAK ");
        bytes[4..8].copy_from_slice(b"V1.0");
        let parsed = read_erf_from_bytes(&bytes).expect("canonical mode should parse HAK");
        assert_eq!(parsed.file_type, ErfFileType::Hak);
    }

    #[test]
    fn writer_defaults_to_tight_mod_layout() {
        let mut mod_erf = Erf::new(ErfFileType::Mod);
        mod_erf.push_resource("a", 10, b"abc".to_vec());
        mod_erf.push_resource("b", 10, b"def".to_vec());
        mod_erf.push_resource("c", 10, b"ghi".to_vec());

        let bytes = write_erf_to_vec(&mod_erf).expect("write should succeed");
        let entry_count = 3usize;
        let keys_offset =
            u32::from_le_bytes(bytes[24..28].try_into().expect("keys offset")) as usize;
        let resources_offset =
            u32::from_le_bytes(bytes[28..32].try_into().expect("resources offset")) as usize;

        let expected_delta = KEY_ENTRY_SIZE * entry_count;
        assert_eq!(resources_offset - keys_offset, expected_delta);
    }

    #[test]
    fn writer_can_include_mod_blank_block_between_keys_and_resource_table() {
        let mut mod_erf = Erf::new(ErfFileType::Mod);
        mod_erf.push_resource("a", 10, b"abc".to_vec());
        mod_erf.push_resource("b", 10, b"def".to_vec());
        mod_erf.push_resource("c", 10, b"ghi".to_vec());

        let bytes = write_erf_to_vec_with_options(
            &mod_erf,
            ErfWriteOptions {
                mod_layout: ModLayout::WithBlankBlock,
                ..ErfWriteOptions::default()
            },
        )
        .expect("write should succeed");
        let entry_count = 3usize;
        let keys_offset =
            u32::from_le_bytes(bytes[24..28].try_into().expect("keys offset")) as usize;
        let resources_offset =
            u32::from_le_bytes(bytes[28..32].try_into().expect("resources offset")) as usize;

        let expected_delta =
            (KEY_ENTRY_SIZE * entry_count) + (MOD_BLANK_BLOCK_ENTRY_SIZE * entry_count);
        assert_eq!(resources_offset - keys_offset, expected_delta);

        let blank_start = keys_offset + (KEY_ENTRY_SIZE * entry_count);
        let blank_end = resources_offset;
        assert!(bytes[blank_start..blank_end].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn writer_does_not_insert_blank_block_for_generic_erf() {
        let mut erf = Erf::new(ErfFileType::Erf);
        erf.push_resource("a", 10, b"abc".to_vec());
        erf.push_resource("b", 10, b"def".to_vec());

        let bytes = write_erf_to_vec(&erf).expect("write should succeed");
        let entry_count = 2usize;
        let keys_offset =
            u32::from_le_bytes(bytes[24..28].try_into().expect("keys offset")) as usize;
        let resources_offset =
            u32::from_le_bytes(bytes[28..32].try_into().expect("resources offset")) as usize;

        let expected_delta = KEY_ENTRY_SIZE * entry_count;
        assert_eq!(resources_offset - keys_offset, expected_delta);
    }

    #[test]
    fn save_helper_reads_mod_signature() {
        let mut erf = Erf::new(ErfFileType::Mod);
        erf.push_resource("save001", 2017, vec![1, 2, 3, 4]);
        let bytes = write_erf_to_vec(&erf).expect("write should succeed");

        let parsed = read_save_archive_from_bytes(&bytes).expect("save helper should parse MOD");
        assert_eq!(parsed.file_type, ErfFileType::Mod);
        assert_eq!(parsed.resources.len(), 1);
    }

    #[test]
    fn save_helper_reads_sav_signature_in_compatibility_mode() {
        let mut erf = Erf::new(ErfFileType::Sav);
        erf.push_resource("save001", 2017, vec![1, 2, 3, 4]);
        let bytes = write_erf_to_vec_with_options(
            &erf,
            ErfWriteOptions {
                output: ErfWriteMode::CompatibilityAurora,
                ..ErfWriteOptions::default()
            },
        )
        .expect("write should succeed");
        assert_eq!(&bytes[0..4], b"SAV ");

        let parsed = read_save_archive_from_bytes(&bytes).expect("save helper should parse SAV");
        assert_eq!(parsed.file_type, ErfFileType::Mod);
        assert_eq!(parsed.resources.len(), 1);
    }

    #[test]
    fn save_helper_writer_emits_canonical_mod_signature() {
        let mut erf = Erf::new(ErfFileType::Sav);
        erf.push_resource("save001", 2017, vec![1, 2, 3, 4]);

        let bytes = write_save_archive_to_vec(&erf).expect("save helper write should succeed");
        assert_eq!(&bytes[0..4], b"MOD ");

        let parsed = read_erf_from_bytes(&bytes).expect("canonical read should succeed");
        assert_eq!(parsed.file_type, ErfFileType::Mod);
    }
}
