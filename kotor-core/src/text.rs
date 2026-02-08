use std::fmt::{Display, Formatter};

use encoding_rs::WINDOWS_1252;

/// Text encodings currently used by supported KotOR formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextEncoding {
    /// Windows-1252 single-byte encoding used by TLK and many text payloads.
    Windows1252,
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
    match encoding {
        TextEncoding::Windows1252 => {
            let (decoded, _actual, _had_errors) = WINDOWS_1252.decode(bytes);
            decoded.into_owned()
        }
    }
}

/// Encodes Unicode text into bytes using strict lossless behavior.
///
/// If any input character is not representable in the selected encoding, this
/// function returns [`EncodeTextError`] instead of replacing data.
pub fn encode_text(input: &str, encoding: TextEncoding) -> Result<Vec<u8>, EncodeTextError> {
    match encoding {
        TextEncoding::Windows1252 => encode_windows_1252_strict(input),
    }
}

fn encode_windows_1252_strict(input: &str) -> Result<Vec<u8>, EncodeTextError> {
    let (encoded, _actual, had_errors) = WINDOWS_1252.encode(input);
    if !had_errors {
        return Ok(encoded.into_owned());
    }

    let (char_index, character) = first_unencodable_windows_1252(input);
    Err(EncodeTextError {
        char_index,
        character,
        encoding: TextEncoding::Windows1252,
    })
}

fn first_unencodable_windows_1252(input: &str) -> (usize, char) {
    for (char_index, ch) in input.chars().enumerate() {
        let as_str = ch.to_string();
        let (_encoded, _actual, had_errors) = WINDOWS_1252.encode(&as_str);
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
}
