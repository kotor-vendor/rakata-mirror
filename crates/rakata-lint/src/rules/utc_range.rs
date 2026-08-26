//! Phase 2 range / 2DA-bounded rules for `.utc` (creature) resources.
//!
//! These rules require a [`LintContext`] to resolve 2DA tables and
//! cross-reference engine-defined enumerations. They are dispatched
//! from [`lint_with_context`](crate::lint_with_context) when the GFF
//! file type is `UTC `.

use rakata_core::tables;
use rakata_core::{ResourceType, ResourceTypeCode};
use rakata_generics::Utc;

use crate::context::LintContext;
use crate::diagnostic::{at, path, LintDiagnostic, Severity};
use crate::rules::range::{check_against_2da, check_portrait_id, check_resref_exists};

/// Runs all Phase 2 range/reference rules for a typed UTC resource.
pub(crate) fn lint(utc: &Utc, ctx: &mut LintContext<'_>) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();
    diagnostics.extend(race_in_racialtypes(utc, ctx));
    diagnostics.extend(class_ids_in_classes(utc, ctx));
    diagnostics.extend(appearance_in_appearance(utc, ctx));
    diagnostics.extend(check_portrait_id(
        ctx,
        utc.portrait_id,
        "UTC-011",
        "UTC-011 (portrait bounds)",
    ));
    diagnostics.extend(referenced_resources_exist(utc, ctx));
    diagnostics
}

/// **UTC-008 (Race Bounds):** errors when `Race` does not resolve to a
/// row in `racialtypes.2da`. An out-of-range race id triggers engine
/// load crash `0x5f4`.
fn race_in_racialtypes(utc: &Utc, ctx: &mut LintContext<'_>) -> Vec<LintDiagnostic> {
    check_against_2da(
        ctx,
        tables::RACIALTYPES,
        "UTC-008 (race bounds)",
        "Race",
        |table| {
            if usize::from(utc.race_id) >= table.row_count() {
                vec![LintDiagnostic {
                    rule_id: "UTC-008",
                    fields: vec![path("Race")],
                    severity: Severity::Error,
                    message: format!(
                    "Race id {} has no row in racialtypes.2da ({} rows); engine load crash 0x5f4",
                    utc.race_id,
                    table.row_count()
                ),
                }]
            } else {
                Vec::new()
            }
        },
    )
}

/// **UTC-009 (Class Bounds):** errors when any `ClassList[].Class`
/// does not resolve to a row in `classes.2da`. Negative class ids are
/// also flagged since a negative table index is undefined behavior on
/// load. Each out-of-range entry produces a separate diagnostic with
/// its `ClassList[i].Class` field path.
fn class_ids_in_classes(utc: &Utc, ctx: &mut LintContext<'_>) -> Vec<LintDiagnostic> {
    if utc.classes.is_empty() {
        return Vec::new();
    }
    check_against_2da(
        ctx,
        tables::CLASSES,
        "UTC-009 (class bounds)",
        "ClassList",
        |table| {
            let row_count = table.row_count();
            utc.classes
            .iter()
            .enumerate()
            .filter_map(|(i, class)| {
                let out_of_range = match usize::try_from(class.class_id) {
                    Ok(idx) => idx >= row_count,
                    Err(_) => true,
                };
                out_of_range.then(|| LintDiagnostic {
                    rule_id: "UTC-009",
                    fields: vec![at("ClassList[].Class", &[i])],
                    severity: Severity::Error,
                    message: format!(
                        "Class id {} (entry {i}) has no row in classes.2da ({row_count} rows); engine load failure",
                        class.class_id
                    ),
                })
            })
            .collect()
        },
    )
}

/// **UTC-010 (Appearance Bounds):** errors when `Appearance` does not
/// resolve to a row in `appearance.2da`. The engine reads the value
/// as a 16-bit index without truncation, so any out-of-range id
/// produces a missing model on load.
fn appearance_in_appearance(utc: &Utc, ctx: &mut LintContext<'_>) -> Vec<LintDiagnostic> {
    check_against_2da(
        ctx,
        tables::APPEARANCE,
        "UTC-010 (appearance bounds)",
        "Appearance",
        |table| {
            if usize::from(utc.appearance_id) >= table.row_count() {
                vec![LintDiagnostic {
                    rule_id: "UTC-010",
                    fields: vec![path("Appearance_Type")],
                    severity: Severity::Error,
                    message: format!(
                        "Appearance id {} has no row in appearance.2da ({} rows); engine renders missing model",
                        utc.appearance_id,
                        table.row_count()
                    ),
                }]
            } else {
                Vec::new()
            }
        },
    )
}

/// **UTC-012 (Resref Existence):** warns when any of the creature's
/// referenced resources does not resolve.
///
/// Checks:
/// - `Conversation`            -> .dlg
/// - `Portrait`                -> .tga
/// - 14 `On*` script hooks     -> .ncs
/// - each `Equip_ItemList[i].EquippedRes` -> .uti
/// - each `ItemList[i].InventoryRes`      -> .uti
fn referenced_resources_exist(utc: &Utc, ctx: &LintContext<'_>) -> Vec<LintDiagnostic> {
    let dlg = ResourceTypeCode::from(ResourceType::Dlg);
    let tga = ResourceTypeCode::from(ResourceType::Tga);
    let ncs = ResourceTypeCode::from(ResourceType::Ncs);
    let uti = ResourceTypeCode::from(ResourceType::Uti);
    let mut diagnostics = Vec::new();

    if let Some(d) = check_resref_exists(ctx, &utc.conversation, dlg, "Conversation", "UTC-012") {
        diagnostics.push(d);
    }
    if let Some(d) = check_resref_exists(ctx, &utc.portrait_resref, tga, "Portrait", "UTC-012") {
        diagnostics.push(d);
    }

    for (resref, name) in [
        (&utc.on_end_dialog, "ScriptEndDialogu"),
        (&utc.on_blocked, "ScriptOnBlocked"),
        (&utc.on_heartbeat, "ScriptHeartbeat"),
        (&utc.on_notice, "ScriptOnNotice"),
        (&utc.on_spell, "ScriptSpellAt"),
        (&utc.on_attacked, "ScriptAttacked"),
        (&utc.on_damaged, "ScriptDamaged"),
        (&utc.on_disturbed, "ScriptDisturbed"),
        (&utc.on_end_round, "ScriptEndRound"),
        (&utc.on_dialog, "ScriptDialogue"),
        (&utc.on_spawn, "ScriptSpawn"),
        (&utc.on_rested, "ScriptRested"),
        (&utc.on_death, "ScriptDeath"),
        (&utc.on_user_defined, "ScriptUserDefine"),
    ] {
        if let Some(d) = check_resref_exists(ctx, resref, ncs, name, "UTC-012") {
            diagnostics.push(d);
        }
    }

    diagnostics.extend(utc.equipment.iter().enumerate().filter_map(|(i, e)| {
        check_resref_exists(
            ctx,
            &e.resref,
            uti,
            format!("Equip_ItemList[{i}].EquippedRes"),
            "UTC-012",
        )
    }));

    diagnostics.extend(utc.inventory.iter().enumerate().filter_map(|(i, item)| {
        check_resref_exists(
            ctx,
            &item.resref,
            uti,
            format!("ItemList[{i}].InventoryRes"),
            "UTC-012",
        )
    }));

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A creature with every script slot cleared and no portrait sentinel.
    ///
    /// `Utc::default()` mirrors the engine's constructor, which pre-arms all
    /// fourteen script slots with the literal resref `"default"` and sets
    /// `PortraitId` to `0xFFFF`. Those are the right values for a creature
    /// nobody has configured, but they make the resref-existence and portrait
    /// rules fire in fixtures that are about race and appearance ranges. These
    /// tests want a creature with nothing set, which is a different thing from
    /// a freshly constructed one.
    fn creature_with_no_scripts() -> Utc {
        Utc {
            on_heartbeat: ResRef::blank(),
            on_notice: ResRef::blank(),
            on_spell: ResRef::blank(),
            on_attacked: ResRef::blank(),
            on_damaged: ResRef::blank(),
            on_disturbed: ResRef::blank(),
            on_end_round: ResRef::blank(),
            on_dialog: ResRef::blank(),
            on_spawn: ResRef::blank(),
            on_rested: ResRef::blank(),
            on_death: ResRef::blank(),
            on_user_defined: ResRef::blank(),
            on_blocked: ResRef::blank(),
            on_end_dialog: ResRef::blank(),
            portrait_id: 0,
            ..Utc::default()
        }
    }

    use rakata_core::{ResRef, ResourceType, ResourceTypeCode};
    use rakata_extract::{GameVfs, OverrideSource};
    use rakata_formats::twoda::{write_twoda_to_vec, TwoDa, TwoDaRow};
    use rakata_generics::utc::UtcClass;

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
            ..creature_with_no_scripts()
        }
    }

    #[test]
    fn race_within_table_emits_no_diagnostic() {
        let utc = utc_with_race(3);
        let overrides = override_source_with_racialtypes(7);
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        assert!(lint(&utc, &mut ctx).is_empty());
    }

    #[test]
    fn race_out_of_range_emits_utc_008_error() {
        let utc = utc_with_race(99);
        let overrides = override_source_with_racialtypes(7);
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utc, &mut ctx);
        assert_eq!(diags.len(), 1);
        let diag = &diags[0];
        assert_eq!(diag.rule_id, "UTC-008");
        assert_eq!(diag.severity, Severity::Error);
        assert_eq!(
            diag.fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Race".to_string()]
        );
        assert!(diag.message.contains("99"));
        assert!(diag.message.contains("0x5f4"));
    }

    #[test]
    fn race_at_row_count_boundary_emits_diagnostic() {
        // race_id == row_count is out of range (rows are 0-indexed).
        let utc = utc_with_race(7);
        let overrides = override_source_with_racialtypes(7);
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utc, &mut ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "UTC-008");
    }

    #[test]
    fn missing_racialtypes_2da_silently_skips_rule() {
        let utc = creature_with_no_scripts();
        let resolver = GameVfs::new();
        let mut ctx = LintContext::new(&resolver);
        assert!(
            lint(&utc, &mut ctx).is_empty(),
            "missing 2DA must not produce false-positive race diagnostics"
        );
    }

    #[test]
    fn race_past_vanilla_row_count_passes_with_mod_extended_racialtypes() {
        // Vanilla racialtypes.2da has 7 rows. A mod that adds a
        // new race at row 50 (well past vanilla) should pass when
        // the user's loaded racialtypes.2da has been extended.
        // Bounds check reads the loaded row count, not a hardcoded
        // vanilla baseline.
        let utc = utc_with_race(50);
        let overrides = override_source_with_racialtypes(64);
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        assert!(lint(&utc, &mut ctx).is_empty());
    }

    #[test]
    fn corrupted_racialtypes_2da_emits_lint_ctx_001_warning() {
        let utc = creature_with_no_scripts();
        let mut overrides = OverrideSource::new();
        overrides
            .add_entry(
                "racialtypes",
                ResourceTypeCode::from(ResourceType::TwoDa),
                b"not a 2da".to_vec(),
                "test",
            )
            .expect("add corrupted entry");
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utc, &mut ctx);
        assert_eq!(diags.len(), 1);
        let diag = &diags[0];
        assert_eq!(diag.rule_id, "LINT-CTX-001");
        assert_eq!(diag.severity, Severity::Warning);
        assert!(diag.message.contains("racialtypes"));
    }

    /// Builds a minimal classes.2da fixture with `row_count` rows.
    fn classes_fixture(row_count: usize) -> Vec<u8> {
        let rows = (0..row_count)
            .map(|i| TwoDaRow {
                label: i.to_string(),
                cells: vec![format!("CLASS_{i}")],
            })
            .collect();
        let table = TwoDa {
            headers: vec!["label".to_string()],
            rows,
        };
        write_twoda_to_vec(&table).expect("synthesize classes 2da fixture")
    }

    fn override_source_with_classes(row_count: usize) -> OverrideSource {
        let bytes = classes_fixture(row_count);
        let mut source = OverrideSource::new();
        source
            .add_entry(
                "classes",
                ResourceTypeCode::from(ResourceType::TwoDa),
                bytes,
                "test",
            )
            .expect("add classes entry");
        source
    }

    fn utc_with_classes(class_ids: &[i32]) -> Utc {
        Utc {
            classes: class_ids
                .iter()
                .map(|&class_id| UtcClass {
                    class_id,
                    class_level: 1,
                    powers: Vec::new(),
                })
                .collect(),
            ..creature_with_no_scripts()
        }
    }

    #[test]
    fn class_ids_within_table_emit_no_utc_009() {
        let utc = utc_with_classes(&[2, 5]);
        let overrides = override_source_with_classes(11);
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        assert!(lint(&utc, &mut ctx).is_empty());
    }

    #[test]
    fn class_id_out_of_range_emits_utc_009() {
        let utc = utc_with_classes(&[42]);
        let overrides = override_source_with_classes(11);
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utc, &mut ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "UTC-009");
        assert_eq!(diags[0].severity, Severity::Error);
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["ClassList[0].Class".to_string()]
        );
        assert!(diags[0].message.contains("42"));
    }

    #[test]
    fn negative_class_id_emits_utc_009() {
        let utc = utc_with_classes(&[-1]);
        let overrides = override_source_with_classes(11);
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utc, &mut ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "UTC-009");
        assert!(diags[0].message.contains("-1"));
    }

    #[test]
    fn multiple_out_of_range_classes_emit_one_diagnostic_each() {
        let utc = utc_with_classes(&[3, 99, 100]);
        let overrides = override_source_with_classes(11);
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utc, &mut ctx);
        let utc_009: Vec<_> = diags.iter().filter(|d| d.rule_id == "UTC-009").collect();
        assert_eq!(utc_009.len(), 2);
        assert_eq!(
            utc_009[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["ClassList[1].Class".to_string()]
        );
        assert_eq!(
            utc_009[1]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["ClassList[2].Class".to_string()]
        );
    }

    #[test]
    fn empty_class_list_does_not_load_classes_2da() {
        // Default Utc has no classes, so the rule should early-return
        // without triggering a TwoDaMissing path even with no resolver.
        let utc = creature_with_no_scripts();
        let resolver = GameVfs::new();
        let mut ctx = LintContext::new(&resolver);
        assert!(lint(&utc, &mut ctx).is_empty());
    }

    #[test]
    fn missing_classes_2da_silently_skips_rule() {
        let utc = utc_with_classes(&[42]);
        let resolver = GameVfs::new();
        let mut ctx = LintContext::new(&resolver);
        assert!(
            lint(&utc, &mut ctx).is_empty(),
            "missing classes 2da must not produce false-positive diagnostics"
        );
    }

    #[test]
    fn corrupted_classes_2da_emits_lint_ctx_001_warning() {
        let utc = utc_with_classes(&[0]);
        let mut overrides = OverrideSource::new();
        overrides
            .add_entry(
                "classes",
                ResourceTypeCode::from(ResourceType::TwoDa),
                b"not a 2da".to_vec(),
                "test",
            )
            .expect("add corrupted entry");
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utc, &mut ctx);
        let ctx_diags: Vec<_> = diags
            .iter()
            .filter(|d| d.rule_id == "LINT-CTX-001")
            .collect();
        assert_eq!(ctx_diags.len(), 1);
        assert!(ctx_diags[0].message.contains("classes"));
    }

    /// Builds a minimal appearance.2da fixture with `row_count` rows.
    fn appearance_fixture(row_count: usize) -> Vec<u8> {
        let rows = (0..row_count)
            .map(|i| TwoDaRow {
                label: i.to_string(),
                cells: vec![format!("APP_{i}")],
            })
            .collect();
        let table = TwoDa {
            headers: vec!["label".to_string()],
            rows,
        };
        write_twoda_to_vec(&table).expect("synthesize appearance fixture")
    }

    fn override_source_with_appearance(row_count: usize) -> OverrideSource {
        let bytes = appearance_fixture(row_count);
        let mut source = OverrideSource::new();
        source
            .add_entry(
                "appearance",
                ResourceTypeCode::from(ResourceType::TwoDa),
                bytes,
                "test",
            )
            .expect("add appearance entry");
        source
    }

    fn utc_with_appearance(appearance_id: u16) -> Utc {
        Utc {
            appearance_id,
            ..creature_with_no_scripts()
        }
    }

    #[test]
    fn appearance_within_table_emits_no_diagnostic() {
        let utc = utc_with_appearance(150);
        let overrides = override_source_with_appearance(800);
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        assert!(lint(&utc, &mut ctx).is_empty());
    }

    #[test]
    fn appearance_out_of_range_emits_utc_010_error() {
        let utc = utc_with_appearance(9999);
        let overrides = override_source_with_appearance(800);
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utc, &mut ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "UTC-010");
        assert_eq!(diags[0].severity, Severity::Error);
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Appearance_Type".to_string()]
        );
        assert!(diags[0].message.contains("9999"));
    }

    #[test]
    fn missing_appearance_2da_silently_skips_rule() {
        let utc = utc_with_appearance(9999);
        let resolver = GameVfs::new();
        let mut ctx = LintContext::new(&resolver);
        assert!(lint(&utc, &mut ctx).is_empty());
    }

    #[test]
    fn missing_conversation_emits_utc_012_targeting_dlg() {
        let utc = Utc {
            conversation: rakata_core::ResRef::new("convo_x").expect("valid"),
            ..creature_with_no_scripts()
        };
        let resolver = GameVfs::new();
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utc, &mut ctx);
        let utc_012: Vec<_> = diags.iter().filter(|d| d.rule_id == "UTC-012").collect();
        assert_eq!(utc_012.len(), 1);
        assert_eq!(
            utc_012[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Conversation".to_string()]
        );
        assert!(utc_012[0].message.contains(".dlg"));
    }

    #[test]
    fn missing_inventory_item_emits_utc_012_indexed_path() {
        let utc = Utc {
            inventory: vec![rakata_generics::utc::UtcInventoryItem {
                resref: rakata_core::ResRef::new("g_w_blade").expect("valid"),
                droppable: false,
                repos_pos_x: None,
                repos_pos_y: None,
            }],
            ..creature_with_no_scripts()
        };
        let resolver = GameVfs::new();
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&utc, &mut ctx);
        let utc_012: Vec<_> = diags.iter().filter(|d| d.rule_id == "UTC-012").collect();
        assert_eq!(utc_012.len(), 1);
        assert_eq!(
            utc_012[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["ItemList[0].InventoryRes".to_string()]
        );
        assert!(utc_012[0].message.contains(".uti"));
    }

    #[test]
    fn portrait_out_of_range_emits_utc_011() {
        let utc = Utc {
            portrait_id: 9000,
            ..creature_with_no_scripts()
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
        let diags = lint(&utc, &mut ctx);
        let portrait_diags: Vec<_> = diags.iter().filter(|d| d.rule_id == "UTC-011").collect();
        assert_eq!(portrait_diags.len(), 1);
    }
}
