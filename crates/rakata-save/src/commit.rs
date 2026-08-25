//! Writing a save back, one staged file at a time.
//!
//! # Nothing is written that was not staged
//!
//! There is no dirty tracking. A caller says which files change and supplies
//! their bytes, and every other file in the folder is left exactly where it
//! is. That is not an optimisation: re-encoding a file nobody asked to change
//! is how a round trip loses what a reader did not model, and a save is the
//! one place that loss is unrecoverable.
//!
//! The same rule holds inside the archive, where it costs more to keep. A
//! staged resource is substituted into `SAVEGAME.sav` by
//! [`rewrite_erf`](rakata_formats::erf::rewrite_erf), which copies every entry
//! it was not asked to change as bytes. A byte copy does not have to
//! understand what it is copying, so a resource this crate cannot parse comes
//! out the far side intact.
//!
//! # Staging takes bytes
//!
//! Never a typed view. A view models what the engine reads and drops the rest,
//! so staging one would discard every field it does not know about, which is
//! the failure [`GffDocument`](rakata_formats::GffDocument) exists to prevent
//! arriving by another door. A caller holding a document passes
//! `document.save()?`; a caller holding a view passes the output of the view's
//! own `author_` function and has thereby said what they are doing.
//!
//! # The archive is rebuilt around what changed
//!
//! Module state lives in an archive nested inside `SAVEGAME.sav`, so editing
//! one module's `GIT` means writing two archives. Only the nested archive
//! holding a staged resource is rebuilt; a save carries one per module the
//! player visited and the rest are copied whole, never opened and never
//! re-encoded.
//!
//! The outer file is streamed rather than assembled, so the only archive this
//! holds whole is a nested one it actually changed. That file does change
//! beyond the entry that was staged: a rebuilt nested archive is a different
//! size, so its payload moves and every payload after it shifts. What does not
//! move is the header, the localized string block and the key table, which are
//! sized from the entry counts alone and are copied verbatim.
//!
//! Which resources a save holds is not something a commit changes. Editing a
//! creature changes a `GIT`'s bytes, not which modules the player visited, so
//! staging a resource the archive does not already carry is refused rather
//! than added.
//!
//! # Write everything, then rename everything
//!
//! Each staged file is written to a temp beside its target and flushed to disk
//! before any rename happens. So a failure while writing leaves the save
//! untouched, and the only window where the folder can be half-updated is the
//! rename sequence itself.
//!
//! That window is real and is not closed here. Per-file rename makes each file
//! whole and gives no atomicity across files, so a crash between two renames
//! leaves a folder that is wrong rather than corrupt. Closing it would mean
//! swapping the whole directory, which costs copying every untouched file in
//! the save. The honest position is that the window exists and is small.
//!
//! # A temp left behind says what it is
//!
//! A commit that dies mid-write can leave a `<name>.rakata-new` in the folder.
//! It is inert, and [`files`](crate::files) reports it as
//! [`Leftover`](crate::SaveFileKind::Leftover) rather than as something
//! unrecognised, so a caller copying the save does not put one in a backup and
//! can delete it knowing what it was.
//!
//! The name is derived from the target rather than made unique, so a leftover
//! is replaced by the next attempt instead of accumulating. Two commits
//! running against one folder at once would collide, and serialising that is
//! the caller's.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use thiserror::Error;

use rakata_core::fs::find_case_insensitive_file;
use rakata_core::{ResRef, ResourceTypeCode};
use rakata_extract::SaveSource;
use rakata_formats::erf::{rewrite_erf, rewrite_erf_to_vec, ErfRewriteError};

use crate::files::{self, SaveFile, ARCHIVE_NAME};
use crate::mounted::MountedSaveError;

/// One outer-table substitution: where it goes, and the bytes to put there.
///
/// Borrowed for a resource staged as it is, owned for a nested module archive
/// this had to rebuild.
type Substitution<'a> = (usize, Cow<'a, [u8]>);

/// Suffix marking a file this library is part-way through writing.
pub(crate) const TEMP_SUFFIX: &str = ".rakata-new";

/// Which file a staged change replaces.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum StagedTarget {
    /// A loose file in the save folder, named as the engine names it.
    ///
    /// The name is matched case-insensitively against what is on disk and
    /// written back in the engine's own spelling, so a folder that has been
    /// through a save manager does not gain a second file differing only in
    /// case.
    Sidecar(String),
    /// A resource stored directly in `SAVEGAME.sav`.
    ///
    /// Named without a resource type, which is how the engine reads these and
    /// the only key the flat set shares: the party stash is filed under the
    /// generic type `0` rather than one of its own.
    Session(ResRef),
    /// A resource inside one module's nested archive.
    ///
    /// Named by type rather than by resref because the `ARE` and `GIT` inside
    /// carry the *area's* name, which the module's name does not give, and a
    /// nested archive holds one resource of each type.
    Module {
        /// The module whose saved state changes.
        module: ResRef,
        /// Which of its resources.
        resource: ResourceTypeCode,
    },
}

impl StagedTarget {
    /// Whether writing this means rebuilding the save's archive.
    fn is_in_archive(&self) -> bool {
        match self {
            Self::Sidecar(_) => false,
            Self::Session(_) | Self::Module { .. } => true,
        }
    }
}

/// What went wrong committing a save.
#[derive(Debug, Error)]
pub enum CommitError {
    /// A temp could not be written, so nothing was renamed and the save is
    /// untouched.
    #[error("could not write `{}`: {source}", .path.display())]
    Write {
        /// The temp being written.
        path: PathBuf,
        /// Why it failed.
        source: std::io::Error,
    },
    /// A rename failed part-way through the sequence.
    ///
    /// The save is in the window this module documents: files renamed before
    /// this one are new, the rest are old, and nothing in the folder says the
    /// two disagree.
    #[error("could not move `{}` into place: {source}; {renamed} file(s) were already replaced", .path.display())]
    Rename {
        /// The target that could not be replaced.
        path: PathBuf,
        /// How many files had already been replaced when this failed.
        renamed: usize,
        /// Why it failed.
        source: std::io::Error,
    },
    /// A staged change names a module the save holds no state for.
    ///
    /// The save is untouched. Adding the module is not on offer: the engine
    /// writes a module's archive when the player leaves it, and inventing one
    /// here produces a save no playthrough could have reached.
    #[error("the save holds no state for module `{module}`")]
    NoSuchModule {
        /// The module that was named.
        module: ResRef,
    },
    /// A staged change names a top-level resource the archive does not hold.
    ///
    /// The save is untouched.
    #[error("the save's archive holds no `{resref}`")]
    NoSuchSessionResource {
        /// The resource that was named.
        resref: ResRef,
    },
    /// A staged change names a resource a module's archive does not hold.
    ///
    /// The save is untouched. An `ARE` is the ordinary case: the engine skips
    /// it for an NWM module, so that module's archive genuinely has none.
    #[error("`{module}`'s saved state holds no resource of type {}", .resource.raw_id())]
    NoSuchModuleResource {
        /// The module whose archive was looked in.
        module: ResRef,
        /// The type that was named.
        resource: ResourceTypeCode,
    },
    /// An archive could not be assembled around its staged resources.
    ///
    /// The save is untouched.
    #[error("the save's archive could not be assembled: {source}")]
    Rebuild {
        /// Why the rewrite failed.
        source: ErfRewriteError,
    },
    /// The save was written and the handle could not be brought up to date.
    ///
    /// The commit itself succeeded and every staged file is on disk. What
    /// failed is re-reading the folder afterwards, so what this reports is a
    /// handle that must not be used again rather than a save that was damaged.
    #[error("the save was written and could not be re-read: {source}")]
    Reopen {
        /// Why the save would not re-open.
        source: Box<MountedSaveError>,
    },
}

/// Files staged for the next commit.
#[derive(Debug, Default)]
pub struct Staged {
    entries: BTreeMap<StagedTarget, Vec<u8>>,
}

impl Staged {
    /// Stages `bytes` as the whole contents of a loose file.
    ///
    /// Staging the same target twice replaces the earlier bytes: a caller
    /// changing their mind is ordinary, and keeping both would mean the commit
    /// deciding which they meant.
    pub fn sidecar(&mut self, name: impl Into<String>, bytes: Vec<u8>) {
        self.entries
            .insert(StagedTarget::Sidecar(name.into()), bytes);
    }

    /// Stages `bytes` as a resource stored directly in `SAVEGAME.sav`.
    ///
    /// `REPUTE`, `AVAILNPC0` through `AVAILNPC8` and `INVENTORY` are the ones
    /// the engine writes, and the set is not closed: both save writers sweep
    /// the working directory into the archive, so a save can carry more.
    ///
    /// Replaces a resource the archive already holds. Committing one it does
    /// not fails with [`CommitError::NoSuchSessionResource`].
    pub fn session_resource(&mut self, resref: ResRef, bytes: Vec<u8>) {
        self.entries.insert(StagedTarget::Session(resref), bytes);
    }

    /// Stages `bytes` as one resource of `module`'s saved state.
    ///
    /// By type rather than by name, matching
    /// [`SavedModule`](crate::SavedModule): the `ARE` and `GIT` a nested
    /// archive holds are named after the area, and the area name is not
    /// derivable from the module name.
    ///
    /// Committing this rebuilds `module`'s nested archive and the outer file
    /// around it. Every other module's archive is copied whole.
    pub fn module_resource(
        &mut self,
        module: ResRef,
        resource: impl Into<ResourceTypeCode>,
        bytes: Vec<u8>,
    ) {
        self.entries.insert(
            StagedTarget::Module {
                module,
                resource: resource.into(),
            },
            bytes,
        );
    }

    /// What this commit would write, in the order it would write it.
    ///
    /// The other half of [`MountedSave::files`](crate::MountedSave::files):
    /// that one answers what the save consists of, this one answers what is
    /// about to change.
    pub fn targets(&self) -> impl Iterator<Item = &StagedTarget> {
        self.entries.keys()
    }

    /// Whether anything is staged.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Forgets everything staged.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// The files this commit would replace, resolved against `folder`.
    ///
    /// Files rather than targets: any number of staged resources land in the
    /// one `SAVEGAME.sav`, and this is the set a caller compares against
    /// [`MountedSave::files`](crate::MountedSave::files). Sorted by path, the
    /// way that one is.
    ///
    /// A staged sidecar that does not exist yet resolves to the engine's
    /// spelling of its name, so staging one creates it.
    pub(crate) fn dirty_files(&self, folder: &Path) -> Vec<SaveFile> {
        let mut files: Vec<SaveFile> = self
            .entries
            .keys()
            .map(|target| {
                let path = target_path(folder, target);
                let kind = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .map_or(files::SaveFileKind::Unrecognised, files::classify);
                SaveFile { path, kind }
            })
            .collect();
        files.sort_by(|a, b| a.path.cmp(&b.path));
        files.dedup_by(|a, b| a.path == b.path);
        files
    }

    /// Whether anything staged lands inside `SAVEGAME.sav`.
    fn touches_archive(&self) -> bool {
        self.entries.keys().any(StagedTarget::is_in_archive)
    }

    /// Writes every staged file into `folder`, rebuilding `save`'s archive
    /// when something staged lands inside it.
    ///
    /// Returns the targets replaced, in the order they were replaced.
    ///
    /// # Errors
    ///
    /// Everything except [`CommitError::Rename`] leaves the save untouched.
    /// That one means some files are new and some are old; the error says how
    /// many.
    pub(crate) fn commit_into(
        &self,
        folder: &Path,
        save: &SaveSource,
    ) -> Result<Vec<PathBuf>, CommitError> {
        // Phase one. Everything reaches the disk before anything moves, so a
        // failure here cannot leave the folder half-updated.
        let mut pending: Vec<(PathBuf, PathBuf)> = Vec::new();
        for (target, bytes) in self
            .entries
            .iter()
            .filter(|(target, _)| !target.is_in_archive())
        {
            let path = target_path(folder, target);
            let temp = temp_beside(&path);
            if let Err(source) = write_and_flush(&temp, bytes) {
                let failure = CommitError::Write {
                    path: temp.clone(),
                    source,
                };
                return Err(discard(&pending, &temp, failure));
            }
            pending.push((temp, path));
        }
        if self.touches_archive() {
            let path = archive_path(folder);
            let temp = temp_beside(&path);
            if let Err(error) = self.write_archive(save, &temp) {
                return Err(discard(&pending, &temp, error));
            }
            pending.push((temp, path));
        }

        // Phase two. Each rename replaces one whole file; nothing here makes
        // the sequence itself atomic, which is the window the module docs name.
        let mut replaced = Vec::new();
        for (index, (temp, path)) in pending.iter().enumerate() {
            if let Err(source) = fs::rename(temp, path) {
                for (temp, _) in &pending[index..] {
                    let _ = fs::remove_file(temp);
                }
                return Err(CommitError::Rename {
                    path: path.clone(),
                    renamed: replaced.len(),
                    source,
                });
            }
            replaced.push(path.clone());
        }
        Ok(replaced)
    }

    /// Streams the rebuilt archive into `temp`.
    ///
    /// Resolution happens before the file is created, so a staged change that
    /// names nothing leaves no temp behind to be cleaned up.
    fn write_archive(&self, save: &SaveSource, temp: &Path) -> Result<(), CommitError> {
        let planned = self.plan(save)?;
        let file = fs::File::create(temp).map_err(|source| CommitError::Write {
            path: temp.to_path_buf(),
            source,
        })?;
        let mut writer = std::io::BufWriter::new(file);
        rewrite_erf(
            save.archive(),
            planned.iter().map(|(at, bytes)| (*at, bytes.as_ref())),
            &mut writer,
        )
        .map_err(|source| rewrite_failure(temp, source))?;
        writer.flush().map_err(|source| CommitError::Write {
            path: temp.to_path_buf(),
            source,
        })?;
        writer
            .get_ref()
            .sync_all()
            .map_err(|source| CommitError::Write {
                path: temp.to_path_buf(),
                source,
            })
    }

    /// Resolves every staged archive change into outer-table substitutions.
    ///
    /// A module's nested archive is rebuilt here, once, however many of its
    /// resources were staged, and the result becomes one substitution in the
    /// outer archive.
    ///
    /// That nested archive is the only thing on this path held whole, because
    /// it *is* the bytes the outer substitution writes. The outer archive is
    /// streamed an entry at a time, so a save that runs to megabytes never
    /// sits in memory to have two fields changed.
    fn plan<'a>(&'a self, save: &SaveSource) -> Result<Vec<Substitution<'a>>, CommitError> {
        let outer = save.archive();
        let mut planned: Vec<Substitution<'a>> = Vec::new();
        let mut by_module: BTreeMap<ResRef, Vec<(usize, &'a [u8])>> = BTreeMap::new();

        for (target, bytes) in &self.entries {
            match target {
                StagedTarget::Sidecar(_) => {}
                StagedTarget::Session(resref) => {
                    // By name alone. The flat set spans three resource types
                    // and one of them is the untyped `0` the party stash sits
                    // under, so the name is the only key all three share.
                    let at = outer
                        .entries()
                        .iter()
                        .position(|entry| entry.resref == *resref)
                        .ok_or(CommitError::NoSuchSessionResource { resref: *resref })?;
                    planned.push((at, Cow::Borrowed(bytes.as_slice())));
                }
                StagedTarget::Module { module, resource } => {
                    let index = save
                        .module(module)
                        .ok_or(CommitError::NoSuchModule { module: *module })?;
                    // By type. A nested archive holds one resource of each,
                    // and the two named after the area cannot be reached
                    // through the module's own name.
                    let at = index
                        .entries()
                        .iter()
                        .position(|entry| entry.resource_type == *resource)
                        .ok_or(CommitError::NoSuchModuleResource {
                            module: *module,
                            resource: *resource,
                        })?;
                    by_module
                        .entry(*module)
                        .or_default()
                        .push((at, bytes.as_slice()));
                }
            }
        }

        for (module, substitutions) in by_module {
            let index = save
                .module(&module)
                .expect("the loop above resolved this module or returned");
            let rebuilt = rewrite_erf_to_vec(index, substitutions)
                .map_err(|source| CommitError::Rebuild { source })?;
            let at = save
                .module_position(&module)
                .expect("a module the mount serves has a position in the outer table");
            planned.push((at, Cow::Owned(rebuilt)));
        }

        Ok(planned)
    }
}

/// Where a staged target lands in `folder`.
///
/// Everything inside the archive resolves to the one archive file, which is
/// what makes any number of staged resources a single write.
fn target_path(folder: &Path, target: &StagedTarget) -> PathBuf {
    match target {
        StagedTarget::Sidecar(name) => find_case_insensitive_file(folder, name)
            .ok()
            .flatten()
            .unwrap_or_else(|| folder.join(files::engine_casing(name))),
        StagedTarget::Session(_) | StagedTarget::Module { .. } => archive_path(folder),
    }
}

/// Where the save's archive sits in `folder`, in whatever casing it is spelled.
fn archive_path(folder: &Path) -> PathBuf {
    find_case_insensitive_file(folder, ARCHIVE_NAME)
        .ok()
        .flatten()
        .unwrap_or_else(|| folder.join(ARCHIVE_NAME))
}

/// Removes the temps a failed commit left, and hands back its error.
fn discard(pending: &[(PathBuf, PathBuf)], current: &Path, error: CommitError) -> CommitError {
    for (temp, _) in pending {
        let _ = fs::remove_file(temp);
    }
    let _ = fs::remove_file(current);
    error
}

/// Turns a rewrite failure into a commit failure.
///
/// A stream that fails on I/O is a write failure like any other and arrives as
/// one, so a caller reads the same guarantee off it: nothing has been renamed.
fn rewrite_failure(temp: &Path, source: ErfRewriteError) -> CommitError {
    match source {
        ErfRewriteError::Io(source) => CommitError::Write {
            path: temp.to_path_buf(),
            source,
        },
        source => CommitError::Rebuild { source },
    }
}

/// The temp a given target is staged through.
fn temp_beside(target: &Path) -> PathBuf {
    let mut name = target
        .file_name()
        .map(std::ffi::OsString::from)
        .unwrap_or_default();
    name.push(TEMP_SUFFIX);
    target.with_file_name(name)
}

/// Writes `bytes` and gets them to the platter before returning.
///
/// The flush is what makes the rename meaningful: renaming a file whose
/// contents are still in the page cache moves a name onto data that may not
/// survive the crash the rename was supposed to protect against.
fn write_and_flush(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_temp_sits_beside_its_target_and_is_named_after_it() {
        let temp = temp_beside(Path::new("/saves/000000 - QUICKSAVE/savenfo.res"));
        assert_eq!(
            temp,
            Path::new("/saves/000000 - QUICKSAVE/savenfo.res.rakata-new")
        );
        // Same directory, which is what makes the rename a rename rather than
        // a copy across filesystems.
        assert_eq!(temp.parent(), Path::new("/saves/000000 - QUICKSAVE").into());
    }

    #[test]
    fn staging_a_target_twice_keeps_the_later_bytes() {
        let mut staged = Staged::default();
        staged.sidecar("savenfo.res", b"first".to_vec());
        staged.sidecar("savenfo.res", b"second".to_vec());
        assert_eq!(staged.targets().count(), 1);
        assert_eq!(
            staged.entries[&StagedTarget::Sidecar("savenfo.res".to_owned())],
            b"second"
        );
    }

    /// Any number of staged resources is one write, because they all land in
    /// the one archive file.
    #[test]
    fn every_staged_resource_resolves_to_the_one_archive_file() {
        let module = ResRef::new("tar_m02aa").expect("a valid resref");
        let folder = Path::new("/saves/000000 - QUICKSAVE");
        let mut staged = Staged::default();
        staged.session_resource(ResRef::new("REPUTE").expect("a valid resref"), Vec::new());
        staged.module_resource(module, rakata_core::ResourceType::Git, Vec::new());
        staged.module_resource(module, rakata_core::ResourceType::Ifo, Vec::new());
        staged.sidecar("savenfo.res", Vec::new());

        assert_eq!(staged.targets().count(), 4);
        let dirty = staged.dirty_files(folder);
        assert_eq!(dirty.len(), 2, "{dirty:?}");
        assert_eq!(dirty[0].name(), ARCHIVE_NAME);
        assert_eq!(dirty[1].name(), "savenfo.res");
    }

    #[test]
    fn only_a_sidecar_leaves_the_archive_alone() {
        let mut staged = Staged::default();
        staged.sidecar("savenfo.res", Vec::new());
        assert!(!staged.touches_archive());
        staged.session_resource(ResRef::new("REPUTE").expect("a valid resref"), Vec::new());
        assert!(staged.touches_archive());
    }
}
