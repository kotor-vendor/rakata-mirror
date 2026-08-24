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
/// Save-domain I/O and layout helpers.
pub mod io;
/// Typed save-domain data model.
pub mod model;
/// A save opened for real, archive mounted.
pub mod mounted;
/// `savenfo.res` load-menu metadata.
pub mod nfo;
/// `PARTYTABLE.res` party and session state.
pub mod partytable;
/// Save discovery from a folder and its sidecars, without opening the archive.
pub mod slot;

pub use commit::{CommitError, Staged, StagedTarget};
pub use files::{SaveFile, SaveFileKind};
pub use from_gff::WrongFileType;
pub use io::{
    discover_saves, open_save, reload, save_in_place_with_backup, validate_k1_save,
    validate_opened_save, OpenedSave, SaveDiscoveryEntry, SaveEditorError, SaveLayout,
    SaveLayoutKind, SaveScreenshot, SaveValidationDiagnostic, SaveValidationReport,
    SaveValidationSeverity,
};
/// Available NPC row.
pub use model::AvailableNpcModel;
/// Boolean global variable entry.
pub use model::BooleanGlobalModel;
/// Character summary row.
pub use model::CharacterModel;
/// Door state row.
pub use model::DoorModel;
/// Global variable groups.
pub use model::GlobalsModel;
/// Inventory item row.
pub use model::InventoryItemModel;
/// Journal entry row.
pub use model::JournalEntryModel;
/// Numeric global variable entry.
pub use model::NumberGlobalModel;
/// Party member row.
pub use model::PartyMemberModel;
/// Party-table data (`partytable`).
pub use model::PartyTableModel;
/// Top-level editable save model.
pub use model::SaveEditorModel;
/// Save metadata fields (`savenfo`).
pub use model::SaveNfoModel;
pub use mounted::{
    MountedSave, MountedSaveError, SaveResourceDefect, SavedModule, SavedModuleError,
};
/// Which write path produced a slot's `savenfo.res`.
pub use slot::SaveContentKind;
/// One save folder, read without opening its archive.
pub use slot::SaveSlot;
/// Something wrong with one slot that did not stop it being listed.
pub use slot::SlotDefect;
/// Which of the engine's slots a save folder is.
pub use slot::SlotRole;
