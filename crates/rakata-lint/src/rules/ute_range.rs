//! Phase 2 range / resource-existence rules for `.ute` (encounter)
//! resources.
//!
//! Dispatched from [`lint_with_context`](crate::lint_with_context)
//! when the GFF file type is `UTE `.

use rakata_core::{ResourceType, ResourceTypeCode};
use rakata_generics::Ute;

use crate::context::LintContext;
use crate::diagnostic::LintDiagnostic;
use crate::rules::range::check_resref_exists;

/// Runs all Phase 2 rules for a typed UTE resource.
pub(crate) fn lint(ute: &Ute, ctx: &LintContext<'_>) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();
    diagnostics.extend(referenced_resources_exist(ute, ctx));
    diagnostics
}

/// **UTE-005 (Resref Existence):** warns when any of the encounter's
/// referenced resources does not resolve to a real file.
///
/// Checks:
/// - `OnEntered`, `OnExit`, `OnHeartbeat`, `OnExhausted`,
///   `OnUserDefined`           -> .ncs (script hooks)
/// - each `CreatureList[i].ResRef` -> .utc (creature templates)
///
/// The toolset-only top-level `TemplateResRef` is skipped -- it is
/// documented as legacy/unused by the engine and would be noise on
/// most real encounters.
fn referenced_resources_exist(ute: &Ute, ctx: &LintContext<'_>) -> Vec<LintDiagnostic> {
    let ncs = ResourceTypeCode::from(ResourceType::Ncs);
    let utc = ResourceTypeCode::from(ResourceType::Utc);
    let mut diagnostics = Vec::new();

    for (resref, name) in [
        (&ute.on_entered, "OnEntered"),
        (&ute.on_exit, "OnExit"),
        (&ute.on_heartbeat, "OnHeartbeat"),
        (&ute.on_exhausted, "OnExhausted"),
        (&ute.on_user_defined, "OnUserDefined"),
    ] {
        if let Some(d) = check_resref_exists(ctx, resref, ncs, name, "UTE-005") {
            diagnostics.push(d);
        }
    }

    diagnostics.extend(ute.creatures.iter().enumerate().filter_map(|(i, c)| {
        check_resref_exists(
            ctx,
            &c.resref,
            utc,
            format!("CreatureList[{i}].ResRef"),
            "UTE-005",
        )
    }));

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_core::ResRef;
    use rakata_extract::{GameVfs, OverrideSource};
    use rakata_generics::ute::UteCreature;

    fn override_source_with(entries: &[(&str, ResourceTypeCode)]) -> OverrideSource {
        let mut source = OverrideSource::new();
        for (resref, kind) in entries {
            source
                .add_entry(resref, *kind, vec![0u8; 4], "test")
                .expect("add entry");
        }
        source
    }

    #[test]
    fn missing_on_entered_script_emits_warning() {
        let ute = Ute {
            on_entered: ResRef::new("k_missing").expect("valid resref"),
            ..Ute::default()
        };
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        let diags = lint(&ute, &ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "UTE-005");
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["OnEntered".to_string()]
        );
        assert!(diags[0].message.contains(".ncs"));
    }

    #[test]
    fn missing_creature_template_emits_warning() {
        let ute = Ute {
            creatures: vec![UteCreature {
                resref: ResRef::new("g_missing").expect("valid resref"),
                ..UteCreature::default()
            }],
            ..Ute::default()
        };
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        let diags = lint(&ute, &ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "UTE-005");
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["CreatureList[0].ResRef".to_string()]
        );
        assert!(diags[0].message.contains(".utc"));
    }

    #[test]
    fn all_referenced_present_emits_no_diagnostic() {
        let ute = Ute {
            on_entered: ResRef::new("k_enter").expect("valid"),
            on_heartbeat: ResRef::new("k_hb").expect("valid"),
            creatures: vec![UteCreature {
                resref: ResRef::new("g_present").expect("valid"),
                ..UteCreature::default()
            }],
            ..Ute::default()
        };
        let ncs = ResourceTypeCode::from(ResourceType::Ncs);
        let utc = ResourceTypeCode::from(ResourceType::Utc);
        let overrides =
            override_source_with(&[("k_enter", ncs), ("k_hb", ncs), ("g_present", utc)]);
        let resolver = GameVfs::new().with_override(overrides);
        let ctx = LintContext::new(&resolver);
        assert!(lint(&ute, &ctx).is_empty());
    }

    #[test]
    fn default_ute_emits_no_diagnostic() {
        let ute = Ute::default();
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        assert!(lint(&ute, &ctx).is_empty());
    }
}
