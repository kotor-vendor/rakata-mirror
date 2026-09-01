//! 2DA binary writer.

use std::collections::HashMap;
use std::io::{Cursor, Write};

use rakata_core::{encode_text, TextEncoding};

use super::{
    binary::{write_u16, write_u32},
    validate_twoda, TwoDa, TwoDaBinaryError, TwoDaBinaryOptions, TWODA_MAGIC, TWODA_VERSION_V2B,
};

/// Writes a binary 2DA (`2DA V2.b`) to a writer.
///
/// # Errors
///
/// The same as [`write_twoda_with_options`] under the default options, which
/// encode text as Windows-1252.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, twoda))
)]
pub fn write_twoda<W: Write>(writer: &mut W, twoda: &TwoDa) -> Result<(), TwoDaBinaryError> {
    write_twoda_with_options(writer, twoda, TwoDaBinaryOptions::default())
}

/// Writes a binary 2DA (`2DA V2.b`) to a writer with explicit text options.
///
/// # Errors
///
/// [`TwoDaBinaryError::InvalidTable`] for a table the format cannot express,
/// checked in full before anything is written: a column name or row label
/// holding a NUL or a tab, a cell holding a NUL, or a row whose width does not
/// match the column count. Those three bytes are the format's own delimiters.
///
/// [`TwoDaBinaryError::ValueOverflow`] when the row count exceeds `u32`, or
/// when a cell offset or the total cell-data size exceeds the `u16` the
/// format gives it. A table can therefore be valid in memory and too large to
/// write.
///
/// [`TwoDaBinaryError::TextEncoding`] when a value has no form in
/// `options.text_encoding`, naming which one, and
/// [`TwoDaBinaryError::Io`] when the writer fails. Either can leave a partial
/// file, since both are raised during the write rather than before it.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, twoda, options))
)]
pub fn write_twoda_with_options<W: Write>(
    writer: &mut W,
    twoda: &TwoDa,
    options: TwoDaBinaryOptions,
) -> Result<(), TwoDaBinaryError> {
    validate_twoda(twoda)?;

    writer.write_all(&TWODA_MAGIC)?;
    writer.write_all(&TWODA_VERSION_V2B)?;
    writer.write_all(b"\n")?;

    for (index, header) in twoda.headers.iter().enumerate() {
        let bytes =
            encode_with_encoding(header, format!("header[{index}]"), options.text_encoding)?;
        writer.write_all(&bytes)?;
        writer.write_all(b"\t")?;
    }
    writer.write_all(&[0])?;

    let row_count = u32::try_from(twoda.rows.len())
        .map_err(|_| TwoDaBinaryError::ValueOverflow("row_count"))?;
    write_u32(writer, row_count)?;

    for (index, row) in twoda.rows.iter().enumerate() {
        let bytes = encode_with_encoding(
            &row.label,
            format!("row label[{index}]"),
            options.text_encoding,
        )?;
        writer.write_all(&bytes)?;
        writer.write_all(b"\t")?;
    }

    let mut unique_values = Vec::<Vec<u8>>::new();
    let mut offset_by_value = HashMap::<Vec<u8>, u16>::new();
    let mut cell_offsets = Vec::<u16>::with_capacity(twoda.rows.len() * twoda.headers.len());
    let mut data_size: usize = 0;

    for (row_index, row) in twoda.rows.iter().enumerate() {
        for (column_index, value) in row.cells.iter().enumerate() {
            let mut encoded = encode_with_encoding(
                value,
                format!("cell[{row_index}][{column_index}]"),
                options.text_encoding,
            )?;
            encoded.push(0);

            let offset = if let Some(existing) = offset_by_value.get(&encoded) {
                *existing
            } else {
                let offset = u16::try_from(data_size)
                    .map_err(|_| TwoDaBinaryError::ValueOverflow("cell_offset"))?;
                data_size = data_size
                    .checked_add(encoded.len())
                    .ok_or(TwoDaBinaryError::ValueOverflow("cell_data_size"))?;
                if data_size > usize::from(u16::MAX) {
                    return Err(TwoDaBinaryError::ValueOverflow("cell_data_size"));
                }
                offset_by_value.insert(encoded.clone(), offset);
                unique_values.push(encoded);
                offset
            };
            cell_offsets.push(offset);
        }
    }

    for offset in &cell_offsets {
        write_u16(writer, *offset)?;
    }
    let data_size_u16 =
        u16::try_from(data_size).map_err(|_| TwoDaBinaryError::ValueOverflow("cell_data_size"))?;
    write_u16(writer, data_size_u16)?;
    for value in &unique_values {
        writer.write_all(value)?;
    }

    Ok(())
}

/// Serializes a binary 2DA to a byte vector.
///
/// # Errors
///
/// The same as [`write_twoda_to_vec_with_options`] under the default options.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(twoda)))]
pub fn write_twoda_to_vec(twoda: &TwoDa) -> Result<Vec<u8>, TwoDaBinaryError> {
    write_twoda_to_vec_with_options(twoda, TwoDaBinaryOptions::default())
}

/// Serializes a binary 2DA to a byte vector with explicit text options.
///
/// # Errors
///
/// Every non-I/O failure [`write_twoda_with_options`] describes. The `Vec`
/// target has no I/O to fail at.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(twoda, options))
)]
pub fn write_twoda_to_vec_with_options(
    twoda: &TwoDa,
    options: TwoDaBinaryOptions,
) -> Result<Vec<u8>, TwoDaBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_twoda_with_options(&mut cursor, twoda, options)?;
    Ok(cursor.into_inner())
}

fn encode_with_encoding(
    value: &str,
    context: String,
    encoding: TextEncoding,
) -> Result<Vec<u8>, TwoDaBinaryError> {
    encode_text(value, encoding)
        .map_err(|source| TwoDaBinaryError::TextEncoding { context, source })
}
