//! KEY binary writer.

use std::io::{Cursor, Write};

use rakata_core::encode_text;

use super::{
    binary::{write_u16, write_u32},
    Key, KeyBinaryError, FILE_ENTRY_SIZE, FILE_HEADER_SIZE, KEY_MAGIC, KEY_TEXT_ENCODING,
    KEY_VERSION_V10,
};

/// Writes a KEY index to a writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, key))
)]
pub fn write_key<W: Write>(writer: &mut W, key: &Key) -> Result<(), KeyBinaryError> {
    let bif_count = u32::try_from(key.bif_entries.len())
        .map_err(|_| KeyBinaryError::ValueOverflow("bif_count"))?;
    let key_count = u32::try_from(key.resources.len())
        .map_err(|_| KeyBinaryError::ValueOverflow("key_count"))?;

    let file_table_offset = u32::try_from(FILE_HEADER_SIZE)
        .map_err(|_| KeyBinaryError::ValueOverflow("file_table_offset"))?;
    let file_table_size = key
        .bif_entries
        .len()
        .checked_mul(FILE_ENTRY_SIZE)
        .ok_or(KeyBinaryError::ValueOverflow("file_table_size"))?;

    let mut encoded_filenames = Vec::with_capacity(key.bif_entries.len());
    let mut filenames_table_size = 0usize;
    for (index, bif_entry) in key.bif_entries.iter().enumerate() {
        if bif_entry.filename.contains('\0') {
            return Err(KeyBinaryError::FilenameContainsNul {
                filename: bif_entry.filename.clone(),
            });
        }
        let encoded = encode_text(&bif_entry.filename, KEY_TEXT_ENCODING).map_err(|source| {
            KeyBinaryError::TextEncoding {
                context: format!("bif_entries[{index}].filename"),
                source,
            }
        })?;

        let disk_len = encoded
            .len()
            .checked_add(1)
            .ok_or(KeyBinaryError::ValueOverflow("filename_size"))?;
        if disk_len > usize::from(u16::MAX) {
            return Err(KeyBinaryError::FilenameTooLong {
                filename: bif_entry.filename.clone(),
                len: disk_len,
                max: usize::from(u16::MAX),
            });
        }

        filenames_table_size = filenames_table_size
            .checked_add(disk_len)
            .ok_or(KeyBinaryError::ValueOverflow("filenames_table_size"))?;
        encoded_filenames.push(encoded);
    }

    let key_table_offset_usize = FILE_HEADER_SIZE
        .checked_add(file_table_size)
        .and_then(|offset| offset.checked_add(filenames_table_size))
        .ok_or(KeyBinaryError::ValueOverflow("key_table_offset"))?;
    let key_table_offset = u32::try_from(key_table_offset_usize)
        .map_err(|_| KeyBinaryError::ValueOverflow("key_table_offset"))?;

    writer.write_all(&KEY_MAGIC)?;
    writer.write_all(&KEY_VERSION_V10)?;
    write_u32(writer, bif_count)?;
    write_u32(writer, key_count)?;
    write_u32(writer, file_table_offset)?;
    write_u32(writer, key_table_offset)?;
    write_u32(writer, key.build_year)?;
    write_u32(writer, key.build_day)?;
    writer.write_all(&key.reserved)?;

    let mut next_filename_offset = file_table_offset
        .checked_add(
            u32::try_from(file_table_size)
                .map_err(|_| KeyBinaryError::ValueOverflow("file_table_size"))?,
        )
        .ok_or(KeyBinaryError::ValueOverflow("filename_offset"))?;

    for (bif_entry, encoded_filename) in key.bif_entries.iter().zip(encoded_filenames.iter()) {
        let disk_len = encoded_filename
            .len()
            .checked_add(1)
            .ok_or(KeyBinaryError::ValueOverflow("filename_size"))?;
        write_u32(writer, bif_entry.file_size)?;
        write_u32(writer, next_filename_offset)?;
        write_u16(
            writer,
            u16::try_from(disk_len).map_err(|_| KeyBinaryError::ValueOverflow("filename_size"))?,
        )?;
        write_u16(writer, bif_entry.drives)?;

        next_filename_offset = next_filename_offset
            .checked_add(
                u32::try_from(disk_len)
                    .map_err(|_| KeyBinaryError::ValueOverflow("filename_size"))?,
            )
            .ok_or(KeyBinaryError::ValueOverflow("filename_offset"))?;
    }

    for encoded_filename in &encoded_filenames {
        writer.write_all(encoded_filename)?;
        writer.write_all(&[0_u8])?;
    }

    for (index, resource) in key.resources.iter().enumerate() {
        if resource.resref.contains('\0') {
            return Err(KeyBinaryError::ResRefContainsNul {
                resref: resource.resref.clone(),
            });
        }

        let encoded_resref =
            encode_text(&resource.resref, KEY_TEXT_ENCODING).map_err(|source| {
                KeyBinaryError::TextEncoding {
                    context: format!("resources[{index}].resref"),
                    source,
                }
            })?;
        if encoded_resref.len() > 16 {
            return Err(KeyBinaryError::ResRefTooLong {
                resref: resource.resref.clone(),
                len: encoded_resref.len(),
                max: 16,
            });
        }

        let mut key_resref = [0_u8; 16];
        key_resref[..encoded_resref.len()].copy_from_slice(&encoded_resref);
        writer.write_all(&key_resref)?;
        write_u16(writer, resource.resource_type.raw_id())?;
        write_u32(writer, resource.resource_id.raw())?;
    }

    crate::trace_debug!(
        bif_count = key.bif_entries.len(),
        resource_count = key.resources.len(),
        "wrote key to writer"
    );
    Ok(())
}

/// Serializes a KEY index to bytes.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(key)))]
pub fn write_key_to_vec(key: &Key) -> Result<Vec<u8>, KeyBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_key(&mut cursor, key)?;
    let bytes = cursor.into_inner();
    crate::trace_debug!(bytes_len = bytes.len(), "serialized key to vec");
    Ok(bytes)
}
