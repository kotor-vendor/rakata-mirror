use std::fmt::{Display, Formatter};

use encoding_rs::{
    Encoding, BIG5, EUC_KR, GBK, SHIFT_JIS, WINDOWS_1250, WINDOWS_1251, WINDOWS_1252, WINDOWS_1253,
    WINDOWS_1254, WINDOWS_1255, WINDOWS_1256, WINDOWS_1257, WINDOWS_1258,
};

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

/// Decodes bytes into Unicode text.
///
/// For single-byte encodings such as Windows-1252, decoding is lossless across
/// all byte values.
pub fn decode_text(bytes: &[u8], encoding: TextEncoding) -> String {
    let (decoded, _actual, _had_errors) = encoding_rs_codec(encoding).decode(bytes);
    decoded.into_owned()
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
}
