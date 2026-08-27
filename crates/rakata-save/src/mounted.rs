//! A save opened for real: the archive mounted and its contents typed.
//!
//! The other half of [`SaveSlot`](crate::slot::SaveSlot). A slot reads the
//! loose sidecars and never opens `SAVEGAME.sav`, which is what the engine's
//! load menu does. This opens it.
//!
//! # What a save holds
//!
//! Two kinds of thing, and the split is the engine's rather than ours. The
//! **flat session resources** belong to the playthrough: the faction table,
//! one snapshot per recruited companion, and the party's shared stash. The
//! **per-module state** belongs to one area the player visited, and a save
//! carries a copy for every module visited rather than only the current one.
//!
//! The flat set is open. Both save writers import the whole working directory
//! into the archive unconditionally, so a file some unrelated engine path left
//! sitting there rides along. A `PC` creature snapshot from a party-leader swap
//! is the known case and one committed fixture carries it. Those are neither
//! served by a named accessor nor treated as damage; they reach a caller
//! through [`MountedSave::archive`].
//!
//! # Every typed view here describes the file as it was opened
//!
//! Nothing on this type re-reads. The views below are decoded once when the
//! save is mounted and again after a commit, so they answer for the bytes on
//! disk rather than for edits somebody is part way through making.
//!
//! That matters to anything editing. A caller holding a
//! [`GffDocument`](rakata_formats::GffDocument) over one of these files has
//! two readings of it, and only the document's is current. Binding a control
//! to the value read here produces one that visibly ignores what is typed into
//! it: the edit lands in the document, the next redraw reads the mount, and the
//! old value comes back.
//!
//! # Writing is explicit and partial
//!
//! Nothing is written that a caller did not stage, and staging takes bytes
//! rather than a typed view. [`MountedSave::stage`] and
//! [`MountedSave::commit`] are the whole surface, and [`crate::commit`] has
//! why each half is shaped that way.
//!
//! Three things can be staged: a whole loose file, a resource stored directly
//! in `SAVEGAME.sav`, and a resource inside one module's nested archive. The
//! last two mean rebuilding an archive around them rather than replacing a
//! file, and only the nested archive that changed is rebuilt.
//!
//! Committing anything rereads the save. A rename replaces the archive rather
//! than editing it, so the handle behind the mount would otherwise go on
//! serving the bytes that were there when it was opened, without failing.
//!
//! Two file sets, because they answer different questions.
//! [`MountedSave::files`] is what the save consists of, which is what a caller
//! needs before editing and cannot derive from a folder they reasonably expect
//! to be one file. [`MountedSave::dirty_files`] is what a commit is about to
//! replace.
//!
//! # The window a per-file rename leaves open
//!
//! Worth stating here rather than beside the write path, because it is a
//! property of the save's shape rather than of any implementation. One logical
//! change can span several files: editing a creature touches a module `GIT`
//! inside the archive while editing party gold touches `PARTYTABLE.res` beside
//! it. Renaming each file into place atomically makes every individual file
//! whole, and gives no atomicity across them, so a crash between two renames
//! leaves a folder that is wrong rather than corrupt.
//!
//! Closing that properly would mean swapping the whole directory, which costs
//! copying every untouched file, hundreds of megabytes to change two fields.
//! The honest position is that the window exists and is small, not that the
//! rename made it safe.
//!
//! # Damage is per resource
//!
//! [`MountedSave::open`] fails only when the archive itself will not mount.
//! Everything else is a diagnostic: a sidecar that will not parse, a companion
//! snapshot that will not decode, a module whose nested archive is corrupt.
//! A save list that shows nothing because one resource is damaged is the worst
//! available behaviour, so the parts that read are served and the rest is
//! reported.

use std::fs;
use std::path::{Path, PathBuf};

use thiserror::Error;

use rakata_core::fs::find_case_insensitive_file;
use rakata_core::{ResRef, ResourceType, ResourceTypeCode};
use rakata_extract::{GameVfs, GameVfsError, SaveSource};
use rakata_formats::erf::{ErfBinaryError, ErfIndex};
use rakata_formats::schema::FromGff;
use rakata_formats::{
    read_gff_from_bytes, read_tga_from_bytes, Gff, GffBinaryError, GffStruct, GffValue, Tga,
};
use rakata_generics::{Fac, SavedCreature};

use crate::commit::{CommitError, Staged};
use crate::files::{self, SaveFile, ARCHIVE_NAME};
use crate::globalvars::GlobalVars;
use crate::inventory::Inv;
use crate::nfo::Nfo;
use crate::partytable::PartyTable;
use crate::slot::SaveSlot;

/// How many companion slots the engine writes, one per `npc.2da` row.
const COMPANION_SLOTS: usize = 9;

/// The label a party roster sits under, wherever the roster is.
///
/// One spelling, and only this one. `Mod_PlayerList` is the label `ifo.md` and
/// `save_deep_dive.md` both name, and the one every committed fixture files its
/// module roster under; a bare `PlayerList` is in neither page and in none of
/// those saves. Tolerating one on read would cost little on its own, but the
/// spelling a reader accepts is the spelling a writer reaches for, and writing
/// a label no engine reads puts a roster somewhere the game will not look.
const ROSTER: &str = "Mod_PlayerList";

/// The two sidecars this reads that [`SaveSlot`] does not.
///
/// `savenfo.res` is not here: the slot already read it and reading it twice is
/// what the folder-level view exists to avoid.
const SIDECARS: [(&str, &str); 2] = [
    ("PARTYTABLE.res", "PartyTable"),
    ("GLOBALVARS.res", "GlobalVars"),
];

/// A save folder that could not be opened at all.
#[derive(Debug, Error)]
pub enum MountedSaveError {
    /// The folder holds no `SAVEGAME.sav`, so there is nothing to mount.
    #[error("`{}` holds no {ARCHIVE_NAME}", .folder.display())]
    NoArchive {
        /// The folder that was opened.
        folder: PathBuf,
    },
    /// The archive is there and will not mount.
    #[error("the save archive could not be mounted: {source}")]
    Mount {
        /// Why the mount failed.
        #[from]
        source: GameVfsError,
    },
}

/// One resource a save carries that could not be turned into its typed form.
///
/// Named per resource rather than per save, because which one failed is what
/// decides whether a caller can carry on.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SaveResourceDefect {
    /// A sidecar file beside the archive could not be read off disk.
    #[error("the sidecar `{name}` could not be read: {detail}")]
    SidecarUnreadable {
        /// The sidecar's filename.
        name: &'static str,
        /// What the reader reported.
        detail: String,
    },
    /// A sidecar is there and is not the container it should be.
    #[error("the sidecar `{name}` will not read as {view}: {detail}")]
    SidecarWrongShape {
        /// The sidecar's filename.
        name: &'static str,
        /// The view it was read as.
        view: &'static str,
        /// What the reader reported.
        detail: String,
    },
    /// An archive entry's bytes could not be read.
    #[error("`{resref}` could not be read out of the archive: {detail}")]
    Unreadable {
        /// The resource's name.
        resref: ResRef,
        /// What the reader reported.
        detail: String,
    },
    /// An archive entry read and will not parse as its typed form.
    #[error("`{resref}` will not read as {view}: {detail}")]
    WrongShape {
        /// The resource's name.
        resref: ResRef,
        /// The view it was read as.
        view: &'static str,
        /// What the reader reported.
        detail: String,
    },
}

/// A resource of a saved module that could not be handed back.
#[derive(Debug, Error)]
pub enum SavedModuleError {
    /// The nested archive carries no resource of that type.
    ///
    /// Ordinary for an `ARE`, which the engine skips for an NWM module.
    /// Damage for the other two.
    #[error("`{module}`'s saved state carries no {resource}")]
    Missing {
        /// The module whose archive was looked in.
        module: ResRef,
        /// Which of the three was wanted.
        resource: &'static str,
    },
    /// The entry is there and its bytes could not be read.
    #[error("`{module}`'s saved {resource} could not be read: {source}")]
    Unreadable {
        /// The module whose archive was looked in.
        module: ResRef,
        /// Which of the three was wanted.
        resource: &'static str,
        /// Why the read failed.
        source: ErfBinaryError,
    },
    /// The bytes read and are not a GFF.
    #[error("`{module}`'s saved {resource} is not a GFF: {source}")]
    Malformed {
        /// The module whose archive was looked in.
        module: ResRef,
        /// Which of the three was wanted.
        resource: &'static str,
        /// Why the parse failed.
        source: GffBinaryError,
    },
}

/// One visited module's saved state, inside the save's archive.
///
/// A handle rather than a decoded value. The active module's `GIT` runs to
/// megabytes late in a playthrough and a save holds one of these per module
/// visited, so nothing is parsed until it is asked for.
///
/// The three accessors hand back the raw tree rather than a typed view. A view
/// models what the engine reads and drops the rest, so returning one would make
/// the lossy route the only route to a module's content;
/// [`Git::from_gff`](rakata_generics::Git::from_gff) is a cheap separate call
/// for a caller that wants structure.
#[derive(Debug, Clone, Copy)]
pub struct SavedModule<'a> {
    module: ResRef,
    index: &'a ErfIndex<fs::File>,
}

impl<'a> SavedModule<'a> {
    /// The module this state belongs to.
    pub fn module(&self) -> ResRef {
        self.module
    }

    /// The nested archive's index.
    ///
    /// An escape hatch for something the three accessors do not cover, not a
    /// substitute for them. Mirrors [`SaveSource::archive`].
    pub fn index(&self) -> &'a ErfIndex<fs::File> {
        self.index
    }

    /// The area the `ARE` and `GIT` inside are named after.
    ///
    /// Not derivable from the module name and not always equal to it: across
    /// one committed save `unk_m41ag` holds area `152unk`. Read off the
    /// archive rather than guessed.
    ///
    /// `None` when the archive carries no `GIT`, which is the resource this
    /// reads the name from.
    pub fn area(&self) -> Option<ResRef> {
        self.entry_of(ResourceType::Git).map(|(_, resref)| resref)
    }

    /// The saved module info (`IFO`).
    ///
    /// # Errors
    ///
    /// [`SavedModuleError`] when the archive carries none, its bytes will not
    /// read, or they are not a GFF.
    pub fn ifo(&self) -> Result<Gff, SavedModuleError> {
        self.read(ResourceType::Ifo, "IFO")
    }

    /// The saved area static (`ARE`), which an NWM module does not carry.
    ///
    /// `Ok(None)` is the engine's own behaviour rather than damage: the writer
    /// skips the area static for a `Mod_IsNWMFile` module. Every committed
    /// fixture carries one, so the absent arm is unexercised by them.
    ///
    /// # Errors
    ///
    /// [`SavedModuleError`] when the entry is there and cannot be turned into
    /// a tree.
    pub fn are(&self) -> Result<Option<Gff>, SavedModuleError> {
        if self.entry_of(ResourceType::Are).is_none() {
            return Ok(None);
        }
        self.read(ResourceType::Are, "ARE").map(Some)
    }

    /// The saved dynamic object state (`GIT`).
    ///
    /// # Errors
    ///
    /// [`SavedModuleError`] when the archive carries none, its bytes will not
    /// read, or they are not a GFF.
    pub fn git(&self) -> Result<Gff, SavedModuleError> {
        self.read(ResourceType::Git, "GIT")
    }

    /// The party members standing in this module (`Mod_PlayerList`).
    ///
    /// One struct per member. The engine's `SavePlayers` puts a community
    /// name, the primary-player flag, first and last names, an object id and
    /// the member's whole creature serialization into each.
    ///
    /// The list rather than a typed view, for the reason the three resource
    /// accessors hand back trees: what a roster entry models is unsettled. It
    /// is a `.bic`-shaped header wrapped around a creature snapshot, which is
    /// not the shape a companion snapshot has, and deciding that is a question
    /// for the schema rather than for a caller in a hurry.
    ///
    /// Empty when the `IFO` carries no such list. The engine treats an absent
    /// container as a skip rather than a clear, which is a fact a writer has
    /// to respect and changes nothing here: either way this file names no
    /// member.
    ///
    /// This is one of the two places a save keeps a roster. The other is
    /// [`MountedSave::pifo_roster`], and which of them holds the party depends
    /// on how the save was taken. Nothing here picks between them.
    ///
    /// # Errors
    ///
    /// [`SavedModuleError`] when the archive carries no `IFO`, its bytes will
    /// not read, or they are not a GFF.
    pub fn roster(&self) -> Result<Vec<GffStruct>, SavedModuleError> {
        Ok(roster_in(&self.ifo()?))
    }

    /// The one entry of `resource_type`, with the resref it is filed under.
    ///
    /// By type rather than by name. The `IFO` is always `Module` but the other
    /// two take the area's name, which the module's name does not give, and a
    /// nested archive holds exactly one of each.
    fn entry_of(&self, resource_type: ResourceType) -> Option<(usize, ResRef)> {
        self.index
            .entries()
            .iter()
            .enumerate()
            .find(|(_, entry)| entry.resource_type == resource_type.into())
            .map(|(at, entry)| (at, entry.resref))
    }

    fn read(
        &self,
        resource_type: ResourceType,
        resource: &'static str,
    ) -> Result<Gff, SavedModuleError> {
        let (at, _) = self
            .entry_of(resource_type)
            .ok_or(SavedModuleError::Missing {
                module: self.module,
                resource,
            })?;
        let bytes = self
            .index
            .read_entry(at)
            .map_err(|source| SavedModuleError::Unreadable {
                module: self.module,
                resource,
                source,
            })?;
        read_gff_from_bytes(&bytes).map_err(|source| SavedModuleError::Malformed {
            module: self.module,
            resource,
            source,
        })
    }
}

/// A save game with its archive mounted and its contents typed.
#[derive(Debug)]
pub struct MountedSave {
    folder: PathBuf,
    vfs: GameVfs,
    slot: SaveSlot,
    party_table: Option<PartyTable>,
    globals: Option<GlobalVars>,
    factions: Option<Fac>,
    companions: Vec<Option<SavedCreature>>,
    stash: Option<Inv>,
    files: Vec<SaveFile>,
    staged: Staged,
    defects: Vec<SaveResourceDefect>,
}

impl MountedSave {
    /// Opens the save folder at `folder`, mounting its archive into `vfs`.
    ///
    /// `vfs` decides what a lookup falls back to. One built with
    /// [`GameVfs::from_game_root`] resolves install content the save does not
    /// override; a bare [`GameVfs::new`] serves the save alone, which is all
    /// anything here needs.
    ///
    /// Reads the sidecars, decodes the flat session resources, and locates the
    /// module the save says was active. Per-module state is not parsed: see
    /// [`SavedModule`].
    ///
    /// # Errors
    ///
    /// [`MountedSaveError`] when the folder holds no `SAVEGAME.sav` or the
    /// archive will not mount. Anything else that goes wrong is in
    /// [`Self::defects`].
    pub fn open(folder: impl AsRef<Path>, mut vfs: GameVfs) -> Result<Self, MountedSaveError> {
        let folder = folder.as_ref();
        mount_archive(folder, &mut vfs)?;

        let mut save = Self {
            folder: folder.to_path_buf(),
            vfs,
            slot: SaveSlot::read(folder),
            party_table: None,
            globals: None,
            factions: None,
            companions: vec![None; COMPANION_SLOTS],
            stash: None,
            files: Vec::new(),
            staged: Staged::default(),
            defects: Vec::new(),
        };
        save.read_contents();
        Ok(save)
    }

    /// The folder this was opened from.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The VFS with this save mounted on top.
    pub fn vfs(&self) -> &GameVfs {
        &self.vfs
    }

    /// The mounted archive.
    pub fn archive(&self) -> &SaveSource {
        self.vfs
            .mounted_save()
            .expect("open mounted the save into this VFS and nothing here unmounts it")
    }

    /// Every file this save consists of, whether or not this layer reads it.
    ///
    /// The set to copy before editing. A save is a folder rather than a file,
    /// so backing up `SAVEGAME.sav` alone leaves the sidecars behind, and
    /// restoring that over a save edited since produces a folder whose halves
    /// disagree with nothing in either saying so.
    ///
    /// Reports what is there rather than what should be. A folder can hold
    /// files no engine wrote, and a caller copying the save wants those too,
    /// so they arrive marked [`Unrecognised`](crate::SaveFileKind::Unrecognised)
    /// rather than dropped. Sorted by path, so two calls agree.
    ///
    /// # Backups are not this layer's
    ///
    /// Nothing here copies anything. Whether to keep a copy, where it goes,
    /// how many are kept and whether a user can turn it off are policy, and a
    /// library creating files nobody asked for is hard to opt out of. A tool
    /// batching a hundred saves wants no backup folders; an editor working on
    /// one probably does. With this set in hand the copy is a few lines and
    /// the policy stays where it belongs.
    pub fn files(&self) -> &[SaveFile] {
        &self.files
    }

    /// What is staged for the next commit.
    ///
    /// The dirty subset, against [`Self::files`]'s complete one. The two
    /// answer different questions: what this commit is about to write, and
    /// what the save consists of. A caller taking a backup wants the second,
    /// since restoring a copy of only what changed over a save edited since
    /// reproduces the mixed folder a commit works to avoid.
    ///
    /// Empty until something is staged, and staging is explicit throughout:
    /// nothing here tracks what a caller has touched.
    pub fn staged(&self) -> &Staged {
        &self.staged
    }

    /// Stages a change, by bytes.
    ///
    /// Bytes rather than a typed view, always. A view models what the engine
    /// reads at each path and drops the rest, so staging one would write a
    /// file missing everything it did not know about. A caller holding a
    /// [`GffDocument`](rakata_formats::GffDocument) passes `document.save()?`,
    /// which is the whole file including what no view models.
    ///
    /// [`Staged::sidecar`](crate::Staged::sidecar) replaces a loose file,
    /// [`session_resource`](crate::Staged::session_resource) one stored
    /// directly in the archive, and
    /// [`module_resource`](crate::Staged::module_resource) one belonging to a
    /// module the player visited.
    pub fn stage(&mut self) -> &mut Staged {
        &mut self.staged
    }

    /// The files this commit would replace.
    ///
    /// Resolved against the folder, so a staged sidecar that is not there yet
    /// names the file staging it would create.
    pub fn dirty_files(&self) -> Vec<SaveFile> {
        self.staged.dirty_files(&self.folder)
    }

    /// Writes every staged change back, and forgets the staging.
    ///
    /// Nothing that was not staged is touched, read, or re-encoded. A file
    /// nothing staged is left alone entirely; an archive entry nothing staged
    /// is copied byte for byte, which is why one this crate cannot parse comes
    /// through a commit intact. Each file goes to a temp beside its target and
    /// every temp reaches the disk before any of them is renamed, so a failure
    /// while writing leaves the save exactly as it was.
    ///
    /// Replacing anything rereads the save, so what a caller reads back after
    /// this is what was just written.
    ///
    /// Returns the files replaced, in the order they were replaced. Doing
    /// nothing when nothing is staged is deliberate rather than an
    /// optimisation: a commit that rewrote an untouched save would be the one
    /// thing this path exists to make impossible.
    ///
    /// # Errors
    ///
    /// Everything except the last two leaves the save untouched, the ones
    /// naming an unresolvable target included.
    /// [`CommitError::Rename`] means some files are new and some are old, and
    /// says how many were replaced. The module docs on
    /// [`commit`](crate::commit) have why that window is not closed here.
    /// [`CommitError::Reopen`] means the write succeeded and this handle is
    /// stale.
    pub fn commit(&mut self) -> Result<Vec<PathBuf>, CommitError> {
        let replaced = self.staged.commit_into(&self.folder, self.archive())?;
        self.staged.clear();
        if replaced.is_empty() {
            return Ok(replaced);
        }
        self.reread().map_err(|source| CommitError::Reopen {
            source: Box::new(source),
        })?;
        Ok(replaced)
    }

    /// Rereads the save from disk, remounting the archive.
    ///
    /// A commit replaces whole files rather than editing them, so everything
    /// this mount decoded describes the files it was opened with, and a rename
    /// leaves the handle behind the archive serving bytes whose file is gone.
    /// Nothing fails; the reads just answer from before the write. That is the
    /// trap this closes: read a `GIT`, edit it, commit, read it again, and
    /// without this the second read hands back the version without the edit,
    /// so an edit built on it drops the first one.
    fn reread(&mut self) -> Result<(), MountedSaveError> {
        mount_archive(&self.folder, &mut self.vfs)?;
        self.slot = SaveSlot::read(&self.folder);
        self.read_contents();
        Ok(())
    }

    /// Reads the sidecars and the archive's flat resources into this mount.
    ///
    /// Everything here is derived from what is on disk now, so it is what a
    /// commit invalidates and what [`Self::reread`] redoes. The mount and the
    /// slot sit outside it because [`Self::open`] needs both before it has a
    /// value to call this on; each of the two callers refreshes them itself.
    fn read_contents(&mut self) {
        let mut defects = Vec::new();
        let party_table = read_sidecar(&self.folder, SIDECARS[0].0, SIDECARS[0].1, &mut defects);
        let globals = read_sidecar(&self.folder, SIDECARS[1].0, SIDECARS[1].1, &mut defects);
        // Through the view, which checks the container's own magic. Reading
        // off the root cannot: a root struct carries no fourcc, so a folder
        // whose sidecars have been swapped would decode each as a table of
        // defaults and report nothing wrong with the save.
        self.party_table = party_table.and_then(|gff| checked(SIDECARS[0], &gff, &mut defects));
        self.globals = globals.and_then(|gff| checked(SIDECARS[1], &gff, &mut defects));
        self.files = files::walk(&self.folder);
        self.defects = defects;
        self.decode_session_resources();
    }

    /// The folder-level view of this save, sidecars included.
    pub fn slot(&self) -> &SaveSlot {
        &self.slot
    }

    /// The load-menu metadata block as opened, from the slot rather than read
    /// again.
    pub fn nfo(&self) -> Option<&Nfo> {
        self.slot.nfo.as_ref()
    }

    /// The party table sidecar, as opened.
    pub fn party_table(&self) -> Option<&PartyTable> {
        self.party_table.as_ref()
    }

    /// The campaign globals sidecar, as opened.
    pub fn globals(&self) -> Option<&GlobalVars> {
        self.globals.as_ref()
    }

    /// The whole-session faction table (`REPUTE`), as opened.
    ///
    /// One per save rather than one per module: the engine rewrites the entire
    /// table whenever it stores a module.
    pub fn factions(&self) -> Option<&Fac> {
        self.factions.as_ref()
    }

    /// The party's shared item stash (`INVENTORY`), as opened.
    pub fn stash(&self) -> Option<&Inv> {
        self.stash.as_ref()
    }

    /// The recruited companion in `npc.2da` row `slot` as opened, when the save
    /// holds one.
    ///
    /// A slot never recruited has no file at all, so an early-game save
    /// answers `None` for most of them. Returns `None` for a slot past the
    /// nine the engine writes.
    pub fn companion(&self, slot: usize) -> Option<&SavedCreature> {
        self.companions.get(slot)?.as_ref()
    }

    /// Every companion snapshot the save holds as opened, with the slot it sits
    /// in.
    pub fn companions(&self) -> impl Iterator<Item = (usize, &SavedCreature)> {
        self.companions
            .iter()
            .enumerate()
            .filter_map(|(slot, creature)| Some((slot, creature.as_ref()?)))
    }

    /// The saved state of the module the save says was active.
    ///
    /// `None` when the sidecar names no module or the archive holds no state
    /// under that name, which is damage rather than an ordinary state: the
    /// module the player was standing in is the one the engine always stores.
    pub fn active_module(&self) -> Option<SavedModule<'_>> {
        let name = &self.nfo()?.last_module;
        self.module(&ResRef::new(name).ok()?)
    }

    /// The saved state of any module the player visited.
    pub fn module(&self, module: &ResRef) -> Option<SavedModule<'_>> {
        Some(SavedModule {
            module: *module,
            index: self.archive().module(module)?,
        })
    }

    /// Every module the save holds state for, in unspecified order.
    pub fn modules(&self) -> impl Iterator<Item = &ResRef> + '_ {
        self.archive().modules()
    }

    /// Every resource stored flat in the archive, by name and type.
    ///
    /// The session tier: the companion snapshots, the party's stash, the
    /// faction table, and whatever else a build of the engine put there. Named
    /// rather than guessed, because which resources a save carries at this
    /// level varies with how far the player has got and a list written here
    /// would be a list of what one save happened to hold.
    ///
    /// A module's nested archive is not one of these. It sits at the same level
    /// of the file and is a container rather than a resource: it holds the
    /// per-module state [`Self::modules`] enumerates, and reading it as a
    /// resource would hand a caller an archive where it expected a document.
    ///
    /// Read off the index, so this costs no archive reads. The order is the
    /// archive's own.
    pub fn session_resources(&self) -> impl Iterator<Item = (ResRef, ResourceTypeCode)> + '_ {
        let nested = ResourceTypeCode::from(ResourceType::Sav);
        self.archive()
            .archive()
            .entries()
            .iter()
            .filter(move |entry| entry.resource_type != nested)
            .map(|entry| (entry.resref, entry.resource_type))
    }

    /// The load-menu screenshot (`Screen.tga`), decoded.
    ///
    /// A loose sidecar, so the load menu can draw a save list without opening
    /// megabytes of archive per slot. Decoded on the way out rather than at
    /// open, because a caller listing saves wants the metadata and none of the
    /// pictures.
    ///
    /// Hands back [`Tga`] itself. Width, height and the RGBA pixels are all
    /// already on it, and a struct carrying copies of the three would be a
    /// copy and nothing else.
    ///
    /// `Ok(None)` is a save with no screenshot, which is ordinary: the
    /// autosave writer places none, and every committed autosave fixture is
    /// without one.
    ///
    /// # Errors
    ///
    /// [`SaveResourceDefect`] when the file is there and will not read off
    /// disk or will not decode.
    pub fn screenshot(&self) -> Result<Option<Tga>, SaveResourceDefect> {
        let Some(bytes) = self.sidecar_bytes(files::SCREENSHOT_NAME)? else {
            return Ok(None);
        };
        read_tga_from_bytes(&bytes).map(Some).map_err(|source| {
            SaveResourceDefect::SidecarWrongShape {
                name: files::SCREENSHOT_NAME,
                view: "a TGA",
                detail: source.to_string(),
            }
        })
    }

    /// The party staged in `pifo.ifo`, when the save carries one.
    ///
    /// A folder sidecar rather than anything inside the archive, and it could
    /// not be otherwise: the autosave writer copies it in after the archive is
    /// finished and torn down, so it arrives too late to be swept in even in
    /// principle. Looking for `pifo` among the archive's resources finds
    /// nothing, whatever the save.
    ///
    /// Written by that path alone. Crossing a module boundary stages the party
    /// out to a scratch `pifo` on the way and reads it back on the way in, and
    /// only the autosave writer keeps a copy, so `None` is what a manual save
    /// answers rather than a sign anything is missing.
    ///
    /// Filed under the same `Mod_PlayerList` label a module roster uses, and
    /// the entries beneath it are not the same shape. A module's are creature
    /// snapshots wrapped in what `SavePlayers` adds: a community name, the
    /// primary-player flag, first and last names, an object id. Both autosaves
    /// this was checked against, the committed fixture and one on the vanilla
    /// install, carry the bare snapshot and none of the five. Each holds a
    /// single member, so nothing here says what a fuller party looks like.
    ///
    /// So this is a separate answer from a module roster rather than a copy of
    /// one, and which of the two describes the party depends on when the save
    /// was taken. Both are served and neither is preferred here; see
    /// [`SavedModule::roster`].
    ///
    /// # Errors
    ///
    /// [`SaveResourceDefect`] when the sidecar is there and will not read off
    /// disk or is not a GFF.
    pub fn pifo_roster(&self) -> Result<Option<Vec<GffStruct>>, SaveResourceDefect> {
        let Some(bytes) = self.sidecar_bytes(files::PIFO_NAME)? else {
            return Ok(None);
        };
        let gff = read_gff_from_bytes(&bytes).map_err(|source| {
            SaveResourceDefect::SidecarWrongShape {
                name: files::PIFO_NAME,
                view: "a GFF",
                detail: source.to_string(),
            }
        })?;
        Ok(Some(roster_in(&gff)))
    }

    /// One loose sidecar's bytes, or `None` when the folder holds no such file.
    ///
    /// For the two sidecars nothing reads at open. The three that are read
    /// there go through [`read_sidecar`], which records why one failed instead
    /// of handing the reason back.
    fn sidecar_bytes(&self, name: &'static str) -> Result<Option<Vec<u8>>, SaveResourceDefect> {
        let Some(path) = find_case_insensitive_file(&self.folder, name)
            .ok()
            .flatten()
        else {
            return Ok(None);
        };
        fs::read(&path)
            .map(Some)
            .map_err(|source| SaveResourceDefect::SidecarUnreadable {
                name,
                detail: source.to_string(),
            })
    }

    /// What could not be turned into its typed form.
    ///
    /// Covers the sidecars and the flat session resources. Damage inside the
    /// archive's own tables is [`SaveSource::defects`] and
    /// [`SaveSource::module_defects`], reached through [`Self::archive`].
    pub fn defects(&self) -> &[SaveResourceDefect] {
        &self.defects
    }

    /// Whether anything about this save was unreadable.
    ///
    /// Covers both what this layer could not decode and what the archive layer
    /// could not index.
    pub fn is_damaged(&self) -> bool {
        !self.defects.is_empty() || self.archive().is_damaged()
    }

    /// Decodes the flat resources the save's archive carries by name.
    ///
    /// By name rather than by type throughout, which is how the engine reads
    /// them and the only way to reach the stash: it is filed under the generic
    /// resource type `0` rather than one of its own.
    fn decode_session_resources(&mut self) {
        let mut defects = std::mem::take(&mut self.defects);

        self.factions = self
            .flat_gff("REPUTE", &mut defects)
            .and_then(|(resref, gff)| match Fac::from_gff(&gff) {
                Ok(factions) => Some(factions),
                Err(source) => {
                    defects.push(SaveResourceDefect::WrongShape {
                        resref,
                        view: "Fac",
                        detail: source.to_string(),
                    });
                    None
                }
            });

        self.stash = self
            .flat_gff("INVENTORY", &mut defects)
            .and_then(|(resref, gff)| match Inv::from_gff(&gff) {
                Ok(stash) => Some(stash),
                Err(source) => {
                    defects.push(SaveResourceDefect::WrongShape {
                        resref,
                        view: "Inv",
                        detail: source.to_string(),
                    });
                    None
                }
            });

        for slot in 0..COMPANION_SLOTS {
            let name = format!("AVAILNPC{slot}");
            self.companions[slot] = self
                .flat_gff(&name, &mut defects)
                .map(|(_, gff)| SavedCreature::read_element(&gff.root));
        }

        self.defects = defects;
    }

    /// Reads one top-level resource by name and parses it as a GFF.
    ///
    /// Matches on the resref alone. The flat set spans three resource types
    /// and one of them is the untyped `0`, so the name is the only key all
    /// three share, and it is the key the engine uses.
    fn flat_gff(&self, name: &str, defects: &mut Vec<SaveResourceDefect>) -> Option<(ResRef, Gff)> {
        let archive = self.archive().archive();
        let (at, resref) = archive
            .entries()
            .iter()
            .enumerate()
            .find(|(_, entry)| entry.resref.to_string().eq_ignore_ascii_case(name))
            .map(|(at, entry)| (at, entry.resref))?;

        let bytes = match archive.read_entry(at) {
            Ok(bytes) => bytes,
            Err(source) => {
                defects.push(SaveResourceDefect::Unreadable {
                    resref,
                    detail: source.to_string(),
                });
                return None;
            }
        };
        match read_gff_from_bytes(&bytes) {
            Ok(gff) => Some((resref, gff)),
            Err(source) => {
                defects.push(SaveResourceDefect::WrongShape {
                    resref,
                    view: "a GFF",
                    detail: source.to_string(),
                });
                None
            }
        }
    }
}

/// Mounts the archive `folder` is built around into `vfs`.
fn mount_archive(folder: &Path, vfs: &mut GameVfs) -> Result<(), MountedSaveError> {
    let archive = find_case_insensitive_file(folder, ARCHIVE_NAME)
        .ok()
        .flatten()
        .ok_or_else(|| MountedSaveError::NoArchive {
            folder: folder.to_path_buf(),
        })?;
    vfs.mount_save(&archive)?;
    Ok(())
}

/// The `Mod_PlayerList` a roster-carrying `IFO` holds.
///
/// Cloned rather than borrowed because both callers read the tree to get here
/// and neither keeps it.
///
/// Empty covers three cases a reader cannot usefully tell apart: no such
/// field, an empty list, and a `Mod_PlayerList` that is not a list at all.
/// None of the three names a party member, and the last is not something any
/// writer produces.
fn roster_in(gff: &Gff) -> Vec<GffStruct> {
    match gff.root.field(ROSTER) {
        Some(GffValue::List(members)) => members.clone(),
        Some(_) | None => Vec::new(),
    }
}

/// Reads one sidecar as its view, recording a container that belongs to
/// something else.
///
/// The check the root-taking reader cannot do. A `PARTYTABLE.res` holding a
/// globals table is a folder somebody rearranged, and decoding it anyway
/// produces a view full of defaults that reads as an ordinary empty save.
fn checked<T: FromGff>(
    sidecar: (&'static str, &'static str),
    gff: &Gff,
    defects: &mut Vec<SaveResourceDefect>,
) -> Option<T>
where
    T::Error: std::fmt::Display,
{
    let (name, view) = sidecar;
    match T::from_gff(gff) {
        Ok(read) => Some(read),
        Err(source) => {
            defects.push(SaveResourceDefect::SidecarWrongShape {
                name,
                view,
                detail: source.to_string(),
            });
            None
        }
    }
}

/// Reads and parses one loose sidecar, recording why it could not be.
///
/// A missing sidecar is not recorded. `SaveSlot` already reports a missing
/// `savenfo.res`, and the other two are absent from a folder somebody unpacked
/// by hand without that being this layer's finding.
fn read_sidecar(
    folder: &Path,
    name: &'static str,
    view: &'static str,
    defects: &mut Vec<SaveResourceDefect>,
) -> Option<Gff> {
    let path = find_case_insensitive_file(folder, name).ok().flatten()?;
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(source) => {
            defects.push(SaveResourceDefect::SidecarUnreadable {
                name,
                detail: source.to_string(),
            });
            return None;
        }
    };
    match read_gff_from_bytes(&bytes) {
        Ok(gff) => Some(gff),
        Err(source) => {
            defects.push(SaveResourceDefect::SidecarWrongShape {
                name,
                view,
                detail: source.to_string(),
            });
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_formats::gff_label;

    fn roster_of(label: &str) -> Gff {
        let mut root = GffStruct::new(0xFFFF_FFFF_u32.cast_signed());
        root.push_field(
            rakata_formats::gff::GffLabel::new(label).expect("a label short enough to fit"),
            GffValue::List(vec![GffStruct::new(0)]),
        );
        Gff {
            file_type: *b"IFO ",
            root,
        }
    }

    /// A roster is read under the documented label and no other.
    ///
    /// The bare `PlayerList` is what the code this replaced also accepted. It
    /// is in no documentation page and in none of the saves on this machine,
    /// and the read side is where a write side would learn the habit.
    #[test]
    fn only_the_documented_spelling_names_a_roster() {
        assert_eq!(roster_in(&roster_of(ROSTER)).len(), 1);
        assert!(roster_in(&roster_of("PlayerList")).is_empty());
    }

    /// The engine reads an absent container as an empty count, so a file
    /// carrying no list and one carrying an empty list name the same party.
    #[test]
    fn a_roster_that_is_not_there_reads_as_no_members() {
        let mut root = GffStruct::new(0);
        assert!(roster_in(&Gff {
            file_type: *b"IFO ",
            root: root.clone(),
        })
        .is_empty());

        root.push_field(gff_label!("Mod_PlayerList"), GffValue::List(Vec::new()));
        assert!(roster_in(&Gff {
            file_type: *b"IFO ",
            root,
        })
        .is_empty());
    }
}
