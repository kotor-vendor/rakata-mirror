use std::fmt::{Display, Formatter};

/// KotOR language identifier used by TLK and localized-string payloads.
///
/// This wrapper preserves unknown/custom IDs losslessly while making language
/// semantics explicit at API boundaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct LanguageId(u32);

impl LanguageId {
    /// Creates a language ID from the raw on-disk numeric value.
    pub const fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    /// Returns the raw on-disk numeric value.
    pub const fn raw(self) -> u32 {
        self.0
    }
}

impl From<u32> for LanguageId {
    fn from(value: u32) -> Self {
        Self::from_raw(value)
    }
}

impl From<LanguageId> for u32 {
    fn from(value: LanguageId) -> Self {
        value.raw()
    }
}

impl Display for LanguageId {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_roundtrip_is_lossless() {
        let language_id = LanguageId::from_raw(131);
        assert_eq!(language_id.raw(), 131);
    }
}
