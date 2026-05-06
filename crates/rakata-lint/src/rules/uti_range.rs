//! Phase 2 range / 2DA-bounded rules for `.uti` (item) resources.
//!
//! These rules require a [`LintContext`] to resolve 2DA tables. They
//! are dispatched from [`lint_with_context`](crate::lint_with_context)
//! when the GFF file type is `UTI `.

use rakata_extract::tables;
use rakata_generics::Uti;

use crate::context::LintContext;
use crate::diagnostic::{LintDiagnostic, Severity};
use crate::rules::range::check_against_2da;

/// Runs all Phase 2 range/reference rules for a typed UTI resource.
pub(crate) fn lint(uti: &Uti, ctx: &mut LintContext<'_>) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();
    diagnostics.extend(base_item_in_baseitems(uti, ctx));
    diagnostics
}

/// **UTI-006 (Base Item Bounds):** errors when `BaseItem` does not
/// resolve to a row in `baseitems.2da`. The engine indexes the table
/// directly to look up model type, equip slot, and weapon class; an
/// invalid id either crashes the load or produces a corrupt item.
///
/// Negative `BaseItem` ids are also flagged since `BaseItem` is
/// declared `i32` in the GFF schema but functions as a non-negative
/// table index at runtime.
fn base_item_in_baseitems(uti: &Uti, ctx: &mut LintContext<'_>) -> Vec<LintDiagnostic> {
    check_against_2da(
        ctx,
        tables::BASEITEMS,
        "UTI-006 (base item bounds)",
        "BaseItem",
        |table| {
            let row_count = table.row_count();
            let out_of_range = match usize::try_from(uti.base_item) {
                Ok(idx) => idx >= row_count,
                Err(_) => true,
            };
            if out_of_range {
                vec![LintDiagnostic {
                    rule_id: "UTI-006",
                    fields: vec!["BaseItem".to_string()],
                    severity: Severity::Error,
                    message: format!(
                        "BaseItem id {} has no row in baseitems.2da ({row_count} rows); engine load failure",
                        uti.base_item
                    ),
                }]
            } else {
                Vec::new()
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_core::{ResourceType, ResourceTypeCode};
    use rakata_extract::{OverrideSource, Resolver, ResolverSourceRef};
    use rakata_formats::twoda::{write_twoda_to_vec, TwoDa, TwoDaRow};

    fn baseitems_fixture(row_count: usize) -> Vec<u8> {
        let rows = (0..row_count)
            .map(|i| TwoDaRow {
                label: i.to_string(),
                cells: vec![format!("ITEM_{i}")],
            })
            .collect();
        let table = TwoDa {
            headers: vec!["label".to_string()],
            rows,
        };
        write_twoda_to_vec(&table).expect("synthesize baseitems 2da fixture")
    }

    fn override_source_with_baseitems(row_count: usize) -> OverrideSource {
        let bytes = baseitems_fixture(row_count);
        let mut source = OverrideSource::new();
        source
            .add_entry(
                "baseitems",
                ResourceTypeCode::from(ResourceType::TwoDa),
                bytes,
                "test",
            )
            .expect("add baseitems entry");
        source
    }

    fn uti_with_base_item(base_item: i32) -> Uti {
        Uti {
            base_item,
            ..Uti::default()
        }
    }

    #[test]
    fn base_item_within_table_emits_no_diagnostic() {
        let uti = uti_with_base_item(12);
        let overrides = override_source_with_baseitems(64);
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut ctx = LintContext::new(&resolver);
        assert!(lint(&uti, &mut ctx).is_empty());
    }

    #[test]
    fn base_item_out_of_range_emits_uti_006_error() {
        let uti = uti_with_base_item(999);
        let overrides = override_source_with_baseitems(64);
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&uti, &mut ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "UTI-006");
        assert_eq!(diags[0].severity, Severity::Error);
        assert_eq!(diags[0].fields, vec!["BaseItem".to_string()]);
        assert!(diags[0].message.contains("999"));
    }

    #[test]
    fn negative_base_item_emits_uti_006_error() {
        let uti = uti_with_base_item(-5);
        let overrides = override_source_with_baseitems(64);
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&uti, &mut ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "UTI-006");
        assert!(diags[0].message.contains("-5"));
    }

    #[test]
    fn base_item_at_row_count_boundary_emits_diagnostic() {
        // base_item == row_count is out of range (rows are 0-indexed).
        let uti = uti_with_base_item(64);
        let overrides = override_source_with_baseitems(64);
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&uti, &mut ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "UTI-006");
    }

    #[test]
    fn missing_baseitems_2da_silently_skips_rule() {
        let uti = uti_with_base_item(999);
        let resolver = Resolver::new();
        let mut ctx = LintContext::new(&resolver);
        assert!(
            lint(&uti, &mut ctx).is_empty(),
            "missing 2DA must not produce false-positive base item diagnostics"
        );
    }

    #[test]
    fn corrupted_baseitems_2da_emits_lint_ctx_001_warning() {
        let uti = uti_with_base_item(0);
        let mut overrides = OverrideSource::new();
        overrides
            .add_entry(
                "baseitems",
                ResourceTypeCode::from(ResourceType::TwoDa),
                b"not a 2da".to_vec(),
                "test",
            )
            .expect("add corrupted entry");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&uti, &mut ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "LINT-CTX-001");
        assert!(diags[0].message.contains("baseitems"));
    }
}
