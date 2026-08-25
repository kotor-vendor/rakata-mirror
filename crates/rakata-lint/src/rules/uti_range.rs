//! Phase 2 range / 2DA-bounded rules for `.uti` (item) resources.
//!
//! These rules require a [`LintContext`] to resolve 2DA tables. They
//! are dispatched from [`lint_with_context`](crate::lint_with_context)
//! when the GFF file type is `UTI `.

use rakata_core::tables;
use rakata_generics::Uti;

use crate::context::LintContext;
use crate::diagnostic::{at, path, LintDiagnostic, Severity};
use crate::rules::range::check_against_2da;

/// Runs all Phase 2 range/reference rules for a typed UTI resource.
pub(crate) fn lint(uti: &Uti, ctx: &mut LintContext<'_>) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();
    diagnostics.extend(base_item_in_baseitems(uti, ctx));
    diagnostics.extend(capability_bounds(uti, ctx));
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
                    fields: vec![path("BaseItem")],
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

/// **UTI-007 (Valid Capability Bounds):** errors when a property
/// entry's addressing fields point outside the engine's dispatch
/// tables.
///
/// Each `PropertiesList` entry is checked twice:
/// - `PropertyName` must resolve to a row in `itempropdef.2da` (the
///   master property-kind dispatch table). Out-of-range entries cause
///   the engine's property handler to read garbage or skip.
/// - `Subtype` must resolve to a row in the per-property subtype
///   `iprp_*.2da` named by `itempropdef[PropertyName].SubTypeResRef`,
///   when that resref is non-empty. Properties whose `PropertyName`
///   row carries an empty `SubTypeResRef` (e.g. `Armor`,
///   `Enhancement`) have no subtype dimension and skip this check.
///
/// `UpgradeType` and `UsesPerDay` use the engine's `0xFF` "not set"
/// sentinel; per the audit, the engine treats both an absent GFF
/// field and an explicit `0xFF` value as "not set" rather than a
/// row index. This rule does not flag the sentinel, and does not
/// currently validate non-sentinel values against any specific
/// upgrade / uses table -- the target table for those fields is not
/// yet pinned down in the engine audit and would need its own
/// follow-up rule.
fn capability_bounds(uti: &Uti, ctx: &mut LintContext<'_>) -> Vec<LintDiagnostic> {
    if uti.properties.is_empty() {
        return Vec::new();
    }

    // First pass: validate property_name against itempropdef and
    // collect a dispatch plan for the subtype check. The plan holds
    // (property index in PropertiesList, raw subtype id, per-property
    // subtype 2DA name) for properties whose itempropdef row carries
    // a non-empty SubTypeResRef.
    //
    // The plan is built inside the `check_against_2da` closure so the
    // itempropdef borrow is released before the subtype loop re-borrows
    // the cache for the per-property subtype 2DAs.
    let mut plan: Vec<(usize, u16, String)> = Vec::new();
    let mut diagnostics = check_against_2da(
        ctx,
        tables::ITEMPROPDEF,
        "UTI-007 (capability bounds)",
        "PropertiesList",
        |table| {
            let row_count = table.row_count();
            let mut diags = Vec::new();
            for (idx, prop) in uti.properties.iter().enumerate() {
                let row = usize::from(prop.property_name);
                if row >= row_count {
                    diags.push(LintDiagnostic {
                        rule_id: "UTI-007",
                        fields: vec![at("PropertiesList[].PropertyName", &[idx])],
                        severity: Severity::Error,
                        message: format!(
                            "PropertiesList[{idx}].PropertyName = {} has no row in itempropdef.2da ({row_count} rows); engine property dispatch would fail",
                            prop.property_name
                        ),
                    });
                    continue;
                }
                if let Some(resref) = table.cell(row, "SubTypeResRef") {
                    let trimmed = resref.trim();
                    if !trimmed.is_empty() {
                        plan.push((idx, prop.subtype, trimmed.to_lowercase()));
                    }
                }
            }
            diags
        },
    );

    // Second pass: per-property subtype bound check, dispatching to the
    // per-property `iprp_*.2da` the plan resolved for each entry. A
    // missing subtype table silently skips (standard Phase 2 behaviour
    // for missing context); a parse failure surfaces as LINT-CTX-001.
    for (idx, subtype, table_name) in plan {
        diagnostics.extend(check_against_2da(
            ctx,
            &table_name,
            "UTI-007 (subtype bounds)",
            format!("PropertiesList[{idx}].Subtype"),
            |table| {
                let row_count = table.row_count();
                if usize::from(subtype) >= row_count {
                    vec![LintDiagnostic {
                        rule_id: "UTI-007",
                        fields: vec![at("PropertiesList[].Subtype", &[idx])],
                        severity: Severity::Error,
                        message: format!(
                            "PropertiesList[{idx}].Subtype = {subtype} has no row in {table_name}.2da ({row_count} rows); engine subtype lookup would fail"
                        ),
                    }]
                } else {
                    Vec::new()
                }
            },
        ));
    }

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_core::{ResourceType, ResourceTypeCode};
    use rakata_extract::{GameVfs, OverrideSource};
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
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        assert!(lint(&uti, &mut ctx).is_empty());
    }

    #[test]
    fn base_item_out_of_range_emits_uti_006_error() {
        let uti = uti_with_base_item(999);
        let overrides = override_source_with_baseitems(64);
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&uti, &mut ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "UTI-006");
        assert_eq!(diags[0].severity, Severity::Error);
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["BaseItem".to_string()]
        );
        assert!(diags[0].message.contains("999"));
    }

    #[test]
    fn negative_base_item_emits_uti_006_error() {
        let uti = uti_with_base_item(-5);
        let overrides = override_source_with_baseitems(64);
        let resolver = GameVfs::new().with_override(overrides);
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
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&uti, &mut ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "UTI-006");
    }

    #[test]
    fn missing_baseitems_2da_silently_skips_rule() {
        let uti = uti_with_base_item(999);
        let resolver = GameVfs::new();
        let mut ctx = LintContext::new(&resolver);
        assert!(
            lint(&uti, &mut ctx).is_empty(),
            "missing 2DA must not produce false-positive base item diagnostics"
        );
    }

    #[test]
    fn base_item_past_vanilla_row_count_passes_with_mod_extended_baseitems() {
        // Vanilla baseitems.2da has ~80 rows. A mod that adds a
        // 100th base item (row 100, well past vanilla) should pass
        // when the user's loaded baseitems.2da has been extended to
        // include it. Bounds check reads the loaded row count, not
        // a hardcoded vanilla baseline.
        let uti = uti_with_base_item(100);
        let overrides = override_source_with_baseitems(256);
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        assert!(lint(&uti, &mut ctx).is_empty());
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
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags = lint(&uti, &mut ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "LINT-CTX-001");
        assert!(diags[0].message.contains("baseitems"));
    }

    // -- UTI-007 (Valid Capability Bounds) --

    use rakata_generics::UtiProperty;

    /// Builds an `itempropdef.2da` fixture with `label` and
    /// `SubTypeResRef` columns. Each tuple is
    /// `(row_index, label, subtype_resref)`; intermediate rows get
    /// blank cells. Mirrors the production decoder's dispatch reads.
    fn itempropdef_with_subtypes(rows: &[(usize, &str, &str)]) -> Vec<u8> {
        let max_row = rows.iter().map(|(idx, _, _)| *idx).max().unwrap_or(0);
        let mut table_rows = Vec::with_capacity(max_row + 1);
        for row_index in 0..=max_row {
            let (label, subtype_resref) = rows
                .iter()
                .find(|(idx, _, _)| *idx == row_index)
                .map(|(_, label, sr)| ((*label).to_string(), (*sr).to_string()))
                .unwrap_or_default();
            table_rows.push(TwoDaRow {
                label: row_index.to_string(),
                cells: vec![label, subtype_resref],
            });
        }
        let table = TwoDa {
            headers: vec!["label".to_string(), "SubTypeResRef".to_string()],
            rows: table_rows,
        };
        write_twoda_to_vec(&table).expect("synthesize itempropdef fixture")
    }

    /// Builds a per-property subtype 2DA (`iprp_abilities`,
    /// `iprp_damagecost`, etc.) with `row_count` placeholder rows.
    fn subtype_2da_fixture(row_count: usize) -> Vec<u8> {
        let rows = (0..row_count)
            .map(|i| TwoDaRow {
                label: i.to_string(),
                cells: vec![format!("ROW_{i}")],
            })
            .collect();
        let table = TwoDa {
            headers: vec!["label".to_string()],
            rows,
        };
        write_twoda_to_vec(&table).expect("synthesize subtype 2da fixture")
    }

    /// UtiProperty with the test-sensitive fields set and sentinels
    /// defaulted; UTI-007 doesn't care about cost / param / chance.
    fn property(property_name: u16, subtype: u16) -> UtiProperty {
        UtiProperty {
            property_name,
            subtype,
            cost_table: 0,
            cost_value: 0,
            param1: 0xFF,
            param1_value: 0,
            chance_appear: 100,
            useable: None,
            uses_per_day: 0,
            upgrade_type: None,
        }
    }

    fn add_2da(overrides: &mut OverrideSource, name: &str, bytes: Vec<u8>) {
        overrides
            .add_entry(
                name,
                ResourceTypeCode::from(ResourceType::TwoDa),
                bytes,
                "test",
            )
            .expect("add 2DA entry");
    }

    fn uti_with_properties(properties: Vec<UtiProperty>) -> Uti {
        Uti {
            properties,
            ..Uti::default()
        }
    }

    #[test]
    fn valid_property_passes_uti_007() {
        // Row 0 = "Ability" backed by iprp_abilities; subtype 2 is in range.
        let uti = uti_with_properties(vec![property(0, 2)]);
        let mut overrides = override_source_with_baseitems(64);
        add_2da(
            &mut overrides,
            "itempropdef",
            itempropdef_with_subtypes(&[(0, "Ability", "iprp_abilities")]),
        );
        add_2da(&mut overrides, "iprp_abilities", subtype_2da_fixture(6));
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags: Vec<_> = lint(&uti, &mut ctx)
            .into_iter()
            .filter(|d| d.rule_id == "UTI-007")
            .collect();
        assert!(diags.is_empty());
    }

    #[test]
    fn property_name_out_of_range_emits_uti_007_error() {
        // PropertyName 99 has no row in an itempropdef with 1 row.
        let uti = uti_with_properties(vec![property(99, 0)]);
        let mut overrides = override_source_with_baseitems(64);
        add_2da(
            &mut overrides,
            "itempropdef",
            itempropdef_with_subtypes(&[(0, "Ability", "iprp_abilities")]),
        );
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags: Vec<_> = lint(&uti, &mut ctx)
            .into_iter()
            .filter(|d| d.rule_id == "UTI-007")
            .collect();
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].severity, Severity::Error);
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["PropertiesList[0].PropertyName".to_string()]
        );
        assert!(diags[0].message.contains("99"));
    }

    #[test]
    fn subtype_out_of_range_emits_uti_007_error() {
        // PropertyName 0 -> iprp_abilities (6 rows); subtype 99 is out of range.
        let uti = uti_with_properties(vec![property(0, 99)]);
        let mut overrides = override_source_with_baseitems(64);
        add_2da(
            &mut overrides,
            "itempropdef",
            itempropdef_with_subtypes(&[(0, "Ability", "iprp_abilities")]),
        );
        add_2da(&mut overrides, "iprp_abilities", subtype_2da_fixture(6));
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags: Vec<_> = lint(&uti, &mut ctx)
            .into_iter()
            .filter(|d| d.rule_id == "UTI-007")
            .collect();
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].severity, Severity::Error);
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["PropertiesList[0].Subtype".to_string()]
        );
        assert!(diags[0].message.contains("99"));
        assert!(diags[0].message.contains("iprp_abilities"));
    }

    #[test]
    fn property_with_no_subtype_resref_skips_subtype_check() {
        // Row 1 = "Armor" with no SubTypeResRef. Subtype value is
        // engine-ignored for this kind, so any value passes.
        let uti = uti_with_properties(vec![property(1, 0xFFFF)]);
        let mut overrides = override_source_with_baseitems(64);
        add_2da(
            &mut overrides,
            "itempropdef",
            itempropdef_with_subtypes(&[(0, "Ability", "iprp_abilities"), (1, "Armor", "")]),
        );
        // No iprp_* subtype table added; the rule must not consult one.
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags: Vec<_> = lint(&uti, &mut ctx)
            .into_iter()
            .filter(|d| d.rule_id == "UTI-007")
            .collect();
        assert!(diags.is_empty());
    }

    #[test]
    fn missing_itempropdef_silently_skips_uti_007() {
        // Without itempropdef the rule has nothing to dispatch
        // against; it must not produce false-positive diagnostics.
        let uti = uti_with_properties(vec![property(99, 99)]);
        let overrides = override_source_with_baseitems(64);
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags: Vec<_> = lint(&uti, &mut ctx)
            .into_iter()
            .filter(|d| d.rule_id == "UTI-007")
            .collect();
        assert!(diags.is_empty());
    }

    #[test]
    fn corrupted_itempropdef_emits_lint_ctx_001() {
        // A 2DA that fails to parse surfaces as a context warning so
        // the user knows the rule was skipped rather than passing.
        let uti = uti_with_properties(vec![property(0, 0)]);
        let mut overrides = override_source_with_baseitems(64);
        add_2da(&mut overrides, "itempropdef", b"not a 2da".to_vec());
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags: Vec<_> = lint(&uti, &mut ctx)
            .into_iter()
            .filter(|d| d.rule_id == "LINT-CTX-001")
            .collect();
        assert!(
            diags.iter().any(|d| d.message.contains("UTI-007")),
            "expected UTI-007 to be named in the LINT-CTX-001 message"
        );
    }

    #[test]
    fn missing_subtype_table_silently_skips_subtype_check() {
        // itempropdef points the property at iprp_abilities, but that
        // table is absent from the resolver. The rule must skip the
        // subtype check silently rather than false-flagging.
        let uti = uti_with_properties(vec![property(0, 99)]);
        let mut overrides = override_source_with_baseitems(64);
        add_2da(
            &mut overrides,
            "itempropdef",
            itempropdef_with_subtypes(&[(0, "Ability", "iprp_abilities")]),
        );
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags: Vec<_> = lint(&uti, &mut ctx)
            .into_iter()
            .filter(|d| d.rule_id == "UTI-007")
            .collect();
        assert!(diags.is_empty());
    }

    #[test]
    fn multiple_offending_properties_yield_per_entry_diagnostics() {
        // Three properties: two out of range, one valid. Expect two
        // distinct diagnostics naming the offending list indices.
        let uti = uti_with_properties(vec![
            property(99, 0), // out-of-range property_name
            property(0, 2),  // valid
            property(0, 99), // out-of-range subtype
        ]);
        let mut overrides = override_source_with_baseitems(64);
        add_2da(
            &mut overrides,
            "itempropdef",
            itempropdef_with_subtypes(&[(0, "Ability", "iprp_abilities")]),
        );
        add_2da(&mut overrides, "iprp_abilities", subtype_2da_fixture(6));
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags: Vec<_> = lint(&uti, &mut ctx)
            .into_iter()
            .filter(|d| d.rule_id == "UTI-007")
            .collect();
        assert_eq!(diags.len(), 2);
        assert!(diags.iter().any(
            |d| d.fields.iter().map(ToString::to_string).collect::<Vec<_>>()
                == vec!["PropertiesList[0].PropertyName".to_string()]
        ));
        assert!(diags.iter().any(
            |d| d.fields.iter().map(ToString::to_string).collect::<Vec<_>>()
                == vec!["PropertiesList[2].Subtype".to_string()]
        ));
    }

    #[test]
    fn upgrade_type_and_uses_per_day_sentinels_do_not_flag() {
        // Both the absent (None) and explicit 0xFF cases must pass.
        // UTI-007 does not flag either form; the engine treats both
        // identically as "not set".
        let mut props = vec![property(0, 2)];
        props[0].upgrade_type = Some(0xFF);
        props[0].uses_per_day = 0xFF;

        // No vanilla entry carries `UsesPerDay`, so the model holds it as the
        // zero the engine stamps rather than as an absence; only
        // `upgrade_type` has an absent form to exercise.
        let mut props_absent = vec![property(0, 2)];
        props_absent[0].upgrade_type = None;
        props_absent[0].uses_per_day = 0;

        for properties in [props, props_absent] {
            let uti = uti_with_properties(properties);
            let mut overrides = override_source_with_baseitems(64);
            add_2da(
                &mut overrides,
                "itempropdef",
                itempropdef_with_subtypes(&[(0, "Ability", "iprp_abilities")]),
            );
            add_2da(&mut overrides, "iprp_abilities", subtype_2da_fixture(6));
            let resolver = GameVfs::new().with_override(overrides);
            let mut ctx = LintContext::new(&resolver);
            let diags: Vec<_> = lint(&uti, &mut ctx)
                .into_iter()
                .filter(|d| d.rule_id == "UTI-007")
                .collect();
            assert!(diags.is_empty());
        }
    }

    #[test]
    fn empty_properties_list_yields_no_uti_007_diagnostics() {
        // Short-circuit path: no entries means no bounds to check.
        let uti = uti_with_properties(Vec::new());
        let overrides = override_source_with_baseitems(64);
        let resolver = GameVfs::new().with_override(overrides);
        let mut ctx = LintContext::new(&resolver);
        let diags: Vec<_> = lint(&uti, &mut ctx)
            .into_iter()
            .filter(|d| d.rule_id == "UTI-007")
            .collect();
        assert!(diags.is_empty());
    }
}
