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
//! # Staging takes bytes
//!
//! Never a typed view. A view models what the engine reads and drops the rest,
//! so staging one would discard every field it does not know about, which is
//! the failure [`GffDocument`](rakata_formats::GffDocument) exists to prevent
//! arriving by another door. A caller holding a document passes
//! `document.save()?`; a caller holding a view passes the output of the view's
//! own `author_` function and has thereby said what they are doing.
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

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use thiserror::Error;

use rakata_core::fs::find_case_insensitive_file;

use crate::files::{self, SaveFile};
use crate::mounted::MountedSaveError;

/// Suffix marking a file this library is part-way through writing.
pub(crate) const TEMP_SUFFIX: &str = ".rakata-new";

/// Which file a staged change replaces.
///
/// One variant so far. A resource inside `SAVEGAME.sav` is a different job:
/// the archive has to be rebuilt around it rather than replaced, and that
/// arrives with the rebuild rather than as a half-answer here.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum StagedTarget {
    /// A loose file in the save folder, named as the engine names it.
    ///
    /// The name is matched case-insensitively against what is on disk and
    /// written back in the engine's own spelling, so a folder that has been
    /// through a save manager does not gain a second file differing only in
    /// case.
    Sidecar(String),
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
    /// A staged sidecar that does not exist yet resolves to the engine's
    /// spelling of its name, so staging one creates it.
    pub(crate) fn dirty_files(&self, folder: &Path) -> Vec<SaveFile> {
        self.entries
            .keys()
            .map(|target| {
                let path = self.target_path(folder, target);
                let kind = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .map_or(files::SaveFileKind::Unrecognised, files::classify);
                SaveFile { path, kind }
            })
            .collect()
    }

    fn target_path(&self, folder: &Path, target: &StagedTarget) -> PathBuf {
        match target {
            StagedTarget::Sidecar(name) => find_case_insensitive_file(folder, name)
                .ok()
                .flatten()
                .unwrap_or_else(|| folder.join(files::engine_casing(name))),
        }
    }

    /// Writes every staged file into `folder`.
    ///
    /// Returns the targets replaced, in the order they were replaced.
    ///
    /// # Errors
    ///
    /// [`CommitError::Write`] leaves the save untouched. [`CommitError::Rename`]
    /// means some files are new and some are old; the error says how many.
    pub(crate) fn commit_into(&self, folder: &Path) -> Result<Vec<PathBuf>, CommitError> {
        // Phase one. Everything reaches the disk before anything moves, so a
        // failure here cannot leave the folder half-updated.
        let mut pending: Vec<(PathBuf, PathBuf)> = Vec::new();
        for (target, bytes) in &self.entries {
            let path = self.target_path(folder, target);
            let temp = temp_beside(&path);
            if let Err(source) = write_and_flush(&temp, bytes) {
                for (temp, _) in &pending {
                    let _ = fs::remove_file(temp);
                }
                let _ = fs::remove_file(&temp);
                return Err(CommitError::Write { path: temp, source });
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
}
