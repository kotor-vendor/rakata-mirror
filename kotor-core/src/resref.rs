use std::fmt::{Display, Formatter};

const MAX_RESREF_LEN: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResRefError {
    TooLong { len: usize, max: usize },
    InvalidChar { ch: char },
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

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ResRef(String);

impl ResRef {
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

    pub fn blank() -> Self {
        Self(String::new())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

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
