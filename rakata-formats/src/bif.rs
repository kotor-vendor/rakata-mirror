//! BIF binary reader and writer.
//!
//! BIF (`BIFF`) files are archive containers referenced by KEY indexes.
//! Each entry stores only `(resource_id, type_id, payload)`; names/resrefs are
//! resolved through KEY metadata.
//!
//! ## Format Layout
//! ```text
//! +------------------------------+ 0x0000
//! | Header (20 bytes)            |
//! +------------------------------+ variable_table_offset
//! | Variable resource table      |
//! | 16 bytes * resource_count    |
//! +------------------------------+ (optional)
//! | Fixed resource table         |
//! | 20 bytes * fixed_count       |
//! +------------------------------+ offsets from table
//! | Resource payload blob        |
//! | (aligned to 4-byte boundary) |
//! +------------------------------+
//! ```
//!
//! ## Variable Resource Entry (16 bytes)
//! ```text
//! 0x00..0x04  resource_id  (u32)
//! 0x04..0x08  data_offset  (u32)
//! 0x08..0x0C  data_size    (u32)
//! 0x0C..0x10  type_id      (u32; validated to u16 range)
//! ```
//!
//! ## Fixed Resource Entry (20 bytes)
//! ```text
//! 0x00..0x04  resource_id  (u32)
//! 0x04..0x08  data_offset  (u32)
//! 0x08..0x0C  part_count   (u32)
//! 0x0C..0x10  data_size    (u32)
//! 0x10..0x14  type_id      (u32; validated to u16 range)
//! ```
//!
//! Notes:
//! - Vanilla KotOR BIFs typically use only variable-resource entries
//!   (`fixed_count == 0`), but files with fixed-table entries are accepted.
//! - BZF (`BZF `) compressed variant support is optional and gated behind the
//!   crate feature `bzf`.

use std::io::{Cursor, Read, Write};
use thiserror::Error;

#[cfg(feature = "bzf")]
use lzma_rust2::{LzmaOptions, LzmaReader, LzmaWriter};
use rakata_core::{ResourceId, ResourceTypeCode};

use crate::binary::{self, write_u32, DecodeBinary, EncodeBinary};

/// BIF header size in bytes.
const FILE_HEADER_SIZE: usize = 20;
/// Variable resource-table entry size.
const VARIABLE_ENTRY_SIZE: usize = 16;
/// Fixed resource-table entry size.
const FIXED_ENTRY_SIZE: usize = 20;
/// BIF file signature.
const BIF_MAGIC: [u8; 4] = *b"BIFF";
/// BZF file signature (not currently decoded).
const BZF_MAGIC: [u8; 4] = *b"BZF ";
/// KotOR BIF version.
const BIF_VERSION_V10: [u8; 4] = *b"V1  ";
/// Alternate BIF version accepted by some tooling.
const BIF_VERSION_V11: [u8; 4] = *b"V1.1";

/// BIF container kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BifContainer {
    /// Uncompressed `BIFF` container.
    #[default]
    Biff,
    /// Compressed `BZF ` container (LZMA payloads).
    Bzf,
}

/// One resource entry stored in a BIF archive.
#[derive(Debug, Clone, Eq)]
pub struct BifResource {
    /// Resource ID used by KEY table lookup.
    pub resource_id: ResourceId,
    /// Resource type code from the variable table.
    ///
    /// Unknown IDs are preserved losslessly.
    pub resource_type: ResourceTypeCode,
    /// Source table metadata for this resource entry.
    pub storage: BifResourceStorage,
    /// Resource payload bytes.
    pub data: Vec<u8>,
    /// Original byte offset of this resource in its source file.
    ///
    /// `Some` when read from a file; the writer uses this offset verbatim (filling any
    /// preceding gap with zero bytes) to preserve the exact on-disk layout.
    /// `None` for programmatically-constructed resources; the writer then uses its
    /// default 4-byte-aligned offset calculation.
    pub source_data_offset: Option<u32>,
}

impl PartialEq for BifResource {
    fn eq(&self, other: &Self) -> bool {
        self.resource_id == other.resource_id
            && self.resource_type == other.resource_type
            && self.storage == other.storage
            && self.data == other.data
        // source_data_offset is layout metadata, not semantic content; excluded from equality.
    }
}

/// Storage table kind for a [`BifResource`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BifResourceStorage {
    /// Entry comes from the variable resource table.
    Variable,
    /// Entry comes from the fixed resource table.
    Fixed {
        /// Declared fixed part count from the fixed table entry.
        part_count: u32,
    },
}

/// In-memory BIF archive.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bif {
    /// On-disk container kind.
    pub container: BifContainer,
    /// Ordered resource entries.
    pub resources: Vec<BifResource>,
}

/// BIF reader option set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BifReadOptions {
    /// Input policy for accepted source variants.
    pub input: BifReadMode,
}

impl Default for BifReadOptions {
    fn default() -> Self {
        Self {
            input: BifReadMode::CanonicalK1,
        }
    }
}

/// BIF reader input policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BifReadMode {
    /// Accept only canonical vanilla K1 BIF variants.
    ///
    /// This mode requires `V1  ` and follows K1 runtime behavior by loading only
    /// variable-table entries.
    CanonicalK1,
    /// Accept broader Aurora-family BIF variants.
    ///
    /// This mode accepts `V1.1`.
    CompatibilityAurora,
}

impl Bif {
    /// Creates an empty BIF archive.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends one resource entry.
    ///
    /// Accepts either a typed [`ResourceId`] or raw `u32`.
    pub fn push_resource(
        &mut self,
        resource_id: impl Into<ResourceId>,
        resource_type_id: u16,
        data: Vec<u8>,
    ) {
        self.push_resource_with_type(
            resource_id,
            ResourceTypeCode::from_raw_id(resource_type_id),
            data,
        );
    }

    /// Appends one resource entry with explicit type wrapper.
    pub fn push_resource_with_type(
        &mut self,
        resource_id: impl Into<ResourceId>,
        resource_type: ResourceTypeCode,
        data: Vec<u8>,
    ) {
        self.resources.push(BifResource {
            resource_id: resource_id.into(),
            resource_type,
            storage: BifResourceStorage::Variable,
            data,
            source_data_offset: None,
        });
    }

    /// Appends one fixed-table resource entry.
    pub fn push_fixed_resource(
        &mut self,
        resource_id: impl Into<ResourceId>,
        resource_type_id: u16,
        part_count: u32,
        data: Vec<u8>,
    ) {
        self.push_fixed_resource_with_type(
            resource_id,
            ResourceTypeCode::from_raw_id(resource_type_id),
            part_count,
            data,
        );
    }

    /// Appends one fixed-table resource entry with explicit type wrapper.
    pub fn push_fixed_resource_with_type(
        &mut self,
        resource_id: impl Into<ResourceId>,
        resource_type: ResourceTypeCode,
        part_count: u32,
        data: Vec<u8>,
    ) {
        self.resources.push(BifResource {
            resource_id: resource_id.into(),
            resource_type,
            storage: BifResourceStorage::Fixed { part_count },
            data,
            source_data_offset: None,
        });
    }

    /// Returns the first matching resource payload by resource ID.
    pub fn resource_by_id(&self, resource_id: impl Into<ResourceId>) -> Option<&[u8]> {
        let resource_id = resource_id.into();
        self.resources
            .iter()
            .find(|resource| resource.resource_id == resource_id)
            .map(|resource| resource.data.as_slice())
    }
}

impl DecodeBinary for Bif {
    type Error = BifBinaryError;

    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error> {
        read_bif_from_bytes(bytes)
    }
}

impl EncodeBinary for Bif {
    type Error = BifBinaryError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_bif_to_vec(self)
    }
}

/// Errors produced while parsing or serializing BIF binary data.
#[derive(Debug, Error)]
pub enum BifBinaryError {
    /// I/O read/write failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Header signature is unsupported.
    #[error("invalid BIF magic: {0:?}")]
    InvalidMagic([u8; 4]),
    /// Header version is unsupported.
    #[error("invalid BIF version: {0:?}")]
    InvalidVersion([u8; 4]),
    /// BZF support is unavailable because the `bzf` crate feature is disabled.
    #[error("BZF support requires enabling the `bzf` feature on `rakata-formats`")]
    BzfFeatureDisabled,
    /// Header/body layout is invalid or truncated.
    #[error("invalid BIF header: {0}")]
    InvalidHeader(String),
    /// Archive content is structurally invalid.
    #[error("invalid BIF data: {0}")]
    InvalidData(String),
    /// Value cannot fit on-disk integer width.
    #[error("value overflow while writing field `{0}`")]
    ValueOverflow(&'static str),
}

impl From<binary::BinaryLayoutError> for BifBinaryError {
    fn from(error: binary::BinaryLayoutError) -> Self {
        Self::InvalidHeader(error.to_string())
    }
}

/// Reads a BIF archive from a reader.
///
/// The stream is consumed from its current position.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_bif<R: Read>(reader: &mut R) -> Result<Bif, BifBinaryError> {
    read_bif_with_options(reader, BifReadOptions::default())
}

/// Reads a BIF archive from a reader with explicit options.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_bif_with_options<R: Read>(
    reader: &mut R,
    options: BifReadOptions,
) -> Result<Bif, BifBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    crate::trace_debug!(bytes_len = bytes.len(), "read bif/bzf bytes from reader");
    read_bif_from_bytes_with_options(&bytes, options)
}

/// Reads a BIF archive from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_bif_from_bytes(bytes: &[u8]) -> Result<Bif, BifBinaryError> {
    read_bif_from_bytes_with_options(bytes, BifReadOptions::default())
}

/// Reads a BIF archive from bytes with explicit options.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_bif_from_bytes_with_options(
    bytes: &[u8],
    options: BifReadOptions,
) -> Result<Bif, BifBinaryError> {
    if bytes.len() < FILE_HEADER_SIZE {
        return Err(BifBinaryError::InvalidHeader(
            "file smaller than BIF header".into(),
        ));
    }

    let magic = binary::read_fourcc(bytes, 0)?;
    let container = if magic == BZF_MAGIC {
        #[cfg(not(feature = "bzf"))]
        {
            return Err(BifBinaryError::BzfFeatureDisabled);
        }
        #[cfg(feature = "bzf")]
        {
            BifContainer::Bzf
        }
    } else {
        binary::expect_fourcc(magic, BIF_MAGIC).map_err(BifBinaryError::InvalidMagic)?;
        BifContainer::Biff
    };

    let version = binary::read_fourcc(bytes, 4)?;
    match options.input {
        BifReadMode::CanonicalK1 => binary::expect_fourcc(version, BIF_VERSION_V10)
            .map_err(BifBinaryError::InvalidVersion)?,
        BifReadMode::CompatibilityAurora => {
            binary::expect_any_fourcc(version, &[BIF_VERSION_V10, BIF_VERSION_V11])
                .map_err(BifBinaryError::InvalidVersion)?
        }
    }

    let variable_count = binary::checked_to_usize(binary::read_u32(bytes, 8)?, "variable_count")?;
    let fixed_count = binary::checked_to_usize(binary::read_u32(bytes, 12)?, "fixed_count")?;

    let variable_table_offset =
        binary::checked_to_usize(binary::read_u32(bytes, 16)?, "variable_table_offset")?;
    let variable_table_size = variable_count
        .checked_mul(VARIABLE_ENTRY_SIZE)
        .ok_or_else(|| BifBinaryError::InvalidHeader("variable table size overflow".into()))?;
    binary::check_slice_in_bounds(
        bytes,
        variable_table_offset,
        variable_table_size,
        "variable resource table",
    )?;

    let parse_fixed_entries = matches!(options.input, BifReadMode::CompatibilityAurora);
    let fixed_table_offset = variable_table_offset
        .checked_add(variable_table_size)
        .ok_or_else(|| BifBinaryError::InvalidHeader("fixed table offset overflow".into()))?;
    if parse_fixed_entries {
        let fixed_table_size = fixed_count
            .checked_mul(FIXED_ENTRY_SIZE)
            .ok_or_else(|| BifBinaryError::InvalidHeader("fixed table size overflow".into()))?;
        binary::check_slice_in_bounds(
            bytes,
            fixed_table_offset,
            fixed_table_size,
            "fixed resource table",
        )?;
    }

    let total_entry_count = if parse_fixed_entries {
        variable_count
            .checked_add(fixed_count)
            .ok_or_else(|| BifBinaryError::InvalidHeader("resource count overflow".into()))?
    } else {
        variable_count
    };
    let mut resource_entries = Vec::with_capacity(total_entry_count);
    for resource_index in 0..variable_count {
        let base = variable_table_offset + resource_index * VARIABLE_ENTRY_SIZE;
        let resource_id = binary::read_u32(bytes, base)?;
        let data_offset_u32 = binary::read_u32(bytes, base + 4)?;
        let data_offset =
            binary::checked_to_usize(data_offset_u32, "resource_data_offset")?;
        let data_size =
            binary::checked_to_usize(binary::read_u32(bytes, base + 8)?, "resource_data_size")?;
        let resource_type_u32 = binary::read_u32(bytes, base + 12)?;
        let resource_type_id = u16::try_from(resource_type_u32).map_err(|_| {
            BifBinaryError::InvalidData(format!(
                "resource[{resource_index}] type id {resource_type_u32} exceeds u16 range"
            ))
        })?;

        resource_entries.push((
            resource_id,
            ResourceTypeCode::from_raw_id(resource_type_id),
            data_offset,
            data_size,
            BifResourceStorage::Variable,
            data_offset_u32,
        ));
    }

    if parse_fixed_entries {
        for fixed_index in 0..fixed_count {
            let base = fixed_table_offset + fixed_index * FIXED_ENTRY_SIZE;
            let resource_id = binary::read_u32(bytes, base)?;
            let data_offset_u32 = binary::read_u32(bytes, base + 4)?;
            let data_offset = binary::checked_to_usize(
                data_offset_u32,
                "fixed_resource_data_offset",
            )?;
            let part_count = binary::read_u32(bytes, base + 8)?;
            let data_size = binary::checked_to_usize(
                binary::read_u32(bytes, base + 12)?,
                "fixed_resource_data_size",
            )?;
            let resource_type_u32 = binary::read_u32(bytes, base + 16)?;
            let resource_type_id = u16::try_from(resource_type_u32).map_err(|_| {
                BifBinaryError::InvalidData(format!(
                    "fixed resource[{fixed_index}] type id {resource_type_u32} exceeds u16 range"
                ))
            })?;

            resource_entries.push((
                resource_id,
                ResourceTypeCode::from_raw_id(resource_type_id),
                data_offset,
                data_size,
                BifResourceStorage::Fixed { part_count },
                data_offset_u32,
            ));
        }
    }

    let packed_sizes = if container == BifContainer::Bzf {
        Some(compute_bzf_packed_sizes(&resource_entries, bytes.len())?)
    } else {
        None
    };

    let mut resources = Vec::with_capacity(resource_entries.len());
    for (resource_index, (resource_id, resource_type, data_offset, data_size, storage, data_offset_u32)) in
        resource_entries.into_iter().enumerate()
    {
        let data = if let Some(packed_sizes) = &packed_sizes {
            let packed_size = packed_sizes[resource_index];
            check_data_slice_in_bounds(
                bytes,
                data_offset,
                packed_size,
                &format!("resource packed data[{resource_index}]"),
            )?;
            let packed_data = bytes
                .get(data_offset..data_offset + packed_size)
                .ok_or_else(|| {
                    BifBinaryError::InvalidData(format!(
                        "resource packed data slice missing for index {resource_index}"
                    ))
                })?;
            #[cfg(feature = "bzf")]
            {
                decode_bzf_payload(packed_data, data_size)?
            }
            #[cfg(not(feature = "bzf"))]
            {
                let _ = packed_data;
                return Err(BifBinaryError::BzfFeatureDisabled);
            }
        } else {
            check_data_slice_in_bounds(
                bytes,
                data_offset,
                data_size,
                &format!("resource data[{resource_index}]"),
            )?;
            bytes
                .get(data_offset..data_offset + data_size)
                .ok_or_else(|| {
                    BifBinaryError::InvalidData(format!(
                        "resource data slice missing for index {resource_index}"
                    ))
                })?
                .to_vec()
        };

        resources.push(BifResource {
            resource_id: ResourceId::from_raw(resource_id),
            resource_type,
            storage,
            data,
            source_data_offset: Some(data_offset_u32),
        });
    }

    let bif = Bif {
        container,
        resources,
    };
    crate::trace_debug!(
        container = ?bif.container,
        resource_count = bif.resources.len(),
        "parsed bif/bzf from bytes"
    );
    Ok(bif)
}

/// Writes a BIF archive to a writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, bif))
)]
pub fn write_bif<W: Write>(writer: &mut W, bif: &Bif) -> Result<(), BifBinaryError> {
    let result = match bif.container {
        BifContainer::Biff => write_bif_impl(writer, bif, false),
        BifContainer::Bzf => {
            #[cfg(not(feature = "bzf"))]
            {
                Err(BifBinaryError::BzfFeatureDisabled)
            }
            #[cfg(feature = "bzf")]
            {
                write_bif_impl(writer, bif, true)
            }
        }
    };
    if result.is_ok() {
        crate::trace_debug!(
            container = ?bif.container,
            resource_count = bif.resources.len(),
            "wrote bif/bzf to writer"
        );
    }
    result
}

#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, bif), fields(as_bzf, resource_count = bif.resources.len()))
)]
fn write_bif_impl<W: Write>(writer: &mut W, bif: &Bif, as_bzf: bool) -> Result<(), BifBinaryError> {
    let variable_resources: Vec<&BifResource> = bif
        .resources
        .iter()
        .filter(|resource| matches!(resource.storage, BifResourceStorage::Variable))
        .collect();
    let fixed_resources: Vec<&BifResource> = bif
        .resources
        .iter()
        .filter(|resource| matches!(resource.storage, BifResourceStorage::Fixed { .. }))
        .collect();

    let variable_count = u32::try_from(variable_resources.len())
        .map_err(|_| BifBinaryError::ValueOverflow("variable_count"))?;
    let fixed_count = u32::try_from(fixed_resources.len())
        .map_err(|_| BifBinaryError::ValueOverflow("fixed_count"))?;
    let variable_table_offset = u32::try_from(FILE_HEADER_SIZE)
        .map_err(|_| BifBinaryError::ValueOverflow("variable_table_offset"))?;

    let variable_table_size = variable_resources
        .len()
        .checked_mul(VARIABLE_ENTRY_SIZE)
        .ok_or(BifBinaryError::ValueOverflow("variable_table_size"))?;
    let fixed_table_size = fixed_resources
        .len()
        .checked_mul(FIXED_ENTRY_SIZE)
        .ok_or(BifBinaryError::ValueOverflow("fixed_table_size"))?;

    #[cfg(feature = "bzf")]
    let variable_payloads = if as_bzf {
        variable_resources
            .iter()
            .map(|resource| encode_bzf_payload(&resource.data))
            .collect::<Result<Vec<_>, _>>()?
    } else {
        Vec::new()
    };
    #[cfg(feature = "bzf")]
    let fixed_payloads = if as_bzf {
        fixed_resources
            .iter()
            .map(|resource| encode_bzf_payload(&resource.data))
            .collect::<Result<Vec<_>, _>>()?
    } else {
        Vec::new()
    };

    let mut variable_offsets = Vec::with_capacity(variable_resources.len());
    let mut fixed_offsets = Vec::with_capacity(fixed_resources.len());
    let mut next_data_offset = FILE_HEADER_SIZE
        .checked_add(variable_table_size)
        .and_then(|offset| offset.checked_add(fixed_table_size))
        .ok_or(BifBinaryError::ValueOverflow("data_offset"))?;

    #[cfg(feature = "bzf")]
    for (index, resource) in variable_resources.iter().enumerate() {
        let target = if let Some(source) = resource.source_data_offset {
            source as usize
        } else {
            align_to_four(next_data_offset)
                .ok_or(BifBinaryError::ValueOverflow("data_offset_alignment"))?
        };
        variable_offsets.push(target);
        let payload_len = if as_bzf {
            variable_payloads[index].len()
        } else {
            resource.data.len()
        };
        next_data_offset = target
            .checked_add(payload_len)
            .ok_or(BifBinaryError::ValueOverflow("data_offset"))?;
    }
    #[cfg(not(feature = "bzf"))]
    for resource in &variable_resources {
        let target = if let Some(source) = resource.source_data_offset {
            source as usize
        } else {
            align_to_four(next_data_offset)
                .ok_or(BifBinaryError::ValueOverflow("data_offset_alignment"))?
        };
        variable_offsets.push(target);
        next_data_offset = target
            .checked_add(resource.data.len())
            .ok_or(BifBinaryError::ValueOverflow("data_offset"))?;
    }

    #[cfg(feature = "bzf")]
    for (index, resource) in fixed_resources.iter().enumerate() {
        let target = if let Some(source) = resource.source_data_offset {
            source as usize
        } else {
            align_to_four(next_data_offset)
                .ok_or(BifBinaryError::ValueOverflow("data_offset_alignment"))?
        };
        fixed_offsets.push(target);
        let payload_len = if as_bzf {
            fixed_payloads[index].len()
        } else {
            resource.data.len()
        };
        next_data_offset = target
            .checked_add(payload_len)
            .ok_or(BifBinaryError::ValueOverflow("data_offset"))?;
    }
    #[cfg(not(feature = "bzf"))]
    for resource in &fixed_resources {
        let target = if let Some(source) = resource.source_data_offset {
            source as usize
        } else {
            align_to_four(next_data_offset)
                .ok_or(BifBinaryError::ValueOverflow("data_offset_alignment"))?
        };
        fixed_offsets.push(target);
        next_data_offset = target
            .checked_add(resource.data.len())
            .ok_or(BifBinaryError::ValueOverflow("data_offset"))?;
    }

    if as_bzf {
        writer.write_all(&BZF_MAGIC)?;
    } else {
        writer.write_all(&BIF_MAGIC)?;
    }
    writer.write_all(&BIF_VERSION_V10)?;
    write_u32(writer, variable_count)?;
    write_u32(writer, fixed_count)?;
    write_u32(writer, variable_table_offset)?;

    for (resource, data_offset) in variable_resources.iter().zip(variable_offsets.iter()) {
        write_u32(writer, resource.resource_id.raw())?;
        write_u32(
            writer,
            u32::try_from(*data_offset)
                .map_err(|_| BifBinaryError::ValueOverflow("data_offset"))?,
        )?;
        write_u32(
            writer,
            u32::try_from(resource.data.len())
                .map_err(|_| BifBinaryError::ValueOverflow("data_size"))?,
        )?;
        write_u32(writer, u32::from(resource.resource_type.raw_id()))?;
    }

    for (resource, data_offset) in fixed_resources.iter().zip(fixed_offsets.iter()) {
        let part_count = match resource.storage {
            BifResourceStorage::Fixed { part_count } => part_count,
            BifResourceStorage::Variable => {
                unreachable!("fixed resource vector must only contain fixed entries")
            }
        };
        write_u32(writer, resource.resource_id.raw())?;
        write_u32(
            writer,
            u32::try_from(*data_offset)
                .map_err(|_| BifBinaryError::ValueOverflow("fixed_data_offset"))?,
        )?;
        write_u32(writer, part_count)?;
        write_u32(
            writer,
            u32::try_from(resource.data.len())
                .map_err(|_| BifBinaryError::ValueOverflow("fixed_data_size"))?,
        )?;
        write_u32(writer, u32::from(resource.resource_type.raw_id()))?;
    }

    let mut written_offset = FILE_HEADER_SIZE
        .checked_add(variable_table_size)
        .and_then(|offset| offset.checked_add(fixed_table_size))
        .ok_or(BifBinaryError::ValueOverflow("written_offset"))?;
    #[cfg(feature = "bzf")]
    for (index, (resource, target_offset)) in variable_resources
        .iter()
        .zip(variable_offsets.iter())
        .enumerate()
    {
        if written_offset < *target_offset {
            let pad_len = target_offset
                .checked_sub(written_offset)
                .ok_or(BifBinaryError::ValueOverflow("padding"))?;
            writer.write_all(&vec![0_u8; pad_len])?;
            written_offset = *target_offset;
        }

        let payload = if as_bzf {
            variable_payloads[index].as_slice()
        } else {
            resource.data.as_slice()
        };

        writer.write_all(payload)?;
        written_offset = written_offset
            .checked_add(payload.len())
            .ok_or(BifBinaryError::ValueOverflow("written_offset"))?;
    }
    #[cfg(not(feature = "bzf"))]
    for (resource, target_offset) in variable_resources.iter().zip(variable_offsets.iter()) {
        if written_offset < *target_offset {
            let pad_len = target_offset
                .checked_sub(written_offset)
                .ok_or(BifBinaryError::ValueOverflow("padding"))?;
            writer.write_all(&vec![0_u8; pad_len])?;
            written_offset = *target_offset;
        }

        let payload = resource.data.as_slice();

        writer.write_all(payload)?;
        written_offset = written_offset
            .checked_add(payload.len())
            .ok_or(BifBinaryError::ValueOverflow("written_offset"))?;
    }

    #[cfg(feature = "bzf")]
    for (index, (resource, target_offset)) in
        fixed_resources.iter().zip(fixed_offsets.iter()).enumerate()
    {
        if written_offset < *target_offset {
            let pad_len = target_offset
                .checked_sub(written_offset)
                .ok_or(BifBinaryError::ValueOverflow("padding"))?;
            writer.write_all(&vec![0_u8; pad_len])?;
            written_offset = *target_offset;
        }

        let payload = if as_bzf {
            fixed_payloads[index].as_slice()
        } else {
            resource.data.as_slice()
        };

        writer.write_all(payload)?;
        written_offset = written_offset
            .checked_add(payload.len())
            .ok_or(BifBinaryError::ValueOverflow("written_offset"))?;
    }
    #[cfg(not(feature = "bzf"))]
    for (resource, target_offset) in fixed_resources.iter().zip(fixed_offsets.iter()) {
        if written_offset < *target_offset {
            let pad_len = target_offset
                .checked_sub(written_offset)
                .ok_or(BifBinaryError::ValueOverflow("padding"))?;
            writer.write_all(&vec![0_u8; pad_len])?;
            written_offset = *target_offset;
        }

        let payload = resource.data.as_slice();

        writer.write_all(payload)?;
        written_offset = written_offset
            .checked_add(payload.len())
            .ok_or(BifBinaryError::ValueOverflow("written_offset"))?;
    }

    Ok(())
}

/// Serializes a BIF archive to bytes.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(bif), fields(container = ?bif.container)))]
pub fn write_bif_to_vec(bif: &Bif) -> Result<Vec<u8>, BifBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_bif(&mut cursor, bif)?;
    let bytes = cursor.into_inner();
    crate::trace_debug!(
        container = ?bif.container,
        bytes_len = bytes.len(),
        "serialized bif/bzf to vec"
    );
    Ok(bytes)
}

fn align_to_four(value: usize) -> Option<usize> {
    let padding = (4 - (value % 4)) % 4;
    value.checked_add(padding)
}

fn check_data_slice_in_bounds(
    bytes: &[u8],
    offset: usize,
    size: usize,
    label: &str,
) -> Result<(), BifBinaryError> {
    binary::check_slice_in_bounds(bytes, offset, size, label)
        .map_err(|error| BifBinaryError::InvalidData(error.to_string()))
}

fn compute_bzf_packed_sizes(
    entries: &[(u32, ResourceTypeCode, usize, usize, BifResourceStorage, u32)],
    file_len: usize,
) -> Result<Vec<usize>, BifBinaryError> {
    let mut by_offset: Vec<(usize, usize)> = entries
        .iter()
        .enumerate()
        .map(|(index, (_, _, offset, _, _, _))| (index, *offset))
        .collect();
    by_offset.sort_by_key(|(_, offset)| *offset);

    let mut packed_sizes = vec![0_usize; entries.len()];
    for (entry_position, (entry_index, offset)) in by_offset.iter().enumerate() {
        let end = if let Some((_, next_offset)) = by_offset.get(entry_position + 1) {
            *next_offset
        } else {
            file_len
        };
        let packed_size = end.checked_sub(*offset).ok_or_else(|| {
            BifBinaryError::InvalidData(format!(
                "resource packed offset ordering invalid at entry index {entry_index}"
            ))
        })?;
        packed_sizes[*entry_index] = packed_size;
    }

    Ok(packed_sizes)
}

#[cfg(feature = "bzf")]
fn decode_bzf_payload(payload: &[u8], expected_size: usize) -> Result<Vec<u8>, BifBinaryError> {
    if expected_size == 0 {
        return Ok(Vec::new());
    }

    let mut attempt_len = payload.len();
    loop {
        let attempt = &payload[..attempt_len];
        let decoded = decode_bzf_payload_raw(attempt, expected_size);
        if let Ok(value) = decoded {
            return Ok(value);
        }

        let trimmed_len = attempt
            .iter()
            .rposition(|byte| *byte != 0)
            .map_or(0, |index| index + 1);
        if trimmed_len == attempt_len {
            return decoded;
        }
        attempt_len = trimmed_len;
    }
}

#[cfg(feature = "bzf")]
fn decode_bzf_payload_raw(payload: &[u8], expected_size: usize) -> Result<Vec<u8>, BifBinaryError> {
    let mut reader = LzmaReader::new(
        Cursor::new(payload),
        expected_size as u64,
        LzmaOptions::LC_DEFAULT,
        LzmaOptions::LP_DEFAULT,
        LzmaOptions::PB_DEFAULT,
        LzmaOptions::DICT_SIZE_DEFAULT,
        None,
    )
    .map_err(|error| {
        BifBinaryError::InvalidData(format!("failed to initialize BZF decoder: {error}"))
    })?;

    let mut out = Vec::new();
    reader.read_to_end(&mut out).map_err(|error| {
        BifBinaryError::InvalidData(format!("failed to decode BZF payload: {error}"))
    })?;
    if out.len() != expected_size {
        return Err(BifBinaryError::InvalidData(format!(
            "decoded BZF payload length mismatch (expected {expected_size}, got {})",
            out.len()
        )));
    }
    Ok(out)
}

#[cfg(feature = "bzf")]
fn encode_bzf_payload(payload: &[u8]) -> Result<Vec<u8>, BifBinaryError> {
    let options = LzmaOptions::with_preset(6);
    let mut writer =
        LzmaWriter::new_no_header(Cursor::new(Vec::new()), &options, false).map_err(|error| {
            BifBinaryError::InvalidData(format!("failed to initialize BZF encoder: {error}"))
        })?;
    writer.write_all(payload).map_err(|error| {
        BifBinaryError::InvalidData(format!("failed to encode BZF payload: {error}"))
    })?;
    let cursor = writer.finish().map_err(|error| {
        BifBinaryError::InvalidData(format!("failed to finalize BZF payload: {error}"))
    })?;
    Ok(cursor.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PYKOTOR_K1_PLAYER_BIF: &[u8] = include_bytes!("../../fixtures/k1_player.bif");

    #[test]
    fn parses_pykotor_bif_fixture() {
        let bif = read_bif_from_bytes(PYKOTOR_K1_PLAYER_BIF).expect("fixture should parse");
        assert_eq!(bif.resources.len(), 126);

        let first = &bif.resources[0];
        assert_eq!(first.resource_id, ResourceId::from_raw(20_971_520));
        assert_eq!(first.resource_type.raw_id(), 2002);
        assert_eq!(first.data.len(), 182_290);

        let second = &bif.resources[1];
        assert_eq!(second.resource_id, ResourceId::from_raw(20_971_521));
        assert_eq!(second.resource_type.raw_id(), 3008);
        assert_eq!(second.data.len(), 144_384);
    }

    #[test]
    fn roundtrip_synthetic_bif() {
        let mut bif = Bif::new();
        bif.push_resource(0x0010_0000, 2017, b"abc".to_vec());
        bif.push_resource(0x0010_0001, 2018, b"defghi".to_vec());

        let bytes = write_bif_to_vec(&bif).expect("write should succeed");
        let parsed = read_bif_from_bytes(&bytes).expect("read should succeed");

        assert_eq!(parsed, bif);
    }

    #[test]
    fn writer_is_deterministic_for_synthetic_bif() {
        let mut bif = Bif::new();
        bif.push_resource(0x0010_0000, 2017, b"abc".to_vec());
        bif.push_resource(0x0010_0001, 2018, b"defghi".to_vec());
        let first = write_bif_to_vec(&bif).expect("first write should succeed");
        let second = write_bif_to_vec(&bif).expect("second write should succeed");
        assert_eq!(first, second, "canonical BIF writer output drifted");
    }

    #[test]
    fn writer_aligns_payload_offsets_to_four_bytes() {
        let mut bif = Bif::new();
        bif.push_resource(1, 10, vec![1, 2, 3]);
        bif.push_resource(2, 10, vec![4, 5]);

        let bytes = write_bif_to_vec(&bif).expect("write should succeed");

        let first_offset = u32::from_le_bytes(bytes[24..28].try_into().expect("slice"));
        let second_offset = u32::from_le_bytes(bytes[40..44].try_into().expect("slice"));
        assert_eq!(first_offset, 52);
        assert_eq!(second_offset, 56);
    }

    #[test]
    fn roundtrip_preserves_unknown_resource_type_ids() {
        let mut bif = Bif::new();
        bif.push_resource_with_type(7, ResourceTypeCode::from_raw_id(42424), vec![1, 2, 3, 4]);

        let bytes = write_bif_to_vec(&bif).expect("write should succeed");
        let parsed = read_bif_from_bytes(&bytes).expect("read should succeed");

        assert_eq!(parsed.resources.len(), 1);
        assert_eq!(parsed.resources[0].resource_type.raw_id(), 42424);
        assert_eq!(parsed.resources[0].resource_type.known_type(), None);
    }

    #[test]
    fn roundtrip_includes_fixed_resource_entries() {
        let mut bif = Bif::new();
        bif.push_resource(0x0010_0000, 2017, b"abc".to_vec());
        bif.push_fixed_resource(0x0010_4000, 2027, 3, b"fixed".to_vec());

        let bytes = write_bif_to_vec(&bif).expect("write should succeed");
        assert_eq!(
            u32::from_le_bytes(bytes[8..12].try_into().expect("slice")),
            1
        );
        assert_eq!(
            u32::from_le_bytes(bytes[12..16].try_into().expect("slice")),
            1
        );

        let parsed = read_bif_from_bytes_with_options(
            &bytes,
            BifReadOptions {
                input: BifReadMode::CompatibilityAurora,
            },
        )
        .expect("read should succeed");
        assert_eq!(parsed, bif);
        assert_eq!(
            parsed.resources[1].storage,
            BifResourceStorage::Fixed { part_count: 3 }
        );
    }

    #[test]
    fn parses_fixed_resource_table_entries() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE + FIXED_ENTRY_SIZE + 4];
        bytes[0..4].copy_from_slice(&BIF_MAGIC);
        bytes[4..8].copy_from_slice(&BIF_VERSION_V10);
        bytes[12..16].copy_from_slice(&1_u32.to_le_bytes()); // fixed_count
        bytes[16..20].copy_from_slice(&(FILE_HEADER_SIZE as u32).to_le_bytes());

        let fixed_base = FILE_HEADER_SIZE;
        bytes[fixed_base..fixed_base + 4].copy_from_slice(&0x0010_4000_u32.to_le_bytes()); // id
        bytes[fixed_base + 4..fixed_base + 8]
            .copy_from_slice(&((FILE_HEADER_SIZE + FIXED_ENTRY_SIZE) as u32).to_le_bytes()); // offset
        bytes[fixed_base + 8..fixed_base + 12].copy_from_slice(&2_u32.to_le_bytes()); // part_count
        bytes[fixed_base + 12..fixed_base + 16].copy_from_slice(&4_u32.to_le_bytes()); // size
        bytes[fixed_base + 16..fixed_base + 20].copy_from_slice(&2027_u32.to_le_bytes()); // type
        bytes[FILE_HEADER_SIZE + FIXED_ENTRY_SIZE..FILE_HEADER_SIZE + FIXED_ENTRY_SIZE + 4]
            .copy_from_slice(&[1, 2, 3, 4]);

        let bif = read_bif_from_bytes_with_options(
            &bytes,
            BifReadOptions {
                input: BifReadMode::CompatibilityAurora,
            },
        )
        .expect("fixed entries should parse");
        assert_eq!(bif.resources.len(), 1);
        assert_eq!(
            bif.resources[0].storage,
            BifResourceStorage::Fixed { part_count: 2 }
        );
        assert_eq!(bif.resources[0].data, vec![1, 2, 3, 4]);
        assert_eq!(
            bif.resource_by_id(0x0010_4000_u32),
            Some([1, 2, 3, 4].as_slice())
        );
    }

    #[test]
    fn canonical_reader_accepts_fixed_resource_table_entries() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE + FIXED_ENTRY_SIZE];
        bytes[0..4].copy_from_slice(&BIF_MAGIC);
        bytes[4..8].copy_from_slice(&BIF_VERSION_V10);
        bytes[12..16].copy_from_slice(&1_u32.to_le_bytes()); // fixed_count
        bytes[16..20].copy_from_slice(&(FILE_HEADER_SIZE as u32).to_le_bytes());

        let bif = read_bif_from_bytes(&bytes).expect("canonical mode should parse");
        assert_eq!(bif.resources.len(), 0);
    }

    #[test]
    fn canonical_reader_ignores_fixed_table_bounds_when_not_loading_fixed_entries() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(&BIF_MAGIC);
        bytes[4..8].copy_from_slice(&BIF_VERSION_V10);
        bytes[12..16].copy_from_slice(&1_u32.to_le_bytes()); // fixed_count
        bytes[16..20].copy_from_slice(&(FILE_HEADER_SIZE as u32).to_le_bytes());

        let bif = read_bif_from_bytes(&bytes).expect("canonical mode should ignore fixed table");
        assert_eq!(bif.resources.len(), 0);

        let err = read_bif_from_bytes_with_options(
            &bytes,
            BifReadOptions {
                input: BifReadMode::CompatibilityAurora,
            },
        )
        .expect_err("compat mode validates fixed table bounds");
        assert!(matches!(err, BifBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn compatibility_reader_accepts_v11_bif_version() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(&BIF_MAGIC);
        bytes[4..8].copy_from_slice(&BIF_VERSION_V11);
        bytes[16..20].copy_from_slice(&(FILE_HEADER_SIZE as u32).to_le_bytes());

        let bif = read_bif_from_bytes_with_options(
            &bytes,
            BifReadOptions {
                input: BifReadMode::CompatibilityAurora,
            },
        )
        .expect("compat mode should accept v1.1");
        assert_eq!(bif.resources.len(), 0);
    }

    #[test]
    fn rejects_invalid_magic() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(b"NOPE");
        bytes[4..8].copy_from_slice(&BIF_VERSION_V10);
        let err = read_bif_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, BifBinaryError::InvalidMagic(_)));
    }

    #[test]
    fn rejects_invalid_version() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(&BIF_MAGIC);
        bytes[4..8].copy_from_slice(b"V9.9");
        let err = read_bif_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, BifBinaryError::InvalidVersion(_)));
    }

    #[test]
    fn rejects_truncated_header() {
        let bytes = vec![0_u8; FILE_HEADER_SIZE - 1];
        let err = read_bif_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, BifBinaryError::InvalidHeader(_)));
    }

    #[cfg(not(feature = "bzf"))]
    #[test]
    fn bzf_requires_feature_when_disabled() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(&BZF_MAGIC);
        bytes[4..8].copy_from_slice(&BIF_VERSION_V10);

        let err = read_bif_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, BifBinaryError::BzfFeatureDisabled));
    }

    #[cfg(feature = "bzf")]
    #[test]
    fn roundtrip_synthetic_bzf() {
        let mut bif = Bif::new();
        bif.container = BifContainer::Bzf;
        bif.push_resource(0x0010_0000, 2017, b"Hello World 1".to_vec());
        bif.push_resource(0x0010_0001, 2017, b"Hello World 2".to_vec());
        bif.push_fixed_resource(0x0010_4000, 2017, 2, b"Hello Fixed".to_vec());

        let bytes = write_bif_to_vec(&bif).expect("write should succeed");
        assert_eq!(&bytes[0..4], b"BZF ");
        let parsed = read_bif_from_bytes_with_options(
            &bytes,
            BifReadOptions {
                input: BifReadMode::CompatibilityAurora,
            },
        )
        .expect("read should succeed");
        assert_eq!(parsed, bif);
    }

    #[cfg(feature = "bzf")]
    #[test]
    fn bzf_reader_tolerates_trailing_zero_padding() {
        let mut bif = Bif::new();
        bif.container = BifContainer::Bzf;
        bif.push_resource(0x0010_0000, 2017, b"Hello World".to_vec());

        let mut bytes = write_bif_to_vec(&bif).expect("write should succeed");
        bytes.extend_from_slice(&[0, 0, 0, 0]);
        let parsed = read_bif_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed, bif);
    }

    #[test]
    fn rejects_out_of_bounds_resource_data() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE + VARIABLE_ENTRY_SIZE];
        bytes[0..4].copy_from_slice(&BIF_MAGIC);
        bytes[4..8].copy_from_slice(&BIF_VERSION_V10);
        bytes[8..12].copy_from_slice(&1_u32.to_le_bytes());
        bytes[16..20].copy_from_slice(&(FILE_HEADER_SIZE as u32).to_le_bytes());

        let base = FILE_HEADER_SIZE;
        bytes[base..base + 4].copy_from_slice(&1_u32.to_le_bytes());
        bytes[base + 4..base + 8].copy_from_slice(&999_u32.to_le_bytes());
        bytes[base + 8..base + 12].copy_from_slice(&10_u32.to_le_bytes());
        bytes[base + 12..base + 16].copy_from_slice(&2017_u32.to_le_bytes());

        let err = read_bif_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, BifBinaryError::InvalidData(_)));
    }

    #[test]
    fn resource_lookup_by_id_accepts_raw_and_typed_values() {
        let mut bif = Bif::new();
        let resource_id = ResourceId::from_raw(0x0010_0000);
        bif.push_resource(resource_id, 2017, b"abc".to_vec());

        assert_eq!(bif.resource_by_id(resource_id), Some(b"abc".as_slice()));
        assert_eq!(
            bif.resource_by_id(resource_id.raw()),
            Some(b"abc".as_slice())
        );
    }
}
