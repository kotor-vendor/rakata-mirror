//! RIM binary reader.

use std::io::Read;

use rakata_core::{decode_text_strict, ResRef};

use crate::binary;

use super::{
    Rim, RimBinaryError, RimReadMode, RimReadOptions, RimResource, FILE_HEADER_SIZE,
    KEY_ENTRY_SIZE, RIM_MAGIC, RIM_TEXT_ENCODING, RIM_VERSION_V10,
};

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
        let resref_str =
            decode_text_strict(&raw_resref[..end], RIM_TEXT_ENCODING).map_err(|source| {
                RimBinaryError::TextDecoding {
                    context: format!("keys[{key_index}].resref"),
                    source,
                }
            })?;
        let resref = ResRef::new(&resref_str).map_err(|source| RimBinaryError::InvalidResRef {
            context: format!("keys[{key_index}].resref"),
            source,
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
            resource_type: rakata_core::ResourceTypeCode::from_raw_id(resource_type_id),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rim::write_rim_to_vec;

    const TEST_RIM: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.rim"
    ));
    const CAPSULE_RIM: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/capsule.rim"
    ));
    const CORRUPTED_RIM: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test_corrupted.rim"
    ));

    #[test]
    fn parses_rim_fixture() {
        let rim = read_rim_from_bytes(TEST_RIM).expect("fixture should parse");
        assert_eq!(rim.resources.len(), 3);
        assert_eq!(
            rim.resource(
                &ResRef::new("1").unwrap(),
                rakata_core::ResourceTypeCode::from_raw_id(10)
            ),
            Some(b"abc".as_slice())
        );
        assert_eq!(
            rim.resource(
                &ResRef::new("2").unwrap(),
                rakata_core::ResourceTypeCode::from_raw_id(10)
            ),
            Some(b"def".as_slice())
        );
        assert_eq!(
            rim.resource(
                &ResRef::new("3").unwrap(),
                rakata_core::ResourceTypeCode::from_raw_id(10)
            ),
            Some(b"ghi".as_slice())
        );
    }

    #[test]
    fn parses_capsule_rim_fixture() {
        let rim = read_rim_from_bytes(CAPSULE_RIM).expect("fixture should parse");
        assert_eq!(rim.resources.len(), 3);
        assert_eq!(rim.resources[0].resref, "m13aa");
        assert!(!rim.resources[0].data.is_empty());
    }

    #[test]
    fn roundtrip_synthetic_rim() {
        let mut rim = Rim::new();
        rim.push_resource(
            ResRef::new("alpha").unwrap(),
            rakata_core::ResourceTypeCode::from_raw_id(2017),
            b"abc".to_vec(),
        );
        rim.push_resource(
            ResRef::new("beta").unwrap(),
            rakata_core::ResourceTypeCode::from_raw_id(2018),
            b"defghi".to_vec(),
        );

        let bytes = write_rim_to_vec(&rim).expect("write should succeed");
        let parsed = read_rim_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed, rim);
    }

    #[test]
    fn roundtrip_preserves_unknown_resource_type_ids() {
        let mut rim = Rim::new();
        rim.push_resource(
            ResRef::new("mystery").unwrap(),
            rakata_core::ResourceTypeCode::from_raw_id(42424),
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
        let parsed = read_rim_from_bytes(TEST_RIM).expect("fixture should parse");
        let bytes = write_rim_to_vec(&parsed).expect("write should succeed");
        let reparsed = read_rim_from_bytes(&bytes).expect("re-read should succeed");
        assert_eq!(reparsed, parsed);
    }

    #[test]
    fn writer_is_deterministic_for_parsed_fixture() {
        let parsed = read_rim_from_bytes(TEST_RIM).expect("fixture should parse");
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
        let mut bytes = TEST_RIM.to_vec();
        bytes[16..20].copy_from_slice(&0_u32.to_le_bytes());

        let rim = read_rim_from_bytes_with_options(
            &bytes,
            RimReadOptions {
                input: RimReadMode::CanonicalK1,
            },
        )
        .expect("canonical mode should parse with fallback offsets");
        assert_eq!(rim.resources.len(), 3);
        assert_eq!(
            rim.resource(
                &ResRef::new("1").unwrap(),
                rakata_core::ResourceTypeCode::from_raw_id(10)
            ),
            Some(b"abc".as_slice())
        );
    }

    #[test]
    fn strict_mode_rejects_zero_keys_offset() {
        let mut bytes = TEST_RIM.to_vec();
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
        let err = read_rim_from_bytes(CORRUPTED_RIM).expect_err("must fail");
        assert!(matches!(
            err,
            RimBinaryError::InvalidHeader(_) | RimBinaryError::InvalidData(_)
        ));
    }

    #[test]
    fn resref_validation_rejects_long_names() {
        // ResRef validation happens at construction time, not write time
        let result = ResRef::new("this_name_is_too_long");
        assert!(result.is_err());
    }

    #[test]
    fn reserved_fields_survive_roundtrip() {
        let mut rim = Rim::new();
        rim.reserved_0x08 = 0xDEADBEEF;
        rim.reserved_0x14 = 0x12345678;
        rim.reserved_0x18[0] = 0xAB;
        rim.reserved_0x18[47] = 0xCD;
        rim.reserved_0x18[95] = 0xEF;
        rim.push_resource(
            ResRef::new("a").unwrap(),
            rakata_core::ResourceTypeCode::from_raw_id(10),
            b"test".to_vec(),
        );

        let bytes = write_rim_to_vec(&rim).expect("write should succeed");
        let parsed = read_rim_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed.reserved_0x08, 0xDEADBEEF);
        assert_eq!(parsed.reserved_0x14, 0x12345678);
        assert_eq!(parsed.reserved_0x18[0], 0xAB);
        assert_eq!(parsed.reserved_0x18[47], 0xCD);
        assert_eq!(parsed.reserved_0x18[95], 0xEF);
    }
}
