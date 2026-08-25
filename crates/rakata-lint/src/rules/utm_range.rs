//! Phase 2 range / resource-existence rules for `.utm` (merchant)
//! resources.
//!
//! Dispatched from [`lint_with_context`](crate::lint_with_context)
//! when the GFF file type is `UTM `.

use rakata_core::{ResourceType, ResourceTypeCode};
use rakata_generics::Utm;

use crate::context::LintContext;
use crate::diagnostic::LintDiagnostic;
use crate::rules::range::check_resref_exists;

/// Runs all Phase 2 rules for a typed UTM resource.
pub(crate) fn lint(utm: &Utm, ctx: &LintContext<'_>) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();
    diagnostics.extend(referenced_resources_exist(utm, ctx));
    diagnostics
}

/// **UTM-004 (Resref Existence):** warns when any of the merchant's
/// referenced resources does not resolve to a real file.
///
/// Checks:
/// - `OnOpenStore` against `.ncs` (on-open script)
/// - each `ItemList[i].InventoryRes` against `.uti` (item template)
///
/// The toolset-only `ResRef` (merchant template) field is skipped --
/// it is documented as never-read by the engine, so flagging it
/// would be noise on most real merchants.
fn referenced_resources_exist(utm: &Utm, ctx: &LintContext<'_>) -> Vec<LintDiagnostic> {
    let ncs = ResourceTypeCode::from(ResourceType::Ncs);
    let uti = ResourceTypeCode::from(ResourceType::Uti);
    let mut diagnostics = Vec::new();

    if let Some(d) = check_resref_exists(ctx, &utm.on_open_store, ncs, "OnOpenStore", "UTM-004") {
        diagnostics.push(d);
    }

    diagnostics.extend(utm.inventory.iter().enumerate().filter_map(|(i, item)| {
        check_resref_exists(
            ctx,
            &item.inventory_res,
            uti,
            format!("ItemList[{i}].InventoryRes"),
            "UTM-004",
        )
    }));

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_core::ResRef;
    use rakata_extract::{GameVfs, OverrideSource};
    use rakata_generics::utm::UtmInventoryItem;

    fn utm_with(on_open_store: &str, items: &[&str]) -> Utm {
        Utm {
            on_open_store: ResRef::new(on_open_store).expect("valid resref"),
            inventory: items
                .iter()
                .map(|r| UtmInventoryItem {
                    inventory_res: ResRef::new(r).expect("valid resref"),
                    infinite: false,
                    droppable: false,
                    repos_pos_x: 0,
                    repos_pos_y: 0,
                })
                .collect(),
            ..Utm::default()
        }
    }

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
    fn all_referenced_resources_present_emits_no_diagnostic() {
        let utm = utm_with("k_open", &["g_a_robe01", "g_w_blstrpstl001"]);
        let ncs = ResourceTypeCode::from(ResourceType::Ncs);
        let uti = ResourceTypeCode::from(ResourceType::Uti);
        let overrides = override_source_with(&[
            ("k_open", ncs),
            ("g_a_robe01", uti),
            ("g_w_blstrpstl001", uti),
        ]);
        let resolver = GameVfs::new().with_override(overrides);
        let ctx = LintContext::new(&resolver);
        assert!(lint(&utm, &ctx).is_empty());
    }

    #[test]
    fn missing_on_open_store_script_emits_warning() {
        let utm = utm_with("k_missing", &[]);
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        let diags = lint(&utm, &ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "UTM-004");
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["OnOpenStore".to_string()]
        );
        assert!(diags[0].message.contains(".ncs"));
    }

    #[test]
    fn missing_inventory_item_emits_uti_targeted_warning() {
        let utm = utm_with("", &["g_present", "g_missing"]);
        let uti = ResourceTypeCode::from(ResourceType::Uti);
        let overrides = override_source_with(&[("g_present", uti)]);
        let resolver = GameVfs::new().with_override(overrides);
        let ctx = LintContext::new(&resolver);
        let diags = lint(&utm, &ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "UTM-004");
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["ItemList[1].InventoryRes".to_string()]
        );
        assert!(diags[0].message.contains(".uti"));
    }

    #[test]
    fn blank_on_open_store_does_not_emit_diagnostic() {
        let utm = Utm::default();
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        assert!(lint(&utm, &ctx).is_empty());
    }
}
