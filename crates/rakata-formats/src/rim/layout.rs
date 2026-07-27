//! Header and key-table parsing shared by the RIM readers.
//!
//! The eager reader and the lazy index parse the same header and the same
//! key table, so that parsing lives here once. Sharing it keeps their error
//! semantics identical: an archive one rejects is rejected the same way, with
//! the same message, by the other.

use rakata_core::{decode_text_strict, ResRef, ResourceTypeCode};

use super::{
    RimBinaryError, RimReadMode, RimReadOptions, FILE_HEADER_SIZE, KEY_ENTRY_SIZE, RIM_MAGIC,
    RIM_TEXT_ENCODING, RIM_VERSION_V10,
};
use crate::binary;

/// Size in bytes of the trailing reserved block in a RIM header.
const RESERVED_SIZE: usize = 96;
/// Offset of the trailing reserved block within the header.
const RESERVED_OFFSET: usize = 24;

/// A parsed RIM fixed header with the key-table offset resolved.
///
/// Some archives leave `keys_offset` zero and rely on the table sitting
/// immediately after the header. Whether that is tolerated depends on the
/// read mode, so it is settled here rather than at each call site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RimHeader {
    pub(crate) reserved_0x08: u32,
    pub(crate) entry_count: usize,
    pub(crate) keys_offset: usize,
    pub(crate) reserved_0x14: u32,
    pub(crate) reserved_0x18: [u8; RESERVED_SIZE],
}

impl RimHeader {
    /// Parses the fixed header from the start of a RIM archive.
    ///
    /// `bytes` must cover at least the header; anything past it is ignored.
    /// Errors when the input is short, the signature or version is wrong, or
    /// the key-table offset is absent under a mode that requires it.
    pub(crate) fn parse(bytes: &[u8], options: RimReadOptions) -> Result<Self, RimBinaryError> {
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
        let mut keys_offset =
            binary::checked_to_usize(binary::read_u32(bytes, 16)?, "keys_offset")?;
        let reserved_0x14 = binary::read_u32(bytes, 20)?;
        let mut reserved_0x18 = [0u8; RESERVED_SIZE];
        if let Some(slice) = bytes.get(RESERVED_OFFSET..RESERVED_OFFSET + RESERVED_SIZE) {
            reserved_0x18.copy_from_slice(slice);
        }
        if keys_offset == 0 {
            keys_offset = match options.input {
                RimReadMode::StrictExplicitOffsets => {
                    return Err(RimBinaryError::InvalidHeader(
                        "keys_offset is zero (strict mode requires explicit key table offset)"
                            .into(),
                    ));
                }
                RimReadMode::CanonicalK1 => FILE_HEADER_SIZE,
            };
        }

        Ok(Self {
            reserved_0x08,
            entry_count,
            keys_offset,
            reserved_0x14,
            reserved_0x18,
        })
    }

    /// Returns the byte length of the key table.
    pub(crate) fn keys_table_size(&self) -> Result<usize, RimBinaryError> {
        self.entry_count
            .checked_mul(KEY_ENTRY_SIZE)
            .ok_or(RimBinaryError::InvalidHeader(
                "keys table size overflow".into(),
            ))
    }
}

/// One decoded key-table entry: the resource's identity and byte range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RimKeyEntry {
    pub(crate) resref: ResRef,
    pub(crate) resource_type: ResourceTypeCode,
    pub(crate) data_offset: usize,
    pub(crate) data_size: usize,
}

/// Parses one key-table entry from a `table` of concatenated entries.
///
/// `index` selects the entry and appears in error messages. Unlike ERF, a RIM
/// key carries its own data offset and size, so there is no second table.
pub(crate) fn parse_key_entry(table: &[u8], index: usize) -> Result<RimKeyEntry, RimBinaryError> {
    let base = index * KEY_ENTRY_SIZE;
    let raw_resref = table
        .get(base..base + 16)
        .ok_or_else(|| RimBinaryError::InvalidData("resref key bytes missing".into()))?;
    let end = raw_resref.iter().position(|byte| *byte == 0).unwrap_or(16);
    let resref_str =
        decode_text_strict(&raw_resref[..end], RIM_TEXT_ENCODING).map_err(|source| {
            RimBinaryError::TextDecoding {
                context: format!("keys[{index}].resref"),
                source,
            }
        })?;
    let resref = ResRef::new(&resref_str).map_err(|source| RimBinaryError::InvalidResRef {
        context: format!("keys[{index}].resref"),
        source,
    })?;
    let resource_type_u32 = binary::read_u32(table, base + 16)?;
    let resource_type_id = u16::try_from(resource_type_u32).map_err(|_| {
        RimBinaryError::InvalidData(format!(
            "keys[{index}] resource_type_id {resource_type_u32} exceeds u16 range"
        ))
    })?;
    let data_offset =
        binary::checked_to_usize(binary::read_u32(table, base + 24)?, "resource_data_offset")?;
    let data_size =
        binary::checked_to_usize(binary::read_u32(table, base + 28)?, "resource_data_size")?;

    Ok(RimKeyEntry {
        resref,
        resource_type: ResourceTypeCode::from_raw_id(resource_type_id),
        data_offset,
        data_size,
    })
}
