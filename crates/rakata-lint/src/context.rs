//! Lint context for Phase 2 range / 2DA / ResRef-existence rules.
//!
//! Phase 2 rules need external context beyond the GFF they are
//! linting -- 2DA tables and the module's resource directory. This
//! module wires those lookups behind a single [`LintContext`] threaded
//! through the rule dispatch in [`crate::lint_with_context`].
//!
//! 2DA caching delegates to [`rakata_extract::TwoDaCache`] so the cache
//! shape stays canonical across the workspace; rules pull a borrowed
//! [`TwoDa`] through [`LintContext::twoda`] and resource-existence
//! checks go through [`LintContext::resource_exists`].

use rakata_core::{ResRef, ResourceTypeCode};
use rakata_extract::{Resolver, TwoDaCache};

use crate::diagnostic::LintDiagnostic;

/// Read-side context shared across the Phase 2 lint rules that
/// reach for external resources.
///
/// Holds a borrowed [`Resolver`] for resref-to-bytes lookups and an
/// owned [`TwoDaCache`] for parsed 2DA tables. Constructed once by
/// the caller and threaded through every rule that needs external
/// context. The 2DA cache is exposed directly as a field; rule code
/// reaches for it as `ctx.twoda_cache.twoda(tables::PORTRAITS)` for
/// well-known vanilla tables, or `ctx.twoda_cache.twoda(name.as_str())`
/// when the name is computed at runtime.
///
/// One `LintContext` is single-threaded -- rules take
/// `&mut LintContext` for cache-mutating calls and `&LintContext` for
/// read-only ones, and the cache itself uses no interior mutability.
/// To lint many files in parallel, give each worker thread its own
/// `LintContext` sharing the borrowed `&Resolver`. Per-thread caches
/// fill independently and stay small (the hot set is a handful of
/// vanilla tables), so they don't need synchronization.
pub struct LintContext<'a> {
    /// External resource resolver (override / module / chitin tree).
    resolver: &'a Resolver<'a>,
    /// Lazily-populated parsed 2DA cache.
    pub(crate) twoda_cache: TwoDaCache<'a>,
    /// Diagnostics about the context itself (e.g. "2DA `x` is missing,
    /// rule UTC-008 was skipped"). Drained by `lint_with_context` at
    /// the end of each pass.
    context_diagnostics: Vec<LintDiagnostic>,
}

impl<'a> LintContext<'a> {
    /// Constructs a new context backed by the given resolver.
    ///
    /// The resolver is borrowed for the lifetime of the context, so
    /// the caller is free to keep adding sources to the resolver
    /// before constructing the context but must not mutate it through
    /// that reference once the context exists.
    pub fn new(resolver: &'a Resolver<'a>) -> Self {
        Self {
            resolver,
            twoda_cache: TwoDaCache::new(resolver),
            context_diagnostics: Vec::new(),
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
    use rakata_core::ResourceType;
    use rakata_extract::{OverrideSource, ResolverSourceRef};

    #[test]
    fn constructs_with_empty_resolver_and_no_diagnostics() {
        let resolver = Resolver::new();
        let mut ctx = LintContext::new(&resolver);
        assert!(ctx.take_context_diagnostics().is_empty());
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
}
