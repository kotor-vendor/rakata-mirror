//! One open save, and the documents every panel edits through.
//!
//! # The invariant this type exists to hold
//!
//! **One [`GffDocument`] per file, owned here, borrowed by panels.**
//!
//! `MountedSave` does not own documents, so nothing in the library stops two
//! panels opening the same file. When that happens each gets its own baseline
//! and its own change map: the review pane shows whichever one it happens to
//! hold, both stage on save, and the last writer wins. None of those four
//! failures reports itself.
//!
//! So a panel cannot open a document. It asks for one by
//! [`DocumentId`](DocumentId) and gets a borrow of the one this session holds,
//! opened on first ask. There is deliberately no method here handing out the
//! bytes a panel could open for itself.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rakata_extract::GameVfs;
use rakata_formats::{GffBinaryError, GffDocument};
use rakata_save::mounted::{MountedSave, MountedSaveError};

/// Which file of a save a document was opened from.
///
/// One variant for now, because one is all a panel edits. The archive's own
/// resources get theirs with the write path, mirroring
/// [`StagedTarget`](rakata_save::StagedTarget) so a document has one target to
/// be written back to and no mapping step in between.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum DocumentId {
    /// A loose file beside the archive, by the engine's name for it.
    Sidecar(String),
}

/// A file named by a [`DocumentId`] that could not be turned into a document.
#[derive(Debug, thiserror::Error)]
pub enum DocumentError {
    /// The save holds no such file.
    #[error("this save carries no {0:?}")]
    NoSuchFile(DocumentId),
    /// A loose sidecar would not read off disk.
    #[error("`{}` could not be read: {source}", .path.display())]
    Unreadable {
        /// The file that would not read.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
    /// The bytes are there and are not a GFF.
    #[error("{0:?} is not a GFF: {1}")]
    Malformed(DocumentId, GffBinaryError),
}

/// A save open for editing, with the documents its panels work through.
#[derive(Debug)]
pub struct SaveSession {
    save: MountedSave,
    /// Ordered so the review pane lists files the same way twice running.
    documents: BTreeMap<DocumentId, GffDocument>,
}

impl SaveSession {
    /// Opens the save at `folder`.
    ///
    /// `vfs` decides what a lookup falls back to. [`GameVfs::new`] serves the
    /// save alone, which is every panel that reads no install content.
    ///
    /// # Errors
    ///
    /// [`MountedSaveError`] when the folder holds no archive or it will not
    /// mount. Everything else is a diagnostic on the mount.
    pub fn open(folder: impl AsRef<Path>, vfs: GameVfs) -> Result<Self, MountedSaveError> {
        Ok(Self {
            save: MountedSave::open(folder, vfs)?,
            documents: BTreeMap::new(),
        })
    }

    /// The mounted save, for the accessors panels read through.
    ///
    /// Read-only on purpose. Everything that edits goes through
    /// [`document`](Self::document), so there is one way in.
    pub fn save(&self) -> &MountedSave {
        &self.save
    }

    /// The document for `id`, opened on first ask and shared after.
    ///
    /// The only way a panel reaches an editable tree. Two panels asking for
    /// the same file get the same document, which is what makes a change made
    /// in one appear in the other and in the review pane.
    ///
    /// # Errors
    ///
    /// [`DocumentError`] when the save carries no such file, it will not read,
    /// or it is not a GFF.
    pub fn document(&mut self, id: &DocumentId) -> Result<&mut GffDocument, DocumentError> {
        if !self.documents.contains_key(id) {
            let bytes = self.read(id)?;
            let document = GffDocument::open(&bytes)
                .map_err(|source| DocumentError::Malformed(id.clone(), source))?;
            self.documents.insert(id.clone(), document);
        }
        Ok(self
            .documents
            .get_mut(id)
            .expect("the document was just inserted if it was not already there"))
    }

    /// Every open document that differs from the file it was opened from.
    ///
    /// What the review pane lists, and what a commit writes. A document a
    /// panel opened and did not change is not in here.
    pub fn edited(&self) -> impl Iterator<Item = (&DocumentId, &GffDocument)> {
        self.documents
            .iter()
            .filter(|(_, document)| document.is_edited())
    }

    /// The bytes behind one document id.
    ///
    /// Private, and the reason a panel cannot open its own document. Handing
    /// this out would make the one-document-per-file invariant a convention
    /// rather than a property of the type.
    fn read(&self, id: &DocumentId) -> Result<Vec<u8>, DocumentError> {
        let DocumentId::Sidecar(name) = id;
        // Off the disclosed file set rather than by joining a name to the
        // folder, so the spelling that is on disk is the one read.
        let file = self
            .save
            .files()
            .iter()
            .find(|file| file.name().eq_ignore_ascii_case(name))
            .ok_or_else(|| DocumentError::NoSuchFile(id.clone()))?;
        std::fs::read(&file.path).map_err(|source| DocumentError::Unreadable {
            path: file.path.clone(),
            source,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

    /// `PT_GOLD` is the party purse, which Overview edits and which lives in a
    /// loose sidecar rather than in the archive.
    fn credits() -> DocumentId {
        DocumentId::Sidecar("PARTYTABLE.res".to_owned())
    }

    fn open(folder: impl AsRef<Path>) -> SaveSession {
        SaveSession::open(folder, GameVfs::new()).expect("the fixture mounts")
    }

    /// The invariant, asserted rather than trusted: two asks for one file are
    /// one document.
    ///
    /// Two documents would each carry their own baseline, so the second ask
    /// would come back unedited and the review pane would show whichever it
    /// held. The failure is silent, which is why it is pinned here.
    #[test]
    fn two_asks_for_one_file_are_one_document() {
        let mut session = open(Path::new(FIXTURES).join("000000 - QUICKSAVE"));
        let before = session
            .document(&credits())
            .expect("the fixture carries a party table")
            .get("PT_GOLD")
            .expect("the party table carries a purse")
            .clone();

        session
            .document(&credits())
            .expect("still there")
            .set("PT_GOLD", 50_000_u32)
            .expect("the purse is a field");

        let second = session.document(&credits()).expect("still there");
        assert_eq!(
            second.changes().len(),
            1,
            "the second ask opened its own document, so the edit is invisible to it"
        );
        assert_ne!(
            second.get("PT_GOLD").expect("still there"),
            &before,
            "the value came back from a baseline rather than from the edit"
        );
        assert_eq!(session.edited().count(), 1, "one file was edited");
    }

    /// A name the save does not carry is a refusal rather than an empty
    /// document, so a panel cannot quietly edit a file that is not there.
    #[test]
    fn a_file_the_save_does_not_hold_is_refused() {
        let mut session = open(Path::new(FIXTURES).join("000000 - QUICKSAVE"));
        // The quicksave fixture carries no `pifo.ifo`; only an autosave does.
        let missing = DocumentId::Sidecar("pifo.ifo".to_owned());
        assert!(matches!(
            session.document(&missing),
            Err(DocumentError::NoSuchFile(_))
        ));
    }
}
