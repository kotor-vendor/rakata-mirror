//! KEY binary reader.

use std::io::Read;

use rakata_core::{decode_text_strict, ResRef, ResourceId, ResourceTypeCode};

use super::{
    binary, Key, KeyBifEntry, KeyBinaryError, KeyReadMode, KeyReadOptions, KeyResourceEntry,
    FILE_ENTRY_SIZE, FILE_HEADER_SIZE, KEY_ENTRY_SIZE, KEY_MAGIC, KEY_TEXT_ENCODING,
    KEY_VERSION_V10, KEY_VERSION_V11,
};

/// Reads a KEY index from a reader.
///
/// The stream is consumed from its current position.
///
/// # Errors
///
/// The same as [`read_key_with_options`] under
/// [`KeyReadMode::CanonicalK1`](crate::key::KeyReadMode::CanonicalK1), which
/// takes `V1  ` alone.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_key<R: Read>(reader: &mut R) -> Result<Key, KeyBinaryError> {
    read_key_with_options(reader, KeyReadOptions::default())
}

/// Reads a KEY index from a reader with explicit options.
///
/// # Errors
///
/// [`KeyBinaryError::Io`] when the stream will not read to end, and whatever
/// [`read_key_from_bytes_with_options`] reports for the bytes it collected.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_key_with_options<R: Read>(
    reader: &mut R,
    options: KeyReadOptions,
) -> Result<Key, KeyBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    crate::trace_debug!(bytes_len = bytes.len(), "read key bytes from reader");
    read_key_from_bytes_with_options(&bytes, options)
}

/// Reads a KEY index from bytes.
///
/// # Errors
///
/// The same as [`read_key_from_bytes_with_options`] under
/// [`KeyReadMode::CanonicalK1`](crate::key::KeyReadMode::CanonicalK1).
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_key_from_bytes(bytes: &[u8]) -> Result<Key, KeyBinaryError> {
    read_key_from_bytes_with_options(bytes, KeyReadOptions::default())
}

/// Reads a KEY index from bytes with explicit options.
///
/// # Errors
///
/// [`KeyBinaryError::InvalidMagic`] when the signature is not `KEY `, and
/// [`KeyBinaryError::InvalidVersion`] for a version `options.input` does not
/// accept: `CanonicalK1` takes `V1  ` alone, where
/// [`CompatibilityAurora`](crate::key::KeyReadMode::CompatibilityAurora) also
/// takes `V1.1`.
///
/// [`KeyBinaryError::InvalidHeader`] when the header is truncated, either
/// table's size overflows, or a table or a BIF filename runs past the end of
/// `bytes`. [`KeyBinaryError::TextDecoding`] for a BIF filename that is not
/// valid text in the KEY's encoding.
///
/// The BIFs a KEY names are not opened, so a KEY pointing at files that are
/// not on disk reads without complaint. That failure arrives at first lookup
/// instead.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_key_from_bytes_with_options(
    bytes: &[u8],
    options: KeyReadOptions,
) -> Result<Key, KeyBinaryError> {
    if bytes.len() < FILE_HEADER_SIZE {
        return Err(KeyBinaryError::InvalidHeader(
            "file smaller than KEY header".into(),
        ));
    }

    let magic = binary::read_fourcc(bytes, 0)?;
    binary::expect_fourcc(magic, KEY_MAGIC).map_err(KeyBinaryError::InvalidMagic)?;

    let version = binary::read_fourcc(bytes, 4)?;
    match options.input {
        KeyReadMode::CanonicalK1 => binary::expect_fourcc(version, KEY_VERSION_V10)
            .map_err(KeyBinaryError::InvalidVersion)?,
        KeyReadMode::CompatibilityAurora => {
            binary::expect_any_fourcc(version, &[KEY_VERSION_V10, KEY_VERSION_V11])
                .map_err(KeyBinaryError::InvalidVersion)?
        }
    }

    let bif_count = binary::checked_to_usize(binary::read_u32(bytes, 8)?, "bif_count")?;
    let key_count = binary::checked_to_usize(binary::read_u32(bytes, 12)?, "key_count")?;
    let file_table_offset =
        binary::checked_to_usize(binary::read_u32(bytes, 16)?, "file_table_offset")?;
    let key_table_offset =
        binary::checked_to_usize(binary::read_u32(bytes, 20)?, "key_table_offset")?;
    let build_year = binary::read_u32(bytes, 24)?;
    let build_day = binary::read_u32(bytes, 28)?;
    let mut reserved = [0u8; 32];
    if let Some(slice) = bytes.get(32..64) {
        reserved.copy_from_slice(slice);
    }

    let file_table_size = bif_count
        .checked_mul(FILE_ENTRY_SIZE)
        .ok_or_else(|| KeyBinaryError::InvalidHeader("file table size overflow".into()))?;
    binary::check_slice_in_bounds(bytes, file_table_offset, file_table_size, "file table")?;

    let mut bif_entries = Vec::with_capacity(bif_count);
    for bif_index in 0..bif_count {
        let base = file_table_offset + bif_index * FILE_ENTRY_SIZE;
        let file_size = binary::read_u32(bytes, base)?;
        let filename_offset =
            binary::checked_to_usize(binary::read_u32(bytes, base + 4)?, "filename_offset")?;
        let filename_size = usize::from(binary::read_u16(bytes, base + 8)?);
        let drives = binary::read_u16(bytes, base + 10)?;

        binary::check_slice_in_bounds(
            bytes,
            filename_offset,
            filename_size,
            &format!("filename[{bif_index}]"),
        )?;

        let raw_filename = bytes
            .get(filename_offset..filename_offset + filename_size)
            .ok_or_else(|| {
                KeyBinaryError::InvalidHeader(format!(
                    "filename bytes missing for entry {bif_index}"
                ))
            })?;
        let filename_end = raw_filename
            .iter()
            .rposition(|byte| *byte != 0)
            .map_or(0, |pos| pos + 1);
        let filename = decode_text_strict(&raw_filename[..filename_end], KEY_TEXT_ENCODING)
            .map_err(|source| KeyBinaryError::TextDecoding {
                context: format!("bif_entries[{bif_index}].filename"),
                source,
            })?;

        bif_entries.push(KeyBifEntry {
            filename,
            file_size,
            drives,
        });
    }

    let key_table_size = key_count
        .checked_mul(KEY_ENTRY_SIZE)
        .ok_or_else(|| KeyBinaryError::InvalidHeader("key table size overflow".into()))?;
    binary::check_slice_in_bounds(bytes, key_table_offset, key_table_size, "key table")?;

    let mut resources = Vec::with_capacity(key_count);
    for key_index in 0..key_count {
        let base = key_table_offset + key_index * KEY_ENTRY_SIZE;
        let raw_resref = bytes
            .get(base..base + 16)
            .ok_or_else(|| KeyBinaryError::InvalidData("resref bytes missing".into()))?;
        let resref_end = raw_resref.iter().position(|byte| *byte == 0).unwrap_or(16);
        let resref_str =
            decode_text_strict(&raw_resref[..resref_end], KEY_TEXT_ENCODING).map_err(|source| {
                KeyBinaryError::TextDecoding {
                    context: format!("resources[{key_index}].resref"),
                    source,
                }
            })?;
        let resref = ResRef::new(&resref_str).map_err(|source| KeyBinaryError::InvalidResRef {
            context: format!("resources[{key_index}].resref"),
            source,
        })?;
        let resource_type = ResourceTypeCode::from_raw_id(binary::read_u16(bytes, base + 16)?);
        let resource_id = ResourceId::from_raw(binary::read_u32(bytes, base + 18)?);

        resources.push(KeyResourceEntry {
            resref,
            resource_type,
            resource_id,
        });
    }

    let key = Key {
        build_year,
        build_day,
        bif_entries,
        resources,
        reserved,
    };
    crate::trace_debug!(
        bif_count = key.bif_entries.len(),
        resource_count = key.resources.len(),
        "parsed key from bytes"
    );
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key::{pack_resource_id, write_key_to_vec, KeyReadMode};
    use rakata_core::ResourceId;

    #[test]
    fn roundtrip_synthetic_key() {
        let mut key = Key::new();
        key.build_year = 123;
        key.build_day = 45;
        key.push_bif_entry("data/models.bif", 111_222, 1);
        key.push_bif_entry("data/textures.bif", 333_444, 1);
        key.push_resource(
            ResRef::new("m13aa").unwrap(),
            ResourceTypeCode::from_raw_id(2014),
            pack_resource_id(0, 1).expect("pack id").into(),
        );
        key.push_resource(
            ResRef::new("m13ab").unwrap(),
            ResourceTypeCode::from_raw_id(2016),
            pack_resource_id(0, 2).expect("pack id").into(),
        );
        key.push_resource(
            ResRef::new("lbl_map").unwrap(),
            ResourceTypeCode::from_raw_id(2017),
            pack_resource_id(1, 7).expect("pack id").into(),
        );

        let bytes = write_key_to_vec(&key).expect("write should succeed");
        let parsed = read_key_from_bytes(&bytes).expect("read should succeed");

        assert_eq!(parsed, key);
    }

    #[test]
    fn writer_is_deterministic_for_synthetic_key() {
        let mut key = Key::new();
        key.build_year = 123;
        key.build_day = 45;
        key.push_bif_entry("data/models.bif", 111_222, 1);
        key.push_bif_entry("data/textures.bif", 333_444, 1);
        key.push_resource(
            ResRef::new("m13aa").unwrap(),
            ResourceTypeCode::from_raw_id(2014),
            pack_resource_id(0, 1).expect("pack id").into(),
        );
        key.push_resource(
            ResRef::new("m13ab").unwrap(),
            ResourceTypeCode::from_raw_id(2016),
            pack_resource_id(0, 2).expect("pack id").into(),
        );
        key.push_resource(
            ResRef::new("lbl_map").unwrap(),
            ResourceTypeCode::from_raw_id(2017),
            pack_resource_id(1, 7).expect("pack id").into(),
        );

        let first = write_key_to_vec(&key).expect("first write should succeed");
        let second = write_key_to_vec(&key).expect("second write should succeed");
        assert_eq!(first, second, "canonical KEY writer output drifted");
    }

    #[test]
    fn roundtrip_preserves_unknown_resource_type_ids() {
        let mut key = Key::new();
        key.push_bif_entry("data/custom.bif", 42, 0);
        key.push_resource(
            ResRef::new("mystery").unwrap(),
            ResourceTypeCode::from_raw_id(42424),
            pack_resource_id(0, 5).expect("pack id").into(),
        );

        let bytes = write_key_to_vec(&key).expect("write should succeed");
        let parsed = read_key_from_bytes(&bytes).expect("read should succeed");

        assert_eq!(parsed.resources.len(), 1);
        assert_eq!(parsed.resources[0].resource_type.raw_id(), 42424);
        assert_eq!(parsed.resources[0].resource_type.known_type(), None);
    }

    #[test]
    fn resource_id_helpers_work() {
        let entry = KeyResourceEntry::from_indices(
            ResRef::new("alpha").expect("valid resref"),
            ResourceTypeCode::from_raw_id(2017),
            0xabc,
            0x54321,
        )
        .expect("indices should fit");

        assert_eq!(entry.bif_index(), 0xabc);
        assert_eq!(entry.resource_index(), 0x54321);
    }

    #[test]
    fn rejects_invalid_resource_id_parts() {
        let err = pack_resource_id(0x1000, 0).expect_err("must fail");
        assert!(matches!(err, KeyBinaryError::InvalidResourceIdParts { .. }));

        let err = pack_resource_id(0, 0x10_0000).expect_err("must fail");
        assert!(matches!(err, KeyBinaryError::InvalidResourceIdParts { .. }));
    }

    #[test]
    fn compatibility_reader_accepts_v11_key_version() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(&KEY_MAGIC);
        bytes[4..8].copy_from_slice(&KEY_VERSION_V11);
        bytes[16..20].copy_from_slice(
            &u32::try_from(FILE_HEADER_SIZE)
                .expect("FILE_HEADER_SIZE fits in u32")
                .to_le_bytes(),
        );
        bytes[20..24].copy_from_slice(
            &u32::try_from(FILE_HEADER_SIZE)
                .expect("FILE_HEADER_SIZE fits in u32")
                .to_le_bytes(),
        );

        let key = read_key_from_bytes_with_options(
            &bytes,
            KeyReadOptions {
                input: KeyReadMode::CompatibilityAurora,
            },
        )
        .expect("v1.1 should parse");
        assert_eq!(key.bif_entries.len(), 0);
        assert_eq!(key.resources.len(), 0);
    }

    #[test]
    fn canonical_reader_rejects_v11_key_version() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(&KEY_MAGIC);
        bytes[4..8].copy_from_slice(&KEY_VERSION_V11);
        bytes[16..20].copy_from_slice(
            &u32::try_from(FILE_HEADER_SIZE)
                .expect("FILE_HEADER_SIZE fits in u32")
                .to_le_bytes(),
        );
        bytes[20..24].copy_from_slice(
            &u32::try_from(FILE_HEADER_SIZE)
                .expect("FILE_HEADER_SIZE fits in u32")
                .to_le_bytes(),
        );

        let err = read_key_from_bytes(&bytes).expect_err("canonical mode must fail");
        assert!(matches!(err, KeyBinaryError::InvalidVersion(_)));
    }

    #[test]
    fn rejects_invalid_magic() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(b"NOPE");
        bytes[4..8].copy_from_slice(&KEY_VERSION_V10);
        let err = read_key_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, KeyBinaryError::InvalidMagic(_)));
    }

    #[test]
    fn rejects_invalid_version() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(&KEY_MAGIC);
        bytes[4..8].copy_from_slice(b"V9.9");
        let err = read_key_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, KeyBinaryError::InvalidVersion(_)));
    }

    #[test]
    fn rejects_truncated_header() {
        let bytes = vec![0_u8; FILE_HEADER_SIZE - 1];
        let err = read_key_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, KeyBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn rejects_out_of_bounds_filename_offset() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE + FILE_ENTRY_SIZE];
        bytes[0..4].copy_from_slice(&KEY_MAGIC);
        bytes[4..8].copy_from_slice(&KEY_VERSION_V10);
        bytes[8..12].copy_from_slice(&1_u32.to_le_bytes());
        bytes[16..20].copy_from_slice(
            &u32::try_from(FILE_HEADER_SIZE)
                .expect("FILE_HEADER_SIZE fits in u32")
                .to_le_bytes(),
        );
        bytes[20..24].copy_from_slice(
            &u32::try_from(FILE_HEADER_SIZE + FILE_ENTRY_SIZE)
                .expect("header + entry size fits in u32")
                .to_le_bytes(),
        );

        // File entry 0.
        let base = FILE_HEADER_SIZE;
        bytes[base + 4..base + 8].copy_from_slice(&999_u32.to_le_bytes());
        bytes[base + 8..base + 10].copy_from_slice(&10_u16.to_le_bytes());

        let err = read_key_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, KeyBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn resref_validation_rejects_long_names() {
        // ResRef validation happens at construction time, not write time
        let result = ResRef::new("resref_is_way_too_long");
        assert!(result.is_err());
    }

    #[test]
    fn resource_lookup_by_packed_id_accepts_raw_and_typed_values() {
        let mut key = Key::new();
        let packed = ResourceId::from_parts(2, 7).expect("valid packed id");
        key.push_resource(
            ResRef::new("alpha").unwrap(),
            ResourceTypeCode::from_raw_id(2017),
            packed,
        );

        assert!(key.resource_by_id(packed).is_some());
        assert!(key
            .resource_by_id(rakata_core::ResourceId::from_raw(packed.raw()))
            .is_some());
    }

    #[test]
    fn pack_resource_id_accepts_boundary_values() {
        let packed = pack_resource_id(0x0fff, 0x0f_ffff).expect("max parts should pack");
        let resource_id = ResourceId::from_raw(packed);

        assert_eq!(resource_id.bif_index(), 0x0fff);
        assert_eq!(resource_id.resource_index(), 0x0f_ffff);
    }

    #[test]
    fn duplicate_key_entries_keep_order_and_first_lookup() {
        let mut key = Key::new();
        key.push_bif_entry("data/test.bif", 10, 0);
        let first_id = ResourceId::from_parts(0, 1).expect("valid id");
        let second_id = ResourceId::from_parts(0, 2).expect("valid id");
        key.push_resource(
            ResRef::new("dup_res").unwrap(),
            ResourceTypeCode::from_raw_id(2017),
            first_id,
        );
        key.push_resource(
            ResRef::new("dup_res").unwrap(),
            ResourceTypeCode::from_raw_id(2017),
            second_id,
        );

        let bytes = write_key_to_vec(&key).expect("write should succeed");
        let parsed = read_key_from_bytes(&bytes).expect("read should succeed");

        assert_eq!(parsed.resources.len(), 2);
        assert_eq!(parsed.resources[0].resource_id, first_id);
        assert_eq!(parsed.resources[1].resource_id, second_id);
        assert_eq!(
            parsed
                .resource(
                    &ResRef::new("dup_res").unwrap(),
                    ResourceTypeCode::from_raw_id(2017)
                )
                .expect("duplicate key should resolve"),
            &parsed.resources[0]
        );
    }

    #[test]
    fn reserved_bytes_survive_roundtrip() {
        let mut key = Key::new();
        key.reserved[0] = 0xAB;
        key.reserved[15] = 0xCD;
        key.reserved[31] = 0xEF;

        let bytes = write_key_to_vec(&key).expect("write should succeed");
        let parsed = read_key_from_bytes(&bytes).expect("read should succeed");

        assert_eq!(parsed.reserved[0], 0xAB);
        assert_eq!(parsed.reserved[15], 0xCD);
        assert_eq!(parsed.reserved[31], 0xEF);
    }
}
