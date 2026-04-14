//! BIF binary reader.

use std::io::Read;

#[cfg(feature = "bzf")]
use std::io::Cursor;

#[cfg(feature = "bzf")]
use lzma_rust2::{LzmaOptions, LzmaReader};
use rakata_core::{ResourceId, ResourceTypeCode};

use super::{
    binary, Bif, BifBinaryError, BifContainer, BifReadMode, BifReadOptions, BifResource,
    BifResourceStorage, BIF_MAGIC, BIF_VERSION_V10, BIF_VERSION_V11, BZF_MAGIC, FILE_HEADER_SIZE,
    FIXED_ENTRY_SIZE, VARIABLE_ENTRY_SIZE,
};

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
        let data_offset = binary::checked_to_usize(data_offset_u32, "resource_data_offset")?;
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
            let data_offset =
                binary::checked_to_usize(data_offset_u32, "fixed_resource_data_offset")?;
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
    for (
        resource_index,
        (resource_id, resource_type, data_offset, data_size, storage, data_offset_u32),
    ) in resource_entries.into_iter().enumerate()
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
        u64::try_from(expected_size).expect("expected_size fits in u64"),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bif::{write_bif_to_vec, BifReadMode};
    use rakata_core::ResourceId;

    const K1_PLAYER_BIF: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/k1_player.bif"
    ));

    #[test]
    fn parses_bif_fixture() {
        let bif = read_bif_from_bytes(K1_PLAYER_BIF).expect("fixture should parse");
        assert_eq!(bif.resources.len(), 3);

        let first = &bif.resources[0];
        assert_eq!(first.resource_id, ResourceId::from_raw(0x0140_0000));
        assert_eq!(first.resource_type.raw_id(), 2002);

        let second = &bif.resources[1];
        assert_eq!(second.resource_id, ResourceId::from_raw(0x0140_0001));
        assert_eq!(second.resource_type.raw_id(), 3008);
    }

    #[test]
    fn roundtrip_synthetic_bif() {
        let mut bif = Bif::new();
        bif.push_resource(
            ResourceId::from_raw(0x0010_0000),
            ResourceTypeCode::from_raw_id(2017),
            b"abc".to_vec(),
        );
        bif.push_resource(
            ResourceId::from_raw(0x0010_0001),
            ResourceTypeCode::from_raw_id(2018),
            b"defghi".to_vec(),
        );

        let bytes = write_bif_to_vec(&bif).expect("write should succeed");
        let parsed = read_bif_from_bytes(&bytes).expect("read should succeed");

        assert_eq!(parsed, bif);
    }

    #[test]
    fn writer_is_deterministic_for_synthetic_bif() {
        let mut bif = Bif::new();
        bif.push_resource(
            ResourceId::from_raw(0x0010_0000),
            ResourceTypeCode::from_raw_id(2017),
            b"abc".to_vec(),
        );
        bif.push_resource(
            ResourceId::from_raw(0x0010_0001),
            ResourceTypeCode::from_raw_id(2018),
            b"defghi".to_vec(),
        );
        let first = write_bif_to_vec(&bif).expect("first write should succeed");
        let second = write_bif_to_vec(&bif).expect("second write should succeed");
        assert_eq!(first, second, "canonical BIF writer output drifted");
    }

    #[test]
    fn writer_aligns_payload_offsets_to_four_bytes() {
        let mut bif = Bif::new();
        bif.push_resource(
            ResourceId::from_raw(1),
            ResourceTypeCode::from_raw_id(10),
            vec![1, 2, 3],
        );
        bif.push_resource(
            ResourceId::from_raw(2),
            ResourceTypeCode::from_raw_id(10),
            vec![4, 5],
        );

        let bytes = write_bif_to_vec(&bif).expect("write should succeed");

        let first_offset = u32::from_le_bytes(bytes[24..28].try_into().expect("slice"));
        let second_offset = u32::from_le_bytes(bytes[40..44].try_into().expect("slice"));
        assert_eq!(first_offset, 52);
        assert_eq!(second_offset, 56);
    }

    #[test]
    fn roundtrip_preserves_unknown_resource_type_ids() {
        let mut bif = Bif::new();
        bif.push_resource(
            ResourceId::from_raw(7),
            ResourceTypeCode::from_raw_id(42424),
            vec![1, 2, 3, 4],
        );

        let bytes = write_bif_to_vec(&bif).expect("write should succeed");
        let parsed = read_bif_from_bytes(&bytes).expect("read should succeed");

        assert_eq!(parsed.resources.len(), 1);
        assert_eq!(parsed.resources[0].resource_type.raw_id(), 42424);
        assert_eq!(parsed.resources[0].resource_type.known_type(), None);
    }

    #[test]
    fn roundtrip_includes_fixed_resource_entries() {
        let mut bif = Bif::new();
        bif.push_resource(
            ResourceId::from_raw(0x0010_0000),
            ResourceTypeCode::from_raw_id(2017),
            b"abc".to_vec(),
        );
        bif.push_fixed_resource(
            ResourceId::from_raw(0x0010_4000),
            ResourceTypeCode::from_raw_id(2027),
            3,
            b"fixed".to_vec(),
        );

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
        bytes[16..20].copy_from_slice(
            &u32::try_from(FILE_HEADER_SIZE)
                .expect("FILE_HEADER_SIZE fits in u32")
                .to_le_bytes(),
        );

        let fixed_base = FILE_HEADER_SIZE;
        bytes[fixed_base..fixed_base + 4].copy_from_slice(&0x0010_4000_u32.to_le_bytes()); // id
        bytes[fixed_base + 4..fixed_base + 8].copy_from_slice(
            &u32::try_from(FILE_HEADER_SIZE + FIXED_ENTRY_SIZE)
                .expect("header + entry size fits in u32")
                .to_le_bytes(),
        ); // offset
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
            bif.resource_by_id(rakata_core::ResourceId::from_raw(0x0010_4000_u32)),
            Some([1, 2, 3, 4].as_slice())
        );
    }

    #[test]
    fn canonical_reader_accepts_fixed_resource_table_entries() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE + FIXED_ENTRY_SIZE];
        bytes[0..4].copy_from_slice(&BIF_MAGIC);
        bytes[4..8].copy_from_slice(&BIF_VERSION_V10);
        bytes[12..16].copy_from_slice(&1_u32.to_le_bytes()); // fixed_count
        bytes[16..20].copy_from_slice(
            &u32::try_from(FILE_HEADER_SIZE)
                .expect("FILE_HEADER_SIZE fits in u32")
                .to_le_bytes(),
        );

        let bif = read_bif_from_bytes(&bytes).expect("canonical mode should parse");
        assert_eq!(bif.resources.len(), 0);
    }

    #[test]
    fn canonical_reader_ignores_fixed_table_bounds_when_not_loading_fixed_entries() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(&BIF_MAGIC);
        bytes[4..8].copy_from_slice(&BIF_VERSION_V10);
        bytes[12..16].copy_from_slice(&1_u32.to_le_bytes()); // fixed_count
        bytes[16..20].copy_from_slice(
            &u32::try_from(FILE_HEADER_SIZE)
                .expect("FILE_HEADER_SIZE fits in u32")
                .to_le_bytes(),
        );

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
        bytes[16..20].copy_from_slice(
            &u32::try_from(FILE_HEADER_SIZE)
                .expect("FILE_HEADER_SIZE fits in u32")
                .to_le_bytes(),
        );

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
        bif.push_resource(
            ResourceId::from_raw(0x0010_0000),
            ResourceTypeCode::from_raw_id(2017),
            b"Hello World 1".to_vec(),
        );
        bif.push_resource(
            ResourceId::from_raw(0x0010_0001),
            ResourceTypeCode::from_raw_id(2017),
            b"Hello World 2".to_vec(),
        );
        bif.push_fixed_resource(
            ResourceId::from_raw(0x0010_4000),
            ResourceTypeCode::from_raw_id(2017),
            2,
            b"Hello Fixed".to_vec(),
        );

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
        bif.push_resource(
            ResourceId::from_raw(0x0010_0000),
            ResourceTypeCode::from_raw_id(2017),
            b"Hello World".to_vec(),
        );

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
        bytes[16..20].copy_from_slice(
            &u32::try_from(FILE_HEADER_SIZE)
                .expect("FILE_HEADER_SIZE fits in u32")
                .to_le_bytes(),
        );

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
        bif.push_resource(
            resource_id,
            ResourceTypeCode::from_raw_id(2017),
            b"abc".to_vec(),
        );

        assert_eq!(bif.resource_by_id(resource_id), Some(b"abc".as_slice()));
        assert_eq!(
            bif.resource_by_id(rakata_core::ResourceId::from_raw(resource_id.raw())),
            Some(b"abc".as_slice())
        );
    }
}
