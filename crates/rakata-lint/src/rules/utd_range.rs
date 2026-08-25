//! Phase 2 range / 2DA-bounded rules for `.utd` (door) resources.
//!
//! These rules require a [`LintContext`] to resolve 2DA tables. They
//! are dispatched from [`lint_with_context`](crate::lint_with_context)
//! when the GFF file type is `UTD `.

use rakata_core::tables;
use rakata_core::{ResourceType, ResourceTypeCode};
use rakata_generics::Utd;

use crate::context::LintContext;
use crate::diagnostic::{path, LintDiagnostic, Severity};
use crate::rules::range::{check_against_2da, check_portrait_id, check_resref_exists};

/// Runs all Phase 2 range/reference rules for a typed UTD resource.
pub(crate) fn lint(utd: &Utd, ctx: &mut LintContext<'_>) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();
    diagnostics.extend(generic_type_in_genericdoors(utd, ctx));
    diagnostics.extend(check_portrait_id(
        ctx,
        utd.portrait_id,
        "UTD-005",
        "UTD-005 (portrait bounds)",
    ));
    diagnostics.extend(referenced_resources_exist(utd, ctx));
    diagnostics
}

/// **UTD-006 (Resref Existence):** warns when any of the door's
/// referenced resources does not resolve.
///
/// Checks:
/// - `Conversation`               -> .dlg
/// - `Portrait`                   -> .tga
/// - 15 `On*` script hooks        -> .ncs
///
/// `LinkedToModule` (area transition target) is not checked --
/// module-file resolution is outside the GameVfs's
/// `(resref, ResourceTypeCode)` API and warrants its own rule shape.
fn referenced_resources_exist(utd: &Utd, ctx: &LintContext<'_>) -> Vec<LintDiagnostic> {
    let dlg = ResourceTypeCode::from(ResourceType::Dlg);
    let tga = ResourceTypeCode::from(ResourceType::Tga);
    let ncs = ResourceTypeCode::from(ResourceType::Ncs);
    let mut diagnostics = Vec::new();

    if let Some(d) = check_resref_exists(ctx, &utd.conversation, dlg, "Conversation", "UTD-006") {
        diagnostics.push(d);
    }
    if let Some(d) = check_resref_exists(ctx, &utd.portrait, tga, "Portrait", "UTD-006") {
        diagnostics.push(d);
    }

    for (resref, name) in [
        (&utd.on_closed, "OnClosed"),
        (&utd.on_damaged, "OnDamaged"),
        (&utd.on_death, "OnDeath"),
        (&utd.on_disarm, "OnDisarm"),
        (&utd.on_heartbeat, "OnHeartbeat"),
        (&utd.on_lock, "OnLock"),
        (&utd.on_melee_attacked, "OnMeleeAttacked"),
        (&utd.on_open, "OnOpen"),
        (&utd.on_spell_cast_at, "OnSpellCastAt"),
        (&utd.on_trap_triggered, "OnTrapTriggered"),
        (&utd.on_unlock, "OnUnlock"),
        (&utd.on_user_defined, "OnUserDefined"),
        (&utd.on_click, "OnClick"),
        (&utd.on_fail_to_open, "OnFailToOpen"),
        (&utd.on_dialog, "OnDialog"),
    ] {
        if let Some(d) = check_resref_exists(ctx, resref, ncs, name, "UTD-006") {
            diagnostics.push(d);
        }
    }

    diagnostics
}

/// **UTD-004 (Generic Door Type Bounds):** errors when `GenericType`
/// does not resolve to a row in `genericdoors.2da`. The engine reads
/// this `u8` field as a direct row index when looking up the door's
/// model and behaviour profile.
///
/// Note: the legacy `Appearance` (u32) field carries a separate
/// truncation issue handled by a future "Appearance Truncation" rule;
/// this rule only checks the actually-consumed `GenericType`.
fn generic_type_in_genericdoors(utd: &Utd, ctx: &mut LintContext<'_>) -> Vec<LintDiagnostic> {
    check_against_2da(
        ctx,
        tables::GENERICDOORS,
        "UTD-004 (generic door type bounds)",
        "GenericType",
        |table| {
            if usize::from(utd.appearance_id) >= table.row_count() {
                vec![LintDiagnostic {
                    rule_id: "UTD-004",
                    fields: vec![path("GenericType")],
                    severity: Severity::Error,
                    message: format!(
                        "GenericType id {} has no row in genericdoors.2da ({} rows); engine renders missing model",
                        utd.appearance_id,
                        table.row_count()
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

    /// A door with every script slot cleared.
    ///
    /// `Utd::default()` mirrors the engine's constructor, which pre-arms all
    /// fifteen script slots with the literal resref `"default"`. That is the
    /// right value for a door nobody has configured, but it makes UTD-006
    /// report fifteen unresolvable scripts in fixtures that are about
    /// `GenericType` or `Portrait`. These tests want a door with nothing set,
    /// which is a different thing from a freshly constructed one.
    fn door_with_no_scripts() -> Utd {
        Utd {
            on_closed: ResRef::blank(),
            on_damaged: ResRef::blank(),
            on_death: ResRef::blank(),
            on_disarm: ResRef::blank(),
            on_heartbeat: ResRef::blank(),
            on_lock: ResRef::blank(),
            on_melee_attacked: ResRef::blank(),
            on_open: ResRef::blank(),
            on_spell_cast_at: ResRef::blank(),
            on_trap_triggered: ResRef::blank(),
            on_unlock: ResRef::blank(),
            on_user_defined: ResRef::blank(),
            on_click: ResRef::blank(),
            on_fail_to_open: ResRef::blank(),
            on_dialog: ResRef::blank(),
            ..Utd::default()
        }
    }

    use rakata_core::{ResRef, ResourceType, ResourceTypeCode};
    use rakata_extract::{GameVfs, OverrideSource};
    use rakata_formats::twoda::{write_twoda_to_vec, TwoDa, TwoDaRow};

    fn genericdoors_fixture(row_count: usize) -> Vec<u8> {
        let rows = (0..row_count)
            .map(|i| TwoDaRow {
                label: i.to_string(),
                cells: vec![format!("DOOR_{i}")],
            })
            .collect();
        let table = TwoDa {
            headers: vec!["label".to_string()],
            rows,
        };
        write_twoda_to_vec(&table).expect("synthesize genericdoors fixture")
    }

    fn override_source_with_genericdoors(row_count: usize) -> OverrideSource {
        let bytes = genericdoors_fixture(row_count);
        let mut source = OverrideSource::new();
        source
            .add_entry(
                "genericdoors",
                ResourceTypeCode::from(ResourceType::TwoDa),
                bytes,
                "test",
            )
            .expect("add genericdoors entry");
        source
    }

    fn utd_with_generic_type(appearance_id: u8) -> Utd {
        Utd {
            appearance_id,
            ..door_with_no_scripts()
        }
    }

    #[test]
    fn generic_type_within_table_emits_no_diagnostic() {
        let utd = utd_with_generic_type(8);
        let overrides = override_source_with_genericdoors(20);
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        assert!(lint(&utd, &mut ctx).is_empty());
    }

    #[test]
    fn generic_type_out_of_range_emits_utd_004_error() {
        let utd = utd_with_generic_type(99);
        let overrides = override_source_with_genericdoors(20);
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utd, &mut ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "UTD-004");
        assert_eq!(diags[0].severity, Severity::Error);
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["GenericType".to_string()]
        );
        assert!(diags[0].message.contains("99"));
    }

    #[test]
    fn missing_genericdoors_2da_silently_skips_rule() {
        let utd = utd_with_generic_type(99);
        let resolver = GameVfs::new();
        let mut ctx = LintContext::new(&resolver);
        assert!(lint(&utd, &mut ctx).is_empty());
    }

    #[test]
    fn corrupted_genericdoors_2da_emits_lint_ctx_001_warning() {
        let utd = utd_with_generic_type(0);
        let mut overrides = OverrideSource::new();
        overrides
            .add_entry(
                "genericdoors",
                ResourceTypeCode::from(ResourceType::TwoDa),
                b"not a 2da".to_vec(),
                "test",
            )
            .expect("add corrupted entry");
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utd, &mut ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "LINT-CTX-001");
        assert!(diags[0].message.contains("genericdoors"));
    }

    #[test]
    fn portrait_out_of_range_emits_utd_005() {
        let utd = Utd {
            portrait_id: 9000,
            ..door_with_no_scripts()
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
        let diags = lint(&utd, &mut ctx);
        let portrait_diags: Vec<_> = diags.iter().filter(|d| d.rule_id == "UTD-005").collect();
        assert_eq!(portrait_diags.len(), 1);
    }

    #[test]
    fn missing_conversation_emits_utd_006_targeting_dlg() {
        use rakata_core::ResRef;
        let utd = Utd {
            conversation: ResRef::new("convo_x").expect("valid"),
            portrait_id: 0xFFFE, // suppress UTD-005
            ..door_with_no_scripts()
        };
        let resolver = GameVfs::new();
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utd, &mut ctx);
        let utd_006: Vec<_> = diags.iter().filter(|d| d.rule_id == "UTD-006").collect();
        assert_eq!(utd_006.len(), 1);
        assert_eq!(
            utd_006[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Conversation".to_string()]
        );
        assert!(utd_006[0].message.contains(".dlg"));
    }

    #[test]
    fn missing_on_open_script_emits_utd_006_targeting_ncs() {
        use rakata_core::ResRef;
        let utd = Utd {
            on_open: ResRef::new("k_open").expect("valid"),
            portrait_id: 0xFFFE,
            ..door_with_no_scripts()
        };
        let resolver = GameVfs::new();
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utd, &mut ctx);
        let utd_006: Vec<_> = diags.iter().filter(|d| d.rule_id == "UTD-006").collect();
        assert_eq!(utd_006.len(), 1);
        assert_eq!(
            utd_006[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["OnOpen".to_string()]
        );
        assert!(utd_006[0].message.contains(".ncs"));
    }
}
