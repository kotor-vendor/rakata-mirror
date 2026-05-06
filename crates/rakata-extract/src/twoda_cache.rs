//! Resolver-backed lazy cache of parsed 2DA tables.
//!
//! Decoders that map raw engine integers (UTI property kinds, UTC class
//! ids, TPC palette refs, ...) to typed semantics need repeated read
//! access to the same handful of 2DA tables: `itempropdef.2da`,
//! `baseitems.2da`, `iprp_*.2da`, etc. Re-resolving and re-parsing
//! those tables on every property read is wasteful, and pushing the
//! cache into each format consumer fragments the duplication.
//!
//! [`TwoDaCache`] is the shared primitive: borrow a [`Resolver`], call
//! [`TwoDaCache::twoda`] with a bare table name (no extension), get
//! back a borrowed [`TwoDa`]. The first call resolves, parses, and
//! caches the table; subsequent calls hand back the cached parse.
//! A single instance can serve a whole batch decode pass across
//! multiple format decoders.

use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::fmt::{Display, Formatter};

use rakata_core::{ResRef, ResRefError, ResourceType, ResourceTypeCode};
use rakata_formats::twoda::{read_twoda_from_bytes, TwoDa, TwoDaBinaryError};

use crate::resolver::Resolver;

/// A validated 2DA table name (e.g. `racialtypes`, `appearance`).
///
/// Wraps [`ResRef`] so cache keys are distinguishable from arbitrary
/// resrefs at the type level. Vanilla K1 2DA names use the same
/// character set [`ResRef`] enforces (ASCII alphanumerics, underscore,
/// hyphen) and the 16-byte limit, so the inner [`ResRef`] validation
/// is sufficient.
///
/// The name does **not** include the `.2da` extension -- the
/// [`ResourceTypeCode`] supplies that at resolver lookup time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TwoDaName(ResRef);

impl TwoDaName {
    /// Creates a 2DA name from a string, validating against the
    /// underlying [`ResRef`] character set.
    pub fn new(name: impl AsRef<str>) -> Result<Self, ResRefError> {
        Ok(Self(ResRef::new(name)?))
    }

    /// Returns a reference to the underlying [`ResRef`] for resolver
    /// lookups that take `&ResRef` directly.
    pub fn as_resref(&self) -> &ResRef {
        &self.0
    }

    /// Returns the canonical lowercase string form of the name,
    /// suitable for passing to [`TwoDaCache::twoda`] without an
    /// extra round trip through [`TwoDaName::new`].
    pub fn as_str(&self) -> &str {
        self.0.as_str()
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

/// Errors produced by [`TwoDaCache`] operations.
///
/// These flow back to the decoder that requested the lookup; callers
/// can choose to surface a diagnostic, fall back to a default decode
/// (e.g. `Unknown` variant), or propagate depending on whether the
/// missing table is fatal to the operation.
#[derive(Debug, thiserror::Error)]
pub enum TwoDaCacheError {
    /// The supplied table name failed [`ResRef`] validation. Carries
    /// the original (invalid) string so callers can surface it
    /// verbatim in diagnostics.
    #[error("invalid 2DA name `{name}`")]
    InvalidName {
        /// Caller-supplied name that failed validation.
        name: String,
        /// Underlying [`ResRef`] validation error.
        #[source]
        source: ResRefError,
    },
    /// The named 2DA could not be resolved through any configured source.
    #[error("2DA `{name}` not found in resource tree")]
    Missing {
        /// Validated table name the caller requested.
        name: TwoDaName,
    },
    /// The named 2DA was located but failed to parse.
    #[error("2DA `{name}` failed to parse")]
    Parse {
        /// Validated table name whose bytes failed to parse.
        name: TwoDaName,
        /// Underlying 2DA parse error.
        #[source]
        source: TwoDaBinaryError,
    },
}

/// Resolver-backed cache of parsed 2DA tables.
///
/// Borrows a [`Resolver`] for resref-to-bytes lookups and owns a
/// lazily-populated [`HashMap`] of parsed [`TwoDa`] tables keyed by
/// [`TwoDaName`]. Construct once, reuse across decode passes.
///
/// Single-threaded by design: [`Self::twoda`] takes `&mut self` so
/// the cache can grow on miss without interior mutability or
/// `Arc<Mutex<_>>` overhead. If a decoder needs data from two tables
/// in one call, it should pull the typed primitives it needs out of
/// the first borrow before requesting the next.
pub struct TwoDaCache<'a> {
    resolver: &'a Resolver<'a>,
    cache: HashMap<TwoDaName, TwoDa>,
}

impl<'a> TwoDaCache<'a> {
    /// Constructs a new cache backed by the given resolver.
    ///
    /// The resolver is borrowed for the lifetime of the cache, so the
    /// caller is free to keep adding sources to the resolver before
    /// constructing the cache but must not mutate it through that
    /// reference once the cache exists.
    pub fn new(resolver: &'a Resolver<'a>) -> Self {
        Self {
            resolver,
            cache: HashMap::new(),
        }
    }

    /// Returns a reference to the named 2DA, lazily loading and caching
    /// it on first request.
    ///
    /// `name` is the bare table name without the `.2da` extension
    /// (e.g. `"itempropdef"`, `"baseitems"`). On a cache miss the name
    /// is validated, the resolver is asked for the table, and on hit
    /// the bytes are parsed via [`read_twoda_from_bytes`] before being
    /// inserted into the cache.
    ///
    /// Callers that already hold a [`TwoDaName`] can pass
    /// `name.as_str()` to avoid re-allocating; the validation step is
    /// cheap (byte-level scan) and never fails for a string sourced
    /// from a [`TwoDaName`].
    ///
    /// Errors:
    /// - [`TwoDaCacheError::InvalidName`] when `name` fails [`ResRef`]
    ///   validation.
    /// - [`TwoDaCacheError::Missing`] when no resolver source contains
    ///   the requested table.
    /// - [`TwoDaCacheError::Parse`] when the bytes are present but
    ///   fail to parse as a valid 2DA.
    pub fn twoda(&mut self, name: &str) -> Result<&TwoDa, TwoDaCacheError> {
        let validated = TwoDaName::new(name).map_err(|source| TwoDaCacheError::InvalidName {
            name: name.to_string(),
            source,
        })?;
        match self.cache.entry(validated) {
            Entry::Occupied(occupied) => Ok(occupied.into_mut()),
            Entry::Vacant(vacant) => {
                let result = self
                    .resolver
                    .resolve(
                        validated.as_resref(),
                        ResourceTypeCode::from(ResourceType::TwoDa),
                    )
                    .ok_or(TwoDaCacheError::Missing { name: validated })?;
                let twoda = read_twoda_from_bytes(result.data.as_ref()).map_err(|source| {
                    TwoDaCacheError::Parse {
                        name: validated,
                        source,
                    }
                })?;
                Ok(vacant.insert(twoda))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resolver::{OverrideSource, ResolverSourceRef};
    use rakata_formats::twoda::{write_twoda_to_vec, TwoDaRow};

    #[test]
    fn twoda_name_accepts_vanilla_table_names() {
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
    fn twoda_name_rejects_extension_in_input() {
        let err = TwoDaName::new("appearance.2da").expect_err("must reject");
        assert!(matches!(err, ResRefError::InvalidChar { ch: '.' }));
    }

    #[test]
    fn twoda_name_lowercases_to_match_resref_canonicalisation() {
        let name = TwoDaName::new("Appearance").expect("valid name");
        assert_eq!(name.to_string(), "appearance");
    }

    #[test]
    fn twoda_name_implements_asref_resref_for_resolver_calls() {
        fn takes_resref(r: &ResRef) -> &str {
            r.as_str()
        }
        let name = TwoDaName::new("baseitems").expect("valid name");
        assert_eq!(takes_resref(name.as_ref()), "baseitems");
    }

    fn fixture_table() -> TwoDa {
        TwoDa {
            headers: vec!["label".to_string(), "value".to_string()],
            rows: vec![
                TwoDaRow {
                    label: "0".to_string(),
                    cells: vec!["alpha".to_string(), "1".to_string()],
                },
                TwoDaRow {
                    label: "1".to_string(),
                    cells: vec!["beta".to_string(), "2".to_string()],
                },
            ],
        }
    }

    fn override_with_table(name: &str, table: &TwoDa) -> OverrideSource {
        let bytes = write_twoda_to_vec(table).expect("write 2da fixture");
        let mut overrides = OverrideSource::new();
        overrides
            .add_entry(
                name,
                ResourceTypeCode::from(ResourceType::TwoDa),
                bytes,
                "test",
            )
            .expect("add override entry");
        overrides
    }

    #[test]
    fn twoda_returns_missing_when_no_source_contains_table() {
        let resolver = Resolver::new();
        let mut cache = TwoDaCache::new(&resolver);
        let err = cache
            .twoda("appearance")
            .expect_err("empty resolver must surface missing");
        assert!(matches!(
            err,
            TwoDaCacheError::Missing { name } if name.to_string() == "appearance"
        ));
    }

    #[test]
    fn twoda_returns_invalid_name_for_garbage_input() {
        let resolver = Resolver::new();
        let mut cache = TwoDaCache::new(&resolver);
        let err = cache
            .twoda("bad name")
            .expect_err("garbage name must surface InvalidName");
        assert!(matches!(
            err,
            TwoDaCacheError::InvalidName { ref name, source: ResRefError::InvalidChar { ch: ' ' } }
                if name == "bad name"
        ));
    }

    #[test]
    fn twoda_loads_parses_and_caches_table_via_resolver() {
        let table = fixture_table();
        let overrides = override_with_table("appearance", &table);
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut cache = TwoDaCache::new(&resolver);

        let loaded = cache.twoda("appearance").expect("must resolve and parse");
        assert_eq!(loaded.headers, vec!["label", "value"]);
        assert_eq!(loaded.rows.len(), 2);
        assert_eq!(loaded.rows[1].cells[0], "beta");

        let first_ptr = std::ptr::from_ref(cache.twoda("appearance").expect("must resolve"));
        let second_ptr = std::ptr::from_ref(cache.twoda("appearance").expect("must resolve"));
        assert_eq!(
            first_ptr, second_ptr,
            "cache must return the same allocation on hit"
        );
    }

    #[test]
    fn twoda_canonicalises_name_so_case_does_not_split_cache() {
        let table = fixture_table();
        let overrides = override_with_table("appearance", &table);
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut cache = TwoDaCache::new(&resolver);

        let lower = std::ptr::from_ref(cache.twoda("appearance").expect("must resolve"));
        let upper = std::ptr::from_ref(cache.twoda("Appearance").expect("must resolve"));
        assert_eq!(
            lower, upper,
            "case variants must hash to the same cache slot"
        );
    }

    #[test]
    fn twoda_surfaces_parse_error_when_bytes_are_invalid() {
        let mut overrides = OverrideSource::new();
        overrides
            .add_entry(
                "broken",
                ResourceTypeCode::from(ResourceType::TwoDa),
                b"not a valid 2da file".to_vec(),
                "test",
            )
            .expect("add override entry");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut cache = TwoDaCache::new(&resolver);

        let err = cache.twoda("broken").expect_err("invalid bytes must error");
        assert!(matches!(
            err,
            TwoDaCacheError::Parse { name, .. } if name.to_string() == "broken"
        ));
    }

    #[test]
    fn twoda_name_as_str_returns_canonical_form() {
        let name = TwoDaName::new("Appearance").expect("valid name");
        assert_eq!(name.as_str(), "appearance");
    }

    #[test]
    fn twoda_accepts_as_str_round_trip_from_typed_name() {
        // A caller holding a TwoDaName can pass `name.as_str()` to
        // the &str entry point and reach the cached slot it would
        // have reached by passing the literal directly.
        let table = fixture_table();
        let overrides = override_with_table("appearance", &table);
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut cache = TwoDaCache::new(&resolver);

        let name = TwoDaName::new("appearance").expect("valid name");
        let via_literal = std::ptr::from_ref(cache.twoda("appearance").expect("must resolve"));
        let via_typed = std::ptr::from_ref(cache.twoda(name.as_str()).expect("must resolve"));
        assert_eq!(via_literal, via_typed);
    }

    #[test]
    fn missing_error_displays_table_name() {
        let name = TwoDaName::new("racialtypes").expect("valid name");
        let err = TwoDaCacheError::Missing { name };
        assert_eq!(
            format!("{err}"),
            "2DA `racialtypes` not found in resource tree"
        );
    }

    #[test]
    fn invalid_name_error_displays_caller_input() {
        let err = TwoDaCacheError::InvalidName {
            name: "bad name".to_string(),
            source: ResRefError::InvalidChar { ch: ' ' },
        };
        assert_eq!(format!("{err}"), "invalid 2DA name `bad name`");
    }
}
