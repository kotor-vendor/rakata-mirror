//! Phase 2 range / 2DA-bounded rules for `.utt` (trigger) resources.
//!
//! These rules require a [`LintContext`] to resolve 2DA tables. They
//! are dispatched from [`lint_with_context`](crate::lint_with_context)
//! when the GFF file type is `UTT `.

use rakata_core::{ResourceType, ResourceTypeCode};
use rakata_generics::Utt;

use crate::context::LintContext;
use crate::diagnostic::LintDiagnostic;
use crate::rules::range::{check_portrait_id, check_resref_exists};

/// Runs all Phase 2 range/reference rules for a typed UTT resource.
pub(crate) fn lint(utt: &Utt, ctx: &mut LintContext<'_>) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();
    diagnostics.extend(check_portrait_id(
        ctx,
        utt.portrait_id,
        "UTT-008",
        "UTT-008 (portrait bounds)",
    ));
    diagnostics.extend(referenced_resources_exist(utt, ctx));
    diagnostics
}

/// **UTT-009 (Resref Existence):** warns when any of the trigger's
/// referenced resources does not resolve.
///
/// Checks:
/// - `OnDisarm`, `OnTrapTriggered`, `OnClick`, `OnHeartbeat`,
///   `OnEnter`, `OnExit`, `OnUserDefined` -> .ncs
/// - `Portrait`                            -> .tga
///
/// `LinkedToModule` (area transition target) is not checked --
/// module-file resolution is outside the GameVfs's
/// `(resref, ResourceTypeCode)` API.
fn referenced_resources_exist(utt: &Utt, ctx: &LintContext<'_>) -> Vec<LintDiagnostic> {
    let ncs = ResourceTypeCode::from(ResourceType::Ncs);
    let tga = ResourceTypeCode::from(ResourceType::Tga);
    let mut diagnostics = Vec::new();

    for (resref, name, kind) in [
        (&utt.on_disarm, "OnDisarm", ncs),
        (&utt.on_trap_triggered, "OnTrapTriggered", ncs),
        (&utt.on_click, "OnClick", ncs),
        (&utt.on_heartbeat, "OnHeartbeat", ncs),
        (&utt.on_enter, "OnEnter", ncs),
        (&utt.on_exit, "OnExit", ncs),
        (&utt.on_user_defined, "OnUserDefined", ncs),
        (&utt.portrait, "Portrait", tga),
    ] {
        if let Some(d) = check_resref_exists(ctx, resref, kind, name, "UTT-009") {
            diagnostics.push(d);
        }
    }

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A trigger with every script slot cleared.
    ///
    /// Same reason as the door helper: `Utt::default()` mirrors the engine
    /// constructor, which seeds all seven slots with `"default"`, and these
    /// fixtures are about portraits and 2DA ranges rather than scripts.
    fn trigger_with_no_scripts() -> Utt {
        Utt {
            on_disarm: ResRef::blank(),
            on_trap_triggered: ResRef::blank(),
            on_click: ResRef::blank(),
            on_heartbeat: ResRef::blank(),
            on_enter: ResRef::blank(),
            on_exit: ResRef::blank(),
            on_user_defined: ResRef::blank(),
            ..Utt::default()
        }
    }

    use rakata_core::{ResRef, ResourceType, ResourceTypeCode};
    use rakata_extract::{GameVfs, OverrideSource};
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
            ..trigger_with_no_scripts()
        }
    }

    #[test]
    fn portrait_within_table_emits_no_diagnostic() {
        let utt = utt_with_portrait(40);
        let overrides = override_source_with_portraits(150);
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        assert!(lint(&utt, &mut ctx).is_empty());
    }

    #[test]
    fn portrait_out_of_range_emits_utt_008_error() {
        let utt = utt_with_portrait(900);
        let overrides = override_source_with_portraits(150);
        let resolver = GameVfs::new().with_override(overrides);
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
        let resolver = GameVfs::new();
        let mut ctx = LintContext::new(&resolver);
        assert!(lint(&utt, &mut ctx).is_empty());
    }

    #[test]
    fn missing_portraits_2da_silently_skips_rule() {
        let utt = utt_with_portrait(900);
        let resolver = GameVfs::new();
        let mut ctx = LintContext::new(&resolver);
        assert!(lint(&utt, &mut ctx).is_empty());
    }

    #[test]
    fn missing_on_enter_script_emits_utt_009() {
        use rakata_core::ResRef;
        let utt = Utt {
            on_enter: ResRef::new("k_missing").expect("valid"),
            portrait_id: 0xFFFE,
            ..trigger_with_no_scripts()
        };
        let resolver = GameVfs::new();
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utt, &mut ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "UTT-009");
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["OnEnter".to_string()]
        );
        assert!(diags[0].message.contains(".ncs"));
    }

    #[test]
    fn missing_portrait_resref_emits_utt_009_targeting_tga() {
        use rakata_core::ResRef;
        let utt = Utt {
            portrait: ResRef::new("po_x").expect("valid"),
            portrait_id: 0xFFFE,
            ..trigger_with_no_scripts()
        };
        let resolver = GameVfs::new();
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utt, &mut ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Portrait".to_string()]
        );
        assert!(diags[0].message.contains(".tga"));
    }
}
