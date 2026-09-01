//! ERF/MOD/HAK binary reader.

use std::io::{Cursor, Read};

use super::layout::{self, ErfHeader};
use super::{binary, Erf, ErfBinaryError, ErfFileType, ErfReadMode, ErfReadOptions, ErfResource};

/// Reads an ERF/MOD/HAK archive from a reader.
///
/// The stream is consumed from its current position.
///
/// # Errors
///
/// The same as [`read_erf_with_options`] under
/// [`ErfReadMode::CanonicalK1`](crate::erf::ErfReadMode::CanonicalK1), which
/// accepts `ERF `, `MOD ` and `HAK ` at `V1.0` and refuses `SAV `.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_erf<R: Read>(reader: &mut R) -> Result<Erf, ErfBinaryError> {
    read_erf_with_options(reader, ErfReadOptions::default())
}

/// Reads an ERF-family archive from a reader with explicit read options.
///
/// # Errors
///
/// [`ErfBinaryError::Io`] when the stream will not read to end, and whatever
/// [`read_erf_from_bytes_with_options`] reports for the bytes it collected.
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
///
/// # Errors
///
/// The same as [`read_erf_from_bytes_with_options`] under
/// [`ErfReadMode::CanonicalK1`](crate::erf::ErfReadMode::CanonicalK1).
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_erf_from_bytes(bytes: &[u8]) -> Result<Erf, ErfBinaryError> {
    read_erf_from_bytes_with_options(bytes, ErfReadOptions::default())
}

/// Reads an ERF-family archive from bytes with explicit read options.
///
/// # Errors
///
/// [`ErfBinaryError::InvalidMagic`] and [`ErfBinaryError::InvalidVersion`] for
/// a signature or version `options.input` does not accept. Which set that is
/// differs by mode, so the same archive can read under
/// [`CompatibilityAurora`](crate::erf::ErfReadMode::CompatibilityAurora) and
/// be refused under `CanonicalK1`.
///
/// [`ErfBinaryError::InvalidHeader`] when the header is truncated or a table
/// size it declares overflows, and [`ErfBinaryError::InvalidData`] when a
/// declared region is not there: the localized-string block, either table, a
/// key naming a resource id the resource table does not hold, or a resource
/// whose data slice runs past the end.
///
/// [`ErfBinaryError::InvalidResRef`] for an entry name that is not a valid
/// resref, and [`ErfBinaryError::TextDecoding`] for a localized string that is
/// not valid text in the archive's encoding.
///
/// Payload bytes are not validated. An entry whose contents are not the format
/// its type claims reads without complaint.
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
    let header = ErfHeader::parse(bytes, options)?;
    let entry_count = header.entry_count;

    let localized_strings = if header.language_count > 0 {
        binary::check_slice_in_bounds(
            bytes,
            header.localized_strings_offset,
            header.localized_string_size,
            "localized string block",
        )?;
        let block = bytes
            .get(
                header.localized_strings_offset
                    ..header.localized_strings_offset + header.localized_string_size,
            )
            .ok_or_else(|| {
                ErfBinaryError::InvalidData("localized string block is missing".into())
            })?;
        layout::parse_localized_strings(block, header.language_count)?
    } else {
        Vec::new()
    };

    let keys_table_size = header.keys_table_size()?;
    let resources_table_size = header.resources_table_size()?;
    binary::check_slice_in_bounds(bytes, header.keys_offset, keys_table_size, "keys table")?;
    binary::check_slice_in_bounds(
        bytes,
        header.resources_offset,
        resources_table_size,
        "resources table",
    )?;
    let keys_table = bytes
        .get(header.keys_offset..header.keys_offset + keys_table_size)
        .ok_or_else(|| ErfBinaryError::InvalidData("keys table is missing".into()))?;
    let resources_table = bytes
        .get(header.resources_offset..header.resources_offset + resources_table_size)
        .ok_or_else(|| ErfBinaryError::InvalidData("resources table is missing".into()))?;

    let keys = (0..entry_count)
        .map(|index| layout::parse_key_entry(keys_table, index))
        .collect::<Result<Vec<_>, _>>()?;

    let mut resources_meta = Vec::with_capacity(entry_count);
    for resource_index in 0..entry_count {
        let (data_offset, data_size) =
            layout::parse_resource_entry(resources_table, resource_index)?;
        binary::check_slice_in_bounds(
            bytes,
            data_offset,
            data_size,
            &format!("resource data[{resource_index}]"),
        )?;
        resources_meta.push((data_offset, data_size));
    }

    let mut resources = Vec::with_capacity(entry_count);
    for (key_index, key) in keys.into_iter().enumerate() {
        let (data_offset, data_size) = resources_meta.get(key.resource_id).ok_or_else(|| {
            ErfBinaryError::InvalidData(format!(
                "keys[{key_index}] references missing resource id {}",
                key.resource_id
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
            resref: key.resref,
            name_as_read: Some(key.raw_resref),
            resource_type: key.resource_type,
            data,
        });
    }

    let erf = Erf {
        file_type: header.file_type,
        build_year: header.build_year,
        build_day: header.build_day,
        description_strref: header.description_strref,
        reserved: header.reserved,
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
///
/// # Errors
///
/// Reads through
/// [`CompatibilityAurora`](crate::erf::ErfReadMode::CompatibilityAurora), so
/// everything [`read_erf_with_options`] reports under that mode, plus
/// [`ErfBinaryError::InvalidData`] for an archive that reads and carries an
/// `ERF ` or `HAK ` signature. That is the one refusal this adds: a save is
/// one of the two signatures or it is not a save.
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
///
/// # Errors
///
/// The same as [`read_save_archive`], which this reads through.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_save_archive_from_bytes(bytes: &[u8]) -> Result<Erf, ErfBinaryError> {
    let mut cursor = Cursor::new(bytes);
    read_save_archive(&mut cursor)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::erf::{
        write_erf_to_vec, write_erf_to_vec_with_options, write_save_archive_to_vec,
        ErfLocalizedString, ErfWriteMode, ErfWriteOptions, ModLayout, FILE_HEADER_SIZE,
        KEY_ENTRY_SIZE, MOD_BLANK_BLOCK_ENTRY_SIZE,
    };
    use rakata_core::{LanguageId, ResRef, ResourceTypeCode, StrRef};

    const TEST_ERF: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.erf"
    ));
    const TEST_MOD: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/capsule.mod"
    ));

    #[test]
    fn parses_erf_fixture() {
        let erf = read_erf_from_bytes(TEST_ERF).expect("fixture should parse");
        assert_eq!(erf.file_type, ErfFileType::Erf);
        assert_eq!(erf.resources.len(), 3);
        assert_eq!(
            erf.resource(
                &ResRef::new("1").unwrap(),
                ResourceTypeCode::from_raw_id(10)
            ),
            Some(b"abc".as_slice())
        );
        assert_eq!(
            erf.resource(
                &ResRef::new("2").unwrap(),
                ResourceTypeCode::from_raw_id(10)
            ),
            Some(b"def".as_slice())
        );
        assert_eq!(
            erf.resource(
                &ResRef::new("3").unwrap(),
                ResourceTypeCode::from_raw_id(10)
            ),
            Some(b"ghi".as_slice())
        );
    }

    #[test]
    fn parses_mod_fixture() {
        let erf = read_erf_from_bytes(TEST_MOD).expect("fixture should parse");
        assert_eq!(erf.file_type, ErfFileType::Mod);
        assert_eq!(erf.resources.len(), 3);
        assert_eq!(erf.resources[0].resref.as_bytes(), b"001ebo");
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
        erf.push_resource(
            ResRef::new("alpha").expect("valid resref"),
            ResourceTypeCode::from_raw_id(2017),
            b"abc".to_vec(),
        );
        erf.push_resource(
            ResRef::new("beta").expect("valid resref"),
            ResourceTypeCode::from_raw_id(2018),
            b"defghi".to_vec(),
        );

        let bytes = write_erf_to_vec(&erf).expect("write should succeed");
        let mut parsed = read_erf_from_bytes(&bytes).expect("read should succeed");

        // A parsed archive knows what its file spelled and one built in memory
        // has nothing to know, so the two differ on provenance and on nothing
        // else. Assert the keys came back as written, then compare the rest.
        for (read, built) in parsed.resources.iter().zip(&erf.resources) {
            assert_eq!(
                read.name_as_read,
                Some(built.resref.to_padded()),
                "the key was written from the resref and read back unchanged"
            );
        }
        for resource in &mut parsed.resources {
            resource.name_as_read = None;
        }
        assert_eq!(parsed, erf);
    }

    #[test]
    fn roundtrip_preserves_unknown_resource_type_ids() {
        let mut erf = Erf::new(ErfFileType::Erf);
        erf.push_resource(
            ResRef::new("mystery").expect("valid resref"),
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
        let parsed = read_erf_from_bytes(TEST_ERF).expect("fixture should parse");
        let bytes = write_erf_to_vec(&parsed).expect("write should succeed");
        let reparsed = read_erf_from_bytes(&bytes).expect("re-read should succeed");
        assert_eq!(reparsed, parsed);
    }

    #[test]
    fn byte_exact_roundtrip_erf_fixture() {
        let parsed = read_erf_from_bytes(TEST_ERF).expect("fixture should parse");
        let bytes = write_erf_to_vec(&parsed).expect("write should succeed");
        assert_eq!(
            bytes.as_slice(),
            TEST_ERF,
            "ERF roundtrip is not byte-exact"
        );
    }

    #[test]
    fn reserved_bytes_survive_roundtrip() {
        let mut erf = Erf::new(ErfFileType::Erf);
        erf.reserved[0] = 0xAB;
        erf.reserved[57] = 0xCD;
        erf.reserved[115] = 0xEF;
        erf.push_resource(
            ResRef::new("a").expect("valid resref"),
            ResourceTypeCode::from_raw_id(10),
            b"test".to_vec(),
        );

        let bytes = write_erf_to_vec(&erf).expect("write should succeed");
        let parsed = read_erf_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed.reserved[0], 0xAB);
        assert_eq!(parsed.reserved[57], 0xCD);
        assert_eq!(parsed.reserved[115], 0xEF);
    }

    #[test]
    fn writer_is_deterministic_for_parsed_fixture() {
        let parsed = read_erf_from_bytes(TEST_ERF).expect("fixture should parse");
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
        let mut bytes = TEST_ERF.to_vec();
        let key_offset = usize::try_from(u32::from_le_bytes(
            bytes[24..28].try_into().expect("key offset"),
        ))
        .expect("header offset fits in usize");
        bytes[key_offset + 16..key_offset + 20].copy_from_slice(&9_u32.to_le_bytes());

        let err = read_erf_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, ErfBinaryError::InvalidData(_)));
    }

    #[test]
    fn fallback_offsets_handle_zero_header_offsets() {
        let mut bytes = TEST_ERF.to_vec();
        bytes[24..28].copy_from_slice(&0_u32.to_le_bytes());
        bytes[28..32].copy_from_slice(&0_u32.to_le_bytes());

        let erf = read_erf_from_bytes(&bytes).expect("should parse with fallback offsets");
        assert_eq!(erf.resources.len(), 3);
        assert_eq!(
            erf.resource(
                &ResRef::new("1").unwrap(),
                ResourceTypeCode::from_raw_id(10)
            ),
            Some(b"abc".as_slice())
        );
    }

    #[test]
    fn resref_validation_rejects_long_names() {
        // ResRef validation happens at construction time, not write time
        let result = ResRef::new("this_name_is_too_long");
        assert!(result.is_err());
    }

    #[test]
    fn canonical_writer_normalizes_sav_signature_to_mod() {
        let mut erf = Erf::new(ErfFileType::Sav);
        erf.description_strref = StrRef::from_raw(0);
        erf.push_resource(
            ResRef::new("save001").expect("valid resref"),
            ResourceTypeCode::from_raw_id(2017),
            vec![1, 2, 3, 4],
        );

        let bytes = write_erf_to_vec(&erf).expect("write should succeed");
        assert_eq!(&bytes[0..4], b"MOD ");
        let parsed = read_erf_from_bytes(&bytes).expect("canonical read should succeed");
        assert_eq!(parsed.file_type, ErfFileType::Mod);
    }

    #[test]
    fn writer_supports_sav_signature_in_compatibility_mode() {
        let mut erf = Erf::new(ErfFileType::Sav);
        erf.description_strref = StrRef::from_raw(0);
        erf.push_resource(
            ResRef::new("save001").expect("valid resref"),
            ResourceTypeCode::from_raw_id(2017),
            vec![1, 2, 3, 4],
        );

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
        mod_erf.push_resource(
            ResRef::new("a").expect("valid resref"),
            ResourceTypeCode::from_raw_id(10),
            b"abc".to_vec(),
        );
        mod_erf.push_resource(
            ResRef::new("b").expect("valid resref"),
            ResourceTypeCode::from_raw_id(10),
            b"def".to_vec(),
        );
        mod_erf.push_resource(
            ResRef::new("c").expect("valid resref"),
            ResourceTypeCode::from_raw_id(10),
            b"ghi".to_vec(),
        );

        let bytes = write_erf_to_vec(&mod_erf).expect("write should succeed");
        let entry_count = 3usize;
        let keys_offset = usize::try_from(u32::from_le_bytes(
            bytes[24..28].try_into().expect("keys offset"),
        ))
        .expect("header offset fits in usize");
        let resources_offset = usize::try_from(u32::from_le_bytes(
            bytes[28..32].try_into().expect("resources offset"),
        ))
        .expect("header offset fits in usize");

        let expected_delta = KEY_ENTRY_SIZE * entry_count;
        assert_eq!(resources_offset - keys_offset, expected_delta);
    }

    #[test]
    fn writer_can_include_mod_blank_block_between_keys_and_resource_table() {
        let mut mod_erf = Erf::new(ErfFileType::Mod);
        mod_erf.push_resource(
            ResRef::new("a").expect("valid resref"),
            ResourceTypeCode::from_raw_id(10),
            b"abc".to_vec(),
        );
        mod_erf.push_resource(
            ResRef::new("b").expect("valid resref"),
            ResourceTypeCode::from_raw_id(10),
            b"def".to_vec(),
        );
        mod_erf.push_resource(
            ResRef::new("c").expect("valid resref"),
            ResourceTypeCode::from_raw_id(10),
            b"ghi".to_vec(),
        );

        let bytes = write_erf_to_vec_with_options(
            &mod_erf,
            ErfWriteOptions {
                mod_layout: ModLayout::WithBlankBlock,
                ..ErfWriteOptions::default()
            },
        )
        .expect("write should succeed");
        let entry_count = 3usize;
        let keys_offset = usize::try_from(u32::from_le_bytes(
            bytes[24..28].try_into().expect("keys offset"),
        ))
        .expect("header offset fits in usize");
        let resources_offset = usize::try_from(u32::from_le_bytes(
            bytes[28..32].try_into().expect("resources offset"),
        ))
        .expect("header offset fits in usize");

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
        erf.push_resource(
            ResRef::new("a").expect("valid resref"),
            ResourceTypeCode::from_raw_id(10),
            b"abc".to_vec(),
        );
        erf.push_resource(
            ResRef::new("b").expect("valid resref"),
            ResourceTypeCode::from_raw_id(10),
            b"def".to_vec(),
        );

        let bytes = write_erf_to_vec(&erf).expect("write should succeed");
        let entry_count = 2usize;
        let keys_offset = usize::try_from(u32::from_le_bytes(
            bytes[24..28].try_into().expect("keys offset"),
        ))
        .expect("header offset fits in usize");
        let resources_offset = usize::try_from(u32::from_le_bytes(
            bytes[28..32].try_into().expect("resources offset"),
        ))
        .expect("header offset fits in usize");

        let expected_delta = KEY_ENTRY_SIZE * entry_count;
        assert_eq!(resources_offset - keys_offset, expected_delta);
    }

    #[test]
    fn save_helper_reads_mod_signature() {
        let mut erf = Erf::new(ErfFileType::Mod);
        erf.push_resource(
            ResRef::new("save001").expect("valid resref"),
            ResourceTypeCode::from_raw_id(2017),
            vec![1, 2, 3, 4],
        );
        let bytes = write_erf_to_vec(&erf).expect("write should succeed");

        let parsed = read_save_archive_from_bytes(&bytes).expect("save helper should parse MOD");
        assert_eq!(parsed.file_type, ErfFileType::Mod);
        assert_eq!(parsed.resources.len(), 1);
    }

    #[test]
    fn save_helper_reads_sav_signature_in_compatibility_mode() {
        let mut erf = Erf::new(ErfFileType::Sav);
        erf.push_resource(
            ResRef::new("save001").expect("valid resref"),
            ResourceTypeCode::from_raw_id(2017),
            vec![1, 2, 3, 4],
        );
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
        erf.push_resource(
            ResRef::new("save001").expect("valid resref"),
            ResourceTypeCode::from_raw_id(2017),
            vec![1, 2, 3, 4],
        );

        let bytes = write_save_archive_to_vec(&erf).expect("save helper write should succeed");
        assert_eq!(&bytes[0..4], b"MOD ");

        let parsed = read_erf_from_bytes(&bytes).expect("canonical read should succeed");
        assert_eq!(parsed.file_type, ErfFileType::Mod);
    }
}
