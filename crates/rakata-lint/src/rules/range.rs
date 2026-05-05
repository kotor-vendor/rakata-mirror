//! Shared helpers for Phase 2 range / 2DA-bounded rules.
//!
//! Every Phase 2 rule that consults a 2DA follows the same context-
//! handling pattern: load the table, run rule-specific work on hit,
//! silent-skip on missing, emit `LINT-CTX-001` warning on parse
//! failure. This module factors that boilerplate out so each rule
//! body only describes its own predicate.

use rakata_formats::twoda::TwoDa;

use crate::context::{LintContext, LintContextError, TwoDaName};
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
pub(super) fn check_against_2da<F>(
    ctx: &mut LintContext<'_>,
    table_name: &'static str,
    rule_label: &'static str,
    skip_field: impl Into<String>,
    on_ok: F,
) -> Vec<LintDiagnostic>
where
    F: FnOnce(&TwoDa) -> Vec<LintDiagnostic>,
{
    let name = TwoDaName::new(table_name)
        .expect("rule code must pass hardcoded valid 2DA names to check_against_2da");

    match ctx.twoda(name) {
        Ok(table) => on_ok(table),
        Err(LintContextError::TwoDaMissing { .. }) => Vec::new(),
        Err(LintContextError::TwoDaParse { name, source }) => vec![LintDiagnostic {
            rule_id: "LINT-CTX-001",
            fields: vec![skip_field.into()],
            severity: Severity::Warning,
            message: format!("skipped {rule_label}: 2DA `{name}` failed to parse: {source}"),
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
