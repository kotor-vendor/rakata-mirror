//! RIM binary writer.

use std::io::{Cursor, Write};

use crate::binary::write_u32;

use super::{Rim, RimBinaryError, FILE_HEADER_SIZE, KEY_ENTRY_SIZE, RIM_MAGIC, RIM_VERSION_V10};

/// Writes a RIM archive to a writer.
///
/// # Errors
///
/// [`RimBinaryError::ValueOverflow`] when the entry count, a key-table offset
/// or the running data offset will not fit the `u32` the format gives it,
/// naming the field. An archive can therefore be valid in memory and too
/// large to write. [`RimBinaryError::Io`] when the writer fails, which can
/// leave a partial archive.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, rim))
)]
pub fn write_rim<W: Write>(writer: &mut W, rim: &Rim) -> Result<(), RimBinaryError> {
    let entry_count = u32::try_from(rim.resources.len())
        .map_err(|_| RimBinaryError::ValueOverflow("entry_count"))?;
    let keys_offset = u32::try_from(FILE_HEADER_SIZE)
        .map_err(|_| RimBinaryError::ValueOverflow("keys_offset"))?;
    let mut next_data_offset = keys_offset
        .checked_add(
            entry_count
                .checked_mul(
                    u32::try_from(KEY_ENTRY_SIZE)
                        .map_err(|_| RimBinaryError::ValueOverflow("KEY_ENTRY_SIZE"))?,
                )
                .ok_or(RimBinaryError::ValueOverflow("data_offset"))?,
        )
        .ok_or(RimBinaryError::ValueOverflow("data_offset"))?;

    writer.write_all(&RIM_MAGIC)?;
    writer.write_all(&RIM_VERSION_V10)?;
    write_u32(writer, rim.reserved_0x08)?;
    write_u32(writer, entry_count)?;
    write_u32(writer, keys_offset)?;
    write_u32(writer, rim.reserved_0x14)?;
    writer.write_all(&rim.reserved_0x18)?;

    for (index, resource) in rim.resources.iter().enumerate() {
        // ResRef stores Windows-1252 bytes (the engine's native
        // encoding) capped at 16 bytes, which is exactly the on-disk
        writer.write_all(&resource.resref.to_padded())?;
        write_u32(writer, u32::from(resource.resource_type.raw_id()))?;
        write_u32(
            writer,
            u32::try_from(index).map_err(|_| RimBinaryError::ValueOverflow("resource_id"))?,
        )?;
        write_u32(writer, next_data_offset)?;
        let data_len = u32::try_from(resource.data.len())
            .map_err(|_| RimBinaryError::ValueOverflow("resource_size"))?;
        write_u32(writer, data_len)?;
        next_data_offset = next_data_offset
            .checked_add(data_len)
            .ok_or(RimBinaryError::ValueOverflow("data_offset"))?;
    }

    for resource in &rim.resources {
        writer.write_all(&resource.data)?;
    }

    crate::trace_debug!(resource_count = rim.resources.len(), "wrote rim to writer");
    Ok(())
}

/// Serializes a RIM archive to bytes.
///
/// # Errors
///
/// [`RimBinaryError::ValueOverflow`] on the terms [`write_rim`] gives. The
/// `Vec` target has no I/O to fail at.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(rim)))]
pub fn write_rim_to_vec(rim: &Rim) -> Result<Vec<u8>, RimBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_rim(&mut cursor, rim)?;
    let bytes = cursor.into_inner();
    crate::trace_debug!(bytes_len = bytes.len(), "serialized rim to vec");
    Ok(bytes)
}
