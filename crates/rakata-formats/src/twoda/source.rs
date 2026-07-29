//! The capability of handing back a 2DA table by name.
//!
//! Decoders that resolve engine integers into typed semantics need to
//! read tables, but they do not need to know where those tables came
//! from. Taking a concrete cache instead drags the whole resource-
//! mounting layer into every crate that only wanted to parse and
//! resolve bytes.
//!
//! This trait is the seam. It lives in `rakata-formats` because it
//! returns a [`TwoDa`], and formats is the lowest crate that can name
//! that type.

use super::TwoDa;

/// Something that can produce a parsed 2DA table by name.
///
/// Implementors decide where tables come from and whether to cache
/// them; `&mut self` is there so a lazy implementation can populate
/// itself on a miss without interior mutability.
pub trait TwoDaSource {
    /// Returns the named table, or `None` if it cannot be produced.
    ///
    /// `name` is a bare table name with no `.2da` extension, so both a
    /// `&str` literal and a `TwoDaName` constant work at the call
    /// site.
    ///
    /// The `None` case merges "no such table" with "the table would
    /// not parse". A decoder falls back to raw values either way, and
    /// a caller that needs to tell the two apart should ask the
    /// implementation directly rather than route that through
    /// resolution.
    fn twoda(&mut self, name: impl AsRef<str>) -> Option<&TwoDa>;
}
