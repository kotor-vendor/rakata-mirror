use std::fmt::{Display, Formatter};
use std::io::{Cursor, Read, Seek, SeekFrom, Write};

use kotor_core::{
    decode_text_strict, encode_text, DecodeTextError, EncodeTextError, ResRef, TextEncoding,
};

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
pub struct Tlk {
    /// Language identifier stored in TLK header.
    pub language_id: u32,
    /// Ordered string entries (stringref index = vector index).
    pub entries: Vec<TlkEntry>,
}

impl Tlk {
    /// Creates an empty TLK with the provided language identifier.
    pub fn new(language_id: u32) -> Self {
        Self {
            language_id,
            entries: Vec::new(),
        }
    }
}

/// One TLK string entry and its metadata flags.
#[derive(Debug, Clone, PartialEq)]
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
#[derive(Debug)]
pub enum TlkBinaryError {
    /// I/O read/write failure.
    Io(std::io::Error),
    /// Header magic does not match `TLK `.
    InvalidMagic([u8; 4]),
    /// Header version is unsupported.
    InvalidVersion([u8; 4]),
    /// Header/offset table is structurally invalid.
    InvalidHeader(String),
    /// Value cannot be represented in binary field width.
    ValueOverflow(&'static str),
    /// Language ID maps to a text encoding that is not currently supported.
    UnsupportedLanguageEncoding(u32),
    /// Entry text contains characters that cannot be represented in the selected encoding.
    TextEncoding {
        /// Index of the entry that failed to encode.
        entry_index: usize,
        /// Source encoding error with exact character location.
        source: EncodeTextError,
    },
    /// Entry text bytes could not be decoded without data loss.
    TextDecoding {
        /// Index of the entry that failed to decode.
        entry_index: usize,
        /// Source decoding error with byte position details.
        source: DecodeTextError,
    },
}

impl Display for TlkBinaryError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(err) => write!(f, "{err}"),
            Self::InvalidMagic(magic) => write!(f, "invalid TLK magic: {magic:?}"),
            Self::InvalidVersion(version) => write!(f, "invalid TLK version: {version:?}"),
            Self::InvalidHeader(msg) => write!(f, "invalid TLK header: {msg}"),
            Self::ValueOverflow(field) => write!(f, "value overflow while writing field `{field}`"),
            Self::UnsupportedLanguageEncoding(language_id) => {
                write!(
                    f,
                    "unsupported TLK language id {language_id} for text encoding"
                )
            }
            Self::TextEncoding {
                entry_index,
                source,
            } => {
                write!(f, "entry {entry_index} text encoding failed: {source}")
            }
            Self::TextDecoding {
                entry_index,
                source,
            } => {
                write!(f, "entry {entry_index} text decoding failed: {source}")
            }
        }
    }
}

impl std::error::Error for TlkBinaryError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            Self::TextEncoding { source, .. } => Some(source),
            Self::TextDecoding { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl From<std::io::Error> for TlkBinaryError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

/// Reads a TLK from a seekable reader.
pub fn read_tlk<R: Read + Seek>(reader: &mut R) -> Result<Tlk, TlkBinaryError> {
    reader.seek(SeekFrom::Start(0))?;
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    read_tlk_from_bytes(&bytes)
}

/// Reads a TLK from in-memory bytes.
pub fn read_tlk_from_bytes(bytes: &[u8]) -> Result<Tlk, TlkBinaryError> {
    if bytes.len() < FILE_HEADER_SIZE {
        return Err(TlkBinaryError::InvalidHeader(
            "file smaller than TLK header".into(),
        ));
    }

    let magic = read_fourcc(bytes, 0)?;
    if &magic != TLK_MAGIC {
        return Err(TlkBinaryError::InvalidMagic(magic));
    }

    let version = read_fourcc(bytes, 4)?;
    if &version != TLK_VERSION_V3 {
        return Err(TlkBinaryError::InvalidVersion(version));
    }

    let language_id = read_u32(bytes, 8)?;
    let text_encoding = text_encoding_for_language(language_id)?;
    let entry_count = usize::try_from(read_u32(bytes, 12)?)
        .map_err(|_| TlkBinaryError::InvalidHeader("entry count does not fit usize".into()))?;
    let entries_offset = usize::try_from(read_u32(bytes, 16)?)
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
        let flags = read_u32(bytes, base)?;

        let sound_bytes = &bytes[base + 4..base + 20];
        let sound_end = sound_bytes
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(sound_bytes.len());
        let sound_name = String::from_utf8_lossy(&sound_bytes[..sound_end]).to_string();
        let voiceover = ResRef::new(sound_name).unwrap_or_else(|_| ResRef::blank());

        let text_offset = usize::try_from(read_u32(bytes, base + 28)?)
            .map_err(|_| TlkBinaryError::InvalidHeader("text offset does not fit usize".into()))?;
        let text_length = usize::try_from(read_u32(bytes, base + 32)?)
            .map_err(|_| TlkBinaryError::InvalidHeader("text length does not fit usize".into()))?;
        let sound_length = read_f32(bytes, base + 36)?;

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
        });
    }

    Ok(tlk)
}

/// Writes a TLK to a writer in KotOR TLK V3.0 binary format.
pub fn write_tlk<W: Write>(writer: &mut W, tlk: &Tlk) -> Result<(), TlkBinaryError> {
    let text_encoding = text_encoding_for_language(tlk.language_id)?;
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
    writer.write_all(&tlk.language_id.to_le_bytes())?;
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
        writer.write_all(&0_u32.to_le_bytes())?;
        writer.write_all(&0_u32.to_le_bytes())?;
        writer.write_all(&text_offset.to_le_bytes())?;
        writer.write_all(&text_length.to_le_bytes())?;
        writer.write_all(&normalized.sound_length.to_le_bytes())?;

        text_blob.extend_from_slice(&text_bytes);
    }

    writer.write_all(&text_blob)?;
    Ok(())
}

/// Serializes a TLK to a byte vector in KotOR TLK V3.0 format.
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

/// Reads a four-byte tag from a byte slice.
fn read_fourcc(bytes: &[u8], offset: usize) -> Result<[u8; 4], TlkBinaryError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| TlkBinaryError::InvalidHeader("fourcc read overflow".into()))?;
    let raw = bytes.get(offset..end).ok_or_else(|| {
        TlkBinaryError::InvalidHeader("unexpected EOF while reading fourcc".into())
    })?;
    let mut out = [0_u8; 4];
    out.copy_from_slice(raw);
    Ok(out)
}

/// Reads little-endian `u32` from a byte slice.
fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, TlkBinaryError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| TlkBinaryError::InvalidHeader("u32 read overflow".into()))?;
    let raw = bytes
        .get(offset..end)
        .ok_or_else(|| TlkBinaryError::InvalidHeader("unexpected EOF while reading u32".into()))?;
    let mut out = [0_u8; 4];
    out.copy_from_slice(raw);
    Ok(u32::from_le_bytes(out))
}

/// Reads little-endian `f32` from a byte slice.
fn read_f32(bytes: &[u8], offset: usize) -> Result<f32, TlkBinaryError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| TlkBinaryError::InvalidHeader("f32 read overflow".into()))?;
    let raw = bytes
        .get(offset..end)
        .ok_or_else(|| TlkBinaryError::InvalidHeader("unexpected EOF while reading f32".into()))?;
    let mut out = [0_u8; 4];
    out.copy_from_slice(raw);
    Ok(f32::from_le_bytes(out))
}

/// Selects text encoding based on TLK language identifier.
///
/// This follows PyKotor's language->codepage mapping for common encodings and
/// official releases. A small number of niche legacy codepages are not yet
/// supported by `encoding_rs` wrappers in this workspace.
fn text_encoding_for_language(language_id: u32) -> Result<TextEncoding, TlkBinaryError> {
    let encoding = match language_id {
        // Official KotOR releases.
        0..=4 => TextEncoding::Windows1252,
        5 => TextEncoding::Windows1250,
        // Central/Eastern European.
        32..=40 | 104 => TextEncoding::Windows1250,
        // Cyrillic.
        41..=46 => TextEncoding::Windows1251,
        // Greek.
        47 => TextEncoding::Windows1253,
        // Turkish-family.
        48..=50 => TextEncoding::Windows1254,
        // Hebrew.
        51 => TextEncoding::Windows1255,
        // Arabic-family.
        52..=54 => TextEncoding::Windows1256,
        // Baltic.
        55..=57 | 105 => TextEncoding::Windows1257,
        // Vietnamese.
        58 => TextEncoding::Windows1258,
        // East Asian language families.
        128 => TextEncoding::EucKr,
        129 => TextEncoding::Big5,
        130 => TextEncoding::Gbk,
        131 => TextEncoding::ShiftJis,
        // TODO(kotor-formats/tlk): Add support for language IDs 70..=72
        // (Armenian/Georgian/Tamil legacy codepages) when fixture coverage
        // and a stable encoding strategy are in place.
        // Legacy single-byte codepages that are not currently mapped.
        70..=72 => return Err(TlkBinaryError::UnsupportedLanguageEncoding(language_id)),
        // Defaults to Western European behavior used by most custom language IDs.
        _ => TextEncoding::Windows1252,
    };
    Ok(encoding)
}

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

        assert_eq!(parsed.language_id, 0);
        assert_eq!(parsed.entries.len(), 2);
        assert_eq!(parsed.entries[0].text, "Hello € world");
        assert_eq!(parsed.entries[0].voiceover.as_str(), "n_gendro");
        assert!(parsed.entries[0].sound_length_present);
        assert!((parsed.entries[0].sound_length - 1.5).abs() < f32::EPSILON);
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
        assert_eq!(parsed.language_id, 5);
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
        assert_eq!(parsed.language_id, 41);
        assert_eq!(parsed.entries[0].text, "Привет");
    }

    #[test]
    fn roundtrip_tlk_binary_japanese_shift_jis() {
        let mut tlk = Tlk::new(131);
        tlk.entries.push(TlkEntry::new("テスト", ResRef::blank()));

        let bytes = write_tlk_to_vec(&tlk).expect("write should succeed");
        let parsed = read_tlk_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed.language_id, 131);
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
}
