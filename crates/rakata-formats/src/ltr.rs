//! LTR binary reader and writer.
//!
//! LTR resources store third-order Markov probability tables used by KotOR
//! name generation.
//!
//! ## Format Layout
//! ```text
//! +------------------------------+ 0x0000
//! | Header (9 bytes)             |
//! +------------------------------+ 0x0009
//! | Singles block                |
//! | 3 * 28 * f32                 |
//! +------------------------------+
//! | Doubles blocks               |
//! | 28 * (3 * 28 * f32)          |
//! +------------------------------+
//! | Triples blocks               |
//! | 28 * 28 * (3 * 28 * f32)     |
//! +------------------------------+
//! ```
//!
//! ## Header (9 bytes)
//! ```text
//! 0x00..0x04  magic         "LTR "
//! 0x04..0x08  version       "V1.0"
//! 0x08..0x09  letter_count  (u8, KotOR expects 28)
//! ```

use std::array::from_fn;
use std::io::{Cursor, Read, Write};
use thiserror::Error;

use crate::binary::{self, write_f32, write_u8, DecodeBinary, EncodeBinary};

/// KotOR LTR header size in bytes.
const FILE_HEADER_SIZE: usize = 9;
/// LTR file signature.
const LTR_MAGIC: [u8; 4] = *b"LTR ";
/// LTR version used by KotOR.
const LTR_VERSION_V10: [u8; 4] = *b"V1.0";
/// Number of letters in KotOR LTR tables (`a-z`, `'`, `-`).
pub const LTR_CHARACTER_COUNT: usize = 28;
const LTR_CHARACTER_COUNT_U8: u8 = 28;
const PROBABILITY_SET_COUNT_PER_BLOCK: usize = 3;
const FLOAT_SIZE_BYTES: usize = std::mem::size_of::<f32>();
const BLOCK_FLOAT_COUNT: usize = LTR_CHARACTER_COUNT * PROBABILITY_SET_COUNT_PER_BLOCK;
const DOUBLE_BLOCK_COUNT: usize = LTR_CHARACTER_COUNT;
const TRIPLE_BLOCK_COUNT: usize = LTR_CHARACTER_COUNT * LTR_CHARACTER_COUNT;
const TOTAL_BLOCK_COUNT: usize = 1 + DOUBLE_BLOCK_COUNT + TRIPLE_BLOCK_COUNT;
const TOTAL_FLOAT_COUNT: usize = TOTAL_BLOCK_COUNT * BLOCK_FLOAT_COUNT;
const EXPECTED_PAYLOAD_SIZE: usize = TOTAL_FLOAT_COUNT * FLOAT_SIZE_BYTES;
const EXPECTED_FILE_SIZE: usize = FILE_HEADER_SIZE + EXPECTED_PAYLOAD_SIZE;

/// One LTR probability block.
///
/// Each block stores probabilities for one context level:
/// - `start`: probability of each character at name start,
/// - `middle`: probability of each character in middle positions,
/// - `end`: probability of each character as terminating character.
#[derive(Debug, Clone, PartialEq)]
pub struct LtrProbabilityBlock {
    /// Start-position probabilities indexed by character ID.
    pub start: [f32; LTR_CHARACTER_COUNT],
    /// Middle-position probabilities indexed by character ID.
    pub middle: [f32; LTR_CHARACTER_COUNT],
    /// End-position probabilities indexed by character ID.
    pub end: [f32; LTR_CHARACTER_COUNT],
}

impl Default for LtrProbabilityBlock {
    fn default() -> Self {
        Self {
            start: [0.0; LTR_CHARACTER_COUNT],
            middle: [0.0; LTR_CHARACTER_COUNT],
            end: [0.0; LTR_CHARACTER_COUNT],
        }
    }
}

impl LtrProbabilityBlock {
    /// Creates a zero-initialized probability block.
    pub fn new() -> Self {
        Self::default()
    }
}

/// In-memory LTR container.
#[derive(Debug, Clone, PartialEq)]
pub struct Ltr {
    /// Singles table (no previous-character context).
    pub singles: LtrProbabilityBlock,
    /// Doubles table (indexed by one previous character).
    pub doubles: Box<[LtrProbabilityBlock; LTR_CHARACTER_COUNT]>,
    /// Triples table (indexed by two previous characters).
    pub triples: Box<[[LtrProbabilityBlock; LTR_CHARACTER_COUNT]; LTR_CHARACTER_COUNT]>,
}

impl Default for Ltr {
    fn default() -> Self {
        Self {
            singles: LtrProbabilityBlock::new(),
            doubles: Box::new(from_fn(|_| LtrProbabilityBlock::new())),
            triples: Box::new(from_fn(|_| from_fn(|_| LtrProbabilityBlock::new()))),
        }
    }
}

impl Ltr {
    /// Creates an empty LTR table set.
    pub fn new() -> Self {
        Self::default()
    }
}

impl DecodeBinary for Ltr {
    type Error = LtrBinaryError;

    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error> {
        read_ltr_from_bytes(bytes)
    }
}

impl EncodeBinary for Ltr {
    type Error = LtrBinaryError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_ltr_to_vec(self)
    }
}

/// Errors produced while parsing or serializing LTR binary data.
#[derive(Debug, Error)]
pub enum LtrBinaryError {
    /// I/O read/write failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Header signature is not `LTR `.
    #[error("invalid LTR magic: {0:?}")]
    InvalidMagic([u8; 4]),
    /// Header version is unsupported.
    #[error("invalid LTR version: {0:?}")]
    InvalidVersion([u8; 4]),
    /// Header/body layout is invalid or truncated.
    #[error("invalid LTR header: {0}")]
    InvalidHeader(String),
    /// LTR content is structurally invalid.
    #[error("invalid LTR data: {0}")]
    InvalidData(String),
    /// Letter count is not supported for current KotOR scope.
    #[error("unsupported LTR letter count `{0}` (expected 28)")]
    UnsupportedLetterCount(u8),
}

/// Reads an LTR file from a reader.
///
/// The stream is consumed from its current position.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_ltr<R: Read>(reader: &mut R) -> Result<Ltr, LtrBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_ltr_from_bytes(&bytes)
}

/// Reads an LTR file directly from bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_ltr_from_bytes(bytes: &[u8]) -> Result<Ltr, LtrBinaryError> {
    if bytes.len() < FILE_HEADER_SIZE {
        return Err(LtrBinaryError::InvalidHeader(
            "file smaller than LTR header".into(),
        ));
    }

    let magic = read_fourcc(bytes, 0)?;
    if magic != LTR_MAGIC {
        return Err(LtrBinaryError::InvalidMagic(magic));
    }

    let version = read_fourcc(bytes, 4)?;
    if version != LTR_VERSION_V10 {
        return Err(LtrBinaryError::InvalidVersion(version));
    }

    let letter_count = bytes[8];
    if usize::from(letter_count) != LTR_CHARACTER_COUNT {
        return Err(LtrBinaryError::UnsupportedLetterCount(letter_count));
    }

    if bytes.len() < EXPECTED_FILE_SIZE {
        return Err(LtrBinaryError::InvalidHeader(format!(
            "file smaller than expected LTR payload: expected at least {EXPECTED_FILE_SIZE} bytes, got {}",
            bytes.len()
        )));
    }

    let mut offset = FILE_HEADER_SIZE;
    let mut ltr = Ltr::new();

    ltr.singles = read_block(bytes, &mut offset)?;
    for block in ltr.doubles.iter_mut() {
        *block = read_block(bytes, &mut offset)?;
    }
    for row in ltr.triples.iter_mut() {
        for block in row.iter_mut() {
            *block = read_block(bytes, &mut offset)?;
        }
    }

    Ok(ltr)
}

/// Writes an LTR file to a writer.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, ltr))
)]
pub fn write_ltr<W: Write>(writer: &mut W, ltr: &Ltr) -> Result<(), LtrBinaryError> {
    writer.write_all(&LTR_MAGIC)?;
    writer.write_all(&LTR_VERSION_V10)?;
    write_u8(writer, LTR_CHARACTER_COUNT_U8)?;

    write_block(writer, &ltr.singles)?;
    for block in ltr.doubles.iter() {
        write_block(writer, block)?;
    }
    for row in ltr.triples.iter() {
        for block in row.iter() {
            write_block(writer, block)?;
        }
    }

    Ok(())
}

/// Serializes an LTR file into a byte vector.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(ltr)))]
pub fn write_ltr_to_vec(ltr: &Ltr) -> Result<Vec<u8>, LtrBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_ltr(&mut cursor, ltr)?;
    Ok(cursor.into_inner())
}

fn read_fourcc(bytes: &[u8], offset: usize) -> Result<[u8; 4], LtrBinaryError> {
    binary::read_fourcc(bytes, offset).map_err(|err| LtrBinaryError::InvalidHeader(err.to_string()))
}

fn read_next_f32(bytes: &[u8], offset: &mut usize) -> Result<f32, LtrBinaryError> {
    let value = binary::read_f32(bytes, *offset)
        .map_err(|err| LtrBinaryError::InvalidData(err.to_string()))?;
    *offset = offset
        .checked_add(FLOAT_SIZE_BYTES)
        .ok_or_else(|| LtrBinaryError::InvalidData("float offset overflow".into()))?;
    Ok(value)
}

fn read_block(bytes: &[u8], offset: &mut usize) -> Result<LtrProbabilityBlock, LtrBinaryError> {
    let mut block = LtrProbabilityBlock::new();

    for chance in &mut block.start {
        *chance = read_next_f32(bytes, offset)?;
    }
    for chance in &mut block.middle {
        *chance = read_next_f32(bytes, offset)?;
    }
    for chance in &mut block.end {
        *chance = read_next_f32(bytes, offset)?;
    }

    Ok(block)
}

fn write_block<W: Write>(
    writer: &mut W,
    block: &LtrProbabilityBlock,
) -> Result<(), LtrBinaryError> {
    for chance in block
        .start
        .iter()
        .chain(block.middle.iter())
        .chain(block.end.iter())
    {
        write_f32(writer, *chance)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // TODO(ltr-fixture-parity): Add fixture-driven LTR parity tests
    fn sample_ltr() -> Ltr {
        let mut ltr = Ltr::new();
        ltr.singles.start[0] = 0.95;
        ltr.singles.middle[1] = 0.80;
        ltr.singles.end[2] = 0.40;
        ltr.doubles[3].start[4] = 0.65;
        ltr.doubles[5].middle[6] = 0.50;
        ltr.doubles[7].end[8] = 0.35;
        ltr.triples[9][10].start[11] = 0.70;
        ltr.triples[12][13].middle[14] = 0.55;
        ltr.triples[15][16].end[17] = 0.45;
        ltr
    }

    #[test]
    fn roundtrip_synthetic_ltr() {
        let ltr = sample_ltr();
        let bytes = write_ltr_to_vec(&ltr).expect("write should succeed");
        let parsed = read_ltr_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed, ltr);
    }

    #[test]
    fn writer_is_deterministic_for_synthetic_ltr() {
        let ltr = sample_ltr();
        let first = write_ltr_to_vec(&ltr).expect("first write should succeed");
        let second = write_ltr_to_vec(&ltr).expect("second write should succeed");
        assert_eq!(first, second);
    }

    #[test]
    fn read_write_roundtrip_via_io_traits() {
        let ltr = sample_ltr();
        let mut out = Vec::new();
        write_ltr(&mut out, &ltr).expect("write should succeed");
        let parsed = read_ltr(&mut Cursor::new(out)).expect("read should succeed");
        assert_eq!(parsed, ltr);
    }

    #[test]
    fn writer_emits_expected_ltr_size() {
        let ltr = Ltr::new();
        let bytes = write_ltr_to_vec(&ltr).expect("write should succeed");
        assert_eq!(bytes.len(), EXPECTED_FILE_SIZE);
    }

    #[test]
    fn rejects_invalid_magic() {
        let mut bytes = write_ltr_to_vec(&Ltr::new()).expect("write should succeed");
        bytes[0] = b'X';
        let err = read_ltr_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, LtrBinaryError::InvalidMagic(_)));
    }

    #[test]
    fn rejects_invalid_version() {
        let mut bytes = write_ltr_to_vec(&Ltr::new()).expect("write should succeed");
        bytes[4] = b'X';
        let err = read_ltr_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, LtrBinaryError::InvalidVersion(_)));
    }

    #[test]
    fn rejects_unsupported_letter_count() {
        let mut bytes = write_ltr_to_vec(&Ltr::new()).expect("write should succeed");
        bytes[8] = 26;
        let err = read_ltr_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, LtrBinaryError::UnsupportedLetterCount(26)));
    }

    #[test]
    fn rejects_truncated_payload() {
        let mut bytes = write_ltr_to_vec(&Ltr::new()).expect("write should succeed");
        bytes.truncate(bytes.len() - 1);
        let err = read_ltr_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, LtrBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn rejects_truncated_header() {
        let bytes = vec![0_u8; FILE_HEADER_SIZE - 1];
        let err = read_ltr_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, LtrBinaryError::InvalidHeader(_)));
    }
}
