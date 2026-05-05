//! Phase 2 range / 2DA-bounded rules for `.utc` (creature) resources.
//!
//! These rules require a [`LintContext`] to resolve 2DA tables and
//! cross-reference engine-defined enumerations. They are dispatched
//! from [`lint_with_context`](crate::lint_with_context) when the GFF
//! file type is `UTC `.

use rakata_generics::Utc;

use crate::context::{LintContext, LintContextError, TwoDaName};
use crate::diagnostic::{LintDiagnostic, Severity};

/// Runs all Phase 2 range/reference rules for a typed UTC resource.
pub(crate) fn lint(utc: &Utc, ctx: &mut LintContext<'_>) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();
    diagnostics.extend(race_in_racialtypes(utc, ctx));
    diagnostics
}

/// **UTC-008 (Race Bounds):** errors when `Race` does not resolve to a
/// row in `racialtypes.2da`. An out-of-range race id is the engine
/// crash `0x5f4` on load.
///
/// On context errors:
/// - Missing 2DA: skip silently (the user is likely linting without a
///   full game install configured; emitting a diagnostic per rule per
///   file would be noisy false signal).
/// - Parse failure: emit a `LINT-CTX-001` warning so the user knows
///   their 2DA bytes are corrupt and the rule could not run.
fn race_in_racialtypes(utc: &Utc, ctx: &mut LintContext<'_>) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();
    let table_name =
        TwoDaName::new("racialtypes").expect("`racialtypes` is a hardcoded valid 2DA name");

    match ctx.twoda(table_name) {
        Ok(table) => {
            if usize::from(utc.race_id) >= table.row_count() {
                diagnostics.push(LintDiagnostic {
                    rule_id: "UTC-008",
                    fields: vec!["Race".to_string()],
                    severity: Severity::Error,
                    message: format!(
                        "Race id {} has no row in racialtypes.2da ({} rows); engine load crash 0x5f4",
                        utc.race_id,
                        table.row_count()
                    ),
                });
            }
        }
        Err(LintContextError::TwoDaMissing { .. }) => {
            // Silent skip: caller has not configured a resource source
            // that contains racialtypes.2da. We do not know whether
            // this is intentional (isolated lint) or a misconfig, so
            // keep the rule output to verifiable claims only.
        }
        Err(LintContextError::TwoDaParse { name, source }) => {
            diagnostics.push(LintDiagnostic {
                rule_id: "LINT-CTX-001",
                fields: vec!["Race".to_string()],
                severity: Severity::Warning,
                message: format!(
                    "skipped UTC-008 (race bounds): 2DA `{name}` failed to parse: {source}"
                ),
            });
        }
    }

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_core::{ResourceType, ResourceTypeCode};
    use rakata_extract::{OverrideSource, Resolver, ResolverSourceRef};
    use rakata_formats::twoda::{write_twoda_to_vec, TwoDa, TwoDaRow};

    /// Builds a minimal racialtypes.2da fixture with `row_count` rows.
    fn racialtypes_fixture(row_count: usize) -> Vec<u8> {
        let rows = (0..row_count)
            .map(|i| TwoDaRow {
                label: i.to_string(),
                cells: vec![format!("RACE_{i}"), "0".to_string()],
            })
            .collect();
        let table = TwoDa {
            headers: vec!["label".to_string(), "stat".to_string()],
            rows,
        };
        write_twoda_to_vec(&table).expect("synthesize racialtypes 2da fixture")
    }

    fn override_source_with_racialtypes(row_count: usize) -> OverrideSource {
        let bytes = racialtypes_fixture(row_count);
        let mut source = OverrideSource::new();
        source
            .add_entry(
                "racialtypes",
                ResourceTypeCode::from(ResourceType::TwoDa),
                bytes,
                "test",
            )
            .expect("add racialtypes entry");
        source
    }

    fn utc_with_race(race_id: u8) -> Utc {
        Utc {
            race_id,
            ..Utc::default()
        }
    }

    #[test]
    fn race_within_table_emits_no_diagnostic() {
        let utc = utc_with_race(3);
        let overrides = override_source_with_racialtypes(7);
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut ctx = LintContext::new(&resolver);
        assert!(lint(&utc, &mut ctx).is_empty());
    }

    #[test]
    fn race_out_of_range_emits_utc_008_error() {
        let utc = utc_with_race(99);
        let overrides = override_source_with_racialtypes(7);
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utc, &mut ctx);
        assert_eq!(diags.len(), 1);
        let diag = &diags[0];
        assert_eq!(diag.rule_id, "UTC-008");
        assert_eq!(diag.severity, Severity::Error);
        assert_eq!(diag.fields, vec!["Race".to_string()]);
        assert!(diag.message.contains("99"));
        assert!(diag.message.contains("0x5f4"));
    }

    #[test]
    fn race_at_row_count_boundary_emits_diagnostic() {
        // race_id == row_count is out of range (rows are 0-indexed).
        let utc = utc_with_race(7);
        let overrides = override_source_with_racialtypes(7);
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utc, &mut ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "UTC-008");
    }

    #[test]
    fn missing_racialtypes_2da_silently_skips_rule() {
        let utc = Utc::default();
        let resolver = Resolver::new();
        let mut ctx = LintContext::new(&resolver);
        assert!(
            lint(&utc, &mut ctx).is_empty(),
            "missing 2DA must not produce false-positive race diagnostics"
        );
    }

    #[test]
    fn corrupted_racialtypes_2da_emits_lint_ctx_001_warning() {
        let utc = Utc::default();
        let mut overrides = OverrideSource::new();
        overrides
            .add_entry(
                "racialtypes",
                ResourceTypeCode::from(ResourceType::TwoDa),
                b"not a 2da".to_vec(),
                "test",
            )
            .expect("add corrupted entry");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utc, &mut ctx);
        assert_eq!(diags.len(), 1);
        let diag = &diags[0];
        assert_eq!(diag.rule_id, "LINT-CTX-001");
        assert_eq!(diag.severity, Severity::Warning);
        assert!(diag.message.contains("racialtypes"));
    }
}
