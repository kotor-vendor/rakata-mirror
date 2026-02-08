use std::fmt::{Display, Formatter};
use std::io::{Cursor, Read, Seek, SeekFrom, Write};

use kotor_core::ResRef;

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
}

impl Display for TlkBinaryError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(err) => write!(f, "{err}"),
            Self::InvalidMagic(magic) => write!(f, "invalid TLK magic: {magic:?}"),
            Self::InvalidVersion(version) => write!(f, "invalid TLK version: {version:?}"),
            Self::InvalidHeader(msg) => write!(f, "invalid TLK header: {msg}"),
            Self::ValueOverflow(field) => write!(f, "value overflow while writing field `{field}`"),
        }
    }
}

impl std::error::Error for TlkBinaryError {}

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

    let magic = <[u8; 4]>::try_from(&bytes[0..4]).expect("slice length is fixed");
    if &magic != TLK_MAGIC {
        return Err(TlkBinaryError::InvalidMagic(magic));
    }

    let version = <[u8; 4]>::try_from(&bytes[4..8]).expect("slice length is fixed");
    if &version != TLK_VERSION_V3 {
        return Err(TlkBinaryError::InvalidVersion(version));
    }

    let language_id = read_u32(bytes, 8)?;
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

        let text = decode_windows_1252(&bytes[text_start..text_end]);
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
    for entry in &tlk.entries {
        let text_bytes = encode_windows_1252(&entry.text);
        let text_offset = u32::try_from(text_blob.len())
            .map_err(|_| TlkBinaryError::ValueOverflow("text_offset"))?;
        let text_length = u32::try_from(text_bytes.len())
            .map_err(|_| TlkBinaryError::ValueOverflow("text_length"))?;

        let mut flags = 0_u32;
        if entry.text_present {
            flags |= 0x0001;
        }
        if entry.sound_present {
            flags |= 0x0002;
        }
        if entry.sound_length_present {
            flags |= 0x0004;
        }

        writer.write_all(&flags.to_le_bytes())?;
        write_resref_field(writer, &entry.voiceover)?;
        writer.write_all(&0_u32.to_le_bytes())?;
        writer.write_all(&0_u32.to_le_bytes())?;
        writer.write_all(&text_offset.to_le_bytes())?;
        writer.write_all(&text_length.to_le_bytes())?;
        writer.write_all(&entry.sound_length.to_le_bytes())?;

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

/// Reads little-endian `u32` from a byte slice.
fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, TlkBinaryError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| TlkBinaryError::InvalidHeader("u32 read overflow".into()))?;
    let raw = bytes
        .get(offset..end)
        .ok_or_else(|| TlkBinaryError::InvalidHeader("unexpected EOF while reading u32".into()))?;
    let arr = <[u8; 4]>::try_from(raw).expect("slice length is fixed");
    Ok(u32::from_le_bytes(arr))
}

/// Reads little-endian `f32` from a byte slice.
fn read_f32(bytes: &[u8], offset: usize) -> Result<f32, TlkBinaryError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| TlkBinaryError::InvalidHeader("f32 read overflow".into()))?;
    let raw = bytes
        .get(offset..end)
        .ok_or_else(|| TlkBinaryError::InvalidHeader("unexpected EOF while reading f32".into()))?;
    let arr = <[u8; 4]>::try_from(raw).expect("slice length is fixed");
    Ok(f32::from_le_bytes(arr))
}

/// Decodes bytes using Windows-1252 fallback mapping.
fn decode_windows_1252(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| decode_byte_1252(*byte)).collect()
}

/// Decodes one Windows-1252 byte into Unicode.
fn decode_byte_1252(byte: u8) -> char {
    match byte {
        0x80 => '\u{20AC}',
        0x82 => '\u{201A}',
        0x83 => '\u{0192}',
        0x84 => '\u{201E}',
        0x85 => '\u{2026}',
        0x86 => '\u{2020}',
        0x87 => '\u{2021}',
        0x88 => '\u{02C6}',
        0x89 => '\u{2030}',
        0x8A => '\u{0160}',
        0x8B => '\u{2039}',
        0x8C => '\u{0152}',
        0x8E => '\u{017D}',
        0x91 => '\u{2018}',
        0x92 => '\u{2019}',
        0x93 => '\u{201C}',
        0x94 => '\u{201D}',
        0x95 => '\u{2022}',
        0x96 => '\u{2013}',
        0x97 => '\u{2014}',
        0x98 => '\u{02DC}',
        0x99 => '\u{2122}',
        0x9A => '\u{0161}',
        0x9B => '\u{203A}',
        0x9C => '\u{0153}',
        0x9E => '\u{017E}',
        0x9F => '\u{0178}',
        _ => char::from(byte),
    }
}

/// Encodes text as Windows-1252 bytes.
fn encode_windows_1252(input: &str) -> Vec<u8> {
    input.chars().map(encode_char_1252).collect()
}

/// Encodes one Unicode scalar to Windows-1252, replacing unsupported chars.
fn encode_char_1252(ch: char) -> u8 {
    match ch {
        '\u{20AC}' => 0x80,
        '\u{201A}' => 0x82,
        '\u{0192}' => 0x83,
        '\u{201E}' => 0x84,
        '\u{2026}' => 0x85,
        '\u{2020}' => 0x86,
        '\u{2021}' => 0x87,
        '\u{02C6}' => 0x88,
        '\u{2030}' => 0x89,
        '\u{0160}' => 0x8A,
        '\u{2039}' => 0x8B,
        '\u{0152}' => 0x8C,
        '\u{017D}' => 0x8E,
        '\u{2018}' => 0x91,
        '\u{2019}' => 0x92,
        '\u{201C}' => 0x93,
        '\u{201D}' => 0x94,
        '\u{2022}' => 0x95,
        '\u{2013}' => 0x96,
        '\u{2014}' => 0x97,
        '\u{02DC}' => 0x98,
        '\u{2122}' => 0x99,
        '\u{0161}' => 0x9A,
        '\u{203A}' => 0x9B,
        '\u{0153}' => 0x9C,
        '\u{017E}' => 0x9E,
        '\u{0178}' => 0x9F,
        _ if ch.is_ascii() => ch as u8,
        _ if (ch as u32) >= 0x00A0 && (ch as u32) <= 0x00FF => ch as u8,
        _ => b'?',
    }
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
    fn cp1252_decodes_smart_quotes() {
        let text = decode_windows_1252(&[0x93, b'H', b'i', 0x94]);
        assert_eq!(text, "“Hi”");
    }
}
