//! ERF/MOD/HAK binary writer.

use std::io::{Cursor, Write};

use rakata_core::encode_text;

use super::{
    binary::{write_u16, write_u32},
    Erf, ErfBinaryError, ErfFileType, ErfWriteMode, ErfWriteOptions, ModLayout, ERF_TEXT_ENCODING,
    ERF_VERSION_V10, FILE_HEADER_SIZE, KEY_ENTRY_SIZE, MOD_BLANK_BLOCK_ENTRY_SIZE,
    RESOURCE_ENTRY_SIZE,
};

/// Writes an ERF/MOD/HAK archive to a writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, erf))
)]
pub fn write_erf<W: Write>(writer: &mut W, erf: &Erf) -> Result<(), ErfBinaryError> {
    write_erf_with_options(writer, erf, ErfWriteOptions::default())
}

/// Writes an ERF/MOD/HAK archive to a writer with explicit layout options.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, erf), fields(file_type = ?erf.file_type, mod_layout = ?options.mod_layout))
)]
pub fn write_erf_with_options<W: Write>(
    writer: &mut W,
    erf: &Erf,
    options: ErfWriteOptions,
) -> Result<(), ErfBinaryError> {
    let entry_count = u32::try_from(erf.resources.len())
        .map_err(|_| ErfBinaryError::ValueOverflow("entry_count"))?;

    let mut localized_bytes = Vec::new();
    for (index, entry) in erf.localized_strings.iter().enumerate() {
        push_u32(&mut localized_bytes, entry.language_id.raw());
        let encoded = encode_text(&entry.text, ERF_TEXT_ENCODING).map_err(|source| {
            ErfBinaryError::TextEncoding {
                context: format!("localized_strings[{index}]"),
                source,
            }
        })?;
        let encoded_len = u32::try_from(encoded.len())
            .map_err(|_| ErfBinaryError::ValueOverflow("localized_string_len"))?;
        push_u32(&mut localized_bytes, encoded_len);
        localized_bytes.extend_from_slice(&encoded);
    }
    let language_count = u32::try_from(erf.localized_strings.len())
        .map_err(|_| ErfBinaryError::ValueOverflow("language_count"))?;
    let localized_size = u32::try_from(localized_bytes.len())
        .map_err(|_| ErfBinaryError::ValueOverflow("localized_string_size"))?;

    let localized_offset = u32::try_from(FILE_HEADER_SIZE)
        .map_err(|_| ErfBinaryError::ValueOverflow("localized_offset"))?;
    let keys_offset = localized_offset
        .checked_add(localized_size)
        .ok_or(ErfBinaryError::ValueOverflow("keys_offset"))?;
    let mod_blank_block_size = if erf.file_type == ErfFileType::Mod
        && options.mod_layout == ModLayout::WithBlankBlock
    {
        entry_count
            .checked_mul(u32::try_from(MOD_BLANK_BLOCK_ENTRY_SIZE).expect("constant fits in u32"))
            .ok_or(ErfBinaryError::ValueOverflow("mod_blank_block_size"))?
    } else {
        0
    };
    let resources_offset = keys_offset
        .checked_add(
            entry_count
                .checked_mul(u32::try_from(KEY_ENTRY_SIZE).expect("constant fits in u32"))
                .ok_or(ErfBinaryError::ValueOverflow("resources_offset"))?,
        )
        .and_then(|offset| offset.checked_add(mod_blank_block_size))
        .ok_or(ErfBinaryError::ValueOverflow("resources_offset"))?;

    let serialized_file_type = match options.output {
        ErfWriteMode::CanonicalK1 if erf.file_type == ErfFileType::Sav => ErfFileType::Mod,
        _ => erf.file_type,
    };

    writer.write_all(&serialized_file_type.fourcc())?;
    writer.write_all(&ERF_VERSION_V10)?;
    write_u32(writer, language_count)?;
    write_u32(writer, localized_size)?;
    write_u32(writer, entry_count)?;
    write_u32(writer, localized_offset)?;
    write_u32(writer, keys_offset)?;
    write_u32(writer, resources_offset)?;
    write_u32(writer, erf.build_year)?;
    write_u32(writer, erf.build_day)?;
    write_u32(
        writer,
        u32::from_le_bytes(erf.description_strref.raw().to_le_bytes()),
    )?;
    writer.write_all(&erf.reserved)?;

    writer.write_all(&localized_bytes)?;

    for (index, resource) in erf.resources.iter().enumerate() {
        let encoded_resref =
            encode_text(&resource.resref, ERF_TEXT_ENCODING).map_err(|source| {
                ErfBinaryError::TextEncoding {
                    context: format!("resources[{index}].resref"),
                    source,
                }
            })?;
        if resource.resref.contains('\0') {
            return Err(ErfBinaryError::ResRefContainsNul {
                resref: resource.resref.clone(),
            });
        }
        if encoded_resref.len() > 16 {
            return Err(ErfBinaryError::ResRefTooLong {
                resref: resource.resref.clone(),
                len: encoded_resref.len(),
                max: 16,
            });
        }
        let mut key_resref = [0_u8; 16];
        key_resref[..encoded_resref.len()].copy_from_slice(&encoded_resref);
        writer.write_all(&key_resref)?;
        write_u32(
            writer,
            u32::try_from(index).map_err(|_| ErfBinaryError::ValueOverflow("resource_id"))?,
        )?;
        write_u16(writer, resource.resource_type.raw_id())?;
        write_u16(writer, 0)?;
    }

    if mod_blank_block_size > 0 {
        writer.write_all(&vec![
            0_u8;
            usize::try_from(mod_blank_block_size).map_err(
                |_| { ErfBinaryError::ValueOverflow("mod_blank_block_size") }
            )?
        ])?;
    }

    let mut next_data_offset = resources_offset
        .checked_add(
            entry_count
                .checked_mul(u32::try_from(RESOURCE_ENTRY_SIZE).expect("constant fits in u32"))
                .ok_or(ErfBinaryError::ValueOverflow("data_offset"))?,
        )
        .ok_or(ErfBinaryError::ValueOverflow("data_offset"))?;
    for resource in &erf.resources {
        write_u32(writer, next_data_offset)?;
        let data_len = u32::try_from(resource.data.len())
            .map_err(|_| ErfBinaryError::ValueOverflow("resource_size"))?;
        write_u32(writer, data_len)?;
        next_data_offset = next_data_offset
            .checked_add(data_len)
            .ok_or(ErfBinaryError::ValueOverflow("data_offset"))?;
    }

    for resource in &erf.resources {
        writer.write_all(&resource.data)?;
    }
    crate::trace_debug!(
        file_type = ?erf.file_type,
        localized_string_count = erf.localized_strings.len(),
        resource_count = erf.resources.len(),
        "wrote erf-family archive to writer"
    );
    Ok(())
}

/// Writes a save archive to a writer.
///
/// Output is canonicalized to the KotOR `MOD ` header signature.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, erf))
)]
pub fn write_save_archive<W: Write>(writer: &mut W, erf: &Erf) -> Result<(), ErfBinaryError> {
    let mut archive = erf.clone();
    archive.file_type = ErfFileType::Mod;
    write_erf(writer, &archive)
}

/// Serializes an ERF/MOD/HAK archive to bytes.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(erf)))]
pub fn write_erf_to_vec(erf: &Erf) -> Result<Vec<u8>, ErfBinaryError> {
    write_erf_to_vec_with_options(erf, ErfWriteOptions::default())
}

/// Serializes an ERF/MOD/HAK archive to bytes with explicit layout options.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(erf), fields(file_type = ?erf.file_type, mod_layout = ?options.mod_layout))
)]
pub fn write_erf_to_vec_with_options(
    erf: &Erf,
    options: ErfWriteOptions,
) -> Result<Vec<u8>, ErfBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_erf_with_options(&mut cursor, erf, options)?;
    let bytes = cursor.into_inner();
    crate::trace_debug!(
        bytes_len = bytes.len(),
        "serialized erf-family archive to vec"
    );
    Ok(bytes)
}

/// Serializes a save archive to bytes.
///
/// Output is canonicalized to the KotOR `MOD ` header signature.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(erf)))]
pub fn write_save_archive_to_vec(erf: &Erf) -> Result<Vec<u8>, ErfBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_save_archive(&mut cursor, erf)?;
    let bytes = cursor.into_inner();
    crate::trace_debug!(bytes_len = bytes.len(), "serialized save archive to vec");
    Ok(bytes)
}

fn push_u32(bytes: &mut Vec<u8>, value: u32) {
    bytes.extend_from_slice(&value.to_le_bytes());
}
