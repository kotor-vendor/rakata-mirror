//! Shared binary helpers and lightweight codec traits.
//!
//! This module is the low-level utility layer used across format modules for:
//! - checked primitive reads (`u16`, `u32`, `u64`, `f32`, fourcc),
//! - bounds validation for offset/size pairs,
//! - narrow encode/decode traits used for composition.
//!
//! ## Layering Overview
//! ```text
//! format module (erf/rim/gff/tlk/twoda)
//!   -> format-specific error mapping
//!   -> binary::{read_*, write_*, check_*}
//!   -> raw byte slice / writer
//! ```

use std::io::Write;
use thiserror::Error;

use rakata_core::{encode_text, EncodeTextError, TextEncoding};

/// Shared binary layout/read error used by low-level format helpers.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BinaryLayoutError {
    /// Integer/index arithmetic overflow while computing offsets or sizes.
    #[error("{0} overflow")]
    Overflow(&'static str),
    /// Requested read exceeds available input bytes.
    #[error("unexpected EOF while reading {0}")]
    UnexpectedEof(&'static str),
    /// Named region exceeds the allowed bounds.
    #[error("{0} exceeds file bounds")]
    BoundsExceeded(String),
}

/// Minimal decode trait for binary format value types.
pub trait DecodeBinary: Sized {
    /// Error type used by the format.
    type Error;

    /// Decodes a value from raw bytes.
    ///
    /// # Errors
    ///
    /// [`Self::Error`], on terms the implementing format decides. Trailing
    /// bytes past the value are the implementation's to accept or refuse.
    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error>;
}

/// Minimal encode trait for binary format value types.
pub trait EncodeBinary {
    /// Error type used by the format.
    type Error;

    /// Encodes a value into an owned byte buffer.
    ///
    /// # Errors
    ///
    /// [`Self::Error`], on terms the implementing format decides. There is no
    /// I/O here, so a failure is a value the format cannot represent.
    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error>;
}

/// Validates that `[offset, offset + size)` is within `total_len`.
///
/// # Errors
///
/// [`BinaryLayoutError::BoundsExceeded`] carrying `label`, both for a range
/// that runs past the end and for one whose end overflows `usize`.
pub fn check_range_in_bounds(
    total_len: usize,
    offset: usize,
    size: usize,
    label: &str,
) -> Result<(), BinaryLayoutError> {
    if offset.checked_add(size).is_none_or(|end| end > total_len) {
        return Err(BinaryLayoutError::BoundsExceeded(label.to_string()));
    }
    Ok(())
}

/// Validates that `[offset, offset + size)` is within `bytes`.
///
/// # Errors
///
/// [`BinaryLayoutError::BoundsExceeded`] carrying `label`, on the terms
/// [`check_range_in_bounds`] gives.
pub fn check_slice_in_bounds(
    bytes: &[u8],
    offset: usize,
    size: usize,
    label: &str,
) -> Result<(), BinaryLayoutError> {
    check_range_in_bounds(bytes.len(), offset, size, label)
}

/// Converts a 32-bit offset/count value to `usize` with overflow checking.
///
/// # Errors
///
/// [`BinaryLayoutError::Overflow`] carrying `field` where `usize` is narrower
/// than 32 bits. Unreachable on the targets this workspace builds for, and
/// checked so that a 16-bit one would fail rather than truncate.
pub fn checked_to_usize(value: u32, field: &'static str) -> Result<usize, BinaryLayoutError> {
    usize::try_from(value).map_err(|_| BinaryLayoutError::Overflow(field))
}

/// Reads a 4-byte tag at `offset`.
///
/// # Errors
///
/// [`BinaryLayoutError::UnexpectedEof`] when fewer than four bytes remain.
pub fn read_fourcc(bytes: &[u8], offset: usize) -> Result<[u8; 4], BinaryLayoutError> {
    read_array::<4>(bytes, offset, "fourcc")
}

/// Validates that a parsed fourcc exactly matches `expected`.
///
/// # Errors
///
/// `Err(actual)` on a mismatch, so callers can map it into a format-specific
/// error variant without re-reading the source bytes.
pub fn expect_fourcc(actual: [u8; 4], expected: [u8; 4]) -> Result<(), [u8; 4]> {
    if actual == expected {
        Ok(())
    } else {
        Err(actual)
    }
}

/// Validates that a parsed fourcc matches one of `expected`.
///
/// # Errors
///
/// `Err(actual)` when no candidate matches.
pub fn expect_any_fourcc(actual: [u8; 4], expected: &[[u8; 4]]) -> Result<(), [u8; 4]> {
    if expected.contains(&actual) {
        Ok(())
    } else {
        Err(actual)
    }
}

/// Reads little-endian `u16` at `offset`.
///
/// # Errors
///
/// [`BinaryLayoutError::UnexpectedEof`] when fewer than two bytes remain.
pub fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, BinaryLayoutError> {
    Ok(u16::from_le_bytes(read_array::<2>(bytes, offset, "u16")?))
}

/// Reads a single byte at `offset`.
///
/// # Errors
///
/// [`BinaryLayoutError::UnexpectedEof`] when `offset` is past the end.
pub fn read_u8(bytes: &[u8], offset: usize) -> Result<u8, BinaryLayoutError> {
    read_array::<1>(bytes, offset, "u8").map(|[b]| b)
}

/// Reads little-endian `u32` at `offset`.
///
/// # Errors
///
/// [`BinaryLayoutError::UnexpectedEof`] when fewer than four bytes remain.
pub fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, BinaryLayoutError> {
    Ok(u32::from_le_bytes(read_array::<4>(bytes, offset, "u32")?))
}

/// Reads little-endian `u64` at `offset`.
///
/// # Errors
///
/// [`BinaryLayoutError::UnexpectedEof`] when fewer than eight bytes remain.
pub fn read_u64(bytes: &[u8], offset: usize) -> Result<u64, BinaryLayoutError> {
    Ok(u64::from_le_bytes(read_array::<8>(bytes, offset, "u64")?))
}

/// Reads little-endian `i32` at `offset`.
///
/// # Errors
///
/// [`BinaryLayoutError::UnexpectedEof`] when fewer than four bytes remain.
pub fn read_i32(bytes: &[u8], offset: usize) -> Result<i32, BinaryLayoutError> {
    Ok(i32::from_le_bytes(read_array::<4>(bytes, offset, "i32")?))
}

/// Reads little-endian `f32` at `offset`.
///
/// # Errors
///
/// [`BinaryLayoutError::UnexpectedEof`] when fewer than four bytes remain. Any
/// four bytes decode, `NaN` and the infinities included.
pub fn read_f32(bytes: &[u8], offset: usize) -> Result<f32, BinaryLayoutError> {
    Ok(f32::from_le_bytes(read_array::<4>(bytes, offset, "f32")?))
}

/// Writes a single byte.
///
/// # Errors
///
/// Propagates the writer's I/O error.
pub fn write_u8<W: Write>(writer: &mut W, value: u8) -> std::io::Result<()> {
    writer.write_all(&[value])
}

/// Writes little-endian `u16`.
///
/// # Errors
///
/// Propagates the writer's I/O error.
pub fn write_u16<W: Write>(writer: &mut W, value: u16) -> std::io::Result<()> {
    writer.write_all(&value.to_le_bytes())
}

/// Writes little-endian `u32`.
///
/// # Errors
///
/// Propagates the writer's I/O error.
pub fn write_u32<W: Write>(writer: &mut W, value: u32) -> std::io::Result<()> {
    writer.write_all(&value.to_le_bytes())
}

/// Writes little-endian `i32`.
///
/// # Errors
///
/// Propagates the writer's I/O error.
pub fn write_i32<W: Write>(writer: &mut W, value: i32) -> std::io::Result<()> {
    writer.write_all(&value.to_le_bytes())
}

/// Writes little-endian `u64`.
///
/// # Errors
///
/// Propagates the writer's I/O error.
pub fn write_u64<W: Write>(writer: &mut W, value: u64) -> std::io::Result<()> {
    writer.write_all(&value.to_le_bytes())
}

/// Writes little-endian `f32`.
///
/// # Errors
///
/// Propagates the writer's I/O error.
pub fn write_f32<W: Write>(writer: &mut W, value: f32) -> std::io::Result<()> {
    writer.write_all(&value.to_le_bytes())
}

/// Writes a 4-byte tag.
///
/// # Errors
///
/// Propagates the writer's I/O error.
pub fn write_fourcc<W: Write>(writer: &mut W, tag: [u8; 4]) -> std::io::Result<()> {
    writer.write_all(&tag)
}

/// Reads a null-terminated string from a fixed-size field in a byte buffer.
///
/// Scans up to `max_len` bytes starting at `offset` for the first null byte,
/// then decodes the preceding bytes as Windows-1252 (the engine's native
/// codepage). If no null byte is found, the entire `max_len` slice is decoded.
///
/// This is the standard binary format string primitive used across KotOR
/// formats (model names, texture names, resource labels, etc.).
pub fn read_fixed_c_string(bytes: &[u8], offset: usize, max_len: usize) -> String {
    let end = (offset + max_len).min(bytes.len());
    let slice = &bytes[offset..end];
    let nul_pos = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    rakata_core::text::decode_text(&slice[..nul_pos], TextEncoding::Windows1252)
}

/// Reads a variable-length null-terminated string from a byte buffer.
///
/// Scans from `offset` to the first null byte (or end of buffer), then
/// decodes the preceding bytes as Windows-1252.
pub fn read_c_string(bytes: &[u8], offset: usize) -> String {
    let end = bytes[offset..]
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(bytes.len() - offset);
    rakata_core::text::decode_text(&bytes[offset..offset + end], TextEncoding::Windows1252)
}

/// Writes a null-terminated string into a fixed-size field, zero-padded.
///
/// Truncates `s` to `field_size - 1` bytes to guarantee a null terminator.
/// The remaining bytes are filled with zeros.
///
/// # Errors
///
/// Propagates the writer's I/O error. Truncation is not one: an over-long `s`
/// is cut silently.
pub fn write_fixed_c_string<W: Write>(
    writer: &mut W,
    s: &str,
    field_size: usize,
) -> std::io::Result<()> {
    let bytes = s.as_bytes();
    let write_len = bytes.len().min(field_size.saturating_sub(1));
    writer.write_all(&bytes[..write_len])?;
    let pad = field_size - write_len;
    for _ in 0..pad {
        writer.write_all(&[0])?;
    }
    Ok(())
}

/// Encodes `text` as Windows-1252 and writes it to `writer`.
///
/// # Errors
///
/// Whatever `map_text_error` builds from `context` where a character has no
/// Windows-1252 form, and the writer's I/O error converted through
/// `From<std::io::Error>`. Encoding runs first, so a text failure writes
/// nothing.
pub fn write_cp1252<W: Write, E, F>(
    writer: &mut W,
    text: &str,
    context: String,
    map_text_error: F,
) -> Result<(), E>
where
    E: From<std::io::Error>,
    F: FnOnce(String, EncodeTextError) -> E,
{
    let encoded = encode_text(text, TextEncoding::Windows1252)
        .map_err(|source| map_text_error(context, source))?;
    writer.write_all(&encoded).map_err(E::from)
}

/// Returns `true` when two resource keys match by type and ASCII
/// case-insensitive resource name.
pub fn matches_resource_key<T: Eq>(
    entry_resref: &str,
    entry_type: T,
    query_resref: &str,
    query_type: T,
) -> bool {
    entry_type == query_type && entry_resref.eq_ignore_ascii_case(query_resref)
}

fn read_array<const N: usize>(
    bytes: &[u8],
    offset: usize,
    context: &'static str,
) -> Result<[u8; N], BinaryLayoutError> {
    let end = offset
        .checked_add(N)
        .ok_or(BinaryLayoutError::Overflow(context))?;
    let raw = bytes
        .get(offset..end)
        .ok_or(BinaryLayoutError::UnexpectedEof(context))?;
    let mut out = [0_u8; N];
    out.copy_from_slice(raw);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_primitives_from_little_endian_bytes() {
        let bytes = [
            b'R', b'I', b'M', b' ', // fourcc
            0x34, 0x12, // u16
            0x78, 0x56, 0x34, 0x12, // u32
            0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01, // u64
            0x00, 0x00, 0x80, 0x3f, // f32 = 1.0
        ];

        assert_eq!(read_fourcc(&bytes, 0).expect("fourcc"), *b"RIM ");
        assert_eq!(read_u16(&bytes, 4).expect("u16"), 0x1234);
        assert_eq!(read_u32(&bytes, 6).expect("u32"), 0x1234_5678);
        assert_eq!(read_u64(&bytes, 10).expect("u64"), 0x0102_0304_0506_0708);
        assert_eq!(read_f32(&bytes, 18).expect("f32"), 1.0);
    }

    #[test]
    fn validates_single_or_multiple_fourcc_values() {
        assert_eq!(expect_fourcc(*b"RIM ", *b"RIM "), Ok(()));
        assert_eq!(expect_fourcc(*b"RIM ", *b"GFF "), Err(*b"RIM "));

        assert_eq!(expect_any_fourcc(*b"V1.1", &[*b"V1  ", *b"V1.1"]), Ok(()));
        assert_eq!(
            expect_any_fourcc(*b"V9.9", &[*b"V1  ", *b"V1.1"]),
            Err(*b"V9.9")
        );
    }

    #[test]
    fn reports_eof_and_overflow_for_invalid_reads() {
        let bytes = [0_u8; 4];

        let eof = read_u32(&bytes, 2).expect_err("expected EOF");
        assert!(matches!(eof, BinaryLayoutError::UnexpectedEof("u32")));

        let overflow = read_u32(&bytes, usize::MAX).expect_err("expected overflow");
        assert!(matches!(overflow, BinaryLayoutError::Overflow("u32")));
    }

    #[test]
    fn validates_slice_bounds() {
        let bytes = [0_u8; 16];

        check_slice_in_bounds(&bytes, 4, 8, "table").expect("in bounds");

        let err = check_slice_in_bounds(&bytes, 12, 8, "table").expect_err("must fail");
        assert_eq!(err, BinaryLayoutError::BoundsExceeded("table".into()));
    }

    #[test]
    fn converts_u32_to_usize_with_error() {
        assert_eq!(checked_to_usize(42, "count").expect("convert"), 42usize);
    }

    #[test]
    fn writes_little_endian_primitives() {
        let mut out = Vec::new();
        write_u8(&mut out, 0xAB).expect("write u8");
        write_u16(&mut out, 0x1234).expect("write u16");
        write_u32(&mut out, 0x1234_5678).expect("write u32");
        write_u64(&mut out, 0x0102_0304_0506_0708).expect("write u64");
        write_f32(&mut out, 1.0_f32).expect("write f32");
        write_fourcc(&mut out, *b"RIM ").expect("write fourcc");
        assert_eq!(
            out,
            vec![
                0xAB, // u8
                0x34, 0x12, // u16
                0x78, 0x56, 0x34, 0x12, // u32
                0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01, // u64
                0x00, 0x00, 0x80, 0x3f, // f32 = 1.0
                b'R', b'I', b'M', b' ', // fourcc
            ]
        );
    }

    #[derive(Debug, PartialEq, Eq)]
    enum Cp1252TestError {
        Io,
        Encode { context: String },
    }

    impl From<std::io::Error> for Cp1252TestError {
        fn from(_value: std::io::Error) -> Self {
            Self::Io
        }
    }

    #[test]
    fn writes_cp1252_text_with_context_mapping() {
        let mut out = Vec::new();
        write_cp1252(&mut out, "café", "payload".into(), |context, _source| {
            Cp1252TestError::Encode { context }
        })
        .expect("cp1252 should encode");
        assert_eq!(out, b"caf\xe9");
    }

    #[test]
    fn reports_cp1252_encoding_failures_with_context() {
        let mut out = Vec::new();
        let err = write_cp1252(
            &mut out,
            "emoji \u{1f600}",
            "payload".into(),
            |context, _source| Cp1252TestError::Encode { context },
        )
        .expect_err("must fail");
        assert_eq!(
            err,
            Cp1252TestError::Encode {
                context: "payload".into()
            }
        );
    }

    #[test]
    fn matches_resource_keys_case_insensitively() {
        assert!(matches_resource_key(
            "P_Bastila",
            2014_u16,
            "p_bastila",
            2014_u16
        ));
        assert!(!matches_resource_key(
            "P_Bastila",
            2014_u16,
            "p_bastila",
            2015_u16
        ));
        assert!(!matches_resource_key(
            "P_Bastila",
            2014_u16,
            "p_carth",
            2014_u16
        ));
    }
}
