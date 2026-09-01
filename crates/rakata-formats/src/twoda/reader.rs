//! 2DA binary reader.

use std::io::Read;

use rakata_core::decode_text_strict;

use super::{
    binary, TwoDa, TwoDaBinaryError, TwoDaBinaryOptions, TwoDaRow, TWODA_MAGIC, TWODA_VERSION_V2B,
};

/// Reads a binary 2DA from a reader.
///
/// The stream is consumed from its current position.
///
/// # Errors
///
/// The same as [`read_twoda_with_options`] under the default options, which
/// decode text as Windows-1252.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_twoda<R: Read>(reader: &mut R) -> Result<TwoDa, TwoDaBinaryError> {
    read_twoda_with_options(reader, TwoDaBinaryOptions::default())
}

/// Reads a binary 2DA from a reader with explicit text options.
///
/// The stream is consumed from its current position.
///
/// # Errors
///
/// [`TwoDaBinaryError::Io`] when the stream will not read to end, and whatever
/// [`read_twoda_from_bytes_with_options`] reports for the bytes it collected.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader, options))
)]
pub fn read_twoda_with_options<R: Read>(
    reader: &mut R,
    options: TwoDaBinaryOptions,
) -> Result<TwoDa, TwoDaBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_twoda_from_bytes_with_options(&bytes, options)
}

/// Reads a binary 2DA (`2DA V2.b`) from in-memory bytes.
///
/// # Errors
///
/// The same as [`read_twoda_from_bytes_with_options`] under the default
/// options, which decode text as Windows-1252.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_twoda_from_bytes(bytes: &[u8]) -> Result<TwoDa, TwoDaBinaryError> {
    read_twoda_from_bytes_with_options(bytes, TwoDaBinaryOptions::default())
}

/// Reads a binary 2DA (`2DA V2.b`) from in-memory bytes with explicit text options.
///
/// # Errors
///
/// [`TwoDaBinaryError::InvalidMagic`] when the signature is not `2DA `, and
/// [`TwoDaBinaryError::InvalidVersion`] for a version other than `V2.b`.
///
/// [`TwoDaBinaryError::InvalidHeader`] covers every structural failure, and
/// it is the arm most malformed files land on: a truncated header, a missing
/// terminator for the column list or a row label, an offset table or cell
/// region running past the end of `bytes`, a cell offset outside the cell
/// region, a cell with no NUL terminator, and any cursor arithmetic that
/// overflows. The message names which one.
///
/// [`TwoDaBinaryError::TextDecoding`] when a column name, row label or cell
/// is not valid text in `options.text_encoding`, naming which one.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes, options), fields(bytes_len = bytes.len()))
)]
pub fn read_twoda_from_bytes_with_options(
    bytes: &[u8],
    options: TwoDaBinaryOptions,
) -> Result<TwoDa, TwoDaBinaryError> {
    if bytes.len() < 9 {
        return Err(TwoDaBinaryError::InvalidHeader(
            "file smaller than 2DA header".into(),
        ));
    }

    let magic = binary::read_fourcc(bytes, 0)?;
    if magic != TWODA_MAGIC {
        return Err(TwoDaBinaryError::InvalidMagic(magic));
    }

    let version = binary::read_fourcc(bytes, 4)?;
    if version != TWODA_VERSION_V2B {
        return Err(TwoDaBinaryError::InvalidVersion(version));
    }

    if bytes[8] != b'\n' {
        return Err(TwoDaBinaryError::InvalidHeader(
            "missing newline after 2DA version".into(),
        ));
    }

    let mut cursor = 9;
    let headers_end = find_byte(bytes, cursor, b'\0')
        .ok_or_else(|| TwoDaBinaryError::InvalidHeader("missing header terminator".into()))?;
    let mut headers = split_tabbed(&bytes[cursor..headers_end])
        .into_iter()
        .enumerate()
        .map(|(index, token)| {
            decode_text_strict(token, options.text_encoding).map_err(|source| {
                TwoDaBinaryError::TextDecoding {
                    context: format!("header[{index}]"),
                    source,
                }
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    if headers.last().is_some_and(String::is_empty) {
        headers.pop();
    }
    cursor = headers_end + 1;

    let row_count = usize::try_from(binary::read_u32(bytes, cursor)?)
        .map_err(|_| TwoDaBinaryError::InvalidHeader("row count does not fit usize".into()))?;
    cursor = cursor
        .checked_add(4)
        .ok_or_else(|| TwoDaBinaryError::InvalidHeader("row count cursor overflow".into()))?;

    let mut rows = Vec::with_capacity(row_count);
    for row_index in 0..row_count {
        let label_end = find_byte(bytes, cursor, b'\t').ok_or_else(|| {
            TwoDaBinaryError::InvalidHeader(format!(
                "missing tab terminator for row label {row_index}"
            ))
        })?;
        let label = decode_text_strict(&bytes[cursor..label_end], options.text_encoding).map_err(
            |source| TwoDaBinaryError::TextDecoding {
                context: format!("row label[{row_index}]"),
                source,
            },
        )?;
        rows.push(TwoDaRow {
            label,
            cells: vec![String::new(); headers.len()],
        });
        cursor = label_end
            .checked_add(1)
            .ok_or_else(|| TwoDaBinaryError::InvalidHeader("row label cursor overflow".into()))?;
    }

    let cell_count = row_count
        .checked_mul(headers.len())
        .ok_or_else(|| TwoDaBinaryError::InvalidHeader("cell count overflow".into()))?;
    let offsets_bytes = cell_count
        .checked_mul(2)
        .ok_or_else(|| TwoDaBinaryError::InvalidHeader("offset table size overflow".into()))?;
    if cursor
        .checked_add(offsets_bytes + 2)
        .is_none_or(|end| end > bytes.len())
    {
        return Err(TwoDaBinaryError::InvalidHeader(
            "offset table exceeds file length".into(),
        ));
    }

    let mut cell_offsets = Vec::with_capacity(cell_count);
    for _ in 0..cell_count {
        cell_offsets.push(binary::read_u16(bytes, cursor)?);
        cursor = cursor
            .checked_add(2)
            .ok_or_else(|| TwoDaBinaryError::InvalidHeader("offset cursor overflow".into()))?;
    }

    let cell_data_size = usize::from(binary::read_u16(bytes, cursor)?);
    cursor = cursor
        .checked_add(2)
        .ok_or_else(|| TwoDaBinaryError::InvalidHeader("cell data cursor overflow".into()))?;
    let cell_data_end = cursor
        .checked_add(cell_data_size)
        .ok_or_else(|| TwoDaBinaryError::InvalidHeader("cell data end overflow".into()))?;
    if cell_data_end > bytes.len() {
        return Err(TwoDaBinaryError::InvalidHeader(
            "cell string table exceeds file length".into(),
        ));
    }
    let cell_data = &bytes[cursor..cell_data_end];

    if !headers.is_empty() {
        for (cell_index, offset) in cell_offsets.iter().enumerate() {
            let offset = usize::from(*offset);
            if offset >= cell_data_size {
                return Err(TwoDaBinaryError::InvalidHeader(format!(
                    "cell offset {offset} out of range for cell index {cell_index}"
                )));
            }

            let value_end = find_byte(cell_data, offset, b'\0').ok_or_else(|| {
                TwoDaBinaryError::InvalidHeader(format!(
                    "missing NUL terminator for cell index {cell_index}"
                ))
            })?;
            let row_index = cell_index / headers.len();
            let column_index = cell_index % headers.len();
            let value = decode_text_strict(&cell_data[offset..value_end], options.text_encoding)
                .map_err(|source| TwoDaBinaryError::TextDecoding {
                    context: format!("cell[{row_index}][{column_index}]"),
                    source,
                })?;
            rows[row_index].cells[column_index] = value;
        }
    }

    Ok(TwoDa { headers, rows })
}

fn find_byte(bytes: &[u8], start: usize, needle: u8) -> Option<usize> {
    bytes
        .get(start..)?
        .iter()
        .position(|byte| *byte == needle)
        .map(|relative| start + relative)
}

fn split_tabbed(bytes: &[u8]) -> Vec<&[u8]> {
    if bytes.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut start = 0;
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == b'\t' {
            out.push(&bytes[start..index]);
            start = index + 1;
        }
    }
    out.push(&bytes[start..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::twoda::{
        write_twoda_to_vec, write_twoda_to_vec_with_options, TwoDaBinaryOptions, TWODA_MAGIC,
        TWODA_VERSION_V2B,
    };
    use rakata_core::TextEncoding;

    #[test]
    fn roundtrip_twoda_binary() {
        let mut table = TwoDa::new(vec!["col3".into(), "col2".into(), "col1".into()]);
        table
            .push_row("10", vec!["ghi".into(), "def".into(), "abc".into()])
            .expect("valid row");
        table
            .push_row("1", vec!["123".into(), "ghi".into(), "def".into()])
            .expect("valid row");
        table
            .push_row("2", vec!["abc".into(), "".into(), "123".into()])
            .expect("valid row");

        let bytes = write_twoda_to_vec(&table).expect("write should succeed");
        let parsed = read_twoda_from_bytes(&bytes).expect("read should succeed");

        assert_eq!(parsed, table);
        assert_eq!(parsed.cell(0, "col1"), Some("abc"));
        assert_eq!(parsed.cell(2, "col2"), Some(""));
    }

    #[test]
    fn writer_is_deterministic_for_synthetic_twoda() {
        let mut table = TwoDa::new(vec!["col3".into(), "col2".into(), "col1".into()]);
        table
            .push_row("10", vec!["ghi".into(), "def".into(), "abc".into()])
            .expect("valid row");
        table
            .push_row("1", vec!["123".into(), "ghi".into(), "def".into()])
            .expect("valid row");
        table
            .push_row("2", vec!["abc".into(), "".into(), "123".into()])
            .expect("valid row");

        let first = write_twoda_to_vec(&table).expect("first write should succeed");
        let second = write_twoda_to_vec(&table).expect("second write should succeed");
        assert_eq!(first, second, "canonical 2DA writer output drifted");
    }

    #[test]
    fn rejects_truncated_header() {
        let bytes = vec![0_u8; 8];
        let err = read_twoda_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, TwoDaBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn rejects_invalid_magic() {
        let mut bytes = vec![0_u8; 9];
        bytes[0..4].copy_from_slice(b"BAD!");
        bytes[4..8].copy_from_slice(&TWODA_VERSION_V2B);
        bytes[8] = b'\n';

        let err = read_twoda_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, TwoDaBinaryError::InvalidMagic(_)));
    }

    #[test]
    fn rejects_invalid_version() {
        let mut bytes = vec![0_u8; 9];
        bytes[0..4].copy_from_slice(&TWODA_MAGIC);
        bytes[4..8].copy_from_slice(b"V2.0");
        bytes[8] = b'\n';

        let err = read_twoda_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, TwoDaBinaryError::InvalidVersion(_)));
    }

    #[test]
    fn writer_rejects_unencodable_text() {
        let mut table = TwoDa::new(vec!["col".into()]);
        table
            .push_row("0", vec!["emoji \u{1f600}".into()])
            .expect("valid table shape");

        let err = write_twoda_to_vec(&table).expect_err("must fail");
        match err {
            TwoDaBinaryError::TextEncoding { context, source } => {
                assert!(context.contains("cell[0][0]"));
                assert_eq!(source.character, '\u{1f600}');
            }
            other => panic!("unexpected error variant: {other}"),
        }
    }

    #[test]
    fn writer_rejects_row_width_mismatch() {
        let mut table = TwoDa::new(vec!["col1".into(), "col2".into()]);
        table.rows.push(TwoDaRow {
            label: "0".into(),
            cells: vec!["only_one".into()],
        });

        let err = write_twoda_to_vec(&table).expect_err("must fail");
        assert!(matches!(err, TwoDaBinaryError::InvalidTable(_)));
    }

    #[test]
    fn writer_deduplicates_identical_cell_strings() {
        let mut table = TwoDa::new(vec!["a".into(), "b".into()]);
        table
            .push_row("0", vec!["same".into(), "x".into()])
            .expect("valid row");
        table
            .push_row("1", vec!["same".into(), "y".into()])
            .expect("valid row");

        let bytes = write_twoda_to_vec(&table).expect("write should succeed");
        let offsets = extract_cell_offsets(&bytes).expect("must parse offsets");
        assert_eq!(offsets.len(), 4);
        assert_eq!(offsets[0], offsets[2]);
    }

    #[test]
    fn configurable_encoding_supports_cp1250_data() {
        let mut table = TwoDa::new(vec!["text".into()]);
        table
            .push_row("0", vec!["Za\u{017c}\u{00f3}\u{0142}\u{0107} g\u{0119}\u{015b}l\u{0105} ja\u{017a}\u{0144}".into()])
            .expect("valid row");
        let options = TwoDaBinaryOptions {
            text_encoding: TextEncoding::Windows1250,
        };

        let bytes = write_twoda_to_vec_with_options(&table, options).expect("write should succeed");
        let parsed =
            read_twoda_from_bytes_with_options(&bytes, options).expect("read should succeed");
        assert_eq!(
            parsed.cell(0, "text"),
            Some(
                "Za\u{017c}\u{00f3}\u{0142}\u{0107} g\u{0119}\u{015b}l\u{0105} ja\u{017a}\u{0144}"
            )
        );
    }

    #[test]
    fn default_encoding_rejects_cp1250_specific_characters() {
        let mut table = TwoDa::new(vec!["text".into()]);
        table
            .push_row("0", vec!["Za\u{017c}\u{00f3}\u{0142}\u{0107} g\u{0119}\u{015b}l\u{0105} ja\u{017a}\u{0144}".into()])
            .expect("valid row");

        let err = write_twoda_to_vec(&table).expect_err("must fail");
        assert!(matches!(err, TwoDaBinaryError::TextEncoding { .. }));
    }

    fn extract_cell_offsets(bytes: &[u8]) -> Result<Vec<u16>, TwoDaBinaryError> {
        let mut cursor = 9;
        let headers_end = find_byte(bytes, cursor, b'\0')
            .ok_or_else(|| TwoDaBinaryError::InvalidHeader("missing header terminator".into()))?;
        cursor = headers_end + 1;

        let row_count = usize::try_from(binary::read_u32(bytes, cursor)?)
            .map_err(|_| TwoDaBinaryError::InvalidHeader("row count conversion failed".into()))?;
        cursor += 4;
        for _ in 0..row_count {
            let label_end = find_byte(bytes, cursor, b'\t')
                .ok_or_else(|| TwoDaBinaryError::InvalidHeader("missing row label tab".into()))?;
            cursor = label_end + 1;
        }

        // Test fixture uses exactly 2 headers.
        let cell_count = row_count * 2;
        let mut offsets = Vec::with_capacity(cell_count);
        for _ in 0..cell_count {
            offsets.push(binary::read_u16(bytes, cursor)?);
            cursor += 2;
        }
        Ok(offsets)
    }
}
