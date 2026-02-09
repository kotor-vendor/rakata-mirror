use std::fmt::{Display, Formatter};

/// Sentinel value used by KotOR formats to indicate an unset string reference.
pub const INVALID_STRREF_RAW: i32 = -1;

/// Error returned when converting a value into [`StrRef`] fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StrRefError {
    /// Unsigned index cannot fit the signed on-disk width.
    IndexOverflow(u32),
}

impl Display for StrRefError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::IndexOverflow(value) => {
                write!(f, "string reference index {value} exceeds i32 range")
            }
        }
    }
}

impl std::error::Error for StrRefError {}

/// TLK string-reference wrapper shared across KotOR formats.
///
/// Most formats store string references as signed 32-bit integers where `-1`
/// means "unset/no string".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StrRef(i32);

impl StrRef {
    /// Creates a string reference from a raw on-disk value.
    pub const fn from_raw(raw: i32) -> Self {
        Self(raw)
    }

    /// Returns the canonical "unset" string-reference value (`-1`).
    pub const fn invalid() -> Self {
        Self(INVALID_STRREF_RAW)
    }

    /// Creates a string reference from a non-negative TLK index.
    pub fn from_index(index: u32) -> Result<Self, StrRefError> {
        let raw = i32::try_from(index).map_err(|_| StrRefError::IndexOverflow(index))?;
        Ok(Self(raw))
    }

    /// Returns the raw on-disk value.
    pub const fn raw(self) -> i32 {
        self.0
    }

    /// Returns `true` if this value is the unset sentinel (`-1`).
    pub const fn is_invalid(self) -> bool {
        self.0 == INVALID_STRREF_RAW
    }

    /// Returns `true` for non-negative TLK indexes.
    pub const fn is_valid(self) -> bool {
        self.0 >= 0
    }

    /// Returns this value as a TLK index when it is non-negative.
    pub fn index(self) -> Option<u32> {
        if self.0 < 0 {
            None
        } else {
            u32::try_from(self.0).ok()
        }
    }
}

impl From<i32> for StrRef {
    fn from(value: i32) -> Self {
        Self::from_raw(value)
    }
}

impl From<StrRef> for i32 {
    fn from(value: StrRef) -> Self {
        value.raw()
    }
}

impl TryFrom<u32> for StrRef {
    type Error = StrRefError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        Self::from_index(value)
    }
}

impl Display for StrRef {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl Default for StrRef {
    fn default() -> Self {
        Self::invalid()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_default_is_minus_one() {
        let strref = StrRef::default();
        assert_eq!(strref.raw(), -1);
        assert!(strref.is_invalid());
        assert!(!strref.is_valid());
        assert_eq!(strref.index(), None);
    }

    #[test]
    fn non_negative_values_are_valid_indexes() {
        let strref = StrRef::from_raw(123_456);
        assert!(strref.is_valid());
        assert!(!strref.is_invalid());
        assert_eq!(strref.index(), Some(123_456));
    }

    #[test]
    fn from_index_rejects_overflow() {
        let err = StrRef::from_index(u32::MAX).expect_err("must fail");
        assert_eq!(err, StrRefError::IndexOverflow(u32::MAX));
    }
}
