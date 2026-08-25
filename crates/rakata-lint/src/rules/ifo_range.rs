//! Phase 2 range / resource-existence rules for `.ifo` (module info)
//! resources.
//!
//! Dispatched from [`lint_with_context`](crate::lint_with_context)
//! when the GFF file type is `IFO `.

use rakata_core::{ResourceType, ResourceTypeCode};
use rakata_generics::Ifo;

use crate::context::LintContext;
use crate::diagnostic::LintDiagnostic;
use crate::rules::range::check_resref_exists;

/// Runs all Phase 2 rules for a typed IFO resource.
pub(crate) fn lint(ifo: &Ifo, ctx: &LintContext<'_>) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();
    diagnostics.extend(referenced_resources_exist(ifo, ctx));
    diagnostics
}

/// **IFO-006 (Resref Existence):** warns when any of the module's
/// referenced resources does not resolve.
///
/// Checks:
/// - `Mod_Entry_Area`                    -> .are (starting area)
/// - each `Mod_Area_list[i].Area_Name`   -> .are (module area roster)
/// - 15 `Mod_On*` script hooks           -> .ncs
///
/// `Mod_StartMovie` (.bik) and `Mod_CutSceneList[i].CutScene_Name`
/// are deferred -- the .bik movie format does not currently have a
/// ResourceTypeCode variant, and cutscene resolution may be either
/// .dlg or .bik depending on engine context (audit deferred).
fn referenced_resources_exist(ifo: &Ifo, ctx: &LintContext<'_>) -> Vec<LintDiagnostic> {
    let are = ResourceTypeCode::from(ResourceType::Are);
    let ncs = ResourceTypeCode::from(ResourceType::Ncs);
    let mut diagnostics = Vec::new();

    if let Some(d) = check_resref_exists(ctx, &ifo.entry_area, are, "Mod_Entry_Area", "IFO-006") {
        diagnostics.push(d);
    }

    diagnostics.extend(ifo.areas.iter().enumerate().filter_map(|(i, a)| {
        check_resref_exists(
            ctx,
            &a.area_name,
            are,
            format!("Mod_Area_list[{i}].Area_Name"),
            "IFO-006",
        )
    }));

    for (resref, name) in [
        (&ifo.on_heartbeat, "Mod_OnHeartbeat"),
        (&ifo.on_user_defined, "Mod_OnUsrDefined"),
        (&ifo.on_mod_load, "Mod_OnModLoad"),
        (&ifo.on_mod_start, "Mod_OnModStart"),
        (&ifo.on_client_enter, "Mod_OnClientEntr"),
        (&ifo.on_client_leave, "Mod_OnClientLeav"),
        (&ifo.on_activate_item, "Mod_OnActvtItem"),
        (&ifo.on_acquire_item, "Mod_OnAcquirItem"),
        (&ifo.on_unacquire_item, "Mod_OnUnAqreItem"),
        (&ifo.on_player_death, "Mod_OnPlrDeath"),
        (&ifo.on_player_dying, "Mod_OnPlrDying"),
        (&ifo.on_spawn_btn_down, "Mod_OnSpawnBtnDn"),
        (&ifo.on_player_rest, "Mod_OnPlrRest"),
        (&ifo.on_player_level_up, "Mod_OnPlrLvlUp"),
        (&ifo.on_equip_item, "Mod_OnEquipItem"),
    ] {
        if let Some(d) = check_resref_exists(ctx, resref, ncs, name, "IFO-006") {
            diagnostics.push(d);
        }
    }

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_core::ResRef;
    use rakata_extract::{GameVfs, OverrideSource};
    use rakata_generics::ifo::IfoArea;
    use rakata_generics::shared::ObjectId;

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
    fn missing_entry_area_emits_warning() {
        let ifo = Ifo {
            entry_area: ResRef::new("missing_area").expect("valid"),
            ..Ifo::default()
        };
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        let diags = lint(&ifo, &ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "IFO-006");
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Mod_Entry_Area".to_string()]
        );
        assert!(diags[0].message.contains(".are"));
    }

    #[test]
    fn missing_area_in_roster_emits_indexed_field_path() {
        let ifo = Ifo {
            areas: vec![IfoArea {
                area_name: ResRef::new("absent").expect("valid"),
                object_id: ObjectId::default(),
            }],
            ..Ifo::default()
        };
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        let diags = lint(&ifo, &ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Mod_Area_list[0].Area_Name".to_string()]
        );
    }

    #[test]
    fn missing_on_mod_start_script_emits_ncs_targeted_warning() {
        let ifo = Ifo {
            on_mod_start: ResRef::new("k_missing").expect("valid"),
            ..Ifo::default()
        };
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        let diags = lint(&ifo, &ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Mod_OnModStart".to_string()]
        );
        assert!(diags[0].message.contains(".ncs"));
    }

    #[test]
    fn all_referenced_present_emits_no_diagnostic() {
        let ifo = Ifo {
            entry_area: ResRef::new("start_area").expect("valid"),
            on_mod_start: ResRef::new("k_start").expect("valid"),
            ..Ifo::default()
        };
        let are = ResourceTypeCode::from(ResourceType::Are);
        let ncs = ResourceTypeCode::from(ResourceType::Ncs);
        let overrides = override_source_with(&[("start_area", are), ("k_start", ncs)]);
        let resolver = GameVfs::new().with_override(overrides);
        let ctx = LintContext::new(&resolver);
        assert!(lint(&ifo, &ctx).is_empty());
    }

    #[test]
    fn default_ifo_emits_no_diagnostic() {
        let ifo = Ifo::default();
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        assert!(lint(&ifo, &ctx).is_empty());
    }
}
