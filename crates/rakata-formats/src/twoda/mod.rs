//! 2DA `V2.b` binary reader and writer.
//!
//! 2DA is a compact table format used for gameplay metadata. The binary form
//! stores column headers, row labels, a cell-offset matrix, and a shared string
//! table.
//!
//! ## Shape of the binary form
//!
//! Six blocks and no offsets to any of them: signature, column headers, a row
//! count, row labels, a cell offset matrix, and a shared string table. Parsing
//! is strictly sequential, so a malformed block does not cause one bad lookup,
//! it invalidates everything after it.
//!
//! Cell offsets are `u16`, which caps the string table at 64 KiB. Deduplication
//! is what keeps real tables inside that, since a 2DA column is typically a few
//! distinct values repeated down thousands of rows -- which is why this writer
//! deduplicates rather than merely producing deterministic output. Writing each
//! cell's string separately can overflow a table the game ships happily.
//!
//! Block contents and the text form's differences are in
//! `docs/src/formats/text/2da.md`, with the engine's own load sequence.

mod reader;
mod writer;

pub use reader::{
    read_twoda, read_twoda_from_bytes, read_twoda_from_bytes_with_options, read_twoda_with_options,
};
pub use writer::{
    write_twoda, write_twoda_to_vec, write_twoda_to_vec_with_options, write_twoda_with_options,
};

use std::io::Read;
use thiserror::Error;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use rakata_core::{DecodeTextError, EncodeTextError, TextEncoding};

use crate::binary::{self, DecodeBinary, EncodeBinary};

/// 2DA file type marker.
const TWODA_MAGIC: [u8; 4] = *b"2DA ";
/// Binary 2DA format version used by KotOR.
const TWODA_VERSION_V2B: [u8; 4] = *b"V2.b";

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
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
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
    ///
    /// # Errors
    ///
    /// [`TwoDaBinaryError::InvalidTable`] when `cells` is not as wide as the
    /// header list, naming both widths. Nothing is appended in that case. The
    /// cell contents are not checked here; a NUL or a tab inside one is
    /// refused later, by the writer.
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
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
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

impl From<binary::BinaryLayoutError> for TwoDaBinaryError {
    fn from(error: binary::BinaryLayoutError) -> Self {
        Self::InvalidHeader(error.to_string())
    }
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

//
// Serde Support (CSV/JSON)
//

#[cfg(feature = "serde")]
mod serde_impl {
    use super::*;

    pub mod csv_impl {
        use super::*;
        use csv::{ReaderBuilder, StringRecord, WriterBuilder};
        use std::io::{Cursor, Write};

        /// Reads a 2DA from CSV format.
        ///
        /// # Errors
        ///
        /// [`TwoDaBinaryError::InvalidTable`] for everything: a CSV the parser
        /// rejects, a record it cannot read, and a row whose width does not
        /// match the header row. The underlying `csv` error is carried as its
        /// text rather than as a typed source, so a caller can show it and not
        /// match on it.
        pub fn read_twoda_from_csv<R: Read>(reader: &mut R) -> Result<TwoDa, TwoDaBinaryError> {
            let mut csv_reader = ReaderBuilder::new()
                .has_headers(true)
                .flexible(true)
                .trim(::csv::Trim::All)
                .from_reader(reader);

            let headers: Vec<String> = csv_reader
                .headers()
                .map_err(|e| TwoDaBinaryError::InvalidTable(e.to_string()))?
                .iter()
                .map(|s| s.to_string())
                .collect();

            // Interoperability Convention:
            // The first column in 2DA CSVs is reserved for the row label.
            // Some tools explicitly name it "label", while others leave it implicit.
            // The first column is always stripped from the header list and treated as metadata.
            let actual_headers = if headers.is_empty() {
                Vec::new()
            } else {
                headers[1..].to_vec()
            };

            let mut twoda = TwoDa::new(actual_headers);

            for result in csv_reader.records() {
                let record = result.map_err(|e| TwoDaBinaryError::InvalidTable(e.to_string()))?;
                if record.is_empty() {
                    continue;
                }

                // First field is the row label
                let label = record.get(0).unwrap_or_default().to_string();
                // Remaining fields are cells
                let cells: Vec<String> = record.iter().skip(1).map(|s| s.to_string()).collect();

                // Ensure row width matches the header count.
                if cells.len() != twoda.headers.len() {
                    return Err(TwoDaBinaryError::InvalidTable(format!(
                        "row width mismatch: expected {}, got {}",
                        twoda.headers.len(),
                        cells.len()
                    )));
                }

                twoda.push_row(label, cells)?;
            }

            Ok(twoda)
        }

        /// Writes a 2DA to CSV format.
        ///
        /// # Errors
        ///
        /// [`TwoDaBinaryError::InvalidTable`] for a table the binary format
        /// cannot express, checked in full before anything is written, and
        /// for a write or flush the `csv` writer refuses. The same validation
        /// as the binary writer, so a table that will not round-trip through
        /// one will not round-trip through the other.
        pub fn write_twoda_to_csv<W: Write>(
            writer: &mut W,
            twoda: &TwoDa,
        ) -> Result<(), TwoDaBinaryError> {
            validate_twoda(twoda)?;

            let mut csv_writer = WriterBuilder::new().has_headers(true).from_writer(writer);

            // Write header row: label column + actual column headers
            let mut header_record = StringRecord::new();
            header_record.push_field("label");
            for header in &twoda.headers {
                header_record.push_field(header);
            }
            csv_writer
                .write_record(&header_record)
                .map_err(|e| TwoDaBinaryError::InvalidTable(e.to_string()))?;

            // Write data rows
            for row in &twoda.rows {
                let mut record = StringRecord::new();
                record.push_field(&row.label);
                for cell in &row.cells {
                    record.push_field(cell);
                }
                csv_writer
                    .write_record(&record)
                    .map_err(|e| TwoDaBinaryError::InvalidTable(e.to_string()))?;
            }

            csv_writer
                .flush()
                .map_err(|e| TwoDaBinaryError::InvalidTable(e.to_string()))?;

            Ok(())
        }

        /// Serializes a 2DA to a CSV byte vector.
        ///
        /// # Errors
        ///
        /// The same as [`write_twoda_to_csv`].
        pub fn write_twoda_to_csv_vec(twoda: &TwoDa) -> Result<Vec<u8>, TwoDaBinaryError> {
            let mut cursor = Cursor::new(Vec::new());
            write_twoda_to_csv(&mut cursor, twoda)?;
            Ok(cursor.into_inner())
        }

        /// Parses a 2DA from CSV bytes.
        ///
        /// # Errors
        ///
        /// The same as [`read_twoda_from_csv`].
        pub fn read_twoda_from_csv_bytes(bytes: &[u8]) -> Result<TwoDa, TwoDaBinaryError> {
            let mut cursor = Cursor::new(bytes);
            read_twoda_from_csv(&mut cursor)
        }
    }

    pub mod json_impl {
        use super::*;
        use serde_json::{from_slice, from_str, to_string_pretty, to_vec};

        /// Serializes a 2DA to JSON.
        ///
        /// # Errors
        ///
        /// [`TwoDaBinaryError::InvalidTable`] carrying the `serde_json`
        /// message. A `TwoDa` is strings all the way down, so nothing in it
        /// resists serialization and this arm is not reachable in practice.
        pub fn write_twoda_to_json(twoda: &TwoDa) -> Result<String, TwoDaBinaryError> {
            to_string_pretty(twoda).map_err(|e| TwoDaBinaryError::InvalidTable(e.to_string()))
        }

        /// Serializes a 2DA to JSON bytes.
        ///
        /// # Errors
        ///
        /// The same as [`write_twoda_to_json`].
        pub fn write_twoda_to_json_vec(twoda: &TwoDa) -> Result<Vec<u8>, TwoDaBinaryError> {
            to_vec(twoda).map_err(|e| TwoDaBinaryError::InvalidTable(e.to_string()))
        }

        /// Deserializes a 2DA from JSON.
        ///
        /// # Errors
        ///
        /// [`TwoDaBinaryError::InvalidTable`] carrying the `serde_json`
        /// message, for JSON that is malformed or does not have a `TwoDa`'s
        /// shape. No 2DA-level validation runs here, so a table this accepts
        /// can still be refused by the writer.
        pub fn read_twoda_from_json(json: &str) -> Result<TwoDa, TwoDaBinaryError> {
            from_str(json).map_err(|e| TwoDaBinaryError::InvalidTable(e.to_string()))
        }

        /// Deserializes a 2DA from JSON bytes.
        ///
        /// # Errors
        ///
        /// The same as [`read_twoda_from_json`].
        pub fn read_twoda_from_json_bytes(bytes: &[u8]) -> Result<TwoDa, TwoDaBinaryError> {
            from_slice(bytes).map_err(|e| TwoDaBinaryError::InvalidTable(e.to_string()))
        }
    }
}

#[cfg(feature = "serde")]
pub use serde_impl::csv_impl::{
    read_twoda_from_csv, read_twoda_from_csv_bytes, write_twoda_to_csv, write_twoda_to_csv_vec,
};

#[cfg(feature = "serde")]
pub use serde_impl::json_impl::{
    read_twoda_from_json, read_twoda_from_json_bytes, write_twoda_to_json, write_twoda_to_json_vec,
};

/// Auto-detects the format from file extension and reads accordingly.
///
/// Supported extensions (case-insensitive):
/// - `.2da`, `.bif`, `.mod`, `.erf`, `.rim` (or unknown) -> binary 2DA
/// - `.csv` -> CSV format
/// - `.json` -> JSON format
///
/// # Errors
///
/// Whatever the format it dispatches to reports. Without the `serde` feature,
/// `.csv` and `.json` are [`TwoDaBinaryError::InvalidTable`] saying the
/// feature is needed, rather than falling through to the binary reader.
///
/// An unrecognised extension is read as binary rather than refused, so a name
/// that names no format fails as a bad 2DA rather than as a bad name.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_twoda_auto<R: Read>(
    reader: &mut R,
    name_or_extension: &str,
) -> Result<TwoDa, TwoDaBinaryError> {
    let ext = if let Some(idx) = name_or_extension.rfind('.') {
        &name_or_extension[idx + 1..]
    } else {
        name_or_extension
    };

    match ext.to_lowercase().as_str() {
        "csv" => {
            #[cfg(feature = "serde")]
            {
                read_twoda_from_csv(reader)
            }
            #[cfg(not(feature = "serde"))]
            Err(TwoDaBinaryError::InvalidTable(
                "CSV format requires serde feature".into(),
            ))
        }
        "json" => {
            #[cfg(feature = "serde")]
            {
                // JSON requires reading to end to parse
                let mut bytes = Vec::new();
                reader.read_to_end(&mut bytes)?;
                read_twoda_from_json_bytes(&bytes)
            }
            #[cfg(not(feature = "serde"))]
            Err(TwoDaBinaryError::InvalidTable(
                "JSON format requires serde feature".into(),
            ))
        }
        _ => read_twoda(reader),
    }
}
