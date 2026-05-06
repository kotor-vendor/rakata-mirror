//! Shared helpers for Phase 2 range / 2DA-bounded rules.
//!
//! Every Phase 2 rule that consults a 2DA follows the same context-
//! handling pattern: load the table, run rule-specific work on hit,
//! silent-skip on missing, emit `LINT-CTX-001` warning on parse
//! failure. This module factors that boilerplate out so each rule
//! body only describes its own predicate.

use rakata_core::{ResRef, ResourceTypeCode};
use rakata_extract::{tables, TwoDaCacheError};
use rakata_formats::twoda::TwoDa;

use crate::context::LintContext;
use crate::diagnostic::{LintDiagnostic, Severity};

/// Runs `on_ok` against the named 2DA, with shared handling of context
/// errors.
///
/// - On a successful load, returns whatever diagnostics `on_ok`
///   produces against the parsed table.
/// - On `TwoDaMissing`, returns an empty vector (silent skip --
///   callers running without a configured resolver should not see
///   false-positive context noise per rule per file).
/// - On `TwoDaParse`, returns a single `LINT-CTX-001` warning naming
///   the rule that was skipped and the underlying parse error.
///
/// `table_name` must be a valid [`TwoDaName`] string (ASCII alphanum +
/// underscore + hyphen, max 16 bytes); the conversion is `expect`-ed
/// because rule code passes hardcoded literals.
/// Checks that a `ResRef` field resolves to a real resource through
/// the [`LintContext`]'s resolver.
///
/// - Returns `None` for blank resrefs (no configured target -- not an
///   error; the absence is meaningful and matches engine behaviour
///   where blank fields are silently skipped).
/// - Returns `None` when the resolver answers the lookup positively.
/// - Returns a single `Warning`-severity diagnostic when the resref
///   is set but does not resolve to any source.
///
/// Severity rationale: a missing referenced resource silently fails
/// the engine call (e.g. an empty NSS run, no portrait drawn) rather
/// than crashing the load. The user's intent was for the file to
/// exist, so the diagnostic prompts them to add it or fix the typo.
/// If real-world testing shows specific missing references actually
/// crash the engine, those rule sites can post-process the helper's
/// output to escalate to `Error`.
pub(super) fn check_resref_exists(
    ctx: &LintContext<'_>,
    resref: &ResRef,
    expected: ResourceTypeCode,
    field_name: impl Into<String>,
    rule_id: &'static str,
) -> Option<LintDiagnostic> {
    if resref.is_empty() {
        return None;
    }
    if ctx.resource_exists(resref, expected) {
        return None;
    }
    let kind_label = expected
        .known_type()
        .map(|t| t.extension().to_string())
        .unwrap_or_else(|| format!("type {}", expected.raw_id()));
    let field_name = field_name.into();
    Some(LintDiagnostic {
        rule_id,
        message: format!(
            "{field_name} resref `{resref}` does not resolve to a `.{kind_label}` resource in any configured source"
        ),
        fields: vec![field_name],
        severity: Severity::Warning,
    })
}

/// Checks that `portrait_id` (a GFF `PortraitId` field, type `u16`)
/// resolves to a row in `portraits.2da`. The same rule shape applies
/// to UTC, UTD, UTP, and UTT, so callers parameterise just the rule
/// id and label.
///
/// The sentinel `0xFFFE` and above means "no portrait id, use the
/// string `Portrait` resref instead" -- the rule is silent in that
/// case since the lookup is intentionally bypassed.
pub(super) fn check_portrait_id(
    ctx: &mut LintContext<'_>,
    portrait_id: u16,
    rule_id: &'static str,
    rule_label: &'static str,
) -> Vec<LintDiagnostic> {
    if portrait_id >= 0xFFFE {
        return Vec::new();
    }
    check_against_2da(ctx, tables::PORTRAITS, rule_label, "PortraitId", |table| {
        if usize::from(portrait_id) >= table.row_count() {
            vec![LintDiagnostic {
                rule_id,
                fields: vec!["PortraitId".to_string()],
                severity: Severity::Error,
                message: format!(
                    "PortraitId {portrait_id} has no row in portraits.2da ({} rows); engine renders missing portrait",
                    table.row_count()
                ),
            }]
        } else {
            Vec::new()
        }
    })
}

/// Runs `on_ok` against the named 2DA, with shared handling of cache
/// errors.
///
/// - On a successful load, returns whatever diagnostics `on_ok`
///   produces against the parsed table.
/// - On [`TwoDaCacheError::Missing`] returns an empty vector (silent
///   skip -- callers running without a configured resolver should not
///   see false-positive context noise per rule per file).
/// - On [`TwoDaCacheError::Parse`] or [`TwoDaCacheError::InvalidName`]
///   returns a single `LINT-CTX-001` warning naming the rule that was
///   skipped and the underlying error. `InvalidName` only fires for
///   programmer errors (a rule passing a malformed table name); it
///   surfaces as a diagnostic rather than panicking so a typo in a
///   single rule does not crash the whole lint pass.
///
/// `table_name` accepts any `impl AsRef<str>`, so callers can pass
/// either a [`tables`] constant (e.g. `tables::PORTRAITS`) or a bare
/// `&str` for ad-hoc test fixtures.
pub(super) fn check_against_2da<F>(
    ctx: &mut LintContext<'_>,
    table_name: impl AsRef<str>,
    rule_label: &'static str,
    skip_field: impl Into<String>,
    on_ok: F,
) -> Vec<LintDiagnostic>
where
    F: FnOnce(&TwoDa) -> Vec<LintDiagnostic>,
{
    let skip_field = skip_field.into();
    match ctx.twoda_cache.twoda(table_name.as_ref()) {
        Ok(table) => on_ok(table),
        Err(TwoDaCacheError::Missing { .. }) => Vec::new(),
        Err(TwoDaCacheError::Parse { name, source }) => vec![LintDiagnostic {
            rule_id: "LINT-CTX-001",
            fields: vec![skip_field],
            severity: Severity::Warning,
            message: format!("skipped {rule_label}: 2DA `{name}` failed to parse: {source}"),
        }],
        Err(TwoDaCacheError::InvalidName { name, source }) => vec![LintDiagnostic {
            rule_id: "LINT-CTX-001",
            fields: vec![skip_field],
            severity: Severity::Warning,
            message: format!("skipped {rule_label}: invalid 2DA name `{name}`: {source}"),
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_core::{ResourceType, ResourceTypeCode};
    use rakata_extract::{OverrideSource, Resolver, ResolverSourceRef};
    use rakata_formats::twoda::{write_twoda_to_vec, TwoDaRow};

    fn empty_2da_bytes() -> Vec<u8> {
        write_twoda_to_vec(&TwoDa {
            headers: vec!["label".to_string()],
            rows: vec![TwoDaRow {
                label: "0".to_string(),
                cells: vec!["zero".to_string()],
            }],
        })
        .expect("synthesize fixture")
    }

    #[test]
    fn missing_table_returns_empty() {
        let resolver = Resolver::new();
        let mut ctx = LintContext::new(&resolver);
        let diagnostics = check_against_2da(
            &mut ctx,
            "racialtypes",
            "UTC-008 (test)",
            "Race",
            |_table| panic!("on_ok must not run when table is missing"),
        );
        assert!(diagnostics.is_empty());
    }

    #[test]
    fn parse_failure_returns_lint_ctx_001_warning() {
        let mut overrides = OverrideSource::new();
        overrides
            .add_entry(
                "broken",
                ResourceTypeCode::from(ResourceType::TwoDa),
                b"not a 2da".to_vec(),
                "test",
            )
            .expect("add corrupt entry");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut ctx = LintContext::new(&resolver);

        let diagnostics =
            check_against_2da(&mut ctx, "broken", "UTC-008 (test)", "Race", |_table| {
                panic!("on_ok must not run when parse fails")
            });
        assert_eq!(diagnostics.len(), 1);
        let diag = &diagnostics[0];
        assert_eq!(diag.rule_id, "LINT-CTX-001");
        assert_eq!(diag.severity, Severity::Warning);
        assert_eq!(diag.fields, vec!["Race".to_string()]);
        assert!(diag.message.contains("UTC-008 (test)"));
        assert!(diag.message.contains("broken"));
    }

    fn portraits_fixture(row_count: usize) -> Vec<u8> {
        let rows = (0..row_count)
            .map(|i| TwoDaRow {
                label: i.to_string(),
                cells: vec![format!("PORTRAIT_{i}")],
            })
            .collect();
        let table = TwoDa {
            headers: vec!["label".to_string()],
            rows,
        };
        write_twoda_to_vec(&table).expect("synthesize portraits fixture")
    }

    fn override_source_with_portraits(row_count: usize) -> OverrideSource {
        let bytes = portraits_fixture(row_count);
        let mut source = OverrideSource::new();
        source
            .add_entry(
                "portraits",
                ResourceTypeCode::from(ResourceType::TwoDa),
                bytes,
                "test",
            )
            .expect("add portraits entry");
        source
    }

    #[test]
    fn check_portrait_id_skips_when_sentinel_value() {
        // 0xFFFE is the "use string Portrait field" sentinel; no lookup.
        let resolver = Resolver::new();
        let mut ctx = LintContext::new(&resolver);
        assert!(check_portrait_id(&mut ctx, 0xFFFE, "TEST-PORTRAIT", "test").is_empty());
        assert!(check_portrait_id(&mut ctx, 0xFFFF, "TEST-PORTRAIT", "test").is_empty());
    }

    #[test]
    fn check_portrait_id_passes_within_table() {
        let overrides = override_source_with_portraits(150);
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut ctx = LintContext::new(&resolver);
        assert!(check_portrait_id(&mut ctx, 30, "TEST-PORTRAIT", "test").is_empty());
    }

    #[test]
    fn check_resref_exists_returns_none_for_blank_resref() {
        let resolver = Resolver::new();
        let ctx = LintContext::new(&resolver);
        let blank = ResRef::blank();
        let kind = ResourceTypeCode::from(ResourceType::Ncs);
        assert!(check_resref_exists(&ctx, &blank, kind, "OnHeartbeat", "TEST-001").is_none());
    }

    #[test]
    fn check_resref_exists_returns_none_when_resolver_hits() {
        let mut overrides = OverrideSource::new();
        overrides
            .add_entry(
                "k_present",
                ResourceTypeCode::from(ResourceType::Ncs),
                vec![0u8; 4],
                "test",
            )
            .expect("add ncs entry");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let ctx = LintContext::new(&resolver);
        let resref = ResRef::new("k_present").expect("valid resref");
        let kind = ResourceTypeCode::from(ResourceType::Ncs);
        assert!(check_resref_exists(&ctx, &resref, kind, "OnHeartbeat", "TEST-001").is_none());
    }

    #[test]
    fn check_resref_exists_emits_warning_when_missing() {
        let resolver = Resolver::new();
        let ctx = LintContext::new(&resolver);
        let resref = ResRef::new("k_missing").expect("valid resref");
        let kind = ResourceTypeCode::from(ResourceType::Ncs);
        let diag = check_resref_exists(&ctx, &resref, kind, "OnHeartbeat", "TEST-001")
            .expect("must produce a diagnostic for unresolved resref");
        assert_eq!(diag.rule_id, "TEST-001");
        assert_eq!(diag.severity, Severity::Warning);
        assert_eq!(diag.fields, vec!["OnHeartbeat".to_string()]);
        assert!(diag.message.contains("k_missing"));
        assert!(diag.message.contains(".ncs"));
    }

    #[test]
    fn check_resref_exists_distinguishes_kind_for_same_resref() {
        let mut overrides = OverrideSource::new();
        overrides
            .add_entry(
                "shared",
                ResourceTypeCode::from(ResourceType::Ncs),
                vec![0u8; 4],
                "test",
            )
            .expect("add ncs entry");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let ctx = LintContext::new(&resolver);
        let resref = ResRef::new("shared").expect("valid resref");

        // Looking for the .ncs hits.
        assert!(check_resref_exists(
            &ctx,
            &resref,
            ResourceTypeCode::from(ResourceType::Ncs),
            "Field",
            "TEST-002",
        )
        .is_none());
        // Looking for a .dlg with the same resref misses.
        assert!(check_resref_exists(
            &ctx,
            &resref,
            ResourceTypeCode::from(ResourceType::Dlg),
            "Field",
            "TEST-002",
        )
        .is_some());
    }

    #[test]
    fn check_portrait_id_emits_error_when_out_of_range() {
        let overrides = override_source_with_portraits(150);
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut ctx = LintContext::new(&resolver);
        let diags = check_portrait_id(&mut ctx, 9000, "TEST-PORTRAIT", "test");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "TEST-PORTRAIT");
        assert_eq!(diags[0].severity, Severity::Error);
        assert_eq!(diags[0].fields, vec!["PortraitId".to_string()]);
        assert!(diags[0].message.contains("9000"));
    }

    #[test]
    fn successful_load_invokes_callback_with_parsed_table() {
        let mut overrides = OverrideSource::new();
        overrides
            .add_entry(
                "loaded",
                ResourceTypeCode::from(ResourceType::TwoDa),
                empty_2da_bytes(),
                "test",
            )
            .expect("add entry");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut ctx = LintContext::new(&resolver);

        let diagnostics = check_against_2da(&mut ctx, "loaded", "rule (test)", "Field", |table| {
            assert_eq!(table.row_count(), 1);
            vec![LintDiagnostic {
                rule_id: "TEST-RULE",
                fields: vec!["Field".to_string()],
                severity: Severity::Info,
                message: "callback ran".into(),
            }]
        });
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].rule_id, "TEST-RULE");
    }
}
