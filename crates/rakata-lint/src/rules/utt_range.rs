//! Phase 2 range / 2DA-bounded rules for `.utt` (trigger) resources.
//!
//! These rules require a [`LintContext`] to resolve 2DA tables. They
//! are dispatched from [`lint_with_context`](crate::lint_with_context)
//! when the GFF file type is `UTT `.

use rakata_generics::Utt;

use crate::context::LintContext;
use crate::diagnostic::LintDiagnostic;
use crate::rules::range::check_portrait_id;

/// Runs all Phase 2 range/reference rules for a typed UTT resource.
pub(crate) fn lint(utt: &Utt, ctx: &mut LintContext<'_>) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();
    diagnostics.extend(check_portrait_id(
        ctx,
        utt.portrait_id,
        "UTT-008",
        "UTT-008 (portrait bounds)",
    ));
    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_core::{ResourceType, ResourceTypeCode};
    use rakata_extract::{OverrideSource, Resolver, ResolverSourceRef};
    use rakata_formats::twoda::{write_twoda_to_vec, TwoDa, TwoDaRow};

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

    fn utt_with_portrait(portrait_id: u16) -> Utt {
        Utt {
            portrait_id,
            ..Utt::default()
        }
    }

    #[test]
    fn portrait_within_table_emits_no_diagnostic() {
        let utt = utt_with_portrait(40);
        let overrides = override_source_with_portraits(150);
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut ctx = LintContext::new(&resolver);
        assert!(lint(&utt, &mut ctx).is_empty());
    }

    #[test]
    fn portrait_out_of_range_emits_utt_008_error() {
        let utt = utt_with_portrait(900);
        let overrides = override_source_with_portraits(150);
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&overrides));
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utt, &mut ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "UTT-008");
        assert!(diags[0].message.contains("900"));
    }

    #[test]
    fn portrait_sentinel_value_skips_lookup() {
        // 0xFFFE means "use the string Portrait field" -- no 2DA lookup.
        let utt = utt_with_portrait(0xFFFE);
        let resolver = Resolver::new();
        let mut ctx = LintContext::new(&resolver);
        assert!(lint(&utt, &mut ctx).is_empty());
    }

    #[test]
    fn missing_portraits_2da_silently_skips_rule() {
        let utt = utt_with_portrait(900);
        let resolver = Resolver::new();
        let mut ctx = LintContext::new(&resolver);
        assert!(lint(&utt, &mut ctx).is_empty());
    }
}
