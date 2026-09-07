//! Phase 2 range / resource-existence rules for `.git` (game-instance)
//! resources.
//!
//! Dispatched from [`lint_with_context`](crate::lint_with_context)
//! when the GFF file type is `GIT `.

use rakata_core::{ResourceType, ResourceTypeCode};
use rakata_generics::Git;

use crate::context::LintContext;
use crate::diagnostic::LintDiagnostic;
use crate::rules::range::check_resref_exists;

/// Runs all Phase 2 rules for a typed GIT resource.
pub(crate) fn lint(git: &Git, ctx: &LintContext<'_>) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();
    diagnostics.extend(referenced_templates_exist(git, ctx));
    diagnostics
}

/// **GIT-006 (Template Resref Existence):** warns when any instance
/// in the area's lists points to a `TemplateResRef` that does not
/// resolve to its expected typed template file.
///
/// GIT instances are spawned at runtime by reading the named template
/// file from the override / module / chitin tree. A missing template
/// either crashes the area load (for required object types) or
/// silently drops the instance (for soft-fail types).
///
/// Per-list type mapping:
/// - Creature List[].TemplateResRef -> .utc
/// - List[].TemplateResRef          -> .uti  (item instances)
/// - Door List[].TemplateResRef     -> .utd
/// - Placeable List[].TemplateResRef -> .utp
/// - SoundList[].TemplateResRef     -> .uts
/// - TriggerList[].TemplateResRef   -> .utt
/// - StoreList[].ResRef             -> .utm
/// - Encounter List[].TemplateResRef -> .ute
///
/// Waypoints are the one list with a `TemplateResRef` this rule skips on
/// purpose. `LoadWaypoint` never looks the field up under any path, so a
/// waypoint pointing at a missing file is not a defect: nothing was going
/// to open it. Every vanilla waypoint carries one regardless.
///
/// Trigger `LinkedToModule` (area transition target) is not checked here --
/// module-file resolution is outside the GameVfs's
/// `(resref, ResourceTypeCode)` API.
fn referenced_templates_exist(git: &Git, ctx: &LintContext<'_>) -> Vec<LintDiagnostic> {
    let utc = ResourceTypeCode::from(ResourceType::Utc);
    let uti = ResourceTypeCode::from(ResourceType::Uti);
    let utd = ResourceTypeCode::from(ResourceType::Utd);
    let utp = ResourceTypeCode::from(ResourceType::Utp);
    let uts = ResourceTypeCode::from(ResourceType::Uts);
    let utt = ResourceTypeCode::from(ResourceType::Utt);
    let utm = ResourceTypeCode::from(ResourceType::Utm);
    let ute = ResourceTypeCode::from(ResourceType::Ute);

    let mut diagnostics = Vec::new();

    // Only static placements carry a `TemplateResRef` to validate. A savegame
    // GIT stores full snapshots with no template to resolve, so there is
    // nothing here for this rule to check.
    let static_creatures = git.creatures.as_static().unwrap_or(&[]);
    diagnostics.extend(static_creatures.iter().enumerate().filter_map(|(i, c)| {
        check_resref_exists(
            ctx,
            &c.template_resref,
            utc,
            format!("Creature List[{i}].TemplateResRef"),
            "GIT-006",
        )
    }));
    let static_items = git.items.as_static().unwrap_or(&[]);
    diagnostics.extend(static_items.iter().enumerate().filter_map(|(i, item)| {
        check_resref_exists(
            ctx,
            &item.template_resref,
            uti,
            format!("List[{i}].TemplateResRef"),
            "GIT-006",
        )
    }));
    let static_doors = git.doors.as_static().unwrap_or(&[]);
    diagnostics.extend(static_doors.iter().enumerate().filter_map(|(i, d)| {
        check_resref_exists(
            ctx,
            &d.template_resref,
            utd,
            format!("Door List[{i}].TemplateResRef"),
            "GIT-006",
        )
    }));
    let static_placeables = git.placeables.as_static().unwrap_or(&[]);
    diagnostics.extend(static_placeables.iter().enumerate().filter_map(|(i, p)| {
        check_resref_exists(
            ctx,
            &p.template_resref,
            utp,
            format!("Placeable List[{i}].TemplateResRef"),
            "GIT-006",
        )
    }));
    let static_sounds = git.sounds.as_static().unwrap_or(&[]);
    diagnostics.extend(static_sounds.iter().enumerate().filter_map(|(i, s)| {
        check_resref_exists(
            ctx,
            &s.template_resref,
            uts,
            format!("SoundList[{i}].TemplateResRef"),
            "GIT-006",
        )
    }));
    let static_triggers = git.triggers.as_static().unwrap_or(&[]);
    diagnostics.extend(static_triggers.iter().enumerate().filter_map(|(i, t)| {
        check_resref_exists(
            ctx,
            &t.template_resref,
            utt,
            format!("TriggerList[{i}].TemplateResRef"),
            "GIT-006",
        )
    }));
    let static_stores = git.stores.as_static().unwrap_or(&[]);
    diagnostics.extend(static_stores.iter().enumerate().filter_map(|(i, s)| {
        check_resref_exists(
            ctx,
            &s.resref,
            utm,
            format!("StoreList[{i}].ResRef"),
            "GIT-006",
        )
    }));
    diagnostics.extend(git.encounters.iter().enumerate().filter_map(|(i, e)| {
        check_resref_exists(
            ctx,
            // A saved encounter carries the whole object and names no
            // blueprint, so there is nothing here to resolve.
            e.template_resref.as_ref()?,
            ute,
            format!("Encounter List[{i}].TemplateResRef"),
            "GIT-006",
        )
    }));

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_core::ResRef;
    use rakata_extract::{GameVfs, OverrideSource};
    use rakata_generics::git::{
        GitCreature, GitCreatures, GitDoor, GitDoors, GitItem, GitItems, GitStore, GitStores,
    };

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
    fn missing_creature_template_emits_diagnostic() {
        let git = Git {
            creatures: GitCreatures::Static(vec![GitCreature {
                template_resref: ResRef::new("g_missing").expect("valid resref"),
                ..GitCreature::default()
            }]),
            ..Git::default()
        };
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        let diags = lint(&git, &ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "GIT-006");
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Creature List[0].TemplateResRef".to_string()]
        );
        assert!(diags[0].message.contains(".utc"));
    }

    #[test]
    fn present_template_emits_no_diagnostic() {
        let git = Git {
            creatures: GitCreatures::Static(vec![GitCreature {
                template_resref: ResRef::new("g_present").expect("valid resref"),
                ..GitCreature::default()
            }]),
            ..Git::default()
        };
        let utc = ResourceTypeCode::from(ResourceType::Utc);
        let overrides = override_source_with(&[("g_present", utc)]);
        let resolver = GameVfs::new().with_override(overrides);
        let ctx = LintContext::new(&resolver);
        assert!(lint(&git, &ctx).is_empty());
    }

    #[test]
    fn store_uses_resref_field_path() {
        let git = Git {
            stores: GitStores::Static(vec![GitStore {
                resref: ResRef::new("merchant_x").expect("valid resref"),
                ..GitStore::default()
            }]),
            ..Git::default()
        };
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        let diags = lint(&git, &ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["StoreList[0].ResRef".to_string()]
        );
        assert!(diags[0].message.contains(".utm"));
    }

    #[test]
    fn item_uses_uti_kind() {
        let git = Git {
            items: GitItems::Static(vec![GitItem {
                template_resref: ResRef::new("g_w_blade").expect("valid resref"),
                ..GitItem::default()
            }]),
            ..Git::default()
        };
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        let diags = lint(&git, &ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["List[0].TemplateResRef".to_string()]
        );
        assert!(diags[0].message.contains(".uti"));
    }

    #[test]
    fn missing_door_template_emits_diagnostic() {
        // The rule skipped doors on the belief that door placements are
        // inlined with no template to resolve. They are not: every vanilla
        // door names a `.utd`, so a mod shipping a door pointing at a
        // missing blueprint used to pass clean.
        let git = Git {
            doors: GitDoors::Static(vec![GitDoor {
                template_resref: ResRef::new("door_missing").expect("valid resref"),
                ..GitDoor::default()
            }]),
            ..Git::default()
        };
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        let diags = lint(&git, &ctx);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].rule_id, "GIT-006");
        assert_eq!(
            diags[0]
                .fields
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec!["Door List[0].TemplateResRef".to_string()]
        );
        assert!(diags[0].message.contains(".utd"));
    }

    #[test]
    fn present_door_template_emits_no_diagnostic() {
        let git = Git {
            doors: GitDoors::Static(vec![GitDoor {
                template_resref: ResRef::new("door_present").expect("valid resref"),
                ..GitDoor::default()
            }]),
            ..Git::default()
        };
        let utd = ResourceTypeCode::from(ResourceType::Utd);
        let overrides = override_source_with(&[("door_present", utd)]);
        let resolver = GameVfs::new().with_override(overrides);
        let ctx = LintContext::new(&resolver);
        assert!(lint(&git, &ctx).is_empty());
    }

    #[test]
    fn empty_git_emits_no_diagnostic() {
        let git = Git::default();
        let resolver = GameVfs::new();
        let ctx = LintContext::new(&resolver);
        assert!(lint(&git, &ctx).is_empty());
    }
}
