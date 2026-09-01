//! TLK V3.0 binary reader and writer.
//!
//! TLK is the global talk table format used for localized game strings.
//! Entries store flags, optional voice-over resrefs, and text offsets into a
//! shared string blob.
//!
//! ## Shape of the container
//!
//! A fixed 20-byte header, an entry table starting immediately after it, and a
//! text blob at `entries_offset`. Each entry's `text_offset` is measured from
//! the blob rather than from the start of the file, so the two offsets compose
//! rather than one superseding the other.
//!
//! Two things to know before touching a reader here. The engine does not
//! validate the version tag but does use it to pick the entry stride, so a
//! mistyped version parses at the wrong width instead of failing. And there is
//! no encoding declaration in the file at all: `language_id` selects it, and we
//! enforce that mapping strictly rather than guessing, so a mislabelled table
//! fails loudly instead of producing mojibake.
//!
//! Byte-level field maps for the header and the entry record live in
//! `docs/src/formats/text/tlk.md`, with the engine's own load sequence.

mod reader;
mod writer;

pub use reader::{read_tlk, read_tlk_from_bytes};
pub use writer::{write_tlk, write_tlk_to_vec};

use thiserror::Error;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use rakata_core::{DecodeTextError, EncodeTextError, LanguageId, ResRef, ResRefError};

use crate::binary::{self, DecodeBinary, EncodeBinary};

/// TLK file type marker.
const TLK_MAGIC: [u8; 4] = *b"TLK ";
/// TLK format version used by KotOR.
const TLK_VERSION_V3: [u8; 4] = *b"V3.0";
/// TLK header size in bytes.
const FILE_HEADER_SIZE: usize = 20;
/// Per-entry header size in bytes.
const ENTRY_SIZE: usize = 40;

/// In-memory representation of a TLK talk table.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Tlk {
    /// Language identifier stored in TLK header.
    pub language_id: LanguageId,
    /// Ordered string entries (stringref index = vector index).
    pub entries: Vec<TlkEntry>,
}

impl Tlk {
    /// Creates an empty TLK with the provided language identifier.
    pub fn new(language_id: impl Into<LanguageId>) -> Self {
        Self {
            language_id: language_id.into(),
            entries: Vec::new(),
        }
    }
}

impl DecodeBinary for Tlk {
    type Error = TlkBinaryError;

    fn decode_binary(bytes: &[u8]) -> Result<Self, Self::Error> {
        read_tlk_from_bytes(bytes)
    }
}

impl EncodeBinary for Tlk {
    type Error = TlkBinaryError;

    fn encode_binary(&self) -> Result<Vec<u8>, Self::Error> {
        write_tlk_to_vec(self)
    }
}

/// One TLK string entry and its metadata flags.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct TlkEntry {
    /// Localized text payload.
    pub text: String,
    /// Voice-over resource reference.
    pub voiceover: ResRef,
    /// TLK flag bit 0: text present.
    pub text_present: bool,
    /// TLK flag bit 1: sound present.
    pub sound_present: bool,
    /// TLK flag bit 2: sound length present.
    pub sound_length_present: bool,
    /// Voice-over length in seconds.
    pub sound_length: f32,
    /// Entry offset 0x14: volume variance (u32, reserved -- written by engine, not semantically used).
    pub volume_var: u32,
    /// Entry offset 0x18: pitch variance (u32, reserved -- written by engine, not semantically used).
    pub pitch_var: u32,
}

impl TlkEntry {
    /// Creates a TLK entry with sensible default flags from content.
    pub fn new(text: impl Into<String>, voiceover: ResRef) -> Self {
        let text = text.into();
        Self {
            text_present: !text.is_empty(),
            sound_present: !voiceover.is_blank(),
            sound_length_present: false,
            sound_length: 0.0,
            volume_var: 0,
            pitch_var: 0,
            text,
            voiceover,
        }
    }

    /// Returns a canonicalized entry that enforces internally consistent flags.
    pub fn normalized(&self) -> Self {
        let mut normalized = self.clone();
        normalized.text_present = !normalized.text.is_empty();
        normalized.sound_present = !normalized.voiceover.is_blank();
        if !normalized.sound_present {
            normalized.sound_length_present = false;
            normalized.sound_length = 0.0;
        } else {
            normalized.sound_length_present =
                normalized.sound_length_present || normalized.sound_length != 0.0;
        }
        normalized
    }
}

/// Errors produced while parsing or serializing TLK binary data.
#[derive(Debug, Error)]
pub enum TlkBinaryError {
    /// I/O read/write failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Header magic does not match `TLK `.
    #[error("invalid TLK magic: {0:?}")]
    InvalidMagic([u8; 4]),
    /// Header version is unsupported.
    #[error("invalid TLK version: {0:?}")]
    InvalidVersion([u8; 4]),
    /// Header/offset table is structurally invalid.
    #[error("invalid TLK header: {0}")]
    InvalidHeader(String),
    /// Value cannot be represented in binary field width.
    #[error("value overflow while writing field `{0}`")]
    ValueOverflow(&'static str),
    /// Language ID maps to a text encoding that is not currently supported.
    #[error("unsupported TLK language id {0} for text encoding")]
    UnsupportedLanguageEncoding(u32),
    /// Entry text contains characters that cannot be represented in the selected encoding.
    #[error("entry {entry_index} text encoding failed: {source}")]
    TextEncoding {
        /// Index of the entry that failed to encode.
        entry_index: usize,
        /// Source encoding error with exact character location.
        #[source]
        source: EncodeTextError,
    },
    /// Entry text bytes could not be decoded without data loss.
    #[error("entry {entry_index} text decoding failed: {source}")]
    TextDecoding {
        /// Index of the entry that failed to decode.
        entry_index: usize,
        /// Source decoding error with byte position details.
        #[source]
        source: DecodeTextError,
    },
    /// Entry sound resref bytes decoded but failed ResRef validation.
    #[error("entry {entry_index} sound resref `{value}` failed validation: {source}")]
    InvalidSoundResRef {
        /// Index of the entry that failed to decode.
        entry_index: usize,
        /// Decoded sound resref token.
        value: String,
        /// ResRef validation error.
        #[source]
        source: ResRefError,
    },
}

impl From<binary::BinaryLayoutError> for TlkBinaryError {
    fn from(error: binary::BinaryLayoutError) -> Self {
        Self::InvalidHeader(error.to_string())
    }
}

//
// Serde Support (JSON)
//

#[cfg(feature = "serde")]
mod serde_impl {
    use super::*;
    use serde_json::{from_slice, from_str, to_string_pretty, to_vec};

    /// Serializes a TLK to JSON string.
    ///
    /// # Errors
    ///
    /// [`TlkBinaryError::Io`] wrapping the `serde_json` message, which is the
    /// variant this reaches for rather than one of its own. A `Tlk` holds
    /// nothing that resists serialization, so it is not reachable in practice.
    pub fn write_tlk_to_json(tlk: &Tlk) -> Result<String, TlkBinaryError> {
        to_string_pretty(tlk).map_err(|e| TlkBinaryError::Io(std::io::Error::other(e)))
    }

    /// Serializes a TLK to JSON bytes.
    ///
    /// # Errors
    ///
    /// The same as [`write_tlk_to_json`].
    pub fn write_tlk_to_json_vec(tlk: &Tlk) -> Result<Vec<u8>, TlkBinaryError> {
        to_vec(tlk).map_err(|e| TlkBinaryError::Io(std::io::Error::other(e)))
    }

    /// Deserializes a TLK from JSON string.
    ///
    /// # Errors
    ///
    /// [`TlkBinaryError::Io`] wrapping the `serde_json` message, for JSON that
    /// is malformed or does not have a `Tlk`'s shape. Nothing checks the
    /// result against the binary format's limits, so a table this accepts can
    /// still be refused by [`write_tlk`](crate::tlk::write_tlk).
    pub fn read_tlk_from_json(json: &str) -> Result<Tlk, TlkBinaryError> {
        from_str(json).map_err(|e| TlkBinaryError::Io(std::io::Error::other(e)))
    }

    /// Deserializes a TLK from JSON bytes.
    ///
    /// # Errors
    ///
    /// The same as [`read_tlk_from_json`].
    pub fn read_tlk_from_json_bytes(bytes: &[u8]) -> Result<Tlk, TlkBinaryError> {
        from_slice(bytes).map_err(|e| TlkBinaryError::Io(std::io::Error::other(e)))
    }
}

#[cfg(feature = "serde")]
pub use serde_impl::{
    read_tlk_from_json, read_tlk_from_json_bytes, write_tlk_to_json, write_tlk_to_json_vec,
};
