//! `save inspect`: show what a mounted save shadows and what it does not.

use std::path::Path;

use rakata_core::{ResRef, ResourceType, ResourceTypeCode};
use rakata_extract::{GameVfs, ResolutionProvenance};

use crate::common::open_game;

/// Mount `save_path` over the install and report tier provenance for
/// everything the save carries, plus one install resource it does not,
/// plus whatever enumeration leaves out.
///
/// Loads `module` (or the save's first module) so the saved per-module
/// state is in scope; without a loaded module the engine would not read
/// it either.
pub fn run(game_dir: &Path, save_path: &Path, module: Option<&str>) {
    let mut game = open_game(game_dir);

    if let Err(error) = game.mount_save(save_path) {
        eprintln!("Failed to mount save: {error}");
        std::process::exit(1);
    }

    report_contents(&game);

    let Some(module_name) = choose_module(&game, module) else {
        eprintln!("\nSave holds no per-module state; nothing to load.");
        report_exclusions(&game);
        return;
    };

    if let Err(error) = game.load_module(&module_name) {
        eprintln!("Failed to load module `{module_name}`: {error}");
        eprintln!("The save has state for it, but the install does not ship it.");
        std::process::exit(1);
    }
    println!("\nLoaded module: {module_name}");

    report_saved_module_state(&game, &module_name);
    report_fallthrough(&game);
    report_flat_resources(&game);
    report_exclusions(&game);
}

/// Prints what the mounted save physically holds.
fn report_contents(game: &GameVfs) {
    let save = game.mounted_save().expect("a save was just mounted");

    println!("Save: {}", save.path().display());
    println!("  modules with saved state: {}", save.module_count());
    println!("  top-level entries:        {}", save.archive().len());
    if save.is_damaged() {
        println!("  DAMAGED: some entries or nested archives are unreadable");
        for defect in save.defects() {
            println!("    unreadable entry: {}", defect.resref);
        }
        for defect in save.module_defects() {
            println!("    unreadable module {}: {}", defect.module, defect.source);
        }
    }
}

/// Picks the module to load: the caller's, or the save's first.
fn choose_module(game: &GameVfs, requested: Option<&str>) -> Option<String> {
    let save = game.mounted_save().expect("a save was just mounted");
    match requested {
        Some(name) => Some(name.to_string()),
        None => {
            // Sorted so a rerun against the same save picks the same module.
            let mut modules: Vec<_> = save.modules().copied().collect();
            modules.sort_unstable();
            modules.first().map(ToString::to_string)
        }
    }
}

/// Resolves every resource the loaded module's saved state carries.
///
/// These are the shadowing cases: each one exists in the install too, and
/// the save's copy is what comes back.
fn report_saved_module_state(game: &GameVfs, module_name: &str) {
    let Ok(module_ref) = ResRef::new(module_name) else {
        return;
    };
    let save = game.mounted_save().expect("a save was just mounted");
    let Some(nested) = save.module(&module_ref) else {
        println!("\nThe save holds no state for `{module_name}`.");
        return;
    };

    println!("\nSaved state for `{module_name}` (shadows the install):");
    // Cloned so the immutable borrow of the save ends before resolving.
    let entries: Vec<(ResRef, ResourceTypeCode)> = nested
        .entries()
        .iter()
        .map(|entry| (entry.resref, entry.resource_type))
        .collect();

    for (resref, resource_type) in entries {
        report_one(game, &resref, resource_type);
    }
}

/// Resolves one resource the save does *not* carry, to show the walk
/// still falls through to the install underneath.
fn report_fallthrough(game: &GameVfs) {
    let Some(module) = game.active_module_handle() else {
        return;
    };
    // Dialogue is a good probe: every module has some, and a save never
    // stores it.
    let dialogue_code = ResourceTypeCode::from(ResourceType::Dlg);
    let probe = module
        .iter_resources(dialogue_code)
        .flatten()
        .map(|(resref, _, _)| resref)
        .next();

    println!("\nA resource the save does not store (falls through):");
    match probe {
        Some(resref) => report_one(game, &resref, dialogue_code),
        None => println!("  (the loaded module ships no dialogue to probe with)"),
    }
}

/// Resolves the save's flat session resources.
///
/// Not filtered to a known set: the engine sweeps its whole working
/// directory into the archive, so incidental files land here too.
fn report_flat_resources(game: &GameVfs) {
    let save = game.mounted_save().expect("a save was just mounted");
    let module_archive = ResourceTypeCode::from(ResourceType::Sav);
    let flat: Vec<(ResRef, ResourceTypeCode)> = save
        .archive()
        .entries()
        .iter()
        .filter(|entry| entry.resource_type != module_archive)
        .map(|entry| (entry.resref, entry.resource_type))
        .collect();

    println!("\nFlat session resources:");
    for (resref, resource_type) in flat {
        report_one(game, &resref, resource_type);
    }
}

/// Prints what enumeration will not report, and why that is not a bug.
fn report_exclusions(game: &GameVfs) {
    println!("\nEnumeration coverage:");
    match game.enumeration_exclusions() {
        Some(excluded) => {
            println!("  {excluded}");
            for module in &excluded.modules {
                println!("    skipped: {module}");
            }
        }
        None => println!("  nothing skipped: the save's saved modules are all in scope"),
    }
}

/// Resolves one `(resref, type)` and prints where it came from.
fn report_one(game: &GameVfs, resref: &ResRef, resource_type: ResourceTypeCode) {
    let label = type_label(resource_type);
    match game.resolve(resref, resource_type) {
        Some(hit) => println!(
            "  {:<18} {:<6} {:>9} bytes  from {}",
            resref.to_string(),
            label,
            hit.data.len(),
            provenance_label(hit.provenance)
        ),
        None => println!(
            "  {:<18} {:<6} {:>9}       unresolved",
            resref.to_string(),
            label,
            "-"
        ),
    }
}

/// Human-facing name for a resource type code, falling back to the raw
/// number for types with no known name (the save's `INVENTORY` sits under
/// the generic type `0`).
fn type_label(resource_type: ResourceTypeCode) -> String {
    match resource_type.known_type() {
        Some(kind) => kind.extension().to_uppercase(),
        None => format!("#{}", resource_type.raw_id()),
    }
}

/// Names the tier a hit came from.
fn provenance_label(provenance: ResolutionProvenance) -> String {
    match provenance {
        ResolutionProvenance::Save { module: Some(name) } => format!("save (module {name})"),
        ResolutionProvenance::Save { module: None } => "save (session)".to_string(),
        ResolutionProvenance::Composite(source) => format!("module ({source:?})"),
        ResolutionProvenance::Override => "override".to_string(),
        ResolutionProvenance::TexturePack(slot) => format!("texture pack ({slot:?})"),
        ResolutionProvenance::KeyBif { bif_index, .. } => format!("chitin (bif {bif_index})"),
    }
}
