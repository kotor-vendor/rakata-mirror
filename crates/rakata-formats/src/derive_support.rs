//! What the `GffModel` derive's generated code calls.
//!
//! A proc macro has no `$crate`, so its output names paths in full and they
//! have to resolve somewhere. Nothing here is meant to be written by hand.

use rakata_core::ResRef;

/// Builds a [`ResRef`] from a declared literal.
///
/// # Panics
///
/// Panics if the literal is not a valid resref, meaning longer than sixteen
/// bytes or not ASCII. The derive calls this from a `const` block, so the
/// panic fails the build at the offending declaration rather than at run
/// time, and an invalid default cannot be quietly replaced by a blank.
#[must_use]
pub const fn resref_default(text: &str) -> ResRef {
    match ResRef::const_new(text) {
        Ok(value) => value,
        Err(_) => panic!("a declared resref default is not a valid resref"),
    }
}
