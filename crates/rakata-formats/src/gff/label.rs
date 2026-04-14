use std::fmt::{Display, Formatter};
use std::str::FromStr;
use thiserror::Error;

/// Maximum number of ASCII characters for a GFF field label.
pub const MAX_GFF_LABEL_LEN: usize = 16;

/// Error returned when constructing a [`GffLabel`] fails validation.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GffLabelError {
    /// Input exceeded the maximum allowed label length.
    #[error("label length {len} exceeds maximum {max}")]
    TooLong {
        /// Actual input length.
        len: usize,
        /// Maximum allowed length.
        max: usize,
    },
    /// Input contained an invalid character.
    #[error("invalid GFF label character '{ch}'")]
    InvalidChar {
        /// The invalid character that caused validation failure.
        ch: char,
    },
}

/// Canonicalized GFF field label.
///
/// GFF labels are identifiers with a maximum length of 16 characters. This type stores
/// the exact casing of the label as an inline fixed-size buffer, making it `Copy` and
/// zero-allocation.
///
///
/// Valid characters are restricted to ASCII alphanumerics, underscores, and spaces (`[A-Za-z0-9_ ]`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "String", into = "String"))]
pub struct GffLabel {
    bytes: [u8; MAX_GFF_LABEL_LEN],
    len: u8,
}

impl GffLabel {
    /// Creates and validates a new GFF label.
    ///
    /// Accepted characters are ASCII alphanumerics, underscores, and spaces.
    pub fn new(value: impl AsRef<str>) -> Result<Self, GffLabelError> {
        let raw = value.as_ref();
        if raw.len() > MAX_GFF_LABEL_LEN {
            return Err(GffLabelError::TooLong {
                len: raw.len(),
                max: MAX_GFF_LABEL_LEN,
            });
        }
        let mut bytes = [0u8; MAX_GFF_LABEL_LEN];
        for (i, ch) in raw.chars().enumerate() {
            if !(ch.is_ascii_alphanumeric() || ch == '_' || ch == ' ') {
                return Err(GffLabelError::InvalidChar { ch });
            }
            // All valid chars are single-byte ASCII.
            bytes[i] = u8::try_from(u32::from(ch)).expect("ASCII char is guaranteed to fit in u8");
        }
        let len = u8::try_from(raw.len()).expect("len already bounded by MAX_GFF_LABEL_LEN");
        Ok(Self { bytes, len })
    }

    /// Returns the string representation of the label.
    pub fn as_str(&self) -> &str {
        // SAFETY-equivalent: all bytes in [0..len) are guaranteed to be ASCII
        // (validated in `new`), so the slice is valid UTF-8.
        std::str::from_utf8(&self.bytes[..usize::from(self.len)])
            .expect("all bytes are validated ASCII during construction")
    }

    /// Returns the length in bytes (equals character count since all content is ASCII).
    #[allow(clippy::as_conversions)]
    pub const fn len(&self) -> usize {
        self.len as usize
    }

    /// Returns `true` when the label is empty.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl std::fmt::Debug for GffLabel {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "GffLabel({:?})", self.as_str())
    }
}

impl Display for GffLabel {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for GffLabel {
    type Err = GffLabelError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl TryFrom<&str> for GffLabel {
    type Error = GffLabelError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl TryFrom<String> for GffLabel {
    type Error = GffLabelError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<GffLabel> for String {
    fn from(val: GffLabel) -> Self {
        val.as_str().to_owned()
    }
}

impl AsRef<str> for GffLabel {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl PartialEq<str> for GffLabel {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for GffLabel {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_label() {
        let parsed = GffLabel::new("Equip_ItemList").expect("valid label");
        assert_eq!(parsed.as_str(), "Equip_ItemList");
    }

    #[test]
    fn rejects_too_long_label() {
        let err = GffLabel::new("this_name_is_longer_than_sixteen").expect_err("must fail");
        assert!(matches!(err, GffLabelError::TooLong { .. }));
    }

    #[test]
    fn rejects_invalid_characters() {
        let err = GffLabel::new("bad!name").expect_err("must fail");
        assert_eq!(err, GffLabelError::InvalidChar { ch: '!' });
    }

    #[test]
    fn is_copy() {
        fn takes_copy<T: Copy>(_: T) {}
        takes_copy(GffLabel::new("Test").unwrap());
    }

    #[test]
    fn roundtrip_through_string() {
        let original = GffLabel::new("test_label").expect("valid");
        let s: String = original.into();
        assert_eq!(s, "test_label");
        let back: GffLabel = s.try_into().expect("valid");
        assert_eq!(back, original);
    }
}
