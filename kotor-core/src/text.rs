use std::fmt::{Display, Formatter};

use encoding_rs::{
    DecoderResult, Encoding, BIG5, EUC_KR, GBK, SHIFT_JIS, WINDOWS_1250, WINDOWS_1251,
    WINDOWS_1252, WINDOWS_1253, WINDOWS_1254, WINDOWS_1255, WINDOWS_1256, WINDOWS_1257,
    WINDOWS_1258, WINDOWS_874,
};

use crate::LanguageId;

/// Text encodings currently used by supported KotOR formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextEncoding {
    /// Windows-1250 (Central/Eastern Europe).
    Windows1250,
    /// Windows-1251 (Cyrillic).
    Windows1251,
    /// Windows-1252 single-byte encoding used by TLK and many text payloads.
    Windows1252,
    /// Windows-1253 (Greek).
    Windows1253,
    /// Windows-1254 (Turkish).
    Windows1254,
    /// Windows-1255 (Hebrew).
    Windows1255,
    /// Windows-1256 (Arabic).
    Windows1256,
    /// Windows-1257 (Baltic).
    Windows1257,
    /// Windows-1258 (Vietnamese).
    Windows1258,
    /// Windows-874 (Thai).
    Windows874,
    /// Shift-JIS (Japanese, cp932-compatible family).
    ShiftJis,
    /// GBK (Simplified Chinese, cp936-compatible family).
    Gbk,
    /// Big5 (Traditional Chinese, cp950-compatible family).
    Big5,
    /// EUC-KR (Korean, cp949-compatible family).
    EucKr,
}

/// Error returned when strict text encoding would lose information.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodeTextError {
    /// Character position (by `char` index) that could not be encoded.
    pub char_index: usize,
    /// Unicode character that is not representable in the target encoding.
    pub character: char,
    /// Target encoding that rejected the character.
    pub encoding: TextEncoding,
}

impl Display for EncodeTextError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "character {:?} at char index {} is not encodable as {:?}",
            self.character, self.char_index, self.encoding
        )
    }
}

impl std::error::Error for EncodeTextError {}

/// Error returned when strict byte decoding encounters malformed input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeTextError {
    /// Byte offset where decoding first failed.
    pub byte_index: usize,
    /// Source encoding that rejected the byte sequence.
    pub encoding: TextEncoding,
}

impl Display for DecodeTextError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "malformed byte sequence at byte index {} while decoding {:?}",
            self.byte_index, self.encoding
        )
    }
}

impl std::error::Error for DecodeTextError {}

/// Error returned when a language ID does not map to a supported text encoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageEncodingError {
    /// Unsupported language ID.
    pub language_id: LanguageId,
}

impl Display for LanguageEncodingError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "unsupported language id {} for text encoding",
            self.language_id.raw()
        )
    }
}

impl std::error::Error for LanguageEncodingError {}

/// Decodes bytes into Unicode text.
///
/// For single-byte encodings such as Windows-1252, decoding is lossless across
/// all byte values.
pub fn decode_text(bytes: &[u8], encoding: TextEncoding) -> String {
    let (decoded, _actual, _had_errors) = encoding_rs_codec(encoding).decode(bytes);
    decoded.into_owned()
}

/// Decodes bytes into Unicode text using strict lossless behavior.
///
/// If the input contains malformed byte sequences for the target encoding,
/// this function returns [`DecodeTextError`] instead of inserting replacements.
pub fn decode_text_strict(bytes: &[u8], encoding: TextEncoding) -> Result<String, DecodeTextError> {
    let codec = encoding_rs_codec(encoding);
    let Some(decoded) = codec.decode_without_bom_handling_and_without_replacement(bytes) else {
        let byte_index = first_malformed_byte_index(bytes, codec);
        return Err(DecodeTextError {
            byte_index,
            encoding,
        });
    };
    Ok(decoded.into_owned())
}

/// Encodes Unicode text into bytes using strict lossless behavior.
///
/// If any input character is not representable in the selected encoding, this
/// function returns [`EncodeTextError`] instead of replacing data.
pub fn encode_text(input: &str, encoding: TextEncoding) -> Result<Vec<u8>, EncodeTextError> {
    let codec = encoding_rs_codec(encoding);
    let (encoded, _actual, had_errors) = codec.encode(input);
    if !had_errors {
        return Ok(encoded.into_owned());
    }

    let (char_index, character) = first_unencodable(input, codec);
    Err(EncodeTextError {
        char_index,
        character,
        encoding,
    })
}

/// Resolves the text encoding for a KotOR language ID.
///
/// This mapping is shared by TLK and GFF localized-string paths so behavior
/// stays centralized and avoids cross-crate drift.
pub fn text_encoding_for_language(
    language_id: impl Into<LanguageId>,
) -> Result<TextEncoding, LanguageEncodingError> {
    let language_id = language_id.into();
    let encoding = match language_id.raw() {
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
        // Thai.
        59 => TextEncoding::Windows874,
        // East Asian language families.
        128 => TextEncoding::EucKr,
        129 => TextEncoding::Big5,
        130 => TextEncoding::Gbk,
        131 => TextEncoding::ShiftJis,
        // Optional enhancement track: add support for language IDs 70..=72
        // (Armenian/Georgian/Tamil legacy codepages) only if downstream
        // extended-localization use cases require it.
        70..=72 => {
            return Err(LanguageEncodingError { language_id });
        }
        // Defaults to Western European behavior used by most custom IDs.
        _ => TextEncoding::Windows1252,
    };
    Ok(encoding)
}

fn encoding_rs_codec(encoding: TextEncoding) -> &'static Encoding {
    match encoding {
        TextEncoding::Windows1250 => WINDOWS_1250,
        TextEncoding::Windows1251 => WINDOWS_1251,
        TextEncoding::Windows1252 => WINDOWS_1252,
        TextEncoding::Windows1253 => WINDOWS_1253,
        TextEncoding::Windows1254 => WINDOWS_1254,
        TextEncoding::Windows1255 => WINDOWS_1255,
        TextEncoding::Windows1256 => WINDOWS_1256,
        TextEncoding::Windows1257 => WINDOWS_1257,
        TextEncoding::Windows1258 => WINDOWS_1258,
        TextEncoding::Windows874 => WINDOWS_874,
        TextEncoding::ShiftJis => SHIFT_JIS,
        TextEncoding::Gbk => GBK,
        TextEncoding::Big5 => BIG5,
        TextEncoding::EucKr => EUC_KR,
    }
}

fn first_unencodable(input: &str, codec: &'static Encoding) -> (usize, char) {
    for (char_index, ch) in input.chars().enumerate() {
        let as_str = ch.to_string();
        let (_encoded, _actual, had_errors) = codec.encode(&as_str);
        if had_errors {
            return (char_index, ch);
        }
    }
    (0, '\u{FFFD}')
}

fn first_malformed_byte_index(bytes: &[u8], codec: &'static Encoding) -> usize {
    let mut decoder = codec.new_decoder_without_bom_handling();
    let mut output = String::new();
    let mut input = bytes;
    let mut consumed_total = 0usize;

    loop {
        let reserve = decoder
            .max_utf8_buffer_length_without_replacement(input.len())
            .unwrap_or(input.len().saturating_mul(4).saturating_add(16));
        output.reserve(reserve.max(8));

        let (result, read) = decoder.decode_to_string_without_replacement(input, &mut output, true);
        consumed_total = consumed_total.saturating_add(read);
        input = &input[read..];

        match result {
            DecoderResult::InputEmpty => return bytes.len(),
            DecoderResult::OutputFull => continue,
            DecoderResult::Malformed(_, _) => return consumed_total,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_1252_roundtrip_is_lossless_for_supported_text() {
        let original = "“Hello” € test";
        let encoded = encode_text(original, TextEncoding::Windows1252).expect("must encode");
        let decoded = decode_text(&encoded, TextEncoding::Windows1252);
        assert_eq!(decoded, original);
    }

    #[test]
    fn strict_encoder_rejects_unencodable_characters() {
        let err = encode_text("hello 😀", TextEncoding::Windows1252).expect_err("must fail");
        assert_eq!(err.character, '😀');
    }

    #[test]
    fn windows_1250_roundtrip_is_lossless_for_supported_text() {
        let original = "Zażółć gęślą jaźń";
        let encoded = encode_text(original, TextEncoding::Windows1250).expect("must encode");
        let decoded = decode_text(&encoded, TextEncoding::Windows1250);
        assert_eq!(decoded, original);
    }

    #[test]
    fn strict_decoder_rejects_malformed_multibyte_sequences() {
        let err = decode_text_strict(&[0x81], TextEncoding::ShiftJis).expect_err("must fail");
        assert_eq!(err.encoding, TextEncoding::ShiftJis);
    }

    #[test]
    fn strict_decoder_roundtrips_valid_multibyte_sequences() {
        let encoded = encode_text("テスト", TextEncoding::ShiftJis).expect("must encode");
        let decoded = decode_text_strict(&encoded, TextEncoding::ShiftJis).expect("must decode");
        assert_eq!(decoded, "テスト");
    }

    #[test]
    fn language_id_mapping_returns_expected_encodings() {
        assert_eq!(
            text_encoding_for_language(0).expect("english"),
            TextEncoding::Windows1252
        );
        assert_eq!(
            text_encoding_for_language(5).expect("polish"),
            TextEncoding::Windows1250
        );
        assert_eq!(
            text_encoding_for_language(59).expect("thai"),
            TextEncoding::Windows874
        );
        assert_eq!(
            text_encoding_for_language(131).expect("japanese"),
            TextEncoding::ShiftJis
        );
    }

    #[test]
    fn language_id_mapping_rejects_unsupported_legacy_codepages() {
        let err = text_encoding_for_language(70).expect_err("must fail");
        assert_eq!(err.language_id, LanguageId::from_raw(70));
    }
}
