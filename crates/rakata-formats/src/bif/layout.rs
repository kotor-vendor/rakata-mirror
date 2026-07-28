//! Header and resource-table parsing shared by the BIF readers.
//!
//! The eager reader and the lazy index parse the same header and the same two
//! resource tables, so that parsing lives here once. Sharing it keeps their
//! error semantics identical: an archive one rejects is rejected the same way,
//! with the same message, by the other.
//!
//! Payload handling stays with the callers. That is where the two genuinely
//! differ: the eager reader slices uncompressed bytes out of a buffer, while
//! the index reads an entry's extent on demand and decompresses it when the
//! archive is a compressed one.

use rakata_core::ResourceTypeCode;

use super::{
    BifBinaryError, BifReadMode, BifReadOptions, BifResourceStorage, BIF_MAGIC, BIF_VERSION_V10,
    BIF_VERSION_V11, FILE_HEADER_SIZE, FIXED_ENTRY_SIZE, VARIABLE_ENTRY_SIZE,
};
use crate::binary;

/// A parsed BIF fixed header with both table offsets resolved.
///
/// The fixed table sits immediately after the variable table, so its offset is
/// derived rather than stored. Whether it is read at all depends on the read
/// mode: canonical K1 archives declare no fixed entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BifHeader {
    pub(crate) variable_count: usize,
    pub(crate) fixed_count: usize,
    pub(crate) variable_table_offset: usize,
    pub(crate) fixed_table_offset: usize,
    pub(crate) parse_fixed_entries: bool,
}

impl BifHeader {
    /// Parses the fixed header from the start of a BIF/BZF archive.
    ///
    /// `bytes` must cover at least the header; anything past it is ignored.
    /// Errors when the input is short, the signature or version is
    /// unsupported, or a table offset overflows.
    pub(crate) fn parse(bytes: &[u8], options: BifReadOptions) -> Result<Self, BifBinaryError> {
        if bytes.len() < FILE_HEADER_SIZE {
            return Err(BifBinaryError::InvalidHeader(
                "file smaller than BIF header".into(),
            ));
        }

        // Compressed archives carry the same `BIFF` signature as uncompressed
        // ones, so the magic says nothing about compression. The container
        // kind is supplied by the caller, from the filename.
        let magic = binary::read_fourcc(bytes, 0)?;
        binary::expect_fourcc(magic, BIF_MAGIC).map_err(BifBinaryError::InvalidMagic)?;

        let version = binary::read_fourcc(bytes, 4)?;
        match options.input {
            BifReadMode::CanonicalK1 => binary::expect_fourcc(version, BIF_VERSION_V10)
                .map_err(BifBinaryError::InvalidVersion)?,
            BifReadMode::CompatibilityAurora => {
                binary::expect_any_fourcc(version, &[BIF_VERSION_V10, BIF_VERSION_V11])
                    .map_err(BifBinaryError::InvalidVersion)?
            }
        }

        let variable_count =
            binary::checked_to_usize(binary::read_u32(bytes, 8)?, "variable_count")?;
        let fixed_count = binary::checked_to_usize(binary::read_u32(bytes, 12)?, "fixed_count")?;
        let variable_table_offset =
            binary::checked_to_usize(binary::read_u32(bytes, 16)?, "variable_table_offset")?;

        let parse_fixed_entries = matches!(options.input, BifReadMode::CompatibilityAurora);
        let variable_table_size = variable_count
            .checked_mul(VARIABLE_ENTRY_SIZE)
            .ok_or_else(|| BifBinaryError::InvalidHeader("variable table size overflow".into()))?;
        let fixed_table_offset = variable_table_offset
            .checked_add(variable_table_size)
            .ok_or_else(|| BifBinaryError::InvalidHeader("fixed table offset overflow".into()))?;

        Ok(Self {
            variable_count,
            fixed_count,
            variable_table_offset,
            fixed_table_offset,
            parse_fixed_entries,
        })
    }

    /// Returns the byte length of the variable resource table.
    pub(crate) fn variable_table_size(&self) -> Result<usize, BifBinaryError> {
        self.variable_count
            .checked_mul(VARIABLE_ENTRY_SIZE)
            .ok_or_else(|| BifBinaryError::InvalidHeader("variable table size overflow".into()))
    }

    /// Returns the byte length of the fixed resource table.
    pub(crate) fn fixed_table_size(&self) -> Result<usize, BifBinaryError> {
        self.fixed_count
            .checked_mul(FIXED_ENTRY_SIZE)
            .ok_or_else(|| BifBinaryError::InvalidHeader("fixed table size overflow".into()))
    }
}

/// One decoded resource-table entry from either table.
///
/// BIF resources carry no name: the resref lives in the KEY file, and the
/// `resource_id` is what links the two.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BifTableEntry {
    pub(crate) resource_id: u32,
    pub(crate) resource_type: ResourceTypeCode,
    pub(crate) data_offset: usize,
    pub(crate) data_size: usize,
    pub(crate) storage: BifResourceStorage,
    pub(crate) source_data_offset: u32,
}

/// Parses one variable-table entry from a `table` of concatenated entries.
pub(crate) fn parse_variable_entry(
    table: &[u8],
    index: usize,
) -> Result<BifTableEntry, BifBinaryError> {
    let base = index * VARIABLE_ENTRY_SIZE;
    let resource_id = binary::read_u32(table, base)?;
    let source_data_offset = binary::read_u32(table, base + 4)?;
    let data_offset = binary::checked_to_usize(source_data_offset, "resource_data_offset")?;
    let data_size =
        binary::checked_to_usize(binary::read_u32(table, base + 8)?, "resource_data_size")?;
    let resource_type = read_resource_type(table, base + 12, index, "resource")?;

    Ok(BifTableEntry {
        resource_id,
        resource_type,
        data_offset,
        data_size,
        storage: BifResourceStorage::Variable,
        source_data_offset,
    })
}

/// Parses one fixed-table entry from a `table` of concatenated entries.
pub(crate) fn parse_fixed_entry(
    table: &[u8],
    index: usize,
) -> Result<BifTableEntry, BifBinaryError> {
    let base = index * FIXED_ENTRY_SIZE;
    let resource_id = binary::read_u32(table, base)?;
    let source_data_offset = binary::read_u32(table, base + 4)?;
    let data_offset = binary::checked_to_usize(source_data_offset, "fixed_resource_data_offset")?;
    let part_count = binary::read_u32(table, base + 8)?;
    let data_size = binary::checked_to_usize(
        binary::read_u32(table, base + 12)?,
        "fixed_resource_data_size",
    )?;
    let resource_type = read_resource_type(table, base + 16, index, "fixed resource")?;

    Ok(BifTableEntry {
        resource_id,
        resource_type,
        data_offset,
        data_size,
        storage: BifResourceStorage::Fixed { part_count },
        source_data_offset,
    })
}

/// Reads a resource type stored as a `u32`, narrowing it to the on-disk `u16`.
fn read_resource_type(
    table: &[u8],
    offset: usize,
    index: usize,
    label: &str,
) -> Result<ResourceTypeCode, BifBinaryError> {
    let raw = binary::read_u32(table, offset)?;
    let narrowed = u16::try_from(raw).map_err(|_| {
        BifBinaryError::InvalidData(format!("{label}[{index}] type id {raw} exceeds u16 range"))
    })?;
    Ok(ResourceTypeCode::from_raw_id(narrowed))
}

/// Derives each entry's on-disk packed length from offset ordering.
///
/// A compressed archive records the *uncompressed* size in its table and
/// stores no packed length, so an entry's compressed extent is the distance
/// to whichever entry starts next, with the final one running to the end of
/// the file. Trailing alignment inside that span is harmless: an LZMA stream
/// stops at its declared output length and ignores what follows.
///
/// Returns lengths positionally matching `entries`.
pub(crate) fn packed_sizes(
    entries: &[BifTableEntry],
    file_len: usize,
) -> Result<Vec<usize>, BifBinaryError> {
    let mut by_offset: Vec<(usize, usize)> = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| (index, entry.data_offset))
        .collect();
    by_offset.sort_by_key(|(_, offset)| *offset);

    let mut packed = vec![0_usize; entries.len()];
    for (position, (entry_index, offset)) in by_offset.iter().enumerate() {
        let end = by_offset
            .get(position + 1)
            .map_or(file_len, |(_, next)| *next);
        packed[*entry_index] = end.checked_sub(*offset).ok_or_else(|| {
            BifBinaryError::InvalidData(format!(
                "resource packed offset ordering invalid at entry index {entry_index}"
            ))
        })?;
    }
    Ok(packed)
}
