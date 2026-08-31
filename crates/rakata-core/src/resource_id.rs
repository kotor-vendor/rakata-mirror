use std::fmt::{Display, Formatter, LowerHex, UpperHex};
use thiserror::Error;

#[cfg(feature = "tracing")]
macro_rules! trace_debug {
    ($($arg:tt)*) => {
        tracing::debug!($($arg)*);
    };
}

#[cfg(not(feature = "tracing"))]
macro_rules! trace_debug {
    ($($arg:tt)*) => {};
}

/// Packed KEY/BIF resource identifier bitmask for the low 20-bit resource index.
pub const RESOURCE_INDEX_MASK: u32 = 0x000F_FFFF;
/// Maximum KEY/BIF BIF index representable in a packed resource ID.
pub const MAX_BIF_INDEX: u32 = 0x0000_0FFF;

/// Error returned when `(bif_index, resource_index)` parts exceed packed limits.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ResourceIdError {
    /// Packed parts exceed the format's fixed bit widths.
    #[error(
        "resource id parts out of range (bif_index={bif_index}, resource_index={resource_index})"
    )]
    InvalidParts {
        /// BIF index (must be `<= 0xFFF`).
        bif_index: u32,
        /// Resource index (must be `<= 0xFFFFF`).
        resource_index: u32,
    },
}

/// Packed KEY/BIF resource identifier.
///
/// Bit layout:
/// - bits `31..20`: BIF index
/// - bits `19..0`: resource index within that BIF
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ResourceId(u32);

impl ResourceId {
    /// Creates a `ResourceId` from a raw on-disk value.
    pub const fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    /// Packs `(bif_index, resource_index)` into a `ResourceId`.
    ///
    /// # Errors
    ///
    /// [`ResourceIdError::InvalidParts`] when either half is too wide for its
    /// field. A resource id gives the BIF index twelve bits and the resource
    /// index twenty, so neither part survives being packed unchecked.
    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(level = "debug", fields(bif_index, resource_index))
    )]
    pub fn from_parts(bif_index: u32, resource_index: u32) -> Result<Self, ResourceIdError> {
        if bif_index > MAX_BIF_INDEX || resource_index > RESOURCE_INDEX_MASK {
            trace_debug!("resource id parts are out of range");
            return Err(ResourceIdError::InvalidParts {
                bif_index,
                resource_index,
            });
        }
        let raw = (bif_index << 20) | resource_index;
        trace_debug!(raw, "packed resource id from parts");
        Ok(Self(raw))
    }

    /// Returns the raw on-disk value.
    pub const fn raw(self) -> u32 {
        self.0
    }

    /// Returns the packed BIF index (`bits 31..20`).
    pub const fn bif_index(self) -> u32 {
        self.0 >> 20
    }

    /// Returns the packed resource index (`bits 19..0`).
    pub const fn resource_index(self) -> u32 {
        self.0 & RESOURCE_INDEX_MASK
    }
}

impl From<u32> for ResourceId {
    fn from(value: u32) -> Self {
        Self::from_raw(value)
    }
}

impl From<ResourceId> for u32 {
    fn from(value: ResourceId) -> Self {
        value.raw()
    }
}

impl Display for ResourceId {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl LowerHex for ResourceId {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        LowerHex::fmt(&self.0, f)
    }
}

impl UpperHex for ResourceId {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        UpperHex::fmt(&self.0, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_parts_packs_expected_bit_layout() {
        let resource_id = ResourceId::from_parts(0xabc, 0x54321).expect("must fit");
        assert_eq!(resource_id.raw(), 0xabc5_4321);
        assert_eq!(resource_id.bif_index(), 0xabc);
        assert_eq!(resource_id.resource_index(), 0x54321);
    }

    #[test]
    fn from_parts_rejects_out_of_range_values() {
        let err = ResourceId::from_parts(0x1000, 0).expect_err("must fail");
        assert_eq!(
            err,
            ResourceIdError::InvalidParts {
                bif_index: 0x1000,
                resource_index: 0,
            }
        );
    }
}
