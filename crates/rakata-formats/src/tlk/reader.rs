//! TLK binary reader.

use std::io::Read;

use rakata_core::{
    decode_text_strict, text_encoding_for_language, LanguageId, ResRef, TextEncoding,
};

use crate::binary;

use super::{
    Tlk, TlkBinaryError, TlkEntry, ENTRY_SIZE, FILE_HEADER_SIZE, TLK_MAGIC, TLK_VERSION_V3,
};

/// Reads a TLK from a reader.
///
/// The stream is consumed from its current position.
///
/// # Errors
///
/// [`TlkBinaryError::Io`] when the stream will not read to end, and whatever
/// [`read_tlk_from_bytes`] reports for the bytes it collected.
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
///
/// # Errors
///
/// [`TlkBinaryError::InvalidMagic`] when the signature is not `TLK `, and
/// [`TlkBinaryError::InvalidVersion`] for a version other than `V3.0`.
///
/// [`TlkBinaryError::InvalidHeader`] when the header is truncated or an
/// entry's string offset and length run past the end of `bytes`.
/// [`TlkBinaryError::UnsupportedLanguageEncoding`] when the header's language
/// id maps to no codepage, and [`TlkBinaryError::TextDecoding`] when an entry's
/// text is not valid in that codepage.
///
/// [`TlkBinaryError::InvalidSoundResRef`] for an entry's sound resref that is
/// not a valid one. The language id is read from the header, so one bad id
/// fails the whole table rather than a single entry.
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
    binary::expect_fourcc(magic, TLK_MAGIC).map_err(TlkBinaryError::InvalidMagic)?;

    let version = binary::read_fourcc(bytes, 4)?;
    binary::expect_fourcc(version, TLK_VERSION_V3).map_err(TlkBinaryError::InvalidVersion)?;

    let language_id = LanguageId::from_raw(binary::read_u32(bytes, 8)?);
    let text_encoding = text_encoding_for_language(language_id)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tlk::write_tlk_to_vec;

    #[test]
    fn roundtrip_tlk_binary() {
        let mut tlk = Tlk::new(0);
        let mut first = TlkEntry::new(
            "Hello \u{20ac} world",
            ResRef::new("n_gendro").expect("valid"),
        );
        first.sound_length_present = true;
        first.sound_length = 1.5;
        tlk.entries.push(first);
        tlk.entries.push(TlkEntry::new("Second", ResRef::blank()));

        let bytes = write_tlk_to_vec(&tlk).expect("write should succeed");
        let parsed = read_tlk_from_bytes(&bytes).expect("read should succeed");

        assert_eq!(parsed.language_id, LanguageId::from_raw(0));
        assert_eq!(parsed.entries.len(), 2);
        assert_eq!(parsed.entries[0].text, "Hello \u{20ac} world");
        assert_eq!(parsed.entries[0].voiceover.as_bytes(), b"n_gendro");
        assert!(parsed.entries[0].sound_length_present);
        assert!((parsed.entries[0].sound_length - 1.5).abs() < f32::EPSILON);
    }

    #[test]
    fn writer_is_deterministic_for_synthetic_tlk() {
        let mut tlk = Tlk::new(0);
        let mut first = TlkEntry::new(
            "Hello \u{20ac} world",
            ResRef::new("n_gendro").expect("valid"),
        );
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
        bytes[4..8].copy_from_slice(&TLK_VERSION_V3);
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
            .push(TlkEntry::new("Unsupported \u{1f600}", ResRef::blank()));

        let err = write_tlk_to_vec(&tlk).expect_err("write must fail");
        match err {
            TlkBinaryError::TextEncoding {
                entry_index,
                source,
            } => {
                assert_eq!(entry_index, 0);
                assert_eq!(source.character, '\u{1f600}');
            }
            other => panic!("unexpected error variant: {other}"),
        }
    }

    #[test]
    fn roundtrip_tlk_binary_polish_cp1250() {
        let mut tlk = Tlk::new(5);
        tlk.entries.push(TlkEntry::new(
            "Za\u{17c}\u{f3}\u{142}\u{107} g\u{119}\u{15b}l\u{105} ja\u{17a}\u{144}",
            ResRef::blank(),
        ));

        let bytes = write_tlk_to_vec(&tlk).expect("write should succeed");
        let parsed = read_tlk_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed.language_id, LanguageId::from_raw(5));
        assert_eq!(
            parsed.entries[0].text,
            "Za\u{17c}\u{f3}\u{142}\u{107} g\u{119}\u{15b}l\u{105} ja\u{17a}\u{144}"
        );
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
        tlk.entries.push(TlkEntry::new(
            "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}",
            ResRef::blank(),
        ));

        let bytes = write_tlk_to_vec(&tlk).expect("write should succeed");
        let parsed = read_tlk_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed.language_id, LanguageId::from_raw(41));
        assert_eq!(
            parsed.entries[0].text,
            "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}"
        );
    }

    #[test]
    fn roundtrip_tlk_binary_japanese_shift_jis() {
        let mut tlk = Tlk::new(131);
        tlk.entries
            .push(TlkEntry::new("\u{30c6}\u{30b9}\u{30c8}", ResRef::blank()));

        let bytes = write_tlk_to_vec(&tlk).expect("write should succeed");
        let parsed = read_tlk_from_bytes(&bytes).expect("read should succeed");
        assert_eq!(parsed.language_id, LanguageId::from_raw(131));
        assert_eq!(parsed.entries[0].text, "\u{30c6}\u{30b9}\u{30c8}");
    }

    #[test]
    fn reader_rejects_unsupported_language_encoding() {
        let mut bytes = vec![0_u8; FILE_HEADER_SIZE];
        bytes[0..4].copy_from_slice(&TLK_MAGIC);
        bytes[4..8].copy_from_slice(&TLK_VERSION_V3);
        bytes[8..12].copy_from_slice(&70_u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&0_u32.to_le_bytes());
        bytes[16..20].copy_from_slice(
            &u32::try_from(FILE_HEADER_SIZE)
                .expect("FILE_HEADER_SIZE fits in u32")
                .to_le_bytes(),
        );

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
