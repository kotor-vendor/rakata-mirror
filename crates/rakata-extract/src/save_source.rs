//! Save-game archive mounting.
//!
//! A save game is an archive of archives. `SAVEGAME.sav` is an ERF holding the
//! flat session resources that belong to the playthrough as a whole, plus one
//! nested ERF per visited module:
//!
//! ```text
//! SAVEGAME.sav
//! +- REPUTE      (FAC)      the whole-session faction table, never per-module
//! +- AVAILNPC0-8 (UTC)      one snapshot per recruited companion
//! +- INVENTORY   (type 0)   the party's shared stash
//! +- tar_m02aa   (type 2057) -+- Module (IFO)
//! +- tar_m02af   (type 2057)  +- m02aa  (ARE)
//! +- ...                      +- m02aa  (GIT)
//! ```
//!
//! Each nested archive is keyed by its module resref under resource type
//! `2057`, and carries only the three resources the engine re-saves: the
//! module info, the area static, and the dynamic object state. Everything else
//! a module needs still comes from the install.
//!
//! Two things about that layout catch people out. The archive is named after
//! the *module* while the `ARE` and `GIT` inside it are named after the
//! *area*, and the area name is not derivable from the module name: across a
//! late-game save, `ebo_m41aa` holds area `m12aa`, `liv_m99aa` holds `m50aa`,
//! and `unk_m41ag` holds `152unk`. Look the archive up by module, then probe
//! it with whatever resref the caller asked for.
//! And the flat set above is not closed: both save writers sweep the whole
//! working directory into the archive, so files staged there by unrelated
//! engine paths ride along. A `PC` creature snapshot left behind by a
//! party-swap script action is the known case, and it can appear in a save of
//! any kind.
//!
//! Nothing here reads a payload. The outer archive is indexed from disk and
//! each nested archive is indexed through a window over bytes the outer index
//! already located, so mounting a save costs table parsing rather than the
//! several megabytes a late-game save occupies.
//!
//! This layer sees an archive, never a save folder. Which file inside a folder
//! is the archive, what the sidecars beside it are called, and how a folder
//! name encodes a save slot are all save-domain questions answered a layer up.
//! Taking the archive path directly also means a `SAVEGAME.sav` that never sat
//! in a conforming folder still mounts.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};

use rakata_core::{ResRef, ResourceType, ResourceTypeCode};
use rakata_formats::erf::{ErfBinaryError, ErfIndex, ErfIndexEntry};

use crate::util::trace_debug;

/// Resource type the nested per-module archives are stored under.
const MODULE_ARCHIVE_TYPE: ResourceType = ResourceType::Sav;

/// A mounted save game's archive contents.
///
/// Indexes `SAVEGAME.sav` and every per-module archive nested inside it.
/// Holds no loose sidecar (`savenfo.res`, `PARTYTABLE.res`, `GLOBALVARS.res`,
/// `Screen.tga`): those are separate files that the engine reads without
/// opening the archive at all, and they belong to the save domain rather than
/// to resource resolution. By the same split, this takes the archive's own
/// path; finding that archive inside a save folder is the save domain's job.
#[derive(Debug)]
pub struct SaveSource {
    path: PathBuf,
    archive: ErfIndex<File>,
    /// Each nested archive with the outer table position it occupies, which
    /// is what a rewrite needs to name the entry it is substituting.
    modules: HashMap<ResRef, (usize, ErfIndex<File>)>,
    module_defects: Vec<SaveModuleDefect>,
}

/// A nested module archive that could not be indexed.
///
/// The outer archive stays usable and every other module is still served. What
/// is lost is one module's saved state.
#[derive(Debug)]
pub struct SaveModuleDefect {
    /// Module resref the nested archive was keyed under.
    pub module: ResRef,
    /// Why the nested archive could not be indexed.
    pub source: ErfBinaryError,
}

impl SaveSource {
    /// Mounts the save archive at `path`.
    ///
    /// Indexes the archive, then indexes every nested per-module archive in
    /// place. `path` points at the `SAVEGAME.sav` itself, not at the folder
    /// containing it.
    ///
    /// # Errors
    ///
    /// Returns an error when the archive cannot be opened or its own tables
    /// will not parse. A *nested* archive that will not parse is not an error:
    /// it is recorded in [`Self::module_defects`] and the rest of the save is
    /// served.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", fields(path = %path.as_ref().display())))]
    pub fn open(path: impl AsRef<Path>) -> Result<Self, ErfBinaryError> {
        let path = path.as_ref().to_path_buf();
        let archive = ErfIndex::open(&path)?;

        let module_type = ResourceTypeCode::from(MODULE_ARCHIVE_TYPE);
        let mut modules = HashMap::new();
        let mut module_defects = Vec::new();
        for (position, entry) in archive.entries().iter().enumerate() {
            if entry.resource_type != module_type {
                continue;
            }
            // `None` here means the entry carries a bounds defect, which the
            // outer index already reports through `defects()`. Recording it
            // again as a module defect would double-count the same damage.
            let Some(section) = archive.entry_section(position) else {
                continue;
            };
            match ErfIndex::new(section) {
                // First entry wins on a duplicate module name, matching the
                // archive's own first-match lookup.
                Ok(index) => {
                    modules.entry(entry.resref).or_insert((position, index));
                }
                Err(source) => module_defects.push(SaveModuleDefect {
                    module: entry.resref,
                    source,
                }),
            }
        }

        trace_debug!(
            entries = archive.len(),
            modules = modules.len(),
            module_defects = module_defects.len(),
            "save mounted"
        );

        Ok(Self {
            path,
            archive,
            modules,
            module_defects,
        })
    }

    /// Returns the archive path this was mounted from.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reads a flat session resource by name and type.
    ///
    /// Only the save's own top-level resources are visible here. Content
    /// belonging to a saved module lives in that module's nested archive and
    /// is reached through [`Self::module`], mirroring the engine: a module's
    /// saved state is only in play once that module is loaded.
    ///
    /// # Errors
    ///
    /// Returns `Ok(None)` when the save holds no such resource, and an error
    /// only when a matching entry exists but its bytes cannot be read.
    pub fn resolve(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Result<Option<Vec<u8>>, ErfBinaryError> {
        self.archive.resolve(resref, resource_type)
    }

    /// Returns the nested archive holding `module`'s saved state.
    ///
    /// The returned index carries the module's `IFO`, `ARE` and `GIT` as saved,
    /// which shadow the static versions shipped in the install.
    pub fn module(&self, module: &ResRef) -> Option<&ErfIndex<File>> {
        self.modules.get(module).map(|(_, index)| index)
    }

    /// Returns where `module`'s nested archive sits in the outer entry table.
    ///
    /// What [`rewrite_erf`](rakata_formats::erf::rewrite_erf) takes to name
    /// the entry it substitutes. Read off the mount rather than looked up
    /// again by name, because the two can disagree: a defective entry is
    /// skipped here and would still win a name lookup, and substituting it
    /// would put the new archive over the wrong bytes.
    pub fn module_position(&self, module: &ResRef) -> Option<usize> {
        self.modules.get(module).map(|(position, _)| *position)
    }

    /// Returns whether the save holds state for `module`.
    pub fn has_module(&self, module: &ResRef) -> bool {
        self.modules.contains_key(module)
    }

    /// Iterates the modules the save holds state for, in unspecified order.
    pub fn modules(&self) -> impl Iterator<Item = &ResRef> + '_ {
        self.modules.keys()
    }

    /// Returns the number of modules the save holds state for.
    pub fn module_count(&self) -> usize {
        self.modules.len()
    }

    /// Returns the indexed top-level archive.
    ///
    /// Exposed for tooling that inspects the save's raw contents; resolution
    /// should go through [`Self::resolve`] and [`Self::module`].
    pub fn archive(&self) -> &ErfIndex<File> {
        &self.archive
    }

    /// Iterates the top-level entries whose bytes cannot be read.
    pub fn defects(&self) -> impl Iterator<Item = &ErfIndexEntry> + '_ {
        self.archive.defects().map(|(_, entry, _)| entry)
    }

    /// Returns the nested module archives that could not be indexed.
    pub fn module_defects(&self) -> &[SaveModuleDefect] {
        &self.module_defects
    }

    /// Returns whether any part of the save was unreadable.
    ///
    /// Covers both a damaged top-level entry and a nested module archive whose
    /// tables would not parse.
    pub fn is_damaged(&self) -> bool {
        self.archive.has_defects() || !self.module_defects.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AUTOSAVE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/saves/000001 - AUTOSAVE/SAVEGAME.sav"
    );
    const QUICKSAVE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/saves/000000 - QUICKSAVE/SAVEGAME.sav"
    );
    const GAME6: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/saves/000007 - Game6/SAVEGAME.sav"
    );

    fn resref(value: &str) -> ResRef {
        ResRef::new(value).expect("test resref is valid")
    }

    #[test]
    fn mounts_a_save_and_finds_its_modules() {
        let save = SaveSource::open(GAME6).expect("fixture save mounts");

        // The smallest fixture is one module deep.
        assert_eq!(save.module_count(), 1);
        assert!(!save.is_damaged());
    }

    #[test]
    fn a_late_game_save_holds_every_visited_module() {
        let save = SaveSource::open(AUTOSAVE).expect("fixture save mounts");

        assert_eq!(save.module_count(), 14);
        assert!(!save.is_damaged());
    }

    #[test]
    fn nested_module_archives_index_in_place() {
        let save = SaveSource::open(QUICKSAVE).expect("fixture save mounts");
        let module = save
            .modules()
            .next()
            .copied()
            .expect("quicksave holds at least one module");

        let nested = save.module(&module).expect("module was just enumerated");

        // Every saved module carries the same three resources.
        assert!(nested.contains(&resref("module"), ResourceType::Ifo.into()));
        assert!(nested
            .entries()
            .iter()
            .any(|entry| entry.resource_type == ResourceType::Git.into()));
    }

    #[test]
    fn module_lookup_ignores_case() {
        let save = SaveSource::open(GAME6).expect("fixture save mounts");
        let module = save.modules().next().copied().expect("one module");

        let upper = ResRef::new(module.to_string().to_ascii_uppercase())
            .expect("uppercased resref is valid");

        assert!(save.has_module(&upper));
    }

    #[test]
    fn flat_session_resources_resolve_from_the_top_level() {
        let save = SaveSource::open(AUTOSAVE).expect("fixture save mounts");

        let repute = save
            .resolve(&resref("repute"), ResourceType::Fac.into())
            .expect("faction table is readable")
            .expect("every save carries one global faction table");

        assert!(!repute.is_empty());
    }

    #[test]
    fn companion_snapshots_are_flat_resources() {
        let save = SaveSource::open(AUTOSAVE).expect("fixture save mounts");

        let companions = (0..9)
            .filter(|slot| {
                save.archive().contains(
                    &resref(&format!("availnpc{slot}")),
                    ResourceType::Utc.into(),
                )
            })
            .count();

        // A late-game save has most of the nine companion slots filled.
        assert_eq!(companions, 9);
    }

    #[test]
    fn module_content_is_not_visible_at_the_top_level() {
        let save = SaveSource::open(GAME6).expect("fixture save mounts");

        // The saved GIT lives inside the module's nested archive. Resolving it
        // flat must miss, or a save would shadow module content for modules
        // the player never actually loaded.
        let module = save.modules().next().copied().expect("one module");
        let found = save
            .resolve(&module, ResourceType::Git.into())
            .expect("lookup runs");

        assert!(found.is_none());
    }

    #[test]
    fn an_archive_outside_a_save_folder_still_mounts() {
        // Taking the archive path rather than the folder means a loose
        // SAVEGAME.sav, or one recovered from a backup, needs no conforming
        // folder around it to be readable.
        let temp = tempfile::tempdir().expect("temp dir");
        let loose = temp.path().join("recovered.sav");
        std::fs::copy(GAME6, &loose).expect("copy fixture archive");

        let save = SaveSource::open(&loose).expect("loose archive mounts");

        assert_eq!(save.module_count(), 1);
        assert_eq!(save.path(), loose);
    }

    #[test]
    fn a_file_that_is_not_an_archive_is_rejected() {
        let temp = tempfile::tempdir().expect("temp dir");
        let bogus = temp.path().join("SAVEGAME.sav");
        std::fs::write(&bogus, b"not an archive").expect("write bogus archive");

        assert!(SaveSource::open(&bogus).is_err());
    }
}
