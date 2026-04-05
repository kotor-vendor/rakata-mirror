#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![warn(clippy::as_conversions)]

//! K1 save-domain backend APIs.
//!
//! This crate provides a K1-focused, typed save model and read/write helpers for
//! canonical split save-directory layouts.

/// Save-domain I/O and layout helpers.
pub mod io;
/// Typed save-domain data model.
pub mod model;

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
