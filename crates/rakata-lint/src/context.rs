//! Lint context for Phase 2 range / 2DA / ResRef-existence rules.
//!
//! This module is the foundation for rules that need external context
//! beyond the GFF being linted -- namely, lookups against 2DA tables
//! and the module's resource directory.
//!
//! Phase 2A introduces the type machinery in stages so each commit
//! leaves the workspace building. This first commit only adds the
//! [`TwoDaName`] newtype; the [`LintContext`](crate::context::LintContext)
//! struct and 2DA cache land in subsequent commits.

use std::fmt::{Display, Formatter};

use rakata_core::{ResRef, ResRefError};

/// A validated 2DA table name (e.g. `racialtypes`, `appearance`).
///
/// Wraps [`ResRef`] to distinguish 2DA file names from arbitrary
/// resrefs at the type level. Vanilla K1 2DA names use the same
/// character set [`ResRef`] enforces (ASCII alphanumerics, underscore,
/// hyphen) and the 16-byte limit, so the inner [`ResRef`] validation
/// is sufficient -- the newtype's value is preventing accidental misuse
/// like passing a script resref where a 2DA name is expected.
///
/// The name does **not** include the `.2da` extension; that comes from
/// the [`ResourceTypeCode`](rakata_core::ResourceTypeCode) at lookup time.
// Constructor and accessors are unused this commit; the LintContext
// 2DA cache that consumes them lands in commit A2 (skeleton) and A3
// (real wiring). Suppressing `dead_code` for one commit so the type
// can land in isolation per the Phase 2A staging plan.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TwoDaName(ResRef);

#[allow(dead_code)]
impl TwoDaName {
    /// Creates a 2DA name from a string slice, validating against the
    /// underlying [`ResRef`] character set.
    pub(crate) fn new(name: impl AsRef<str>) -> Result<Self, ResRefError> {
        Ok(Self(ResRef::new(name)?))
    }

    /// Returns the canonical lowercase name (no `.2da` suffix).
    pub(crate) fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Returns a reference to the underlying [`ResRef`] for resolver
    /// lookups that take `&ResRef` directly.
    pub(crate) fn as_resref(&self) -> &ResRef {
        &self.0
    }
}

impl Display for TwoDaName {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        Display::fmt(&self.0, f)
    }
}

impl AsRef<ResRef> for TwoDaName {
    fn as_ref(&self) -> &ResRef {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_vanilla_2da_names() {
        for name in [
            "appearance",
            "racialtypes",
            "classes",
            "baseitems",
            "spells",
            "feat",
            "soundset",
            "creaturespeed",
        ] {
            let parsed = TwoDaName::new(name).expect("vanilla 2da name must validate");
            assert_eq!(parsed.as_str(), name);
        }
    }

    #[test]
    fn round_trips_via_as_str_and_display() {
        let name = TwoDaName::new("portraits").expect("valid name");
        assert_eq!(name.as_str(), "portraits");
        assert_eq!(format!("{name}"), "portraits");
    }

    #[test]
    fn rejects_extension_in_name() {
        // The `.` is outside the ResRef character set; callers must
        // pass the bare name and let the ResourceTypeCode supply the
        // 2DA type at lookup time.
        let err = TwoDaName::new("appearance.2da").expect_err("must reject");
        assert!(matches!(err, ResRefError::InvalidChar { ch: '.' }));
    }

    #[test]
    fn rejects_invalid_character() {
        let err = TwoDaName::new("bad name").expect_err("must reject");
        assert!(matches!(err, ResRefError::InvalidChar { ch: ' ' }));
    }

    #[test]
    fn rejects_overlength_name() {
        let err = TwoDaName::new("this_name_exceeds_sixteen").expect_err("must reject");
        assert!(matches!(err, ResRefError::TooLong { .. }));
    }

    #[test]
    fn lowercases_uppercase_input() {
        // ResRef canonicalises to lowercase, so TwoDaName inherits that.
        let name = TwoDaName::new("Appearance").expect("valid name");
        assert_eq!(name.as_str(), "appearance");
    }

    #[test]
    fn as_resref_returns_inner_for_resolver_calls() {
        let name = TwoDaName::new("classes").expect("valid name");
        let resref: &ResRef = name.as_resref();
        assert_eq!(resref.as_str(), "classes");
    }

    #[test]
    fn implements_asref_resref_for_ergonomic_passing() {
        fn takes_resref(r: &ResRef) -> &str {
            r.as_str()
        }
        let name = TwoDaName::new("baseitems").expect("valid name");
        assert_eq!(takes_resref(name.as_ref()), "baseitems");
    }

    #[test]
    fn is_copy_for_use_as_cache_key() {
        fn takes_copy<T: Copy>(_: T) {}
        let name = TwoDaName::new("spells").expect("valid name");
        takes_copy(name);
    }

    #[test]
    fn equal_names_hash_to_same_bucket() {
        use std::collections::HashSet;
        let a = TwoDaName::new("feat").expect("valid name");
        let b = TwoDaName::new("FEAT").expect("valid name");
        let mut set = HashSet::new();
        set.insert(a);
        assert!(
            set.contains(&b),
            "case-insensitive ResRef equality must propagate"
        );
    }
}
