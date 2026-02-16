//! Save-domain I/O and layout helpers.
//!
//! ## Topology
//! - `types`: public save-layout and opened-save data types.
//! - `error`: public error type for save I/O operations.
//! - `read`: open/reload flows for embedded and split-save layouts.
//! - `write`: save/backup flows for embedded and split-save layouts.
//! - `map_gff`: typed model <-> GFF/archive mapping helpers.
//! - `archive_updates`: archive patch routines for inventory/character/door edits.

mod archive_updates;
mod error;
mod map_gff;
mod read;
mod types;
mod write;

pub use error::SaveEditorError;
pub use read::{open_save, reload};
pub use types::{OpenedSave, SaveLayout, SaveScreenshot};
pub use write::save_in_place_with_backup;
