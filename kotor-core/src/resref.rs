use std::fmt::{Display, Formatter};

/// Maximum number of ASCII characters for a KotOR resource reference.
const MAX_RESREF_LEN: usize = 16;

/// Error returned when constructing a [`ResRef`] fails validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResRefError {
    /// Input exceeded the maximum allowed resref length.
    TooLong {
        /// Actual input length.
        len: usize,
        /// Maximum allowed length.
        max: usize,
    },
    /// Input contained a character outside `[A-Za-z0-9_]`.
    InvalidChar {
        /// The invalid character that caused validation failure.
        ch: char,
    },
}

impl Display for ResRefError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLong { len, max } => write!(f, "resref length {len} exceeds maximum {max}"),
            Self::InvalidChar { ch } => write!(f, "invalid resref character '{ch}'"),
        }
    }
}

impl std::error::Error for ResRefError {}

/// Canonicalized resource reference.
///
/// KotOR resource references are case-insensitive identifiers with a maximum
/// length of 16 characters. This type stores the lowercase canonical form.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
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

impl TryFrom<&str> for ResRef {
    type Error = ResRefError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::new(value)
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
