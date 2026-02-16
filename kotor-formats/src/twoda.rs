//! 2DA `V2.b` binary reader and writer.
//!
//! 2DA is a compact table format used for gameplay metadata. The binary form
//! stores column headers, row labels, a cell-offset matrix, and a shared string
//! table.
//!
//! ## Format Layout
//! ```text
//! +------------------------------+
//! | "2DA " + "V2.b" + '\n'       |
//! +------------------------------+
//! | Header row text              |
//! | tab-separated, NUL-terminated|
//! +------------------------------+
//! | Row count (u32)              |
//! +------------------------------+
//! | Row labels                   |
//! | each terminated by '\t'      |
//! +------------------------------+
//! | Cell offset table            |
//! | u16 * (rows * columns)       |
//! +------------------------------+
//! | String table blob            |
//! | NUL-terminated cell strings  |
//! +------------------------------+
//! ```
//!
//! Writer output is deterministic: repeated cell strings are deduplicated in
//! the string table while preserving row and column order.

use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use thiserror::Error;

use kotor_core::{decode_text_strict, encode_text, DecodeTextError, EncodeTextError, TextEncoding};

use crate::binary::{self, DecodeBinary, EncodeBinary};

/// 2DA file type marker.
const TWODA_MAGIC: &[u8; 4] = b"2DA ";
/// Binary 2DA format version used by KotOR.
const TWODA_VERSION_V2B: &[u8; 4] = b"V2.b";

/// Encoding options for binary 2DA reader/writer operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TwoDaBinaryOptions {
    /// Text encoding used for headers, row labels, and cell values.
    pub text_encoding: TextEncoding,
}

impl Default for TwoDaBinaryOptions {
    fn default() -> Self {
        Self {
            text_encoding: TextEncoding::Windows1252,
        }
    }
}

/// In-memory representation of a binary 2DA table.
///
/// The structure keeps header order and row order stable so a write->read
/// roundtrip remains deterministic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwoDa {
    /// Ordered column headers.
    pub headers: Vec<String>,
    /// Ordered table rows.
    pub rows: Vec<TwoDaRow>,
}

impl TwoDa {
    /// Creates an empty table with no headers and no rows.
    pub fn empty() -> Self {
        Self {
            headers: Vec::new(),
            rows: Vec::new(),
        }
    }

    /// Creates an empty table with the provided headers.
    pub fn new(headers: Vec<String>) -> Self {
        Self {
            headers,
            rows: Vec::new(),
        }
    }

    /// Appends a row, validating that cell count matches header count.
    pub fn push_row(
        &mut self,
        label: impl Into<String>,
        cells: Vec<String>,
    ) -> Result<(), TwoDaBinaryError> {
        if cells.len() != self.headers.len() {
            return Err(TwoDaBinaryError::InvalidTable(format!(
                "row width {} does not match header width {}",
                cells.len(),
                self.headers.len()
            )));
        }
        self.rows.push(TwoDaRow {
            label: label.into(),
            cells,
        });
        Ok(())
    }

    /// Returns the number of rows.
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// Returns the number of columns.
    pub fn column_count(&self) -> usize {
        self.headers.len()
    }

    /// Returns a cell by row index and column header name.
    pub fn cell(&self, row_index: usize, column_name: &str) -> Option<&str> {
        let column_index = self
            .headers
            .iter()
            .position(|header| header == column_name)?;
        self.rows
            .get(row_index)
            .and_then(|row| row.cells.get(column_index))
            .map(String::as_str)
    }
}

impl DecodeBinary for TwoDa {
    type Error = TwoDaBinaryError;

    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error> {
        read_twoda_from_bytes(bytes)
    }
}

impl EncodeBinary for TwoDa {
    type Error = TwoDaBinaryError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_twoda_to_vec(self)
    }
}

/// One row in a 2DA table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwoDaRow {
    /// Row label written in the row-label table.
    pub label: String,
    /// Ordered cell values aligned with [`TwoDa::headers`].
    pub cells: Vec<String>,
}

/// Errors produced while parsing or serializing binary 2DA data.
#[derive(Debug, Error)]
pub enum TwoDaBinaryError {
    /// I/O read/write failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Header magic does not match `2DA `.
    #[error("invalid 2DA magic: {0:?}")]
    InvalidMagic([u8; 4]),
    /// Header version is unsupported.
    #[error("invalid 2DA version: {0:?}")]
    InvalidVersion([u8; 4]),
    /// Header/body layout is invalid or truncated.
    #[error("invalid 2DA header: {0}")]
    InvalidHeader(String),
    /// In-memory table content is structurally invalid for writing.
    #[error("invalid 2DA table: {0}")]
    InvalidTable(String),
    /// Value cannot fit the target on-disk integer width.
    #[error("value overflow while writing field `{0}`")]
    ValueOverflow(&'static str),
    /// Text cannot be represented losslessly as the configured target encoding.
    #[error("2DA text encoding failed for {context}: {source}")]
    TextEncoding {
        /// Context of the value being encoded.
        context: String,
        /// Source encoding error with exact character location.
        #[source]
        source: EncodeTextError,
    },
    /// Text bytes cannot be decoded losslessly using the configured encoding.
    #[error("2DA text decoding failed for {context}: {source}")]
    TextDecoding {
        /// Context of the value being decoded.
        context: String,
        /// Source decoding error with byte position details.
        #[source]
        source: DecodeTextError,
    },
}

/// Reads a binary 2DA from a reader.
///
/// The stream is consumed from its current position.
pub fn read_twoda<R: Read>(reader: &mut R) -> Result<TwoDa, TwoDaBinaryError> {
    read_twoda_with_options(reader, TwoDaBinaryOptions::default())
}

/// Reads a binary 2DA from a reader with explicit text options.
///
/// The stream is consumed from its current position.
pub fn read_twoda_with_options<R: Read>(
    reader: &mut R,
    options: TwoDaBinaryOptions,
) -> Result<TwoDa, TwoDaBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_twoda_from_bytes_with_options(&bytes, options)
}

/// Reads a binary 2DA (`2DA V2.b`) from in-memory bytes.
pub fn read_twoda_from_bytes(bytes: &[u8]) -> Result<TwoDa, TwoDaBinaryError> {
    read_twoda_from_bytes_with_options(bytes, TwoDaBinaryOptions::default())
}

/// Reads a binary 2DA (`2DA V2.b`) from in-memory bytes with explicit text options.
pub fn read_twoda_from_bytes_with_options(
    bytes: &[u8],
    options: TwoDaBinaryOptions,
) -> Result<TwoDa, TwoDaBinaryError> {
    if bytes.len() < 9 {
        return Err(TwoDaBinaryError::InvalidHeader(
            "file smaller than 2DA header".into(),
        ));
    }

    let magic = read_fourcc(bytes, 0)?;
    if &magic != TWODA_MAGIC {
        return Err(TwoDaBinaryError::InvalidMagic(magic));
    }

    let version = read_fourcc(bytes, 4)?;
    if &version != TWODA_VERSION_V2B {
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

    let row_count = usize::try_from(read_u32(bytes, cursor)?)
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
        cell_offsets.push(read_u16(bytes, cursor)?);
        cursor = cursor
            .checked_add(2)
            .ok_or_else(|| TwoDaBinaryError::InvalidHeader("offset cursor overflow".into()))?;
    }

    let cell_data_size = usize::from(read_u16(bytes, cursor)?);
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

/// Writes a binary 2DA (`2DA V2.b`) to a writer.
pub fn write_twoda<W: Write>(writer: &mut W, twoda: &TwoDa) -> Result<(), TwoDaBinaryError> {
    write_twoda_with_options(writer, twoda, TwoDaBinaryOptions::default())
}

/// Writes a binary 2DA (`2DA V2.b`) to a writer with explicit text options.
pub fn write_twoda_with_options<W: Write>(
    writer: &mut W,
    twoda: &TwoDa,
    options: TwoDaBinaryOptions,
) -> Result<(), TwoDaBinaryError> {
    validate_twoda(twoda)?;

    writer.write_all(TWODA_MAGIC)?;
    writer.write_all(TWODA_VERSION_V2B)?;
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
    writer.write_all(&row_count.to_le_bytes())?;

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
        writer.write_all(&offset.to_le_bytes())?;
    }
    let data_size_u16 =
        u16::try_from(data_size).map_err(|_| TwoDaBinaryError::ValueOverflow("cell_data_size"))?;
    writer.write_all(&data_size_u16.to_le_bytes())?;
    for value in &unique_values {
        writer.write_all(value)?;
    }

    Ok(())
}

/// Serializes a binary 2DA to a byte vector.
pub fn write_twoda_to_vec(twoda: &TwoDa) -> Result<Vec<u8>, TwoDaBinaryError> {
    write_twoda_to_vec_with_options(twoda, TwoDaBinaryOptions::default())
}

/// Serializes a binary 2DA to a byte vector with explicit text options.
pub fn write_twoda_to_vec_with_options(
    twoda: &TwoDa,
    options: TwoDaBinaryOptions,
) -> Result<Vec<u8>, TwoDaBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_twoda_with_options(&mut cursor, twoda, options)?;
    Ok(cursor.into_inner())
}

fn validate_twoda(twoda: &TwoDa) -> Result<(), TwoDaBinaryError> {
    for (index, header) in twoda.headers.iter().enumerate() {
        if header.contains('\0') || header.contains('\t') {
            return Err(TwoDaBinaryError::InvalidTable(format!(
                "header[{index}] contains reserved delimiter"
            )));
        }
    }
    for (row_index, row) in twoda.rows.iter().enumerate() {
        if row.cells.len() != twoda.headers.len() {
            return Err(TwoDaBinaryError::InvalidTable(format!(
                "row[{row_index}] width {} does not match header width {}",
                row.cells.len(),
                twoda.headers.len()
            )));
        }
        if row.label.contains('\0') || row.label.contains('\t') {
            return Err(TwoDaBinaryError::InvalidTable(format!(
                "row label[{row_index}] contains reserved delimiter"
            )));
        }
        for (column_index, value) in row.cells.iter().enumerate() {
            if value.contains('\0') {
                return Err(TwoDaBinaryError::InvalidTable(format!(
                    "cell[{row_index}][{column_index}] contains NUL byte"
                )));
            }
        }
    }
    Ok(())
}

fn encode_with_encoding(
    value: &str,
    context: String,
    encoding: TextEncoding,
) -> Result<Vec<u8>, TwoDaBinaryError> {
    encode_text(value, encoding)
        .map_err(|source| TwoDaBinaryError::TextEncoding { context, source })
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

fn read_fourcc(bytes: &[u8], offset: usize) -> Result<[u8; 4], TwoDaBinaryError> {
    binary::read_fourcc(bytes, offset).map_err(layout_to_header_error)
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, TwoDaBinaryError> {
    binary::read_u32(bytes, offset).map_err(layout_to_header_error)
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, TwoDaBinaryError> {
    binary::read_u16(bytes, offset).map_err(layout_to_header_error)
}

fn layout_to_header_error(error: binary::BinaryLayoutError) -> TwoDaBinaryError {
    TwoDaBinaryError::InvalidHeader(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        bytes[4..8].copy_from_slice(TWODA_VERSION_V2B);
        bytes[8] = b'\n';

        let err = read_twoda_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, TwoDaBinaryError::InvalidMagic(_)));
    }

    #[test]
    fn rejects_invalid_version() {
        let mut bytes = vec![0_u8; 9];
        bytes[0..4].copy_from_slice(TWODA_MAGIC);
        bytes[4..8].copy_from_slice(b"V2.0");
        bytes[8] = b'\n';

        let err = read_twoda_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, TwoDaBinaryError::InvalidVersion(_)));
    }

    #[test]
    fn writer_rejects_unencodable_text() {
        let mut table = TwoDa::new(vec!["col".into()]);
        table
            .push_row("0", vec!["emoji 😀".into()])
            .expect("valid table shape");

        let err = write_twoda_to_vec(&table).expect_err("must fail");
        match err {
            TwoDaBinaryError::TextEncoding { context, source } => {
                assert!(context.contains("cell[0][0]"));
                assert_eq!(source.character, '😀');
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
            .push_row("0", vec!["Zażółć gęślą jaźń".into()])
            .expect("valid row");
        let options = TwoDaBinaryOptions {
            text_encoding: TextEncoding::Windows1250,
        };

        let bytes = write_twoda_to_vec_with_options(&table, options).expect("write should succeed");
        let parsed =
            read_twoda_from_bytes_with_options(&bytes, options).expect("read should succeed");
        assert_eq!(parsed.cell(0, "text"), Some("Zażółć gęślą jaźń"));
    }

    #[test]
    fn default_encoding_rejects_cp1250_specific_characters() {
        let mut table = TwoDa::new(vec!["text".into()]);
        table
            .push_row("0", vec!["Zażółć gęślą jaźń".into()])
            .expect("valid row");

        let err = write_twoda_to_vec(&table).expect_err("must fail");
        assert!(matches!(err, TwoDaBinaryError::TextEncoding { .. }));
    }

    fn extract_cell_offsets(bytes: &[u8]) -> Result<Vec<u16>, TwoDaBinaryError> {
        let mut cursor = 9;
        let headers_end = find_byte(bytes, cursor, b'\0')
            .ok_or_else(|| TwoDaBinaryError::InvalidHeader("missing header terminator".into()))?;
        cursor = headers_end + 1;

        let row_count = usize::try_from(read_u32(bytes, cursor)?)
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
            offsets.push(read_u16(bytes, cursor)?);
            cursor += 2;
        }
        Ok(offsets)
    }
}
