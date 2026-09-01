//! RIM binary reader.

use std::io::Read;

use crate::binary;

use super::layout::{self, RimHeader};
use super::{Rim, RimBinaryError, RimReadOptions, RimResource};

/// Reads a RIM archive from a reader.
///
/// The stream is consumed from its current position.
///
/// # Errors
///
/// The same as [`read_rim_with_options`] under
/// [`RimReadMode::CanonicalK1`](crate::rim::RimReadMode::CanonicalK1), which
/// tolerates a zero `keys_offset` by falling back to the 120-byte header size
/// some files rely on.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_rim<R: Read>(reader: &mut R) -> Result<Rim, RimBinaryError> {
    read_rim_with_options(reader, RimReadOptions::default())
}

/// Reads a RIM archive from a reader with explicit read options.
///
/// # Errors
///
/// [`RimBinaryError::Io`] when the stream will not read to end, and whatever
/// [`read_rim_from_bytes_with_options`] reports for the bytes it collected.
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
///
/// # Errors
///
/// The same as [`read_rim_from_bytes_with_options`] under
/// [`RimReadMode::CanonicalK1`](crate::rim::RimReadMode::CanonicalK1).
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_rim_from_bytes(bytes: &[u8]) -> Result<Rim, RimBinaryError> {
    read_rim_from_bytes_with_options(bytes, RimReadOptions::default())
}

/// Reads a RIM archive from bytes with explicit read options.
///
/// # Errors
///
/// [`RimBinaryError::InvalidMagic`] when the signature is not `RIM `, and
/// [`RimBinaryError::InvalidVersion`] for an unsupported version.
///
/// [`RimBinaryError::InvalidHeader`] when the header is truncated or the key
/// table it declares runs past the end of `bytes`. A zero `keys_offset` is one
/// of these under
/// [`StrictExplicitOffsets`](crate::rim::RimReadMode::StrictExplicitOffsets)
/// and not under `CanonicalK1`, so the mode decides whether an
/// implicit-layout file reads.
///
/// [`RimBinaryError::InvalidData`] when a key's declared data range escapes
/// the archive, [`RimBinaryError::InvalidResRef`] for an entry name that is
/// not a valid resref, and [`RimBinaryError::TextDecoding`] for a name that is
/// not valid text in the archive's encoding.
///
/// Payload bytes are not validated, so an entry whose contents are not the
/// format its type claims reads without complaint.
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
    let header = RimHeader::parse(bytes, options)?;
    let keys_table_size = header.keys_table_size()?;
    binary::check_slice_in_bounds(bytes, header.keys_offset, keys_table_size, "keys table")?;
    let keys_table = bytes
        .get(header.keys_offset..header.keys_offset + keys_table_size)
        .ok_or_else(|| RimBinaryError::InvalidData("keys table is missing".into()))?;

    let mut resources = Vec::with_capacity(header.entry_count);
    for key_index in 0..header.entry_count {
        let key = layout::parse_key_entry(keys_table, key_index)?;
        binary::check_slice_in_bounds(
            bytes,
            key.data_offset,
            key.data_size,
            &format!("resource data[{key_index}]"),
        )?;
        let data = bytes
            .get(key.data_offset..(key.data_offset + key.data_size))
            .ok_or_else(|| {
                RimBinaryError::InvalidData(format!(
                    "resource data slice missing for keys[{key_index}]"
                ))
            })?
            .to_vec();
        resources.push(RimResource {
            resref: key.resref,
            resource_type: key.resource_type,
            data,
        });
    }

    let rim = Rim {
        reserved_0x08: header.reserved_0x08,
        reserved_0x14: header.reserved_0x14,
        reserved_0x18: header.reserved_0x18,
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
    use crate::rim::{write_rim_to_vec, RimReadMode, FILE_HEADER_SIZE, RIM_MAGIC, RIM_VERSION_V10};
    use rakata_core::ResRef;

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
