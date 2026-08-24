//! Header and entry-table parsing shared by the ERF readers.
//!
//! Two readers consume this layer: the eager reader, which slices resource
//! bytes straight out of a fully-buffered file, and the lazy index, which
//! keeps only the tables and reads entry bytes on demand. Both parse the
//! same header and the same tables, so the parsing lives here once. Sharing
//! it keeps their error semantics identical: a file the eager reader rejects
//! is rejected the same way, with the same message, by the index.

use rakata_core::{decode_text_strict, LanguageId, ResRef, ResourceTypeCode, StrRef};

use super::{
    ErfBinaryError, ErfFileType, ErfLocalizedString, ErfReadMode, ErfReadOptions,
    ERF_TEXT_ENCODING, ERF_VERSION_V10, ERF_VERSION_V11, FILE_HEADER_SIZE, KEY_ENTRY_SIZE,
    RESOURCE_ENTRY_SIZE,
};
use crate::binary;

/// Size in bytes of the trailing reserved block in an ERF header.
const RESERVED_SIZE: usize = 116;
/// Offset of the reserved block within the header.
const RESERVED_OFFSET: usize = 44;
/// Size of one localized-string entry header (language id + length).
const LOCALIZED_STRING_HEADER_SIZE: usize = 8;

/// A parsed ERF-family fixed header with table offsets resolved.
///
/// `keys_offset` and `resources_offset` are the effective values: some files
/// leave them zero and rely on the tables sitting immediately after the
/// header, so those cases are filled in here rather than at each call site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ErfHeader {
    pub(crate) file_type: ErfFileType,
    pub(crate) language_count: usize,
    pub(crate) localized_string_size: usize,
    pub(crate) entry_count: usize,
    pub(crate) localized_strings_offset: usize,
    pub(crate) keys_offset: usize,
    pub(crate) resources_offset: usize,
    pub(crate) build_year: u32,
    pub(crate) build_day: u32,
    pub(crate) description_strref: StrRef,
    pub(crate) reserved: [u8; RESERVED_SIZE],
}

impl ErfHeader {
    /// Parses the fixed header from the start of an ERF-family archive.
    ///
    /// `bytes` must cover at least the header; anything past it is ignored.
    /// Errors when the input is short, the signature is unknown, or the
    /// version is not accepted under `options`.
    pub(crate) fn parse(bytes: &[u8], options: ErfReadOptions) -> Result<Self, ErfBinaryError> {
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
            ErfReadMode::CanonicalK1 => binary::expect_fourcc(version, ERF_VERSION_V10)
                .map_err(ErfBinaryError::InvalidVersion),
            ErfReadMode::CompatibilityAurora => {
                if version == ERF_VERSION_V10 || version == ERF_VERSION_V11 {
                    Ok(())
                } else {
                    Err(ErfBinaryError::InvalidVersion(version))
                }
            }
        }?;

        let language_count =
            binary::checked_to_usize(binary::read_u32(bytes, 8)?, "language_count")?;
        let localized_string_size =
            binary::checked_to_usize(binary::read_u32(bytes, 12)?, "localized_string_size")?;
        let entry_count = binary::checked_to_usize(binary::read_u32(bytes, 16)?, "entry_count")?;
        let localized_strings_offset =
            binary::checked_to_usize(binary::read_u32(bytes, 20)?, "localized_strings_offset")?;
        let mut keys_offset =
            binary::checked_to_usize(binary::read_u32(bytes, 24)?, "keys_offset")?;
        let mut resources_offset =
            binary::checked_to_usize(binary::read_u32(bytes, 28)?, "resources_offset")?;
        let build_year = binary::read_u32(bytes, 32)?;
        let build_day = binary::read_u32(bytes, 36)?;
        let description_strref = StrRef::from_raw(i32::from_le_bytes(
            binary::read_u32(bytes, 40)?.to_le_bytes(),
        ));
        let mut reserved = [0u8; RESERVED_SIZE];
        if let Some(slice) = bytes.get(RESERVED_OFFSET..RESERVED_OFFSET + RESERVED_SIZE) {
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

        Ok(Self {
            file_type,
            language_count,
            localized_string_size,
            entry_count,
            localized_strings_offset,
            keys_offset,
            resources_offset,
            build_year,
            build_day,
            description_strref,
            reserved,
        })
    }

    /// Returns the byte length of the key table.
    pub(crate) fn keys_table_size(&self) -> Result<usize, ErfBinaryError> {
        self.entry_count
            .checked_mul(KEY_ENTRY_SIZE)
            .ok_or(ErfBinaryError::InvalidHeader(
                "keys table size overflow".into(),
            ))
    }

    /// Returns the byte length of the resource table.
    pub(crate) fn resources_table_size(&self) -> Result<usize, ErfBinaryError> {
        self.entry_count
            .checked_mul(RESOURCE_ENTRY_SIZE)
            .ok_or(ErfBinaryError::InvalidHeader(
                "resources table size overflow".into(),
            ))
    }
}

/// Parses the localized-string block.
///
/// `block` is the block itself, already sliced to `localized_string_size`.
/// Returns an empty vector when the archive declares no languages.
pub(crate) fn parse_localized_strings(
    block: &[u8],
    language_count: usize,
) -> Result<Vec<ErfLocalizedString>, ErfBinaryError> {
    if language_count == 0 {
        return Ok(Vec::new());
    }
    if block.len() < LOCALIZED_STRING_HEADER_SIZE {
        return Err(ErfBinaryError::InvalidHeader(
            "localized string block too small".into(),
        ));
    }

    let mut strings = Vec::with_capacity(language_count);
    let mut cursor = 0usize;
    for index in 0..language_count {
        if cursor
            .checked_add(LOCALIZED_STRING_HEADER_SIZE)
            .is_none_or(|end| end > block.len())
        {
            return Err(ErfBinaryError::InvalidData(format!(
                "localized string entry {index} header out of bounds"
            )));
        }
        let language_id = LanguageId::from_raw(binary::read_u32(block, cursor)?);
        let text_len =
            binary::checked_to_usize(binary::read_u32(block, cursor + 4)?, "localized_string_len")?;
        cursor += LOCALIZED_STRING_HEADER_SIZE;
        if cursor
            .checked_add(text_len)
            .is_none_or(|end| end > block.len())
        {
            return Err(ErfBinaryError::InvalidData(format!(
                "localized string entry {index} text out of bounds"
            )));
        }
        let text_bytes = block.get(cursor..cursor + text_len).ok_or_else(|| {
            ErfBinaryError::InvalidData(format!("localized string entry {index} bytes are missing"))
        })?;
        let text = decode_text_strict(text_bytes, ERF_TEXT_ENCODING).map_err(|source| {
            ErfBinaryError::TextDecoding {
                context: format!("localized_strings[{index}]"),
                source,
            }
        })?;
        strings.push(ErfLocalizedString { language_id, text });
        cursor += text_len;
    }
    Ok(strings)
}

/// One decoded key-table entry: the resource name and where to find its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ErfKeyEntry {
    pub(crate) resref: ResRef,
    /// The sixteen key bytes exactly as read, before the resref folded them.
    ///
    /// Kept so a rewrite can put back what the file said. The engine spells
    /// most keys uppercase and its extractor takes an extracted file's name
    /// off this field, so a rewrite deriving the key from the folded resref
    /// renames every entry it did not touch.
    pub(crate) raw_resref: [u8; 16],
    pub(crate) resource_id: usize,
    pub(crate) resource_type: ResourceTypeCode,
}

/// Parses one key-table entry from a `table` of concatenated entries.
///
/// `index` selects the entry and appears in error messages.
pub(crate) fn parse_key_entry(table: &[u8], index: usize) -> Result<ErfKeyEntry, ErfBinaryError> {
    let base = index * KEY_ENTRY_SIZE;
    let raw_resref = table
        .get(base..base + 16)
        .ok_or_else(|| ErfBinaryError::InvalidData("resref key bytes missing".into()))?;
    let end = raw_resref.iter().position(|byte| *byte == 0).unwrap_or(16);
    let resref_str =
        decode_text_strict(&raw_resref[..end], ERF_TEXT_ENCODING).map_err(|source| {
            ErfBinaryError::TextDecoding {
                context: format!("keys[{index}].resref"),
                source,
            }
        })?;
    let resref = ResRef::new(&resref_str).map_err(|source| ErfBinaryError::InvalidResRef {
        context: format!("keys[{index}].resref"),
        source,
    })?;
    let resource_id = binary::checked_to_usize(binary::read_u32(table, base + 16)?, "resource_id")?;
    let resource_type_id = binary::read_u16(table, base + 20)?;
    let mut raw = [0_u8; 16];
    raw.copy_from_slice(raw_resref);
    Ok(ErfKeyEntry {
        resref,
        raw_resref: raw,
        resource_id,
        resource_type: ResourceTypeCode::from_raw_id(resource_type_id),
    })
}

/// Parses one resource-table entry, yielding its `(offset, size)` pair.
///
/// The pair is relative to the start of the container, and is not bounds
/// checked here: the caller knows whether it is validating against a whole
/// buffer or a windowed section.
pub(crate) fn parse_resource_entry(
    table: &[u8],
    index: usize,
) -> Result<(usize, usize), ErfBinaryError> {
    let base = index * RESOURCE_ENTRY_SIZE;
    let data_offset =
        binary::checked_to_usize(binary::read_u32(table, base)?, "resource_data_offset")?;
    let data_size =
        binary::checked_to_usize(binary::read_u32(table, base + 4)?, "resource_data_size")?;
    Ok((data_offset, data_size))
}
