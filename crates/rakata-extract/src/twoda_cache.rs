//! GameVfs-backed lazy cache of parsed 2DA tables.
//!
//! Decoders that map raw engine integers (UTI property kinds, UTC class
//! ids, TPC palette refs, ...) to typed semantics need repeated read
//! access to the same handful of 2DA tables: `itempropdef.2da`,
//! `baseitems.2da`, `iprp_*.2da`, etc. Re-resolving and re-parsing
//! those tables on every property read is wasteful, and pushing the
//! cache into each format consumer fragments the duplication.
//!
//! [`TwoDaCache`] is the shared primitive: borrow a [`GameVfs`], call
//! [`TwoDaCache::twoda`] with a bare table name (no extension), get
//! back a borrowed [`TwoDa`](rakata_formats::twoda::TwoDa). The first
//! call resolves, parses, and
//! caches the table; subsequent calls hand back the cached parse.
//! A single instance can serve a whole batch decode pass across
//! multiple format decoders.

use std::collections::hash_map::Entry;
use std::collections::HashMap;

use rakata_core::{ResRefError, ResourceType, ResourceTypeCode, TwoDaName};
use rakata_formats::twoda::{read_twoda_from_bytes, TwoDa, TwoDaBinaryError, TwoDaSource};

use crate::game_vfs::GameVfs;

/// Errors produced by [`TwoDaCache`] operations.
///
/// These flow back to the decoder that requested the lookup; callers
/// can choose to surface a diagnostic, fall back to a default decode
/// (e.g. `Unknown` variant), or propagate depending on whether the
/// missing table is fatal to the operation.
#[derive(Debug, thiserror::Error)]
pub enum TwoDaCacheError {
    /// The supplied table name failed [`ResRef`](rakata_core::ResRef)
    /// validation. Carries the original (invalid) string so callers
    /// can surface it verbatim in diagnostics.
    #[error("invalid 2DA name `{name}`")]
    InvalidName {
        /// Caller-supplied name that failed validation.
        name: String,
        /// Underlying `ResRef` validation error.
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

/// GameVfs-backed cache of parsed 2DA tables.
///
/// Borrows a [`GameVfs`] for resref-to-bytes lookups and owns a
/// lazily-populated [`HashMap`] of parsed [`TwoDa`] tables keyed by
/// [`TwoDaName`]. Construct once, reuse across decode passes.
///
/// Single-threaded by design: [`Self::twoda`] takes `&mut self` so
/// the cache can grow on miss without interior mutability or
/// `Arc<Mutex<_>>` overhead. If a decoder needs data from two tables
/// in one call, it should pull the typed primitives it needs out of
/// the first borrow before requesting the next.
pub struct TwoDaCache<'a> {
    resolver: &'a GameVfs,
    cache: HashMap<TwoDaName, TwoDa>,
}

impl<'a> TwoDaCache<'a> {
    /// Constructs a new cache backed by the given resolver.
    ///
    /// The resolver is borrowed for the lifetime of the cache, so the
    /// caller is free to keep adding sources to the VFS before
    /// constructing the cache but must not mutate it through that
    /// reference once the cache exists.
    pub fn new(resolver: &'a GameVfs) -> Self {
        Self {
            resolver,
            cache: HashMap::new(),
        }
    }

    /// Returns a reference to the named 2DA, lazily loading and caching
    /// it on first request.
    ///
    /// `name` is anything that yields a bare table name string without
    /// the `.2da` extension. Two natural inputs:
    /// - a `&str` literal (`cache.twoda("itempropdef")`),
    /// - a [`TwoDaName`] constant from the
    ///   [`tables`](rakata_core::tables) module
    ///   (`cache.twoda(tables::ITEMPROPDEF)`).
    ///
    /// On a cache miss the name is validated, the VFS is asked
    /// for the table, and on hit the bytes are parsed via
    /// [`read_twoda_from_bytes`] before being inserted into the
    /// cache.
    ///
    /// Errors:
    /// - [`TwoDaCacheError::InvalidName`] when the resolved string
    ///   fails [`ResRef`](rakata_core::ResRef) validation. Cannot fire
    ///   when the input is a [`TwoDaName`] (already validated) or a
    ///   `tables` constant (validated at compile time).
    /// - [`TwoDaCacheError::Missing`] when no GameVfs source contains
    ///   the requested table.
    /// - [`TwoDaCacheError::Parse`] when the bytes are present but
    ///   fail to parse as a valid 2DA.
    pub fn twoda(&mut self, name: impl AsRef<str>) -> Result<&TwoDa, TwoDaCacheError> {
        let name = name.as_ref();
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

impl TwoDaSource for TwoDaCache<'_> {
    /// Discards the reason a lookup failed. Callers holding a concrete
    /// `TwoDaCache` still reach the inherent [`TwoDaCache::twoda`] and
    /// its error; the trait exists for callers that only need a table.
    fn twoda(&mut self, name: impl AsRef<str>) -> Option<&TwoDa> {
        TwoDaCache::twoda(self, name).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_vfs::OverrideSource;
    use rakata_core::tables;
    use rakata_formats::twoda::{write_twoda_to_vec, TwoDaRow};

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
    fn trait_lookup_reaches_the_cache_through_a_generic_receiver() {
        // The point of the trait: a caller that only knows
        // `impl TwoDaSource` still gets the cached parse.
        fn read_label(source: &mut impl TwoDaSource, name: &str) -> Option<String> {
            Some(source.twoda(name)?.rows.first()?.cells.first()?.clone())
        }

        let table = fixture_table();
        let overrides = override_with_table("appearance", &table);
        let resolver = GameVfs::new().with_override(overrides);
        let mut cache = TwoDaCache::new(&resolver);

        assert_eq!(
            read_label(&mut cache, "appearance"),
            Some("alpha".to_string())
        );
        assert_eq!(read_label(&mut cache, "racialtypes"), None);
    }

    #[test]
    fn trait_lookup_folds_every_failure_into_none() {
        // Missing, unparseable and invalid-name all collapse to None;
        // the inherent method is where the distinction survives.
        let mut overrides = OverrideSource::new();
        overrides
            .add_entry(
                "broken",
                ResourceTypeCode::from(ResourceType::TwoDa),
                b"not a valid 2da file".to_vec(),
                "test",
            )
            .expect("add override entry");
        let resolver = GameVfs::new().with_override(overrides);
        let mut cache = TwoDaCache::new(&resolver);

        assert!(TwoDaSource::twoda(&mut cache, "broken").is_none());
        assert!(TwoDaSource::twoda(&mut cache, "appearance").is_none());
        assert!(TwoDaSource::twoda(&mut cache, "café").is_none());
    }

    #[test]
    fn twoda_returns_missing_when_no_source_contains_table() {
        let resolver = GameVfs::new();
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
    fn twoda_returns_invalid_name_for_non_ascii_input() {
        // The cache rejects only non-ASCII / multi-byte UTF-8 input;
        // arbitrary ASCII bytes (`+`, `!`, space, etc.) are valid in
        // resrefs per the engine audit. Use a multi-byte UTF-8 string
        // to trigger the InvalidName path.
        let resolver = GameVfs::new();
        let mut cache = TwoDaCache::new(&resolver);
        let err = cache
            .twoda("café")
            .expect_err("non-ASCII name must surface InvalidName");
        assert!(matches!(
            err,
            TwoDaCacheError::InvalidName { ref name, source: ResRefError::InvalidChar { .. } }
                if name == "café"
        ));
    }

    #[test]
    fn twoda_loads_parses_and_caches_table_via_resolver() {
        let table = fixture_table();
        let overrides = override_with_table("appearance", &table);
        let resolver = GameVfs::new().with_override(overrides);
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
        let resolver = GameVfs::new().with_override(overrides);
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
        let resolver = GameVfs::new().with_override(overrides);
        let mut cache = TwoDaCache::new(&resolver);

        let err = cache.twoda("broken").expect_err("invalid bytes must error");
        assert!(matches!(
            err,
            TwoDaCacheError::Parse { name, .. } if name.to_string() == "broken"
        ));
    }

    #[test]
    fn twoda_accepts_as_str_round_trip_from_typed_name() {
        // A caller holding a TwoDaName can pass `name.as_str()` to
        // the &str entry point and reach the cached slot it would
        // have reached by passing the literal directly.
        let table = fixture_table();
        let overrides = override_with_table("appearance", &table);
        let resolver = GameVfs::new().with_override(overrides);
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
    fn twoda_accepts_typed_constant_via_as_ref() {
        // The cache method takes `impl AsRef<str>`, so a `TwoDaName`
        // (which impls AsRef<str>) is interchangeable with a `&str`
        // literal at the call site.
        let table = fixture_table();
        let overrides = override_with_table("itempropdef", &table);
        let resolver = GameVfs::new().with_override(overrides);
        let mut cache = TwoDaCache::new(&resolver);

        let via_constant = std::ptr::from_ref(
            cache
                .twoda(tables::ITEMPROPDEF)
                .expect("constant must resolve"),
        );
        let via_literal =
            std::ptr::from_ref(cache.twoda("itempropdef").expect("literal must resolve"));
        assert_eq!(
            via_constant, via_literal,
            "typed constant and literal must hash to the same cache slot"
        );
    }

    #[test]
    fn invalid_name_error_displays_caller_input() {
        let err = TwoDaCacheError::InvalidName {
            name: "café".to_string(),
            source: ResRefError::InvalidChar { ch: 'é' },
        };
        assert_eq!(format!("{err}"), "invalid 2DA name `café`");
    }
}
