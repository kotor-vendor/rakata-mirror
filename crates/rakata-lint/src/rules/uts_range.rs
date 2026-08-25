//! Phase 2 range / resource-existence rules for `.uts` (sound)
//! resources.
//!
//! These rules require a [`LintContext`] to resolve referenced
//! resources. Dispatched from
//! [`lint_with_context`](crate::lint_with_context) when the GFF file
//! type is `UTS `.

use rakata_core::{ResourceType, ResourceTypeCode};
use rakata_generics::Uts;

use crate::context::LintContext;
use crate::diagnostic::LintDiagnostic;
use crate::rules::range::check_resref_exists;

/// Runs all Phase 2 rules for a typed UTS resource.
pub(crate) fn lint(uts: &Uts, ctx: &LintContext<'_>) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();
    diagnostics.extend(referenced_sounds_exist(uts, ctx));
    diagnostics
}

/// **UTS-006 (Sound References):** warns when an entry in the
/// `Sounds` list points to a `Sound` resref that does not resolve to
/// a `.wav` resource in any configured source.
///
/// The engine silently drops sounds whose backing files are missing
/// (audited as the `UTS-002` audio-integrity Phase 1 rule for blank
/// entries); this rule catches the inverse case where the entry name
/// is non-blank but the underlying file is absent.
fn referenced_sounds_exist(uts: &Uts, ctx: &LintContext<'_>) -> Vec<LintDiagnostic> {
    let wav_kind = ResourceTypeCode::from(ResourceType::Wav);
    uts.sounds
        .iter()
        .enumerate()
        .filter_map(|(i, sound)| {
            check_resref_exists(
                ctx,
                &sound.sound,
                wav_kind,
                format!("Sounds[{i}].Sound"),
                "UTS-006",
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_core::ResRef;
    use rakata_extract::{GameVfs, OverrideSource};
    use rakata_generics::uts::UtsSound;

    fn uts_with_sounds(resrefs: &[&str]) -> Uts {
        Uts {
            sounds: resrefs
                .iter()
                .map(|r| UtsSound {
                    sound: ResRef::new(r).expect("valid resref in test fixture"),
                })
                .collect(),
            ..Uts::default()
        }
    }

    fn override_source_with_wavs(resrefs: &[&str]) -> OverrideSource {
        let kind = ResourceTypeCode::from(ResourceType::Wav);
        let mut source = OverrideSource::new();
        for r in resrefs {
            source
                .add_entry(r, kind, vec![0u8; 4], "test")
                .expect("add wav entry");
        }
        source
    }

    #[test]
    fn all_sounds_present_emits_no_diagnostic() {
        let uts = uts_with_sounds(&["beep", "boop"]);
        let overrides = override_source_with_wavs(&["beep", "boop"]);
        let resolver = GameVfs::new().with_override(overrides);
        let ctx = LintContext::new(&resolver);
        assert!(lint(&uts, &ctx).is_empty());
    }

    #[test]
    fn missing_sound_emits_uts_006_warning() {
        let uts = uts_with_sounds(&["present", "absent"]);
        let overrides = override_source_with_wavs(&["present"]);
        let resolver = GameVfs::new().with_override(overrides);
        let ctx = LintContext::new(&resolver);
        let diags = lint(&uts, &ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "UTS-006");
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Sounds[1].Sound".to_string()]
        );
        assert!(diags[0].message.contains("absent"));
        assert!(diags[0].message.contains(".wav"));
    }

    #[test]
    fn blank_sound_entry_does_not_emit_diagnostic() {
        // UTS-002 (Phase 1) covers blank entries; the existence rule
        // must skip them so we don't double-flag.
        let uts = Uts {
            sounds: vec![UtsSound {
                sound: ResRef::blank(),
            }],
            ..Uts::default()
        };
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        assert!(lint(&uts, &ctx).is_empty());
    }

    #[test]
    fn empty_sound_list_skips_entirely() {
        let uts = Uts::default();
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        assert!(lint(&uts, &ctx).is_empty());
    }
}
