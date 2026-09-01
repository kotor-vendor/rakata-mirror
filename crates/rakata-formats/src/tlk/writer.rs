//! TLK binary writer.

use std::io::{Cursor, Write};

use rakata_core::{encode_text, text_encoding_for_language, ResRef};

use crate::binary::{write_f32, write_u32};

use super::{Tlk, TlkBinaryError, ENTRY_SIZE, FILE_HEADER_SIZE, TLK_MAGIC, TLK_VERSION_V3};

/// Writes a TLK to a writer in KotOR TLK V3.0 binary format.
///
/// # Errors
///
/// [`TlkBinaryError::UnsupportedLanguageEncoding`] when the table's language
/// id maps to no codepage, and [`TlkBinaryError::TextEncoding`] when an
/// entry's text has no form in it.
///
/// [`TlkBinaryError::ValueOverflow`] when the entry count or a string offset
/// or length will not fit its `u32`, and [`TlkBinaryError::Io`] when the
/// writer fails, which can leave a partial file.
#[cfg_attr(
    feature = "tracing",
    tracing::instrument(level = "debug", skip(writer, tlk))
)]
pub fn write_tlk<W: Write>(writer: &mut W, tlk: &Tlk) -> Result<(), TlkBinaryError> {
    let text_encoding = text_encoding_for_language(tlk.language_id)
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

    writer.write_all(&TLK_MAGIC)?;
    writer.write_all(&TLK_VERSION_V3)?;
    write_u32(writer, tlk.language_id.raw())?;
    write_u32(writer, entry_count)?;
    write_u32(writer, entries_offset)?;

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

        write_u32(writer, flags)?;
        write_resref_field(writer, &normalized.voiceover)?;
        write_u32(writer, normalized.volume_var)?;
        write_u32(writer, normalized.pitch_var)?;
        write_u32(writer, text_offset)?;
        write_u32(writer, text_length)?;
        write_f32(writer, normalized.sound_length)?;

        text_blob.extend_from_slice(&text_bytes);
    }

    writer.write_all(&text_blob)?;
    Ok(())
}

/// Serializes a TLK to a byte vector in KotOR TLK V3.0 format.
///
/// # Errors
///
/// Every non-I/O failure [`write_tlk`] describes. The `Vec` target has no I/O
/// to fail at.
#[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(tlk)))]
pub fn write_tlk_to_vec(tlk: &Tlk) -> Result<Vec<u8>, TlkBinaryError> {
    let mut cursor = Cursor::new(Vec::new());
    write_tlk(&mut cursor, tlk)?;
    Ok(cursor.into_inner())
}

/// Writes a fixed 16-byte TLK sound resref field.
fn write_resref_field<W: Write>(writer: &mut W, resref: &ResRef) -> Result<(), TlkBinaryError> {
    // No overflow arm: a `ResRef` refuses anything past sixteen bytes at
    // construction, so one that would not fit this field cannot reach here.
    writer.write_all(&resref.to_padded())?;
    Ok(())
}
