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
//! [`DocumentId`] and gets a borrow of the one this session holds,
//! opened on first ask. There is deliberately no method here handing out the
//! bytes a panel could open for itself.
//!
//! # Staleness after a commit
//!
//! [`MountedSave::commit`] replaces whole files by rename and rereads itself
//! afterwards, so the mount is current. The documents are not: each still holds
//! the bytes it was opened from and a baseline describing them, and a second
//! edit built on that would be measured against a file no longer on disk.
//!
//! They are dropped rather than refreshed, so the next ask reopens from the
//! save as it now stands. Refreshing in place would mean deciding what an
//! outstanding change to a rewritten file means, and there is no answer to that
//! a user would want.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rakata_core::{ResRef, ResourceTypeCode};
use rakata_extract::GameVfs;
#[cfg(test)]
use rakata_formats::schema::GffScalar;
use rakata_formats::{GffBinaryError, GffDocument};
use rakata_save::mounted::{MountedSave, MountedSaveError};
use rakata_save::{CommitError, StagedTarget};

/// Which file of a save a document was opened from.
///
/// Mirrors [`StagedTarget`], so a document has one
/// target to be written back to and no mapping step in between.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum DocumentId {
    /// A loose file beside the archive, by the engine's name for it.
    Sidecar(String),
    /// A resource stored directly in `SAVEGAME.sav`, by name alone.
    ///
    /// Without a resource type, which is how the engine reads these and the
    /// only key the flat set shares: the party's stash is filed under the
    /// generic type rather than one of its own, so a lookup by type would miss
    /// it.
    Session(ResRef),
    /// One resource of a module's saved state, inside its nested archive.
    ///
    /// By type rather than by name, because the `ARE` and `GIT` inside carry
    /// the area's name and not the module's, and a nested archive holds one
    /// resource of each type.
    Module {
        /// The module whose state it belongs to.
        module: ResRef,
        /// Which of its resources.
        resource: ResourceTypeCode,
    },
}

/// One of the files every save carries, recognised rather than described.
///
/// The counterpart to the constructors below, and the thing a caller holding a
/// [`DocumentId`] asks instead of comparing its name against a literal. Both
/// halves are derived from the same constructors, so they cannot come to
/// disagree about which file is which.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WellKnown {
    /// The load-menu metadata.
    Metadata,
    /// The party table: the purse, the roster and the journal.
    PartyTable,
    /// The global variable tables.
    Globals,
    /// The party's shared stash.
    Stash,
    /// One companion's snapshot, by roster slot.
    Companion(usize),
}

impl DocumentId {
    /// The load-menu metadata.
    ///
    /// The engine writes this one lower case and the other two sidecars upper.
    /// That asymmetry is the engine's and is stated here rather than
    /// rediscovered at each call site.
    pub fn metadata() -> Self {
        Self::Sidecar("savenfo.res".to_owned())
    }

    /// The party table, which carries the purse, the roster and the journal.
    pub fn party_table() -> Self {
        Self::Sidecar("PARTYTABLE.res".to_owned())
    }

    /// The global variable tables.
    pub fn globals() -> Self {
        Self::Sidecar("GLOBALVARS.res".to_owned())
    }

    /// The party's shared stash, filed in the archive under its own name.
    ///
    /// # Panics
    ///
    /// Never. The name is a literal well inside a resref's length.
    pub fn stash() -> Self {
        Self::Session(ResRef::new("INVENTORY").expect("a literal this short is a resref"))
    }

    /// One companion's snapshot, by roster slot.
    ///
    /// `None` for a slot whose number makes a name too long to be a resref,
    /// which no roster the engine writes reaches.
    pub fn companion(slot: usize) -> Option<Self> {
        ResRef::new(format!("AVAILNPC{slot}"))
            .ok()
            .map(Self::Session)
    }

    /// Whether this is one of a module's resources rather than a save-wide file.
    ///
    /// The line session-scope work draws: a module's state runs to tens of
    /// thousands of values and everything else in a save is small.
    pub fn is_module(&self) -> bool {
        matches!(self, Self::Module { .. })
    }

    /// Which of a save's known files this is, if it is one of them.
    ///
    /// `None` for a module's state and for anything else, which is most of
    /// what a save holds and is not a failure.
    pub fn well_known(&self) -> Option<WellKnown> {
        match self {
            Self::Sidecar(_) if *self == Self::metadata() => Some(WellKnown::Metadata),
            Self::Sidecar(_) if *self == Self::party_table() => Some(WellKnown::PartyTable),
            Self::Sidecar(_) if *self == Self::globals() => Some(WellKnown::Globals),
            Self::Session(_) if *self == Self::stash() => Some(WellKnown::Stash),
            // A resref compares without case, so a companion is recognised
            // however the name reached us.
            Self::Session(name) => name
                .to_string()
                .to_ascii_uppercase()
                .strip_prefix("AVAILNPC")
                .and_then(|slot| slot.parse().ok())
                .map(WellKnown::Companion),
            Self::Sidecar(_) | Self::Module { .. } => None,
        }
    }
}

impl std::fmt::Display for DocumentId {
    /// What a user calls this file.
    ///
    /// A sidecar is its filename and an archive resource is its name, which is
    /// what the engine calls each of them and what a review surface heading
    /// should say. Nothing here renders the distinction, because a user
    /// editing a save does not care which of the two a value came out of.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sidecar(name) => f.write_str(name),
            Self::Session(resref) => write!(f, "{resref}"),
            // The extension, because that is what the engine calls the
            // resource and what a person reads. A type code has no `Display`
            // and debugging the newtype prints `ResourceTypeCode(2012)`, which
            // names the thing to nobody.
            Self::Module { module, resource } => match resource.known_type() {
                Some(known) => write!(f, "{module} / {}", known.extension()),
                // A code no build of this knows is still a file somebody may
                // need to open, so it reads as its number rather than as
                // nothing.
                None => write!(f, "{module} / type {}", resource.raw_id()),
            },
        }
    }
}

impl DocumentId {
    /// Where a commit writes this document back to.
    fn target(&self) -> StagedTarget {
        match self {
            Self::Sidecar(name) => StagedTarget::Sidecar(name.clone()),
            Self::Session(resref) => StagedTarget::Session(*resref),
            Self::Module { module, resource } => StagedTarget::Module {
                module: *module,
                resource: *resource,
            },
        }
    }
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
    /// An archive entry is there and its bytes would not come out.
    #[error("{id:?} could not be read out of the archive: {detail}")]
    ArchiveUnreadable {
        /// What was being read.
        id: DocumentId,
        /// What the archive reported.
        detail: String,
    },
    /// The bytes are there and are not a GFF.
    #[error("{0:?} is not a GFF: {1}")]
    Malformed(DocumentId, GffBinaryError),
}

/// A commit that did not go through.
#[derive(Debug, thiserror::Error)]
pub enum CommitFailure {
    /// One edited document could not be turned back into bytes.
    ///
    /// A field takes any value the type allows and the encoding is only
    /// checked on the way out, so this is where a save name nobody can write
    /// to Windows-1252 surfaces. Raised before anything is staged, which is
    /// what keeps a save whole when one of several edited files is the problem.
    #[error("`{id}` could not be written back: {source}")]
    Encode {
        /// The document that would not encode.
        id: DocumentId,
        /// What the writer refused.
        source: GffBinaryError,
    },
    /// The save's own commit failed once the writing had begun.
    #[error(transparent)]
    Commit(#[from] CommitError),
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

    /// Every document this save holds, whether or not it has been opened.
    ///
    /// Sidecars first, then the archive's own resources, then each module's
    /// three. In that order because it is the order somebody thinks about a
    /// save in, and stable because two panels reading it should agree.
    ///
    /// The archive itself and the screenshot are left out: one is the container
    /// the other tiers come out of and the other is an image, and neither is a
    /// tree. Anything else that will not parse as a GFF is included and fails
    /// at [`document`](Self::document), which is where a caller can say so.
    ///
    /// Derived rather than declared, so a save carrying something unusual is
    /// offered rather than quietly skipped. The tree's file picker and the
    /// search's source list are the two readers, and they were separately
    /// deciding what a save contains: the picker enumerated and the search
    /// named five files, so a save's faction table was openable and unsearchable.
    pub fn documents(&self) -> Vec<DocumentId> {
        let save = self.save();
        let mut found: Vec<DocumentId> = save
            .files()
            .iter()
            .map(rakata_save::SaveFile::name)
            .filter(|name| {
                !name.eq_ignore_ascii_case("SAVEGAME.sav")
                    && !name.eq_ignore_ascii_case("Screen.tga")
            })
            .map(|name| DocumentId::Sidecar(name.to_owned()))
            .collect();

        // By name alone and deduplicated, because a session document is keyed
        // by name alone: two archive entries sharing a resref are one document
        // as far as anything here can address.
        let mut named = std::collections::BTreeSet::new();
        for (resref, _type) in save.session_resources() {
            if named.insert(resref) {
                found.push(DocumentId::Session(resref));
            }
        }

        let modules: Vec<ResRef> = save.modules().copied().collect();
        for module in modules {
            for resource in [
                rakata_core::ResourceType::Ifo,
                rakata_core::ResourceType::Are,
                rakata_core::ResourceType::Git,
            ] {
                found.push(DocumentId::Module {
                    module,
                    resource: resource.into(),
                });
            }
        }
        found
    }

    /// Whether `id` is already open, opening nothing.
    ///
    /// The answer to whether a [`document`](Self::document) call is a map
    /// lookup or a parse, which for a module means pulling its state out of a
    /// nested archive.
    pub fn holds(&self, id: &DocumentId) -> bool {
        self.documents.contains_key(id)
    }

    /// Drops an open document, unless it carries edits, and says whether it
    /// went.
    ///
    /// An edited document is kept. The next ask would reopen from the file,
    /// which is the state before the change, so dropping one discards the edit
    /// with no way back. Dropping an unedited one costs the reparse.
    pub fn release(&mut self, id: &DocumentId) -> bool {
        if self.documents.get(id).is_some_and(GffDocument::is_edited) {
            return false;
        }
        self.documents.remove(id).is_some()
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

    /// Whether anything is waiting to be written.
    ///
    /// The cheap form for a status bar, which asks every frame. Content rather
    /// than mutator calls, so a text field rewriting its own value on every
    /// redraw does not make a save look dirty.
    pub fn is_edited(&self) -> bool {
        self.documents.values().any(GffDocument::is_edited)
    }

    /// Writes every edited document back, and forgets what was open.
    ///
    /// Stages each edited document at its own file, commits once, and drops
    /// the documents so the next ask reopens from what is now on disk. Does
    /// nothing at all when nothing is edited, so a commit never rewrites an
    /// untouched save.
    ///
    /// Returns the files replaced, in the order they were replaced.
    ///
    /// # Errors
    ///
    /// [`CommitFailure::Encode`] when an edited document will not serialise,
    /// in which case nothing was written and every edit is still staged.
    /// [`CommitFailure::Commit`] from the save's own commit, whose docs say
    /// which failures leave the folder whole and which leave it mixed.
    pub fn commit(&mut self) -> Result<Vec<PathBuf>, CommitFailure> {
        // Every edited document is encoded before any of them is staged. Doing
        // it as they are staged would let one file be written and the next one
        // refuse, leaving a save half in each state over a value the field
        // accepted when it was typed.
        let staged: Vec<(StagedTarget, Vec<u8>)> = self
            .documents
            .iter()
            .filter(|(_, document)| document.is_edited())
            .map(|(id, document)| {
                let bytes = document.save().map_err(|source| CommitFailure::Encode {
                    id: id.clone(),
                    source,
                })?;
                Ok((id.target(), bytes))
            })
            .collect::<Result<_, CommitFailure>>()?;
        if staged.is_empty() {
            return Ok(Vec::new());
        }
        for (target, bytes) in staged {
            match target {
                StagedTarget::Sidecar(name) => self.save.stage().sidecar(name, bytes),
                StagedTarget::Session(resref) => {
                    self.save.stage().session_resource(resref, bytes);
                }
                StagedTarget::Module { module, resource } => {
                    self.save.stage().module_resource(module, resource, bytes);
                }
            }
        }
        let replaced = self.save.commit()?;
        // Every document describes bytes that have been replaced, so the
        // baselines are stale even for a file this commit did not touch: the
        // mount behind them was rebuilt.
        self.documents.clear();
        Ok(replaced)
    }

    /// The bytes behind one document id.
    ///
    /// Private, and the reason a panel cannot open its own document. Handing
    /// this out would make the one-document-per-file invariant a convention
    /// rather than a property of the type.
    fn read(&self, id: &DocumentId) -> Result<Vec<u8>, DocumentError> {
        match id {
            DocumentId::Sidecar(name) => {
                // Off the disclosed file set rather than by joining a name to
                // the folder, so the spelling that is on disk is the one read.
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
            DocumentId::Session(resref) => {
                // By name alone, matching how the engine reads the flat set:
                // the stash is filed under the generic resource type, so the
                // name is the only key it shares with its neighbours.
                //
                // Plain equality rather than a case-insensitive compare:
                // `ResRef` lowercases on construction, so folding again would
                // allocate twice per entry to re-answer a closed question.
                let archive = self.save.archive().archive();
                let at = archive
                    .entries()
                    .iter()
                    .position(|entry| entry.resref == *resref)
                    .ok_or_else(|| DocumentError::NoSuchFile(id.clone()))?;
                archive
                    .read_entry(at)
                    .map_err(|source| DocumentError::ArchiveUnreadable {
                        id: id.clone(),
                        detail: source.to_string(),
                    })
            }
            DocumentId::Module { module, resource } => {
                // By type. The `ARE` and `GIT` inside carry the area's name,
                // which the module's name does not give, so a lookup by name
                // would have to know the area first.
                let saved = self
                    .save
                    .module(module)
                    .ok_or_else(|| DocumentError::NoSuchFile(id.clone()))?;
                let index = saved.index();
                let at = index
                    .entries()
                    .iter()
                    .position(|entry| entry.resource_type == *resource)
                    .ok_or_else(|| DocumentError::NoSuchFile(id.clone()))?;
                index
                    .read_entry(at)
                    .map_err(|source| DocumentError::ArchiveUnreadable {
                        id: id.clone(),
                        detail: source.to_string(),
                    })
            }
        }
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    /// The five constructors name five different files.
    ///
    /// The hazard in a table of near-identical constructors is a copied line
    /// nobody re-read, which would leave two panels editing one file and
    /// agreeing perfectly about it.
    #[test]
    fn the_known_files_are_all_different() {
        let known = [
            DocumentId::metadata(),
            DocumentId::party_table(),
            DocumentId::globals(),
            DocumentId::stash(),
            DocumentId::companion(0).expect("slot zero is a resref"),
        ];
        let mut seen: Vec<&DocumentId> = Vec::new();
        for id in &known {
            assert!(!seen.contains(&id), "{id} is named twice");
            seen.push(id);
        }
    }

    /// A module's resource reads as its extension rather than as a type code.
    ///
    /// `Display` is what the tree's file picker, the review pane's headings and
    /// a search result all show, and its own contract is what a user calls
    /// this file. Debugging the newtype gave `ResourceTypeCode(2012)`.
    #[test]
    fn a_module_resource_reads_as_its_extension() {
        let id = DocumentId::Module {
            module: ResRef::new("tar_m02aa").expect("a resref"),
            resource: rakata_core::ResourceType::Git.into(),
        };
        assert_eq!(id.to_string(), "tar_m02aa / git");

        // A code this build does not know still names itself, since the file
        // is openable either way.
        let unknown = DocumentId::Module {
            module: ResRef::new("tar_m02aa").expect("a resref"),
            resource: rakata_core::ResourceTypeCode::from_raw_id(31337),
        };
        assert_eq!(unknown.to_string(), "tar_m02aa / type 31337");
    }

    /// A companion's name carries its slot, so two slots are two files.
    #[test]
    fn two_companion_slots_are_two_files() {
        assert_ne!(DocumentId::companion(0), DocumentId::companion(1));
    }

    /// Every well-known file is recognised as the one it was constructed as.
    ///
    /// The property the pair exists for. The names live in the constructors
    /// and the recognition is derived from them, so this fails only if the two
    /// stop describing the same file.
    #[test]
    fn a_well_known_file_is_recognised_as_itself() {
        assert_eq!(
            DocumentId::metadata().well_known(),
            Some(WellKnown::Metadata)
        );
        assert_eq!(
            DocumentId::party_table().well_known(),
            Some(WellKnown::PartyTable)
        );
        assert_eq!(DocumentId::globals().well_known(), Some(WellKnown::Globals));
        assert_eq!(DocumentId::stash().well_known(), Some(WellKnown::Stash));
        for slot in [0_usize, 3, 11] {
            assert_eq!(
                DocumentId::companion(slot)
                    .expect("a slot number this small is a resref")
                    .well_known(),
                Some(WellKnown::Companion(slot)),
                "companion slot {slot}"
            );
        }
    }

    /// Anything else is not mistaken for one of them.
    ///
    /// The stash and a companion are both `Session` ids, so a name that merely
    /// looks similar must not be swept into either.
    #[test]
    fn an_unknown_file_is_recognised_as_nothing() {
        assert_eq!(
            DocumentId::Sidecar("pifo.ifo".to_owned()).well_known(),
            None
        );
        assert_eq!(
            DocumentId::Session(ResRef::new("AVAILNPCX").expect("a resref")).well_known(),
            None,
            "a name that is not a numbered slot read as one"
        );
    }

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

    /// `PT_GOLD` is the party purse, which Overview edits and which lives in a
    /// loose sidecar rather than in the archive.
    fn credits() -> DocumentId {
        DocumentId::party_table()
    }

    fn open(folder: impl AsRef<Path>) -> SaveSession {
        SaveSession::open(folder, GameVfs::new()).expect("the fixture mounts")
    }

    /// A writable copy, since a commit replaces files and the fixtures are
    /// committed.
    fn scratch() -> (tempfile::TempDir, PathBuf) {
        let temp = tempfile::TempDir::new().expect("tempdir");
        let folder = temp.path().join("000000 - QUICKSAVE");
        std::fs::create_dir_all(&folder).expect("create the slot");
        let source = Path::new(FIXTURES).join("000000 - QUICKSAVE");
        for entry in std::fs::read_dir(&source)
            .expect("read the fixture")
            .flatten()
        {
            std::fs::copy(entry.path(), folder.join(entry.file_name())).expect("copy");
        }
        (temp, folder)
    }

    /// A commit writes what was staged and leaves nothing open, so the next
    /// ask measures against the file that is now on disk rather than the one
    /// that was replaced.
    #[test]
    fn a_commit_writes_the_edit_and_reopens_against_it() {
        let (_temp, folder) = scratch();
        let mut session = open(&folder);
        session
            .document(&credits())
            .expect("a party table")
            .set("PT_GOLD", 50_000_u32)
            .expect("the purse is a field");

        let replaced = session.commit().expect("the commit lands");
        assert_eq!(replaced.len(), 1, "one file was edited");
        assert!(!session.is_edited(), "the documents outlived the commit");
        assert_eq!(session.edited().count(), 0);

        // The value is the edited one and the document says nothing changed,
        // which together mean it was reopened rather than kept.
        let reopened = session.document(&credits()).expect("a party table");
        assert_eq!(
            reopened.get("PT_GOLD").expect("a purse"),
            &50_000_u32.to_gff_value()
        );
        assert!(reopened.changes().is_empty(), "a stale baseline survived");
    }

    /// An edit that cannot be written back fails the commit rather than being
    /// dropped out of it.
    ///
    /// A save name is a free text box and the file holds Windows-1252, so a
    /// character outside that encoding is what a person typing an emoji or a
    /// name in the wrong alphabet produces. The write is where that is caught,
    /// long after the field accepted it, and skipping the file would report a
    /// save that succeeded while that edit was silently gone.
    #[test]
    fn an_edit_that_will_not_encode_fails_the_commit() {
        let (_temp, folder) = scratch();
        let nfo = DocumentId::metadata();
        let before = std::fs::read(folder.join("savenfo.res")).expect("a sidecar");

        let mut session = open(&folder);
        session
            .document(&nfo)
            .expect("a savenfo")
            .set("SAVEGAMENAME", "a save named \u{1F600}".to_owned())
            .expect("the field takes any string");
        session
            .document(&credits())
            .expect("a party table")
            .set("PT_GOLD", 50_000_u32)
            .expect("the purse is a field");

        let error = session
            .commit()
            .expect_err("an unencodable edit was written as a success");
        assert!(
            error.to_string().contains("savenfo.res"),
            "the failure does not name the file that could not be written: {error}"
        );

        // And nothing was written, so the two edited files cannot have come
        // apart: a partial write is what refusing up front avoids.
        assert_eq!(
            std::fs::read(folder.join("savenfo.res")).expect("a sidecar"),
            before
        );
        assert!(session.is_edited(), "the edits were dropped on a failure");
    }

    /// Committing an untouched save writes nothing at all. A tool that
    /// rewrote a save the user only looked at is the failure the whole commit
    /// path is shaped to avoid.
    #[test]
    fn a_save_nobody_edited_is_not_written() {
        let (_temp, folder) = scratch();
        let archive = folder.join("SAVEGAME.sav");
        let before = std::fs::metadata(&archive).expect("an archive").len();

        let mut session = open(&folder);
        session.document(&credits()).expect("opened, not edited");
        assert_eq!(
            session.commit().expect("nothing to do"),
            Vec::<PathBuf>::new()
        );
        assert_eq!(
            std::fs::metadata(&archive).expect("an archive").len(),
            before
        );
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
