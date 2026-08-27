#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![warn(clippy::as_conversions)]

//! K1 save-domain backend APIs.
//!
//! This crate provides a K1-focused, typed save model and read/write helpers for
//! canonical split save-directory layouts.

/// Writing a save back.
pub mod commit;
/// What a save folder consists of.
pub mod files;
mod from_gff;
/// `GLOBALVARS.res` campaign plot state.
pub mod globalvars;
/// `INVENTORY`, the party's shared item stash.
pub mod inventory;
/// A save opened for real, archive mounted.
pub mod mounted;
/// `savenfo.res` load-menu metadata.
pub mod nfo;
/// `PARTYTABLE.res` party and session state.
pub mod partytable;
/// Which of this crate's views models a given container.
pub mod schema;
/// Save discovery from a folder and its sidecars, without opening the archive.
pub mod slot;

pub use commit::{CommitError, Staged, StagedTarget};
pub use files::{SaveFile, SaveFileKind};
pub use from_gff::WrongFileType;
pub use mounted::{
    MountedSave, MountedSaveError, SaveResourceDefect, SavedModule, SavedModuleError,
};
/// The schema of the view modelling a container, found by its magic.
pub use schema::schema_for;
/// Which write path produced a slot's `savenfo.res`.
pub use slot::SaveContentKind;
/// One save folder, read without opening its archive.
pub use slot::SaveSlot;
/// Something wrong with one slot that did not stop it being listed.
pub use slot::SlotDefect;
/// Which of the engine's slots a save folder is.
pub use slot::SlotRole;
