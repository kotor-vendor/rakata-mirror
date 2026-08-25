//! Phase 2 range / resource-existence rules for `.are` (area) resources.
//!
//! Dispatched from [`lint_with_context`](crate::lint_with_context)
//! when the GFF file type is `ARE `.

use rakata_core::{ResourceType, ResourceTypeCode};
use rakata_generics::Are;

use crate::context::LintContext;
use crate::diagnostic::LintDiagnostic;
use crate::rules::range::check_resref_exists;

/// Runs all Phase 2 rules for a typed ARE resource.
pub(crate) fn lint(are: &Are, ctx: &LintContext<'_>) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();
    diagnostics.extend(referenced_resources_exist(are, ctx));
    diagnostics
}

/// **ARE-006 (Resref Existence):** warns when any of the area's
/// referenced resources does not resolve.
///
/// Top-level checks:
/// - `OnEnter`, `OnExit`, `OnHeartbeat`, `OnUserDefined` -> .ncs
///
/// Per-room checks:
/// - each `Rooms[i].PartSounds[j].Sound` -> .wav
///
/// Texture references (`DefaultEnvMap`, `Grass_TexName`) and the
/// MiniGame nested model/track/music graph are deferred -- they
/// resolve to engine-specific texture and model packs whose
/// ResourceTypeCode mapping warrants its own audit. They will land
/// in follow-up rules.
fn referenced_resources_exist(are: &Are, ctx: &LintContext<'_>) -> Vec<LintDiagnostic> {
    let ncs = ResourceTypeCode::from(ResourceType::Ncs);
    let wav = ResourceTypeCode::from(ResourceType::Wav);
    let mut diagnostics = Vec::new();

    for (resref, name) in [
        (&are.on_enter, "OnEnter"),
        (&are.on_exit, "OnExit"),
        (&are.on_heartbeat, "OnHeartbeat"),
        (&are.on_user_defined, "OnUserDefined"),
    ] {
        if let Some(d) = check_resref_exists(ctx, resref, ncs, name, "ARE-006") {
            diagnostics.push(d);
        }
    }

    for (i, room) in are.rooms.iter().enumerate() {
        for (j, ps) in room.part_sounds.iter().enumerate() {
            if let Some(d) = check_resref_exists(
                ctx,
                &ps.sound,
                wav,
                format!("Rooms[{i}].PartSounds[{j}].Sound"),
                "ARE-006",
            ) {
                diagnostics.push(d);
            }
        }
    }

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_core::ResRef;
    use rakata_extract::{GameVfs, OverrideSource};
    use rakata_generics::are::{ArePartSound, AreRoom};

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
    fn missing_on_enter_emits_warning() {
        let are = Are {
            on_enter: ResRef::new("k_missing").expect("valid"),
            ..Are::default()
        };
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        let diags = lint(&are, &ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "ARE-006");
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
    fn missing_per_room_part_sound_emits_indexed_field_path() {
        let are = Are {
            rooms: vec![AreRoom {
                room_name: "kor_m02ai_a".into(),
                ambient_scale: 1.0,
                env_audio: 0,
                part_sounds: vec![ArePartSound {
                    looping: false,
                    model_part: String::new(),
                    omen_event: String::new(),
                    sound: ResRef::new("amb_x").expect("valid"),
                }],
            }],
            ..Are::default()
        };
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        let diags = lint(&are, &ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Rooms[0].PartSounds[0].Sound".to_string()]
        );
        assert!(diags[0].message.contains(".wav"));
    }

    #[test]
    fn all_referenced_present_emits_no_diagnostic() {
        let are = Are {
            on_enter: ResRef::new("k_enter").expect("valid"),
            ..Are::default()
        };
        let ncs = ResourceTypeCode::from(ResourceType::Ncs);
        let overrides = override_source_with(&[("k_enter", ncs)]);
        let resolver = GameVfs::new().with_override(overrides);
        let ctx = LintContext::new(&resolver);
        assert!(lint(&are, &ctx).is_empty());
    }

    #[test]
    fn default_are_emits_no_diagnostic() {
        let are = Are::default();
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        assert!(lint(&are, &ctx).is_empty());
    }
}
