use std::fmt::{Display, Formatter};
use std::str::FromStr;
use thiserror::Error;

/// Maximum number of ASCII characters for a KotOR resource reference.
const MAX_RESREF_LEN: usize = 16;

/// Error returned when constructing a [`ResRef`] fails validation.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ResRefError {
    /// Input exceeded the maximum allowed resref length.
    #[error("resref length {len} exceeds maximum {max}")]
    TooLong {
        /// Actual input length.
        len: usize,
        /// Maximum allowed length.
        max: usize,
    },
    /// Input contained a character outside `[A-Za-z0-9_]`.
    #[error("invalid resref character '{ch}'")]
    InvalidChar {
        /// The invalid character that caused validation failure.
        ch: char,
    },
}

/// Canonicalized resource reference.
///
/// KotOR resource references are case-insensitive identifiers with a maximum
/// length of 16 characters. This type stores the lowercase canonical form.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "String", into = "String"))]
pub struct ResRef(String);

impl ResRef {
    /// Creates and validates a new resource reference.
    ///
    /// Accepted characters are ASCII alphanumerics and underscore.
    pub fn new(value: impl AsRef<str>) -> Result<Self, ResRefError> {
        let raw = value.as_ref();
        if raw.len() > MAX_RESREF_LEN {
            return Err(ResRefError::TooLong {
                len: raw.len(),
                max: MAX_RESREF_LEN,
            });
        }
        for ch in raw.chars() {
            if !(ch.is_ascii_alphanumeric() || ch == '_') {
                return Err(ResRefError::InvalidChar { ch });
            }
        }
        Ok(Self(raw.to_ascii_lowercase()))
    }

    /// Returns an empty resource reference.
    pub fn blank() -> Self {
        Self(String::new())
    }

    /// Returns the canonical lowercase string representation.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns `true` when the resource reference is empty.
    pub fn is_blank(&self) -> bool {
        self.0.is_empty()
    }
}

impl From<ResRef> for String {
    fn from(val: ResRef) -> Self {
        val.0
    }
}

impl TryFrom<&str> for ResRef {
    type Error = ResRefError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl TryFrom<String> for ResRef {
    type Error = ResRefError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl Default for ResRef {
    fn default() -> Self {
        Self::blank()
    }
}

impl FromStr for ResRef {
    type Err = ResRefError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl Display for ResRef {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_resref() {
        let parsed = ResRef::new("P_Bastila").expect("valid resref");
        assert_eq!(parsed.as_str(), "p_bastila");
    }

    #[test]
    fn rejects_too_long_resref() {
        let err = ResRef::new("this_name_is_longer_than_sixteen").expect_err("must fail");
        assert!(matches!(err, ResRefError::TooLong { .. }));
    }

    #[test]
    fn rejects_invalid_characters() {
        let err = ResRef::new("bad-name").expect_err("must fail");
        assert_eq!(err, ResRefError::InvalidChar { ch: '-' });
    }
}
