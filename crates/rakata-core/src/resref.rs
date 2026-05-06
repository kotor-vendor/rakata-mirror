use std::fmt::{Display, Formatter};
use std::str::FromStr;
use thiserror::Error;

/// Maximum number of ASCII characters for a KotOR resource reference.
pub const MAX_RESREF_LEN: usize = 16;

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
/// length of 16 characters. This type stores the lowercase canonical form as
/// an inline fixed-size buffer, making it `Copy` and zero-allocation.
///
/// The valid character set is ASCII alphanumerics, underscore, and hyphen
/// (`[A-Za-z0-9_-]`). Hyphens appear in stock KotOR content (for example
/// `t3-m4`, `hk-47`), so they are accepted by validation.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "String", into = "String"))]
pub struct ResRef {
    bytes: [u8; MAX_RESREF_LEN],
    len: u8,
}

impl ResRef {
    /// Creates and validates a new resource reference.
    ///
    /// Accepted characters are ASCII alphanumerics, underscore, and hyphen.
    /// The input is canonicalized to lowercase. An empty string produces a
    /// blank ResRef.
    pub fn new(value: impl AsRef<str>) -> Result<Self, ResRefError> {
        let raw = value.as_ref();
        if raw.len() > MAX_RESREF_LEN {
            return Err(ResRefError::TooLong {
                len: raw.len(),
                max: MAX_RESREF_LEN,
            });
        }
        let mut bytes = [0u8; MAX_RESREF_LEN];
        for (i, ch) in raw.chars().enumerate() {
            if !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '-') {
                return Err(ResRefError::InvalidChar { ch });
            }
            // All valid chars are single-byte ASCII, so i is also the byte index
            // and u8::try_from is guaranteed to succeed.
            bytes[i] = u8::try_from(ch.to_ascii_lowercase())
                .expect("ASCII char is guaranteed to fit in u8");
        }
        let len = u8::try_from(raw.len()).expect("len already bounded by MAX_RESREF_LEN");
        Ok(Self { bytes, len })
    }

    /// `const`-friendly version of [`Self::new`] suitable for
    /// declaring `pub const` resref constants at compile time.
    ///
    /// Same validation rules as [`Self::new`] (ASCII alphanumerics,
    /// underscore, or hyphen; max 16 bytes; canonicalized to
    /// lowercase). Implemented as a `while`-loop port that stays
    /// inside `const fn`-stable primitives instead of relying on
    /// the trait-driven `chars()` iterator the runtime version
    /// uses.
    pub const fn const_new(value: &str) -> Result<Self, ResRefError> {
        let raw = value.as_bytes();
        if raw.len() > MAX_RESREF_LEN {
            return Err(ResRefError::TooLong {
                len: raw.len(),
                max: MAX_RESREF_LEN,
            });
        }
        let mut bytes = [0u8; MAX_RESREF_LEN];
        let mut i = 0;
        while i < raw.len() {
            let b = raw[i];
            if !(b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
                // CLIPPY: char::from_u32 is not const-stable, and every
                // u8 is a valid Unicode scalar value (latin-1 range) so
                // the cast is sound.
                #[allow(clippy::as_conversions)]
                return Err(ResRefError::InvalidChar { ch: b as char });
            }
            bytes[i] = b.to_ascii_lowercase();
            i += 1;
        }
        // CLIPPY: u8::try_from is not const-stable as of 1.85, and the
        // length is already bounded above by MAX_RESREF_LEN = 16, so
        // truncation cannot occur.
        #[allow(clippy::as_conversions)]
        let len = raw.len() as u8;
        Ok(Self { bytes, len })
    }

    /// Returns an empty resource reference.
    pub const fn blank() -> Self {
        Self {
            bytes: [0u8; MAX_RESREF_LEN],
            len: 0,
        }
    }

    /// Returns the canonical lowercase string representation.
    pub fn as_str(&self) -> &str {
        // SAFETY-equivalent: all bytes in [0..len) are guaranteed to be ASCII
        // (validated in `new`), so the slice is valid UTF-8.
        std::str::from_utf8(&self.bytes[..usize::from(self.len)])
            .expect("all bytes are validated ASCII during construction")
    }

    /// Returns `true` when the resource reference is empty.
    pub const fn is_blank(&self) -> bool {
        self.len == 0
    }

    /// Returns `true` when the resource reference is empty.
    ///
    /// Alias for [`is_blank`](Self::is_blank) matching the standard collection API.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns the length in bytes (equals character count since all content is ASCII).
    #[allow(clippy::as_conversions)]
    pub const fn len(&self) -> usize {
        // u8 to usize is a lossless widening; usize::from is not yet const-stable
        // as of 1.93, so `as` is the only option in a const context.
        self.len as usize
    }
}

impl std::fmt::Debug for ResRef {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "ResRef({:?})", self.as_str())
    }
}

impl Default for ResRef {
    fn default() -> Self {
        Self::blank()
    }
}

impl Display for ResRef {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ResRef {
    type Err = ResRefError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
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

impl From<ResRef> for String {
    fn from(val: ResRef) -> Self {
        val.as_str().to_owned()
    }
}

impl AsRef<str> for ResRef {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl PartialEq<str> for ResRef {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for ResRef {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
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
        let err = ResRef::new("bad!name").expect_err("must fail");
        assert_eq!(err, ResRefError::InvalidChar { ch: '!' });
    }

    #[test]
    fn accepts_hyphen_resrefs() {
        let parsed = ResRef::new("t3-m4").expect("hyphen is valid");
        assert_eq!(parsed.as_str(), "t3-m4");
    }

    #[test]
    fn blank_is_empty() {
        let r = ResRef::blank();
        assert!(r.is_blank());
        assert_eq!(r.as_str(), "");
        assert_eq!(r.len(), 0);
    }

    #[test]
    fn max_length_accepted() {
        let parsed = ResRef::new("a23456789_123456").expect("16 chars is valid");
        assert_eq!(parsed.as_str(), "a23456789_123456");
        assert_eq!(parsed.len(), 16);
    }

    #[test]
    fn is_copy() {
        fn takes_copy<T: Copy>(_: T) {}
        takes_copy(ResRef::blank());
    }

    #[test]
    fn roundtrip_through_string() {
        let original = ResRef::new("test_resref").expect("valid");
        let s: String = original.into();
        assert_eq!(s, "test_resref");
        let back: ResRef = s.try_into().expect("valid");
        assert_eq!(back, original);
    }

    #[test]
    fn const_new_accepts_valid_resref() {
        let parsed = ResRef::const_new("itempropdef").expect("valid");
        assert_eq!(parsed.as_str(), "itempropdef");
    }

    #[test]
    fn const_new_lowercases_uppercase_input() {
        let parsed = ResRef::const_new("ItemPropDef").expect("valid");
        assert_eq!(parsed.as_str(), "itempropdef");
    }

    #[test]
    fn const_new_rejects_too_long() {
        let err = ResRef::const_new("this_name_is_longer_than_sixteen").expect_err("must fail");
        assert!(matches!(err, ResRefError::TooLong { .. }));
    }

    #[test]
    fn const_new_rejects_invalid_character() {
        let err = ResRef::const_new("bad!name").expect_err("must fail");
        assert_eq!(err, ResRefError::InvalidChar { ch: '!' });
    }

    #[test]
    fn const_new_matches_runtime_new_for_valid_inputs() {
        for name in ["appearance", "Hk-47", "iprp_damagecost", "T3-M4"] {
            let runtime = ResRef::new(name).expect("valid");
            let compile_time = ResRef::const_new(name).expect("valid");
            assert_eq!(runtime, compile_time, "mismatch for `{name}`");
        }
    }

    #[test]
    fn const_new_can_be_called_in_const_context() {
        // The point of `const_new`: this declaration would fail to
        // compile if the function weren't usable in a `const`.
        const APPEARANCE: Result<ResRef, ResRefError> = ResRef::const_new("appearance");
        let parsed = APPEARANCE.expect("compile-time-valid");
        assert_eq!(parsed.as_str(), "appearance");
    }
}
