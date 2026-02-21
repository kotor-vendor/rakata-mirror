//! TLK V3.0 binary reader and writer.
//!
//! TLK is the global talk table format used for localized game strings.
//! Entries store flags, optional voice-over resrefs, and text offsets into a
//! shared string blob.
//!
//! ## Format Layout
//! ```text
//! +------------------------------+ 0x0000
//! | Header (20 bytes)            |
//! | magic/version/language/count |
//! +------------------------------+ 0x0014
//! | Entry table                  |
//! | 40 bytes * entry_count       |
//! +------------------------------+ entries_offset
//! | Text blob                    |
//! | concatenated string bytes    |
//! +------------------------------+
//! ```
//!
//! ## Header (20 bytes)
//! ```text
//! 0x00..0x04  magic          ("TLK ")
//! 0x04..0x08  version        ("V3.0")
//! 0x08..0x0C  language_id    (u32)
//! 0x0C..0x10  entry_count    (u32)
//! 0x10..0x14  entries_offset (u32, text blob start)
//! ```
//!
//! ## Entry Record (40 bytes)
//! ```text
//! 0x00..0x04  flags        (u32)
//! 0x04..0x14  sound_resref (16-byte field)
//! 0x14..0x18  volume var   (u32, reserved)
//! 0x18..0x1C  pitch var    (u32, reserved)
//! 0x1C..0x20  text_offset  (u32, relative to text blob start)
//! 0x20..0x24  text_length  (u32)
//! 0x24..0x28  sound_length (f32)
//! ```
//!
//! Text encoding is selected from `language_id` and enforced strictly for
//! lossless behavior.

use std::io::{Cursor, Read, Write};
use thiserror::Error;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use rakata_core::{
    decode_text_strict, encode_text, text_encoding_for_language, DecodeTextError, EncodeTextError,
    LanguageId, ResRef, ResRefError, TextEncoding,
};

use crate::binary::{self, DecodeBinary, EncodeBinary};

/// TLK file type marker.
const TLK_MAGIC: &[u8; 4] = b"TLK ";
/// TLK format version used by KotOR.
const TLK_VERSION_V3: &[u8; 4] = b"V3.0";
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
    /// Entry offset 0x14: volume variance (u32, reserved — written by engine, not semantically used).
    pub volume_var: u32,
    /// Entry offset 0x18: pitch variance (u32, reserved — written by engine, not semantically used).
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

/// Reads a TLK from a reader.
///
/// The stream is consumed from its current position.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(reader))
)]
pub fn read_tlk<R: Read>(reader: &mut R) -> Result<Tlk, TlkBinaryError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_tlk_from_bytes(&bytes)
}

/// Reads a TLK from in-memory bytes.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(bytes), fields(bytes_len = bytes.len()))
)]
pub fn read_tlk_from_bytes(bytes: &[u8]) -> Result<Tlk, TlkBinaryError> {
    if bytes.len() < FILE_HEADER_SIZE {
        return Err(TlkBinaryError::InvalidHeader(
            "file smaller than TLK header".into(),
        ));
    }

    let magic = binary::read_fourcc(bytes, 0)?;
    binary::expect_fourcc(magic, *TLK_MAGIC).map_err(TlkBinaryError::InvalidMagic)?;

    let version = binary::read_fourcc(bytes, 4)?;
    binary::expect_fourcc(version, *TLK_VERSION_V3).map_err(TlkBinaryError::InvalidVersion)?;

    let language_id = LanguageId::from_raw(binary::read_u32(bytes, 8)?);
    let text_encoding = text_encoding_for_language(language_id)
        // Optional enhancement track: language IDs 70..=72 remain unsupported
        // by default because they are not required for vanilla K1/K2 parity.
        .map_err(|err| TlkBinaryError::UnsupportedLanguageEncoding(err.language_id.raw()))?;
    let entry_count = usize::try_from(binary::read_u32(bytes, 12)?)
        .map_err(|_| TlkBinaryError::InvalidHeader("entry count does not fit usize".into()))?;
    let entries_offset = usize::try_from(binary::read_u32(bytes, 16)?)
        .map_err(|_| TlkBinaryError::InvalidHeader("entries offset does not fit usize".into()))?;

    let entries_table_end = FILE_HEADER_SIZE
        .checked_add(
            entry_count
                .checked_mul(ENTRY_SIZE)
                .ok_or_else(|| TlkBinaryError::InvalidHeader("entry table size overflow".into()))?,
        )
        .ok_or_else(|| TlkBinaryError::InvalidHeader("entry table end overflow".into()))?;

    if entries_offset < entries_table_end {
        return Err(TlkBinaryError::InvalidHeader(
            "string data offset overlaps entry headers".into(),
        ));
    }
    if entries_offset > bytes.len() {
        return Err(TlkBinaryError::InvalidHeader(
            "string data offset beyond file size".into(),
        ));
    }

    let mut tlk = Tlk::new(language_id);
    tlk.entries.reserve(entry_count);

    for index in 0..entry_count {
        let base = FILE_HEADER_SIZE + index * ENTRY_SIZE;
        let flags = binary::read_u32(bytes, base)?;

        let sound_bytes = &bytes[base + 4..base + 20];
        let sound_end = sound_bytes
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(sound_bytes.len());
        let sound_name = decode_text_strict(&sound_bytes[..sound_end], TextEncoding::Windows1252)
            .map_err(|source| TlkBinaryError::TextDecoding {
            entry_index: index,
            source,
        })?;
        let voiceover =
            ResRef::new(&sound_name).map_err(|source| TlkBinaryError::InvalidSoundResRef {
                entry_index: index,
                value: sound_name,
                source,
            })?;

        let volume_var = binary::read_u32(bytes, base + 20)?;
        let pitch_var = binary::read_u32(bytes, base + 24)?;
        let text_offset = usize::try_from(binary::read_u32(bytes, base + 28)?)
            .map_err(|_| TlkBinaryError::InvalidHeader("text offset does not fit usize".into()))?;
        let text_length = usize::try_from(binary::read_u32(bytes, base + 32)?)
            .map_err(|_| TlkBinaryError::InvalidHeader("text length does not fit usize".into()))?;
        let sound_length = binary::read_f32(bytes, base + 36)?;

        // `entries_offset` points at the text blob start; each entry stores
        // offsets relative to that blob.
        let text_start = entries_offset
            .checked_add(text_offset)
            .ok_or_else(|| TlkBinaryError::InvalidHeader("text start overflow".into()))?;
        let text_end = text_start
            .checked_add(text_length)
            .ok_or_else(|| TlkBinaryError::InvalidHeader("text end overflow".into()))?;
        if text_end > bytes.len() {
            return Err(TlkBinaryError::InvalidHeader(format!(
                "text for entry {index} exceeds file length"
            )));
        }

        let text =
            decode_text_strict(&bytes[text_start..text_end], text_encoding).map_err(|source| {
                TlkBinaryError::TextDecoding {
                    entry_index: index,
                    source,
                }
            })?;
        tlk.entries.push(TlkEntry {
            text,
            voiceover,
            text_present: (flags & 0x0001) != 0,
            sound_present: (flags & 0x0002) != 0,
            sound_length_present: (flags & 0x0004) != 0,
            sound_length,
            volume_var,
            pitch_var,
        });
    }

    Ok(tlk)
}

/// Writes a TLK to a writer in KotOR TLK V3.0 binary format.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, tlk))
)]
pub fn write_tlk<W: Write>(writer: &mut W, tlk: &Tlk) -> Result<(), TlkBinaryError> {
    let text_encoding = text_encoding_for_language(tlk.language_id)
        // Optional enhancement track: language IDs 70..=72 remain unsupported
        // by default because they are not required for vanilla K1/K2 parity.
        .map_err(|err| TlkBinaryError::UnsupportedLanguageEncoding(err.language_id.raw()))?;
    let entry_count = u32::try_from(tlk.entries.len())
        .map_err(|_| TlkBinaryError::ValueOverflow("entry_count"))?;
    let entries_offset = u32::try_from(
        FILE_HEADER_SIZE
            .checked_add(
                tlk.entries
                    .len()
                    .checked_mul(ENTRY_SIZE)
                    .ok_or(TlkBinaryError::ValueOverflow("entries_offset"))?,
            )
            .ok_or(TlkBinaryError::ValueOverflow("entries_offset"))?,
    )
    .map_err(|_| TlkBinaryError::ValueOverflow("entries_offset"))?;

    writer.write_all(TLK_MAGIC)?;
    writer.write_all(TLK_VERSION_V3)?;
    writer.write_all(&tlk.language_id.raw().to_le_bytes())?;
    writer.write_all(&entry_count.to_le_bytes())?;
    writer.write_all(&entries_offset.to_le_bytes())?;

    let mut text_blob = Vec::new();
    for (entry_index, entry) in tlk.entries.iter().enumerate() {
        let normalized = entry.normalized();
        let text_bytes = encode_text(&normalized.text, text_encoding).map_err(|source| {
            TlkBinaryError::TextEncoding {
                entry_index,
                source,
            }
        })?;
        let text_offset = u32::try_from(text_blob.len())
            .map_err(|_| TlkBinaryError::ValueOverflow("text_offset"))?;
        let text_length = u32::try_from(text_bytes.len())
            .map_err(|_| TlkBinaryError::ValueOverflow("text_length"))?;

        let mut flags = 0_u32;
        if normalized.text_present {
            flags |= 0x0001;
        }
        if normalized.sound_present {
            flags |= 0x0002;
        }
        if normalized.sound_length_present {
            flags |= 0x0004;
        }

        writer.write_all(&flags.to_le_bytes())?;
        write_resref_field(writer, &normalized.voiceover)?;
        writer.write_all(&normalized.volume_var.to_le_bytes())?;
        writer.write_all(&normalized.pitch_var.to_le_bytes())?;
        writer.write_all(&text_offset.to_le_bytes())?;
        writer.write_all(&text_length.to_le_bytes())?;
        writer.write_all(&normalized.sound_length.to_le_bytes())?;

        text_blob.extend_from_slice(&text_bytes);
    }

    writer.write_all(&text_blob)?;
    Ok(())
}

/// Serializes a TLK to a byte vector in KotOR TLK V3.0 format.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(tlk)))]
pub fn write_tlk_to_vec(tlk: &Tlk) -> Result<Vec<u8>, TlkBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_tlk(&mut cursor, tlk)?;
    Ok(cursor.into_inner())
}

/// Writes a fixed 16-byte TLK sound resref field.
fn write_resref_field<W: Write>(writer: &mut W, resref: &ResRef) -> Result<(), TlkBinaryError> {
    let mut field = [0_u8; 16];
    let bytes = resref.as_str().as_bytes();
    if bytes.len() > field.len() {
        return Err(TlkBinaryError::ValueOverflow("sound_resref"));
    }
    field[..bytes.len()].copy_from_slice(bytes);
    writer.write_all(&field)?;
    Ok(())
}

//
// Serde Support (JSON)
//

#[cfg(feature = "serde")]
mod serde_impl {
    use super::*;
    use serde_json::{from_slice, from_str, to_string_pretty, to_vec};

    /// Serializes a TLK to JSON string.
    pub fn write_tlk_to_json(tlk: &Tlk) -> Result<String, TlkBinaryError> {
        to_string_pretty(tlk)
            .map_err(|e| TlkBinaryError::Io(std::io::Error::new(std::io::ErrorKind::Other, e)))
    }

    /// Serializes a TLK to JSON bytes.
    pub fn write_tlk_to_json_vec(tlk: &Tlk) -> Result<Vec<u8>, TlkBinaryError> {
        to_vec(tlk)
            .map_err(|e| TlkBinaryError::Io(std::io::Error::new(std::io::ErrorKind::Other, e)))
    }

    /// Deserializes a TLK from JSON string.
    pub fn read_tlk_from_json(json: &str) -> Result<Tlk, TlkBinaryError> {
        from_str(json)
            .map_err(|e| TlkBinaryError::Io(std::io::Error::new(std::io::ErrorKind::Other, e)))
    }

    /// Deserializes a TLK from JSON bytes.
    pub fn read_tlk_from_json_bytes(bytes: &[u8]) -> Result<Tlk, TlkBinaryError> {
        from_slice(bytes)
            .map_err(|e| TlkBinaryError::Io(std::io::Error::new(std::io::ErrorKind::Other, e)))
    }
}

// Re-export serde functions for convenient access
#[cfg(feature = "serde")]
pub use serde_impl::{
    read_tlk_from_json, read_tlk_from_json_bytes, write_tlk_to_json, write_tlk_to_json_vec,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_tlk_binary() {
        let mut tlk = Tlk::new(0);
        let mut first = TlkEntry::new("Hello € world", ResRef::new("n_gendro").expect("valid"));
        first.sound_length_present = true;
        first.sound_length = 1.5;
        tlk.entries.push(first);
        tlk.entries.push(TlkEntry::new("Second", ResRef::blank()));

        let bytes = write_tlk_to_vec(&tlk).expect("write should succeed");
        let parsed = read_tlk_from_bytes(&bytes).expect("read should succeed");

        assert_eq!(parsed.language_id, LanguageId::from_raw(0));
        assert_eq!(parsed.entries.len(), 2);
        assert_eq!(parsed.entries[0].text, "Hello € world");
        assert_eq!(parsed.entries[0].voiceover.as_str(), "n_gendro");
        assert!(parsed.entries[0].sound_length_present);
        assert!((parsed.entries[0].sound_length - 1.5).abs() < f32::EPSILON);
    }

    #[test]
    fn writer_is_deterministic_for_synthetic_tlk() {
        let mut tlk = Tlk::new(0);
        let mut first = TlkEntry::new("Hello € world", ResRef::new("n_gendro").expect("valid"));
        first.sound_length_present = true;
        first.sound_length = 1.5;
        tlk.entries.push(first);
        tlk.entries.push(TlkEntry::new("Second", ResRef::blank()));

        let first = write_tlk_to_vec(&tlk).expect("first write should succeed");
        let second = write_tlk_to_vec(&tlk).expect("second write should succeed");
        assert_eq!(first, second, "canonical TLK writer output drifted");
    }

    #[test]
    fn rejects_truncated_header() {
        let bytes = vec![0_u8; FILE_HEADER_SIZE - 1];
        let err = read_tlk_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, TlkBinaryError::InvalidHeader(_)));
    }

    #[test]
    fn rejects_invalid_magic() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(b"NOPE");
        bytes[4..8].copy_from_slice(TLK_VERSION_V3);
        let err = read_tlk_from_bytes(&bytes).expect_err("must fail");
        assert!(matches!(err, TlkBinaryError::InvalidMagic(_)));
    }

    #[test]
    fn writer_normalizes_inconsistent_entry_flags() {
        let mut tlk = Tlk::new(0);
        let mut inconsistent = TlkEntry::new("Line", ResRef::blank());
        inconsistent.text_present = false;
        inconsistent.sound_present = true;
        inconsistent.sound_length_present = true;
        inconsistent.sound_length = 2.0;
        tlk.entries.push(inconsistent);

        let bytes = write_tlk_to_vec(&tlk).expect("write should succeed");
        let parsed = read_tlk_from_bytes(&bytes).expect("read should succeed");
        let entry = &parsed.entries[0];
        assert!(entry.text_present);
        assert!(!entry.sound_present);
        assert!(!entry.sound_length_present);
        assert_eq!(entry.sound_length, 0.0);
    }

    #[test]
    fn writer_rejects_unencodable_text() {
        let mut tlk = Tlk::new(0);
        tlk.entries
            .push(TlkEntry::new("Unsupported 😀", ResRef::blank()));

        let err = write_tlk_to_vec(&tlk).expect_err("write must fail");
        match err {
            TlkBinaryError::TextEncoding {
                entry_index,
                source,
            } => {
                assert_eq!(entry_index, 0);
                assert_eq!(source.character, '😀');
            }
            other => panic!("unexpected error variant: {other}"),
        }
    }

    #[test]
    fn roundtrip_tlk_binary_polish_cp1250() {
        let mut tlk = Tlk::new(5);
        tlk.entries
            .push(TlkEntry::new("Zażółć gęślą jaźń", ResRef::blank()));

        let bytes = write_tlk_to_vec(&tlk).expect("write should succeed");
        let parsed = read_tlk_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed.language_id, LanguageId::from_raw(5));
        assert_eq!(parsed.entries[0].text, "Zażółć gęślą jaźń");
    }

    #[test]
    fn writer_rejects_unsupported_language_encoding() {
        let mut tlk = Tlk::new(70);
        tlk.entries.push(TlkEntry::new("abc", ResRef::blank()));

        let err = write_tlk_to_vec(&tlk).expect_err("write must fail");
        assert!(matches!(
            err,
            TlkBinaryError::UnsupportedLanguageEncoding(70)
        ));
    }

    #[test]
    fn roundtrip_tlk_binary_russian_cp1251() {
        let mut tlk = Tlk::new(41);
        tlk.entries.push(TlkEntry::new("Привет", ResRef::blank()));

        let bytes = write_tlk_to_vec(&tlk).expect("write should succeed");
        let parsed = read_tlk_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed.language_id, LanguageId::from_raw(41));
        assert_eq!(parsed.entries[0].text, "Привет");
    }

    #[test]
    fn roundtrip_tlk_binary_japanese_shift_jis() {
        let mut tlk = Tlk::new(131);
        tlk.entries.push(TlkEntry::new("テスト", ResRef::blank()));

        let bytes = write_tlk_to_vec(&tlk).expect("write should succeed");
        let parsed = read_tlk_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed.language_id, LanguageId::from_raw(131));
        assert_eq!(parsed.entries[0].text, "テスト");
    }

    #[test]
    fn reader_rejects_unsupported_language_encoding() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(TLK_MAGIC);
        bytes[4..8].copy_from_slice(TLK_VERSION_V3);
        bytes[8..12].copy_from_slice(&70_u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&0_u32.to_le_bytes());
        bytes[16..20].copy_from_slice(&(FILE_HEADER_SIZE as u32).to_le_bytes());

        let err = read_tlk_from_bytes(&bytes).expect_err("read must fail");
        assert!(matches!(
            err,
            TlkBinaryError::UnsupportedLanguageEncoding(70)
        ));
    }

    #[test]
    fn reader_rejects_malformed_multibyte_text() {
        let mut tlk = Tlk::new(131);
        tlk.entries.push(TlkEntry::new("ok", ResRef::blank()));

        let mut bytes = write_tlk_to_vec(&tlk).expect("write should succeed");
        let entry_base = FILE_HEADER_SIZE;
        let text_offset = usize::try_from(u32::from_le_bytes(
            bytes[entry_base + 28..entry_base + 32]
                .try_into()
                .expect("offset bytes"),
        ))
        .expect("offset fits");
        let blob_start = FILE_HEADER_SIZE + ENTRY_SIZE;
        bytes[blob_start + text_offset] = 0x81;
        bytes[entry_base + 32..entry_base + 36].copy_from_slice(&1_u32.to_le_bytes());

        let err = read_tlk_from_bytes(&bytes).expect_err("read must fail");
        assert!(matches!(err, TlkBinaryError::TextDecoding { .. }));
    }

    #[test]
    fn reader_rejects_invalid_sound_resref_token() {
        let mut tlk = Tlk::new(0);
        tlk.entries
            .push(TlkEntry::new("ok", ResRef::new("voice").expect("valid")));

        let mut bytes = write_tlk_to_vec(&tlk).expect("write should succeed");
        let entry_base = FILE_HEADER_SIZE;
        bytes[entry_base + 4] = b'-';

        let err = read_tlk_from_bytes(&bytes).expect_err("read must fail");
        assert!(matches!(
            err,
            TlkBinaryError::InvalidSoundResRef { entry_index: 0, .. }
        ));
    }

    #[test]
    fn volume_var_and_pitch_var_survive_roundtrip() {
        let mut tlk = Tlk::new(0);
        let mut entry = TlkEntry::new("test", ResRef::blank());
        entry.volume_var = 0xDEADBEEF;
        entry.pitch_var = 0x12345678;
        tlk.entries.push(entry);

        let bytes = write_tlk_to_vec(&tlk).expect("write should succeed");
        let parsed = read_tlk_from_bytes(&bytes).expect("read should succeed");

        assert_eq!(parsed.entries[0].volume_var, 0xDEADBEEF);
        assert_eq!(parsed.entries[0].pitch_var, 0x12345678);
    }
}
