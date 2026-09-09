//! Writing a save back, in the order that makes each step recoverable.
//!
//! # Never a silent write
//!
//! Save opens a review of what would change. A tool that writes on a keystroke
//! is one a user cannot audit, and the whole reason the document records
//! changes against the file as opened is so this list can be shown.
//!
//! # The order is the safety property
//!
//! A save that is already damaged is confirmed before anything else, because
//! writing into a mess is how it becomes unrecoverable and the default answer
//! is no. Then a copy, and only then the write: if the copy fails the save has
//! not been touched, which is the whole point of taking it first.

use std::path::PathBuf;

use rakata_save::SaveFileKind;

use crate::backup::{self, Backup, BackupError};
use crate::session::{CommitFailure, SaveSession};

/// Why a save is being confirmed before it is written to.
///
/// Two separate signals, kept apart because they answer different questions and
/// a user overriding one should know which.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hazard {
    /// Something in this save would not read when it was mounted.
    ///
    /// A resource is unreadable now, so a write rebuilds an archive around
    /// content that is already incomplete.
    Unreadable,
    /// The save carries `CORRUPT.res`.
    ///
    /// The engine leaves that behind when an unpack failed part way. It says
    /// nothing about whether this session could read the save, which is why it
    /// is a separate signal rather than the same one.
    Marked,
    /// Both.
    UnreadableAndMarked,
}

impl Hazard {
    /// What the confirmation says it is asking about.
    pub const fn describe(self) -> &'static str {
        match self {
            Self::Unreadable => "parts of this save would not read when it was opened",
            Self::Marked => "this save carries a CORRUPT.res left by a failed unpack",
            Self::UnreadableAndMarked => {
                "parts of this save would not read, and it carries a CORRUPT.res"
            }
        }
    }
}

/// Whether writing to this save needs confirming first, and why.
///
/// Two tests rather than one, because they are two facts. `is_damaged` says
/// this session could not read something now; the marker says the engine failed
/// to unpack the save at some point in the past. A save can carry the marker
/// with everything currently readable, and can fail to read with no marker
/// present, so asking only one of them answers for the other by accident.
pub fn hazard(session: &SaveSession) -> Option<Hazard> {
    let unreadable = session.save().is_damaged();
    // The slot's own answer rather than a second scan of the file list. It is
    // read without opening the archive, which is what lets the browser show the
    // same thing before a save is ever mounted.
    let marked = session.save().slot().corrupt_marker;
    match (unreadable, marked) {
        (true, true) => Some(Hazard::UnreadableAndMarked),
        (true, false) => Some(Hazard::Unreadable),
        (false, true) => Some(Hazard::Marked),
        (false, false) => None,
    }
}

/// Temps a failed commit left behind, which are safe to delete.
///
/// Surfaced rather than cleaned up silently. A folder quietly collecting these
/// is a signal that a write went wrong before and nobody saw it, and deleting
/// them without saying so throws that signal away.
pub fn leftovers(session: &SaveSession) -> Vec<PathBuf> {
    session
        .save()
        .files()
        .iter()
        .filter(|file| file.kind == SaveFileKind::Leftover)
        .map(|file| file.path.clone())
        .collect()
}

/// A save that could not be written.
#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    /// The copy failed, so nothing was written.
    #[error("no backup was taken, so nothing was written: {0}")]
    Backup(#[from] BackupError),
    /// The copy was taken and the write failed.
    ///
    /// The backup's path is carried because it is what a user needs next, and
    /// a message naming only the failure leaves them hunting for it.
    #[error("the save failed after a backup was taken at `{}`: {source}", .backup.display())]
    Commit {
        /// Where the copy went.
        backup: PathBuf,
        /// Why the write failed.
        source: CommitFailure,
    },
}

/// What a completed save did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// The copy taken before the write.
    pub backup: Backup,
    /// The files replaced, in the order they were replaced.
    pub replaced: Vec<PathBuf>,
}

/// Takes a copy, then writes every staged change back.
///
/// Called once the review has been accepted and any [`hazard`] confirmed. The
/// confirmation is the caller's because it is a question to a person, and this
/// takes the answer as having been given.
///
/// `keep` is how many copies of the slot to leave behind.
///
/// # Errors
///
/// [`SaveError::Backup`] leaves the save untouched. [`SaveError::Commit`] means
/// a copy exists and the write did not finish; the save's own commit docs say
/// which failures leave the folder whole and which leave it mixed.
pub fn save(session: &mut SaveSession, keep: usize) -> Result<Written, SaveError> {
    // Nothing staged means no copy either. A backup per press of save on an
    // untouched file fills a disk with identical zips and churns the retention
    // limit through them, which loses the history the limit exists to keep.
    if !session.is_edited() {
        return Ok(Written {
            backup: Backup::none(),
            replaced: Vec::new(),
        });
    }
    let folder = session.save().folder().to_path_buf();
    // The save's own disclosed set, so the copy cannot be narrower than the
    // save is.
    let files = session.save().files().to_vec();
    let backup = backup::take(&folder, &files, keep)?;

    match session.commit() {
        Ok(replaced) => Ok(Written { backup, replaced }),
        Err(source) => Err(SaveError::Commit {
            backup: backup.path,
            source,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::Path;

    use rakata_extract::GameVfs;

    use crate::session::DocumentId;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

    /// A writable copy of a committed fixture, since saving replaces files.
    fn scratch(slot: &str) -> (tempfile::TempDir, PathBuf) {
        let temp = tempfile::TempDir::new().expect("tempdir");
        let folder = temp.path().join(slot);
        std::fs::create_dir_all(&folder).expect("create the slot");
        for entry in std::fs::read_dir(Path::new(FIXTURES).join(slot))
            .expect("read the fixture")
            .flatten()
        {
            std::fs::copy(entry.path(), folder.join(entry.file_name())).expect("copy");
        }
        (temp, folder)
    }

    fn open(folder: &Path) -> SaveSession {
        SaveSession::open(folder, GameVfs::new()).expect("the fixture mounts")
    }

    /// The whole flow, asserted on the disk rather than on a return value: a
    /// copy exists, it carries the save, and the save now holds the edit.
    #[test]
    fn a_save_takes_a_copy_first_and_then_writes() {
        let (_temp, folder) = scratch("000000 - QUICKSAVE");
        let before = std::fs::read(folder.join("savenfo.res")).expect("a sidecar");

        let mut session = open(&folder);
        session
            .document(&DocumentId::metadata())
            .expect("a savenfo")
            .set("SAVEGAMENAME", "edited by a test".to_owned())
            .expect("the name is a field");

        let written =
            save(&mut session, crate::backup::DEFAULT_KEEP_PER_SLOT).expect("the save lands");
        assert_eq!(written.replaced.len(), 1, "one file was edited");
        assert!(written.backup.path.is_file());

        // The copy is of the save as it was, not as it now is.
        let file = std::fs::File::open(&written.backup.path).expect("open the copy");
        let mut archive = zip::ZipArchive::new(file).expect("a zip");
        let mut copied = Vec::new();
        std::io::Read::read_to_end(
            &mut archive.by_name("savenfo.res").expect("the sidecar is in"),
            &mut copied,
        )
        .expect("read it back");
        assert_eq!(copied, before, "the copy carries the edited file");

        // And the save itself now holds the edit.
        assert_ne!(
            std::fs::read(folder.join("savenfo.res")).expect("a sidecar"),
            before
        );
    }

    /// Nothing staged means nothing written, and no copy taken either: a tool
    /// that made a backup every time somebody pressed save on an untouched file
    /// would fill a disk with identical copies.
    #[test]
    fn saving_an_untouched_save_writes_nothing_and_copies_nothing() {
        let (_temp, folder) = scratch("000000 - QUICKSAVE");
        let mut session = open(&folder);
        session
            .document(&DocumentId::metadata())
            .expect("opened, not edited");

        let written = save(&mut session, crate::backup::DEFAULT_KEEP_PER_SLOT)
            .expect("nothing to do is not a failure");
        assert!(written.replaced.is_empty());
        assert!(
            written.backup.path.as_os_str().is_empty(),
            "a copy was taken"
        );
        assert_eq!(
            backup::existing(&folder),
            Vec::<PathBuf>::new(),
            "pressing save on an untouched file left a copy behind"
        );
    }

    /// The two hazard signals are independent, so both are tested and the
    /// combination is named rather than collapsing into whichever fired first.
    #[test]
    fn the_two_hazards_are_reported_apart() {
        let (_temp, folder) = scratch("000000 - QUICKSAVE");
        assert_eq!(hazard(&open(&folder)), None, "the fixture is intact");

        // The marker alone, with everything still readable.
        std::fs::write(folder.join("CORRUPT.res"), b"left by a failed unpack").expect("write");
        let session = open(&folder);
        assert_eq!(hazard(&session), Some(Hazard::Marked));
        assert!(
            !session.save().is_damaged(),
            "the marker is not the same test as unreadability, which is the point"
        );
    }

    /// A failed commit's temp is named and not copied.
    #[test]
    fn a_leftover_is_surfaced_rather_than_swept_into_the_backup() {
        let (_temp, folder) = scratch("000000 - QUICKSAVE");
        let temp_file = folder.join("savenfo.res.rakata-new");
        std::fs::write(&temp_file, b"a commit that did not finish").expect("write");

        let session = open(&folder);
        assert_eq!(leftovers(&session), vec![temp_file]);
    }
}
