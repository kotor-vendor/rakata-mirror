//! Phase 2 range / resource-existence rules for `.dlg` (dialogue)
//! resources.
//!
//! Dispatched from [`lint_with_context`](crate::lint_with_context)
//! when the GFF file type is `DLG `.

use rakata_core::{ResourceType, ResourceTypeCode};
use rakata_generics::Dlg;

use crate::context::LintContext;
use crate::diagnostic::LintDiagnostic;
use crate::rules::range::check_resref_exists;

/// Runs all Phase 2 rules for a typed DLG resource.
pub(crate) fn lint(dlg: &Dlg, ctx: &LintContext<'_>) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();
    diagnostics.extend(referenced_resources_exist(dlg, ctx));
    diagnostics
}

/// **DLG-006 (Resref Existence):** warns when any of the dialogue's
/// referenced resources does not resolve to a real file.
///
/// Top-level checks:
/// - `EndConversation`, `EndConverAbort` -> .ncs (end scripts)
/// - `CameraModel`                       -> .mdl (cutscene camera model)
/// - `AmbientTrack`                      -> .wav (background music)
///
/// Per-stunt and per-node checks:
/// - `StuntList[i].StuntModel`           -> .mdl
/// - `EntryList[i].Script`,
///   `ReplyList[i].Script`               -> .ncs
/// - `EntryList[i].Sound`,
///   `ReplyList[i].Sound`                -> .wav
/// - `EntryList[i].VO_ResRef`,
///   `ReplyList[i].VO_ResRef`            -> .wav (fallback voice-over)
/// - per-link `Active` condition scripts -> .ncs
fn referenced_resources_exist(dlg: &Dlg, ctx: &LintContext<'_>) -> Vec<LintDiagnostic> {
    let ncs = ResourceTypeCode::from(ResourceType::Ncs);
    let mdl = ResourceTypeCode::from(ResourceType::Mdl);
    let wav = ResourceTypeCode::from(ResourceType::Wav);
    let mut diagnostics = Vec::new();

    for (resref, name, kind) in [
        (&dlg.end_conversation, "EndConversation", ncs),
        (&dlg.end_conver_abort, "EndConverAbort", ncs),
        (&dlg.camera_model, "CameraModel", mdl),
        (&dlg.ambient_track, "AmbientTrack", wav),
    ] {
        if let Some(d) = check_resref_exists(ctx, resref, kind, name, "DLG-006") {
            diagnostics.push(d);
        }
    }

    diagnostics.extend(dlg.stunt_list.iter().enumerate().filter_map(|(i, s)| {
        check_resref_exists(
            ctx,
            &s.stunt_model,
            mdl,
            format!("StuntList[{i}].StuntModel"),
            "DLG-006",
        )
    }));

    let mut check_node_list = |list_name: &'static str, nodes: &[rakata_generics::dlg::DlgNode]| {
        for (i, node) in nodes.iter().enumerate() {
            for (resref, suffix, kind) in [
                (&node.script, "Script", ncs),
                (&node.sound, "Sound", wav),
                (&node.vo_resref, "VO_ResRef", wav),
            ] {
                if let Some(d) = check_resref_exists(
                    ctx,
                    resref,
                    kind,
                    format!("{list_name}[{i}].{suffix}"),
                    "DLG-006",
                ) {
                    diagnostics.push(d);
                }
            }
            for (j, link) in node.links.iter().enumerate() {
                if let Some(d) = check_resref_exists(
                    ctx,
                    &link.active,
                    ncs,
                    format!("{list_name}[{i}].Links[{j}].Active"),
                    "DLG-006",
                ) {
                    diagnostics.push(d);
                }
            }
        }
    };

    check_node_list("EntryList", &dlg.entries);
    check_node_list("ReplyList", &dlg.replies);

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_core::ResRef;
    use rakata_extract::{GameVfs, OverrideSource};
    use rakata_generics::dlg::{DlgLink, DlgNode, DlgStunt};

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
    fn missing_top_level_script_emits_warning() {
        let dlg = Dlg {
            end_conversation: ResRef::new("k_missing").expect("valid"),
            ..Dlg::default()
        };
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        let diags = lint(&dlg, &ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "DLG-006");
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["EndConversation".to_string()]
        );
        assert!(diags[0].message.contains(".ncs"));
    }

    #[test]
    fn missing_camera_model_targets_mdl_kind() {
        let dlg = Dlg {
            camera_model: ResRef::new("cam_x").expect("valid"),
            ..Dlg::default()
        };
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        let diags = lint(&dlg, &ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["CameraModel".to_string()]
        );
        assert!(diags[0].message.contains(".mdl"));
    }

    #[test]
    fn per_node_resrefs_use_indexed_field_paths() {
        let dlg = Dlg {
            entries: vec![DlgNode {
                sound: ResRef::new("v_npc01").expect("valid"),
                links: vec![DlgLink {
                    active: ResRef::new("k_cond").expect("valid"),
                    ..DlgLink::default()
                }],
                ..DlgNode::default()
            }],
            ..Dlg::default()
        };
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        let diags = lint(&dlg, &ctx);
        let fields: Vec<String> = diags
            .iter()
            .flat_map(|d| d.fields.iter().map(ToString::to_string))
            .collect();
        assert!(fields.iter().any(|f| *f == "EntryList[0].Sound"));
        assert!(fields.iter().any(|f| *f == "EntryList[0].Links[0].Active"));
    }

    #[test]
    fn stunt_model_uses_mdl_kind() {
        let dlg = Dlg {
            stunt_list: vec![DlgStunt {
                participant: "TANK".into(),
                stunt_model: ResRef::new("s_jedi").expect("valid"),
            }],
            ..Dlg::default()
        };
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        let diags = lint(&dlg, &ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["StuntList[0].StuntModel".to_string()]
        );
        assert!(diags[0].message.contains(".mdl"));
    }

    #[test]
    fn all_referenced_present_emits_no_diagnostic() {
        let dlg = Dlg {
            end_conversation: ResRef::new("k_end").expect("valid"),
            ambient_track: ResRef::new("mus_amb").expect("valid"),
            ..Dlg::default()
        };
        let ncs = ResourceTypeCode::from(ResourceType::Ncs);
        let wav = ResourceTypeCode::from(ResourceType::Wav);
        let overrides = override_source_with(&[("k_end", ncs), ("mus_amb", wav)]);
        let resolver = GameVfs::new().with_override(overrides);
        let ctx = LintContext::new(&resolver);
        assert!(lint(&dlg, &ctx).is_empty());
    }

    #[test]
    fn default_dlg_emits_no_diagnostic() {
        let dlg = Dlg::default();
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        assert!(lint(&dlg, &ctx).is_empty());
    }
}
