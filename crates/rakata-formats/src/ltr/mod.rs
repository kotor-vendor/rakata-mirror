//! LTR binary reader and writer.
//!
//! LTR resources store third-order Markov probability tables used by KotOR
//! name generation.
//!
//! ## Shape of the container
//!
//! A 9-byte header, then three probability blocks of first, second and third
//! Markov order. Nothing points anywhere: every size falls out of the header's
//! `letter_count`, so the whole file is positional.
//!
//! The recurring factor of three is position within a name -- start, middle and
//! end each carry their own distribution. At KotOR's 28 letters the blocks are
//! `3 x 28`, `28 x (3 x 28)` and `28 x 28 x (3 x 28)` floats, which makes every
//! file exactly 273,177 bytes. The engine closes its read by asserting the final
//! offset equals the buffer length, so there is no slack: a file a byte off is
//! rejected rather than partially accepted.
//!
//! Byte-level field maps live in `docs/src/formats/text/ltr.md`, with the
//! engine's own load sequence.

mod reader;
mod writer;

pub use reader::{read_ltr, read_ltr_from_bytes};
pub use writer::{write_ltr, write_ltr_to_vec};

use std::array::from_fn;
use thiserror::Error;

use crate::binary::{DecodeBinary, EncodeBinary};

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
