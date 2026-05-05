//! Lint context for Phase 2 range / 2DA / ResRef-existence rules.
//!
//! This module is the foundation for rules that need external context
//! beyond the GFF being linted -- namely, lookups against 2DA tables
//! and the module's resource directory.
//!
//! Phase 2A introduces the type machinery in stages so each commit
//! leaves the workspace building:
//!
//! - **A1** (committed): [`TwoDaName`] newtype.
//! - **A2** (committed): [`LintContext`] struct skeleton and
//!   [`LintContextError`] enum.
//! - **A3** (committed): real 2DA cache wiring via the resolver.
//! - **A4** (committed):
//!   [`resource_exists`](LintContext::resource_exists) wired via the
//!   resolver.
//! - **A5** (this commit): [`LintContext`] is exposed publicly so
//!   external callers can construct it; the new
//!   [`lint_with_context`](crate::lint_with_context) entry point in
//!   `lib.rs` runs the standard `lint()` pass and drains any context
//!   diagnostics into the result. Phase 2B rule modules will hook
//!   into the dispatcher inside `lint_with_context` as they land.

use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::fmt::{Display, Formatter};

use rakata_core::{ResRef, ResRefError, ResourceType, ResourceTypeCode};
use rakata_extract::Resolver;
use rakata_formats::twoda::{read_twoda_from_bytes, TwoDa, TwoDaBinaryError};

use crate::diagnostic::LintDiagnostic;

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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TwoDaName(ResRef);

impl TwoDaName {
    /// Creates a 2DA name from a string slice, validating against the
    /// underlying [`ResRef`] character set.
    pub(crate) fn new(name: impl AsRef<str>) -> Result<Self, ResRefError> {
        Ok(Self(ResRef::new(name)?))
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

/// Errors produced by [`LintContext`] operations that depend on
/// external resources (2DA tables, module resource lookups).
///
/// These errors flow back to the rule that requested the lookup;
/// rules can choose to emit a `LINT-CTX-*` diagnostic, skip the check,
/// or propagate the error depending on whether the missing context is
/// fatal to the rule's purpose.
#[derive(Debug, thiserror::Error)]
pub(crate) enum LintContextError {
    /// The named 2DA could not be resolved through any configured source.
    #[error("2DA `{name}` not found in resource tree")]
    TwoDaMissing {
        /// Name of the 2DA the rule requested.
        name: TwoDaName,
    },
    /// The named 2DA was located but failed to parse.
    #[error("2DA `{name}` failed to parse")]
    TwoDaParse {
        /// Name of the 2DA whose bytes failed to parse.
        name: TwoDaName,
        /// Underlying parse error from the 2DA reader.
        #[source]
        source: TwoDaBinaryError,
    },
}

/// Read-side context shared across Phase 2 lint rules.
///
/// Holds a borrowed [`Resolver`] for resref-to-bytes lookups and an
/// owned, lazily-populated cache of parsed 2DA tables. Constructed
/// once by the caller and threaded through every rule that needs
/// external context.
///
/// Single-threaded by design: rules take `&mut LintContext` for
/// cache-mutating calls and `&LintContext` for read-only ones. There
/// is no interior mutability and no `Arc<Mutex<_>>`; if a rule needs
/// data from two 2DAs, it should pull the typed primitives it needs
/// out of the first borrow before requesting the next.
pub struct LintContext<'a> {
    /// External resource resolver (override / module / chitin tree).
    resolver: &'a Resolver<'a>,
    /// Parsed 2DA cache, keyed by table name. Lazily populated.
    twoda_cache: HashMap<TwoDaName, TwoDa>,
    /// Diagnostics about the context itself (e.g. "2DA `x` is missing,
    /// rule UTC-008 was skipped"). Drained by `lint_with_context` at
    /// the end of each pass.
    context_diagnostics: Vec<LintDiagnostic>,
}

impl<'a> LintContext<'a> {
    /// Constructs a new context backed by the given resolver.
    ///
    /// The resolver is borrowed for the lifetime of the context, so the
    /// caller is free to keep adding sources to the resolver before
    /// constructing the context but must not mutate it through that
    /// reference once the context exists.
    pub fn new(resolver: &'a Resolver<'a>) -> Self {
        Self {
            resolver,
            twoda_cache: HashMap::new(),
            context_diagnostics: Vec::new(),
        }
    }

    /// Returns a reference to the named 2DA, lazily loading and caching
    /// it on first request.
    ///
    /// On a cache miss, the resolver is asked for the table; on hit
    /// the bytes are parsed via [`read_twoda_from_bytes`] and the
    /// owned [`TwoDa`] is inserted into the cache before returning a
    /// borrowed reference.
    ///
    /// Errors:
    /// - [`LintContextError::TwoDaMissing`] when no resolver source
    ///   contains the requested table.
    /// - [`LintContextError::TwoDaParse`] when the bytes are present
    ///   but fail to parse as a valid 2DA.
    pub(crate) fn twoda(&mut self, name: TwoDaName) -> Result<&TwoDa, LintContextError> {
        match self.twoda_cache.entry(name) {
            Entry::Occupied(occupied) => Ok(occupied.into_mut()),
            Entry::Vacant(vacant) => {
                let result = self
                    .resolver
                    .resolve(
                        name.as_resref(),
                        ResourceTypeCode::from(ResourceType::TwoDa),
                    )
                    .ok_or(LintContextError::TwoDaMissing { name })?;
                let twoda = read_twoda_from_bytes(result.data.as_ref())
                    .map_err(|source| LintContextError::TwoDaParse { name, source })?;
                Ok(vacant.insert(twoda))
            }
        }
    }

    /// Returns `true` when the resolver can answer the given
    /// `(resref, kind)` query with a hit.
    ///
    /// The resolver's response bytes are discarded; lint rules only
    /// need the existence answer. At our scale (tens of lookups per
    /// file, not millions) the resolver's internal read cost is
    /// acceptable. If profiling later shows this dominates, add a
    /// cheap existence-only path to the resolver and switch over.
    // Wired and tested in A4 but not consumed by any rule until the
    // Phase 2B B6 commits introduce per-format resref-existence rules.
    // Remove the allow when the first format's _range module starts
    // calling this.
    #[allow(dead_code)]
    pub(crate) fn resource_exists(&self, resref: &ResRef, kind: ResourceTypeCode) -> bool {
        self.resolver.resolve(resref, kind).is_some()
    }

    /// Drains diagnostics that the context itself produced (e.g.
    /// notices about missing 2DAs blocking downstream rules) so the
    /// caller can fold them into the final diagnostic vector.
    pub(crate) fn take_context_diagnostics(&mut self) -> Vec<LintDiagnostic> {
        std::mem::take(&mut self.context_diagnostics)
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
            assert_eq!(parsed.to_string(), name);
        }
    }

    #[test]
    fn display_renders_name_without_2da_suffix() {
        let name = TwoDaName::new("portraits").expect("valid name");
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
        assert_eq!(name.to_string(), "appearance");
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

    #[test]
    fn lint_context_skeleton_constructs_with_empty_resolver() {
        let resolver = Resolver::new();
        let ctx = LintContext::new(&resolver);
        assert!(ctx.twoda_cache.is_empty());
        assert!(ctx.context_diagnostics.is_empty());
    }

    #[test]
    fn twoda_returns_missing_when_no_source_contains_table() {
        let resolver = Resolver::new();
        let mut ctx = LintContext::new(&resolver);
        let name = TwoDaName::new("appearance").expect("valid name");
        let err = ctx
            .twoda(name)
            .expect_err("empty resolver must surface missing");
        assert!(matches!(err, LintContextError::TwoDaMissing { name: n } if n == name));
    }

    #[test]
    fn twoda_loads_parses_and_caches_table_via_resolver() {
        use rakata_extract::{OverrideSource, ResolverSourceRef};
        use rakata_formats::twoda::{write_twoda_to_vec, TwoDa, TwoDaRow};

        let table = TwoDa {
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
        };
        let bytes = write_twoda_to_vec(&table).expect("write 2da fixture");

        let mut overrides = OverrideSource::new();
        overrides
            .add_entry(
                "appearance",
                ResourceTypeCode::from(ResourceType::TwoDa),
                bytes,
                "test",
            )
            .expect("add override entry");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut ctx = LintContext::new(&resolver);

        let name = TwoDaName::new("appearance").expect("valid name");
        let loaded = ctx.twoda(name).expect("must resolve and parse");
        assert_eq!(loaded.headers, vec!["label", "value"]);
        assert_eq!(loaded.rows.len(), 2);
        assert_eq!(loaded.rows[1].cells[0], "beta");

        // Second call returns the cached table -- pointer equality
        // confirms we did not re-parse from bytes.
        let first_ptr = std::ptr::from_ref(ctx.twoda(name).expect("must resolve"));
        let second_ptr = std::ptr::from_ref(ctx.twoda(name).expect("must resolve"));
        assert_eq!(
            first_ptr, second_ptr,
            "cache must return the same allocation"
        );
    }

    #[test]
    fn twoda_surfaces_parse_error_when_bytes_are_invalid() {
        use rakata_extract::{OverrideSource, ResolverSourceRef};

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
        let mut ctx = LintContext::new(&resolver);

        let name = TwoDaName::new("broken").expect("valid name");
        let err = ctx.twoda(name).expect_err("invalid bytes must error");
        assert!(matches!(err, LintContextError::TwoDaParse { name: n, .. } if n == name));
    }

    #[test]
    fn resource_exists_returns_false_when_no_source_holds_resource() {
        let resolver = Resolver::new();
        let ctx = LintContext::new(&resolver);
        let resref = ResRef::new("any_resref").expect("valid resref");
        assert!(!ctx.resource_exists(&resref, ResourceTypeCode::from(ResourceType::Utc)));
    }

    #[test]
    fn resource_exists_returns_true_when_resolver_hits() {
        use rakata_extract::{OverrideSource, ResolverSourceRef};

        let mut overrides = OverrideSource::new();
        overrides
            .add_entry(
                "g_brejik",
                ResourceTypeCode::from(ResourceType::Utc),
                vec![0u8; 4], // bytes are not parsed for existence checks
                "test",
            )
            .expect("add override entry");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let ctx = LintContext::new(&resolver);

        let present = ResRef::new("g_brejik").expect("valid resref");
        let absent = ResRef::new("g_missing").expect("valid resref");
        let utc_kind = ResourceTypeCode::from(ResourceType::Utc);
        assert!(ctx.resource_exists(&present, utc_kind));
        assert!(!ctx.resource_exists(&absent, utc_kind));
    }

    #[test]
    fn resource_exists_distinguishes_kind_for_same_resref() {
        use rakata_extract::{OverrideSource, ResolverSourceRef};

        let mut overrides = OverrideSource::new();
        overrides
            .add_entry(
                "shared",
                ResourceTypeCode::from(ResourceType::Utc),
                vec![0u8; 4],
                "test",
            )
            .expect("add override entry");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let ctx = LintContext::new(&resolver);

        let resref = ResRef::new("shared").expect("valid resref");
        assert!(ctx.resource_exists(&resref, ResourceTypeCode::from(ResourceType::Utc)));
        assert!(!ctx.resource_exists(&resref, ResourceTypeCode::from(ResourceType::Uti)));
    }

    #[test]
    fn take_context_diagnostics_drains_and_resets() {
        let resolver = Resolver::new();
        let mut ctx = LintContext::new(&resolver);
        ctx.context_diagnostics.push(LintDiagnostic {
            rule_id: "LINT-CTX-TEST",
            fields: vec![],
            severity: crate::diagnostic::Severity::Info,
            message: "synthetic".into(),
        });
        let drained = ctx.take_context_diagnostics();
        assert_eq!(drained.len(), 1);
        assert!(ctx.context_diagnostics.is_empty());
    }

    #[test]
    fn lint_context_error_displays_table_name() {
        let name = TwoDaName::new("racialtypes").expect("valid name");
        let err = LintContextError::TwoDaMissing { name };
        assert_eq!(
            format!("{err}"),
            "2DA `racialtypes` not found in resource tree"
        );
    }
}
