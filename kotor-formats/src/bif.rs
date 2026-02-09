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
//! Notes:
//! - KotOR uses variable-resource entries (`fixed_count == 0`).
//! - BZF (`BZF `) compressed variant is intentionally deferred in this module.

use std::fmt::{Display, Formatter};
use std::io::{Cursor, Read, Write};

use kotor_resource::{ResourceId, ResourceTypeCode};

use crate::binary::{self, write_u32, DecodeBinary, EncodeBinary};

/// BIF header size in bytes.
const FILE_HEADER_SIZE: usize = 20;
/// Variable resource-table entry size.
const VARIABLE_ENTRY_SIZE: usize = 16;
/// BIF file signature.
const BIF_MAGIC: [u8; 4] = *b"BIFF";
/// BZF file signature (not currently decoded).
const BZF_MAGIC: [u8; 4] = *b"BZF ";
/// KotOR BIF version.
const BIF_VERSION_V10: [u8; 4] = *b"V1  ";
/// Alternate BIF version accepted by some tooling.
const BIF_VERSION_V11: [u8; 4] = *b"V1.1";

/// One resource entry stored in a BIF archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BifResource {
    /// Resource ID used by KEY table lookup.
    pub resource_id: ResourceId,
    /// Resource type code from the variable table.
    ///
    /// Unknown IDs are preserved losslessly.
    pub resource_type: ResourceTypeCode,
    /// Resource payload bytes.
    pub data: Vec<u8>,
}

/// In-memory BIF archive.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bif {
    /// Ordered resource entries.
    pub resources: Vec<BifResource>,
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
            data,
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
#[derive(Debug)]
pub enum BifBinaryError {
    /// I/O read/write failure.
    Io(std::io::Error),
    /// Header signature is unsupported.
    InvalidMagic([u8; 4]),
    /// Header version is unsupported.
    InvalidVersion([u8; 4]),
    /// BZF compressed variant is not implemented in this module.
    UnsupportedCompressedVariant,
    /// Header/body layout is invalid or truncated.
    InvalidHeader(String),
    /// Archive content is structurally invalid.
    InvalidData(String),
    /// KotOR does not use fixed resources in BIF files.
    UnsupportedFixedResources(u32),
    /// Value cannot fit on-disk integer width.
    ValueOverflow(&'static str),
}

impl Display for BifBinaryError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(err) => write!(f, "{err}"),
            Self::InvalidMagic(magic) => write!(f, "invalid BIF magic: {magic:?}"),
            Self::InvalidVersion(version) => write!(f, "invalid BIF version: {version:?}"),
            Self::UnsupportedCompressedVariant => {
                write!(f, "BZF compressed BIF variant is not yet implemented")
            }
            Self::InvalidHeader(msg) => write!(f, "invalid BIF header: {msg}"),
            Self::InvalidData(msg) => write!(f, "invalid BIF data: {msg}"),
            Self::UnsupportedFixedResources(count) => {
                write!(f, "BIF fixed resources are unsupported (count={count})")
            }
            Self::ValueOverflow(field) => write!(f, "value overflow while writing field `{field}`"),
        }
    }
}

impl std::error::Error for BifBinaryError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<std::io::Error> for BifBinaryError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

/// Reads a BIF archive from a reader.
///
/// The stream is consumed from its current position.
pub fn read_bif<R: Read>(reader: &mut R) -> Result<Bif, BifBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_bif_from_bytes(&bytes)
}

/// Reads a BIF archive from bytes.
pub fn read_bif_from_bytes(bytes: &[u8]) -> Result<Bif, BifBinaryError> {
    if bytes.len() < FILE_HEADER_SIZE {
        return Err(BifBinaryError::InvalidHeader(
            "file smaller than BIF header".into(),
        ));
    }

    let magic = read_fourcc(bytes, 0)?;
    if magic == BZF_MAGIC {
        // TODO(kotor-formats/bif): Implement BZF decode parity (LZMA payload handling)
        // and add fixture-driven read/write differential coverage.
        return Err(BifBinaryError::UnsupportedCompressedVariant);
    }
    binary::expect_fourcc(magic, BIF_MAGIC).map_err(BifBinaryError::InvalidMagic)?;

    let version = read_fourcc(bytes, 4)?;
    binary::expect_any_fourcc(version, &[BIF_VERSION_V10, BIF_VERSION_V11])
        .map_err(BifBinaryError::InvalidVersion)?;

    let variable_count = to_usize(read_u32(bytes, 8)?, "variable_count")?;
    let fixed_count = read_u32(bytes, 12)?;
    if fixed_count != 0 {
        // TODO(kotor-formats/bif): Support fixed-resource table entries when
        // fixture-backed layout details are validated.
        return Err(BifBinaryError::UnsupportedFixedResources(fixed_count));
    }

    let variable_table_offset = to_usize(read_u32(bytes, 16)?, "variable_table_offset")?;
    let variable_table_size = variable_count
        .checked_mul(VARIABLE_ENTRY_SIZE)
        .ok_or_else(|| BifBinaryError::InvalidHeader("variable table size overflow".into()))?;
    check_header_slice_in_bounds(
        bytes,
        variable_table_offset,
        variable_table_size,
        "variable resource table",
    )?;

    let mut resource_entries = Vec::with_capacity(variable_count);
    for resource_index in 0..variable_count {
        let base = variable_table_offset + resource_index * VARIABLE_ENTRY_SIZE;
        let resource_id = read_u32(bytes, base)?;
        let data_offset = to_usize(read_u32(bytes, base + 4)?, "resource_data_offset")?;
        let data_size = to_usize(read_u32(bytes, base + 8)?, "resource_data_size")?;
        let resource_type_u32 = read_u32(bytes, base + 12)?;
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
        ));
    }

    let mut resources = Vec::with_capacity(variable_count);
    for (resource_index, (resource_id, resource_type, data_offset, data_size)) in
        resource_entries.into_iter().enumerate()
    {
        check_data_slice_in_bounds(
            bytes,
            data_offset,
            data_size,
            &format!("resource data[{resource_index}]"),
        )?;

        let data = bytes
            .get(data_offset..data_offset + data_size)
            .ok_or_else(|| {
                BifBinaryError::InvalidData(format!(
                    "resource data slice missing for index {resource_index}"
                ))
            })?
            .to_vec();

        resources.push(BifResource {
            resource_id: ResourceId::from_raw(resource_id),
            resource_type,
            data,
        });
    }

    Ok(Bif { resources })
}

/// Writes a BIF archive to a writer.
pub fn write_bif<W: Write>(writer: &mut W, bif: &Bif) -> Result<(), BifBinaryError> {
    let variable_count = u32::try_from(bif.resources.len())
        .map_err(|_| BifBinaryError::ValueOverflow("variable_count"))?;
    let variable_table_offset = u32::try_from(FILE_HEADER_SIZE)
        .map_err(|_| BifBinaryError::ValueOverflow("variable_table_offset"))?;

    let variable_table_size = bif
        .resources
        .len()
        .checked_mul(VARIABLE_ENTRY_SIZE)
        .ok_or(BifBinaryError::ValueOverflow("variable_table_size"))?;

    let mut resource_offsets = Vec::with_capacity(bif.resources.len());
    let mut next_data_offset = FILE_HEADER_SIZE
        .checked_add(variable_table_size)
        .ok_or(BifBinaryError::ValueOverflow("data_offset"))?;

    for resource in &bif.resources {
        next_data_offset = align_to_four(next_data_offset)
            .ok_or(BifBinaryError::ValueOverflow("data_offset_alignment"))?;
        resource_offsets.push(next_data_offset);
        next_data_offset = next_data_offset
            .checked_add(resource.data.len())
            .ok_or(BifBinaryError::ValueOverflow("data_offset"))?;
    }

    writer.write_all(&BIF_MAGIC)?;
    writer.write_all(&BIF_VERSION_V10)?;
    write_u32(writer, variable_count)?;
    write_u32(writer, 0)?; // fixed_count
    write_u32(writer, variable_table_offset)?;

    for (resource, data_offset) in bif.resources.iter().zip(resource_offsets.iter()) {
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

    let mut written_offset = FILE_HEADER_SIZE
        .checked_add(variable_table_size)
        .ok_or(BifBinaryError::ValueOverflow("written_offset"))?;
    for (resource, target_offset) in bif.resources.iter().zip(resource_offsets.iter()) {
        if written_offset < *target_offset {
            let pad_len = target_offset
                .checked_sub(written_offset)
                .ok_or(BifBinaryError::ValueOverflow("padding"))?;
            writer.write_all(&vec![0_u8; pad_len])?;
            written_offset = *target_offset;
        }

        writer.write_all(&resource.data)?;
        written_offset = written_offset
            .checked_add(resource.data.len())
            .ok_or(BifBinaryError::ValueOverflow("written_offset"))?;
    }

    Ok(())
}

/// Serializes a BIF archive to bytes.
pub fn write_bif_to_vec(bif: &Bif) -> Result<Vec<u8>, BifBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_bif(&mut cursor, bif)?;
    Ok(cursor.into_inner())
}

fn align_to_four(value: usize) -> Option<usize> {
    let padding = (4 - (value % 4)) % 4;
    value.checked_add(padding)
}

fn check_header_slice_in_bounds(
    bytes: &[u8],
    offset: usize,
    size: usize,
    label: &str,
) -> Result<(), BifBinaryError> {
    binary::check_slice_in_bounds(bytes, offset, size, label).map_err(layout_to_header_error)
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

fn to_usize(value: u32, field: &'static str) -> Result<usize, BifBinaryError> {
    binary::checked_to_usize(value, field).map_err(layout_to_header_error)
}

fn read_fourcc(bytes: &[u8], offset: usize) -> Result<[u8; 4], BifBinaryError> {
    binary::read_fourcc(bytes, offset).map_err(layout_to_header_error)
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, BifBinaryError> {
    binary::read_u32(bytes, offset).map_err(layout_to_header_error)
}

fn layout_to_header_error(error: binary::BinaryLayoutError) -> BifBinaryError {
    BifBinaryError::InvalidHeader(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PYKOTOR_K1_PLAYER_BIF: &[u8] =
        include_bytes!("../../PyKotor/Libraries/PyKotor/tests/test_files/k1_player.bif");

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
    fn rejects_bzf_variant_for_now() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(&BZF_MAGIC);
        bytes[4..8].copy_from_slice(&BIF_VERSION_V10);

        let err = read_bif_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, BifBinaryError::UnsupportedCompressedVariant));
    }

    #[test]
    fn rejects_fixed_resources() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(&BIF_MAGIC);
        bytes[4..8].copy_from_slice(&BIF_VERSION_V10);
        bytes[12..16].copy_from_slice(&1_u32.to_le_bytes());
        bytes[16..20].copy_from_slice(&(FILE_HEADER_SIZE as u32).to_le_bytes());

        let err = read_bif_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, BifBinaryError::UnsupportedFixedResources(1)));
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
