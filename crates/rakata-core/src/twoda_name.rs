//! Validated 2DA table names and the known vanilla table set.
//!
//! Which 2DA tables exist and what they are called is game-content
//! knowledge, the same kind of thing [`ResourceType`] already carries.
//! It is not knowledge about how files get mounted, so it does not
//! belong with the cache that mounts them, and a 2DA parser has no
//! business knowing `appearance.2da` exists either.
//!
//! [`TwoDaName`] and the [`tables`] constants move together: the
//! constants are typed, not `&str`.
//!
//! [`ResourceType`]: crate::ResourceType

use std::fmt::{Display, Formatter};

use crate::resref::{ResRef, ResRefError};

/// A validated 2DA table name (e.g. `racialtypes`, `appearance`).
///
/// Wraps [`ResRef`] so cache keys are distinguishable from arbitrary
/// resrefs at the type level. Layers an ASCII-only check on top of
/// `ResRef`'s broader Windows-1252 acceptance: vanilla K1 2DA names
/// are pure ASCII, and `chitin.key`'s filename table is ASCII-only,
/// so an extended-character 2DA name would not resolve anyway.
///
/// The name does **not** include the `.2da` extension -- the
/// [`ResourceTypeCode`](crate::ResourceTypeCode) supplies that at
/// lookup time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TwoDaName(ResRef);

impl TwoDaName {
    /// Creates a 2DA name from a string.
    ///
    /// 2DA filenames are conventionally ASCII; this constructor
    /// enforces that invariant on top of [`ResRef`]'s broader
    /// Windows-1252 acceptance, since extended-character 2DA names
    /// would not round-trip through `chitin.key`'s ASCII-only
    /// filename table anyway.
    ///
    /// # Errors
    ///
    /// Whatever [`ResRef::new`] reports, plus [`ResRefError::InvalidChar`] for
    /// a Windows-1252 character outside ASCII, naming the first one. A name
    /// `ResRef` accepts can therefore still be refused here.
    pub fn new(name: impl AsRef<str>) -> Result<Self, ResRefError> {
        let resref = ResRef::new(name)?;
        if !resref.as_bytes().iter().all(u8::is_ascii) {
            // Find the first non-ASCII byte to report which character
            // tripped the rejection.
            let bad = resref
                .as_bytes()
                .iter()
                .find(|b| !b.is_ascii())
                .copied()
                .expect("just verified at least one byte fails is_ascii");
            return Err(ResRefError::InvalidChar {
                ch: char::from(bad),
            });
        }
        Ok(Self(resref))
    }

    /// Returns a reference to the underlying [`ResRef`] for resolver
    /// lookups that take `&ResRef` directly.
    pub fn as_resref(&self) -> &ResRef {
        &self.0
    }

    /// Returns the canonical lowercase string form of the name,
    /// suitable for handing to a table lookup that takes `&str`
    /// without an extra round trip through [`TwoDaName::new`].
    ///
    /// `TwoDaName` enforces an ASCII-only invariant on construction
    /// (2DA filenames are conventionally ASCII), so this can return
    /// a borrowed `&str` directly.
    pub fn as_str(&self) -> &str {
        // SAFETY-equivalent: TwoDaName::new and ::from_static both
        // verify the bytes are ASCII before constructing, so the
        // underlying ResRef bytes are guaranteed valid UTF-8.
        std::str::from_utf8(self.0.as_bytes()).expect("TwoDaName bytes are ASCII by construction")
    }

    /// `const`-friendly constructor for `pub const` table-name
    /// declarations.
    ///
    /// Validation runs at compile time via [`ResRef::const_new`]; an
    /// invalid input panics during compilation rather than at first
    /// use. Mirrors `http::HeaderName::from_static`. Use this only
    /// for hardcoded vanilla / known table names whose validity you
    /// can verify by inspection -- runtime-discovered names should
    /// go through [`Self::new`] instead.
    ///
    /// # Panics
    ///
    /// Panics where `name` is longer than sixteen bytes or is not ASCII. In a
    /// `const` context that is a compile error rather than a runtime one,
    /// which is the whole reason to reach for this over [`Self::new`].
    pub const fn from_static(name: &'static str) -> Self {
        match ResRef::const_new(name) {
            Ok(resref) => Self(resref),
            // String literal failed ResRef validation -- this is a
            // programmer error, not a recoverable runtime condition.
            Err(_) => panic!("invalid 2DA name passed to TwoDaName::from_static"),
        }
    }
}

impl AsRef<str> for TwoDaName {
    fn as_ref(&self) -> &str {
        self.as_str()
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

/// Compile-time-validated [`TwoDaName`] constants for the vanilla
/// K1 2DA tables the workspace currently consumes.
///
/// Constants land here as new tables get used; growing the module is
/// a one-line `pub const FOO: TwoDaName = TwoDaName::from_static("foo");`
/// addition. Mod-extended or runtime-discovered tables go through
/// [`TwoDaName::new`] at the call site instead.
pub mod tables {
    use super::TwoDaName;

    /// `appearance.2da` -- character / creature appearance table.
    pub const APPEARANCE: TwoDaName = TwoDaName::from_static("appearance");
    /// `baseitems.2da` -- base item type table (model, equip slot,
    /// weapon class, etc.).
    pub const BASEITEMS: TwoDaName = TwoDaName::from_static("baseitems");
    /// `classes.2da` -- character class definitions.
    pub const CLASSES: TwoDaName = TwoDaName::from_static("classes");
    /// `feat.2da` -- feat definitions (combat techniques, weapon and
    /// armour proficiencies, Force feats, droid upgrades, etc.).
    pub const FEAT: TwoDaName = TwoDaName::from_static("feat");
    /// `genericdoors.2da` -- door appearance / model table.
    pub const GENERICDOORS: TwoDaName = TwoDaName::from_static("genericdoors");
    /// `itempropdef.2da` -- master item-property kind table; root of
    /// the per-property subtype dispatch chain.
    pub const ITEMPROPDEF: TwoDaName = TwoDaName::from_static("itempropdef");
    /// `placeables.2da` -- placeable appearance table.
    pub const PLACEABLES: TwoDaName = TwoDaName::from_static("placeables");
    /// `portraits.2da` -- character portrait list.
    pub const PORTRAITS: TwoDaName = TwoDaName::from_static("portraits");
    /// `racialtypes.2da` -- creature race table.
    pub const RACIALTYPES: TwoDaName = TwoDaName::from_static("racialtypes");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_vanilla_table_names() {
        for name in [
            "appearance",
            "racialtypes",
            "classes",
            "baseitems",
            "spells",
            "feat",
            "itempropdef",
            "iprp_damagecost",
        ] {
            let parsed = TwoDaName::new(name).expect("vanilla 2da name must validate");
            assert_eq!(parsed.to_string(), name);
        }
    }

    #[test]
    fn rejects_non_ascii_input() {
        // ResRef accepts any byte that round-trips through Windows-1252,
        // so `é` (0xE9) is a valid resref byte. TwoDaName layers an
        // ASCII-only check on top because 2DA filenames in chitin.key
        // are conventionally ASCII, so the constructor still rejects
        // here even though plain ResRef::new would accept.
        let err = TwoDaName::new("café").expect_err("must reject");
        assert!(matches!(err, ResRefError::InvalidChar { .. }));
    }

    #[test]
    fn lowercases_to_match_resref_canonicalisation() {
        let name = TwoDaName::new("Appearance").expect("valid name");
        assert_eq!(name.to_string(), "appearance");
    }

    #[test]
    fn as_str_returns_canonical_form() {
        let name = TwoDaName::new("Appearance").expect("valid name");
        assert_eq!(name.as_str(), "appearance");
    }

    #[test]
    fn implements_asref_resref_for_resolver_calls() {
        fn takes_resref(r: &ResRef) -> Vec<u8> {
            r.as_bytes().to_vec()
        }
        let name = TwoDaName::new("baseitems").expect("valid name");
        assert_eq!(takes_resref(name.as_ref()), b"baseitems");
    }

    #[test]
    fn from_static_produces_valid_name_for_known_tables() {
        // Every `tables::*` entry must round-trip without panic. If a
        // future addition contains an invalid character, the const
        // initialization would fail at compile time -- this test is a
        // belt-and-suspenders check that the runtime values match.
        assert_eq!(tables::ITEMPROPDEF.as_str(), "itempropdef");
        assert_eq!(tables::BASEITEMS.as_str(), "baseitems");
        assert_eq!(tables::PORTRAITS.as_str(), "portraits");
        assert_eq!(tables::APPEARANCE.as_str(), "appearance");
    }
}
