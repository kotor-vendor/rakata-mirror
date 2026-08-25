//! Phase 2 range / 2DA-bounded rules for `.utp` (placeable) resources.
//!
//! These rules require a [`LintContext`] to resolve 2DA tables. They
//! are dispatched from [`lint_with_context`](crate::lint_with_context)
//! when the GFF file type is `UTP `.

use rakata_core::tables;
use rakata_core::{ResourceType, ResourceTypeCode};
use rakata_generics::Utp;

use crate::context::LintContext;
use crate::diagnostic::{path, LintDiagnostic, Severity};
use crate::rules::range::{check_against_2da, check_portrait_id, check_resref_exists};

/// Runs all Phase 2 range/reference rules for a typed UTP resource.
pub(crate) fn lint(utp: &Utp, ctx: &mut LintContext<'_>) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();
    diagnostics.extend(appearance_in_placeables(utp, ctx));
    diagnostics.extend(check_portrait_id(
        ctx,
        utp.portrait_id,
        "UTP-007",
        "UTP-007 (portrait bounds)",
    ));
    diagnostics.extend(referenced_resources_exist(utp, ctx));
    diagnostics
}

/// **UTP-008 (Resref Existence):** warns when any of the placeable's
/// referenced resources does not resolve.
///
/// Checks:
/// - `Conversation`                       -> .dlg
/// - `Portrait`                           -> .tga
/// - 16 `On*` script hooks                -> .ncs
/// - each `ItemList[i].InventoryRes`      -> .uti
///
/// `OnFailToOpen` is intentionally NOT checked here -- the existing
/// `UTP-003` Phase 1 rule already warns that the placeable engine
/// ignores it (door-exclusive). Adding existence-check on top would
/// double-flag the same field.
fn referenced_resources_exist(utp: &Utp, ctx: &LintContext<'_>) -> Vec<LintDiagnostic> {
    let dlg = ResourceTypeCode::from(ResourceType::Dlg);
    let tga = ResourceTypeCode::from(ResourceType::Tga);
    let ncs = ResourceTypeCode::from(ResourceType::Ncs);
    let uti = ResourceTypeCode::from(ResourceType::Uti);
    let mut diagnostics = Vec::new();

    if let Some(d) = check_resref_exists(ctx, &utp.conversation, dlg, "Conversation", "UTP-008") {
        diagnostics.push(d);
    }
    if let Some(d) = check_resref_exists(ctx, &utp.portrait, tga, "Portrait", "UTP-008") {
        diagnostics.push(d);
    }

    for (resref, name) in [
        (&utp.on_closed, "OnClosed"),
        (&utp.on_damaged, "OnDamaged"),
        (&utp.on_death, "OnDeath"),
        (&utp.on_disarm, "OnDisarm"),
        (&utp.on_heartbeat, "OnHeartbeat"),
        (&utp.on_inventory, "OnInvDisturbed"),
        (&utp.on_lock, "OnLock"),
        (&utp.on_melee_attacked, "OnMeleeAttacked"),
        (&utp.on_open, "OnOpen"),
        (&utp.on_spell_cast_at, "OnSpellCastAt"),
        (&utp.on_unlock, "OnUnlock"),
        (&utp.on_used, "OnUsed"),
        (&utp.on_user_defined, "OnUserDefined"),
        (&utp.on_dialog, "OnDialog"),
        (&utp.on_end_dialogue, "OnEndDialogue"),
        (&utp.on_trap_triggered, "OnTrapTriggered"),
    ] {
        if let Some(d) = check_resref_exists(ctx, resref, ncs, name, "UTP-008") {
            diagnostics.push(d);
        }
    }

    diagnostics.extend(utp.inventory.iter().enumerate().filter_map(|(i, item)| {
        check_resref_exists(
            ctx,
            &item.inventory_res,
            uti,
            format!("ItemList[{i}].InventoryRes"),
            "UTP-008",
        )
    }));

    diagnostics
}

/// **UTP-006 (Appearance Bounds):** errors when `Appearance` does not
/// resolve to a row in `placeables.2da`. The engine truncates this
/// field to a single byte before lookup (audited separately as a
/// "Pending" Appearance Truncation rule) but the bounds check on the
/// original value is still useful: any value above `row_count` --
/// even a value below 256 -- produces a missing model.
fn appearance_in_placeables(utp: &Utp, ctx: &mut LintContext<'_>) -> Vec<LintDiagnostic> {
    check_against_2da(
        ctx,
        tables::PLACEABLES,
        "UTP-006 (appearance bounds)",
        "Appearance",
        |table| {
            let row_count = table.row_count();
            let out_of_range = match usize::try_from(utp.appearance_id) {
                Ok(idx) => idx >= row_count,
                Err(_) => true,
            };
            if out_of_range {
                vec![LintDiagnostic {
                    rule_id: "UTP-006",
                    fields: vec![path("Appearance")],
                    severity: Severity::Error,
                    message: format!(
                        "Appearance id {} has no row in placeables.2da ({row_count} rows); engine renders missing model",
                        utp.appearance_id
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
    use rakata_extract::{GameVfs, OverrideSource};
    use rakata_formats::twoda::{write_twoda_to_vec, TwoDa, TwoDaRow};

    fn placeables_fixture(row_count: usize) -> Vec<u8> {
        let rows = (0..row_count)
            .map(|i| TwoDaRow {
                label: i.to_string(),
                cells: vec![format!("PLC_{i}")],
            })
            .collect();
        let table = TwoDa {
            headers: vec!["label".to_string()],
            rows,
        };
        write_twoda_to_vec(&table).expect("synthesize placeables fixture")
    }

    fn override_source_with_placeables(row_count: usize) -> OverrideSource {
        let bytes = placeables_fixture(row_count);
        let mut source = OverrideSource::new();
        source
            .add_entry(
                "placeables",
                ResourceTypeCode::from(ResourceType::TwoDa),
                bytes,
                "test",
            )
            .expect("add placeables entry");
        source
    }

    fn utp_with_appearance(appearance_id: u32) -> Utp {
        Utp {
            appearance_id,
            ..Utp::default()
        }
    }

    #[test]
    fn appearance_within_table_emits_no_diagnostic() {
        let utp = utp_with_appearance(50);
        let overrides = override_source_with_placeables(200);
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        assert!(lint(&utp, &mut ctx).is_empty());
    }

    #[test]
    fn appearance_out_of_range_emits_utp_006_error() {
        let utp = utp_with_appearance(999);
        let overrides = override_source_with_placeables(200);
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utp, &mut ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "UTP-006");
        assert_eq!(diags[0].severity, Severity::Error);
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Appearance".to_string()]
        );
        assert!(diags[0].message.contains("999"));
    }

    #[test]
    fn missing_placeables_2da_silently_skips_rule() {
        let utp = utp_with_appearance(999);
        let resolver = GameVfs::new();
        let mut ctx = LintContext::new(&resolver);
        assert!(lint(&utp, &mut ctx).is_empty());
    }

    #[test]
    fn corrupted_placeables_2da_emits_lint_ctx_001_warning() {
        let utp = utp_with_appearance(0);
        let mut overrides = OverrideSource::new();
        overrides
            .add_entry(
                "placeables",
                ResourceTypeCode::from(ResourceType::TwoDa),
                b"not a 2da".to_vec(),
                "test",
            )
            .expect("add corrupted entry");
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utp, &mut ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "LINT-CTX-001");
        assert!(diags[0].message.contains("placeables"));
    }

    #[test]
    fn portrait_out_of_range_emits_utp_007() {
        let utp = Utp {
            portrait_id: 9000,
            ..Utp::default()
        };
        let mut overrides = OverrideSource::new();
        overrides
            .add_entry(
                "portraits",
                ResourceTypeCode::from(ResourceType::TwoDa),
                {
                    let table = TwoDa {
                        headers: vec!["label".to_string()],
                        rows: (0..150)
                            .map(|i| TwoDaRow {
                                label: i.to_string(),
                                cells: vec![format!("P_{i}")],
                            })
                            .collect(),
                    };
                    write_twoda_to_vec(&table).expect("portraits fixture")
                },
                "test",
            )
            .expect("add portraits");
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utp, &mut ctx);
        let portrait_diags: Vec<_> = diags.iter().filter(|d| d.rule_id == "UTP-007").collect();
        assert_eq!(portrait_diags.len(), 1);
    }

    #[test]
    fn missing_conversation_emits_utp_008_targeting_dlg() {
        use rakata_core::ResRef;
        let utp = Utp {
            conversation: ResRef::new("convo_x").expect("valid"),
            portrait_id: 0xFFFE,
            ..Utp::default()
        };
        let resolver = GameVfs::new();
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utp, &mut ctx);
        let utp_008: Vec<_> = diags.iter().filter(|d| d.rule_id == "UTP-008").collect();
        assert_eq!(utp_008.len(), 1);
        assert_eq!(
            utp_008[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Conversation".to_string()]
        );
        assert!(utp_008[0].message.contains(".dlg"));
    }

    #[test]
    fn missing_inventory_item_emits_utp_008_indexed_path() {
        use rakata_core::ResRef;
        use rakata_generics::utp::UtpInventoryItem;
        let utp = Utp {
            inventory: vec![UtpInventoryItem {
                inventory_res: ResRef::new("g_w_blade").expect("valid"),
                droppable: false,
                repos_pos_x: 0,
                repos_pos_y: 0,
            }],
            portrait_id: 0xFFFE,
            ..Utp::default()
        };
        let resolver = GameVfs::new();
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utp, &mut ctx);
        let utp_008: Vec<_> = diags.iter().filter(|d| d.rule_id == "UTP-008").collect();
        assert_eq!(utp_008.len(), 1);
        assert_eq!(
            utp_008[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["ItemList[0].InventoryRes".to_string()]
        );
        assert!(utp_008[0].message.contains(".uti"));
    }
}
