//! Save-domain I/O and layout helpers.
//!
//! ## Topology
//! - `types`: public save-layout and opened-save data types.
//! - `error`: public error type for save I/O operations.
//! - `read`: open/reload flows for canonical split-save layouts.
//! - `write`: save/backup flows for canonical split-save layouts.
//! - `discover`: save-path discovery/index helpers.
//! - `map_gff`: typed model <-> GFF/archive mapping helpers.
//! - `archive_updates`: archive patch routines for inventory/character/door edits.
//!
//! ## Flow
//! ```text
//! open_save
//!   -> read (archive + sidecars)
//!   -> map_gff (typed model extraction)
//!
//! save_in_place_with_backup
//!   -> map_gff (typed model serialization)
//!   -> archive_updates (inventory/character/door patches)
//!   -> write (persist + backup)
//! ```

mod archive_updates;
mod discover;
mod error;
mod map_gff;
mod read;
mod types;
mod validate;
mod write;

/// Save discovery/index entrypoints and data types.
pub use discover::{discover_saves, SaveDiscoveryEntry, SaveLayoutKind};
/// Save I/O error type.
pub use error::SaveEditorError;
/// Save open/reload entrypoints.
pub use read::{open_save, reload};
/// Public save layout and loaded-save data types.
pub use types::{OpenedSave, SaveLayout, SaveScreenshot};
/// Save validation entrypoints and diagnostics.
pub use validate::{
    validate_k1_save, validate_opened_save, SaveValidationDiagnostic, SaveValidationReport,
    SaveValidationSeverity,
};
/// Save persistence entrypoint with backup creation.
pub use write::save_in_place_with_backup;
