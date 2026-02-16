//! Save-domain I/O and layout helpers.
//!
//! ## Topology
//! - `read`: open/reload flows for embedded and split-save layouts.
//! - `write`: save/backup flows for embedded and split-save layouts.
//! - `mapping`: typed model <-> GFF/archive mapping and patch helpers.
//!
//! ## Save Layouts
//! - Embedded: `SAVEGAME.sav` containing `savenfo/globalvars/partytable`.
//! - Split: directory sidecars (`savenfo.res`, `globalvars.res`, `partytable.res`) plus
//!   `savegame.sav`.

use std::path::PathBuf;

use kotor_formats::{Erf, ErfBinaryError, GffBinaryError};
use thiserror::Error;

use crate::model::SaveEditorModel;

mod mapping;
mod read;
mod write;

/// Opened save state and editable model.
#[derive(Debug)]
pub struct OpenedSave {
    /// Input path used to open the save.
    pub path: PathBuf,
    /// Canonical save archive (`savegame.sav`).
    pub archive: Erf,
    /// Embedded `savenfo` index for single-file layouts.
    pub savenfo_index: Option<usize>,
    /// Embedded `globalvars` index for single-file layouts.
    pub globalvars_index: Option<usize>,
    /// Embedded `partytable` index for single-file layouts.
    pub partytable_index: Option<usize>,
    /// Editable typed model.
    pub model: SaveEditorModel,
    /// Save layout metadata.
    pub layout: SaveLayout,
    /// Optional screenshot preview payload.
    pub screenshot: Option<SaveScreenshot>,
}

/// Backing save layout.
#[derive(Debug, Clone)]
pub enum SaveLayout {
    /// Single archive save.
    EmbeddedInSav,
    /// Directory save with sidecars.
    Directory {
        /// Save directory root.
        save_dir: PathBuf,
        /// Path to `savegame.sav`.
        savegame_path: PathBuf,
        /// Path to `savenfo.res`.
        savenfo_path: PathBuf,
        /// Path to `globalvars.res`.
        globalvars_path: PathBuf,
        /// Path to `partytable.res`.
        partytable_path: PathBuf,
    },
}

/// Decoded save screenshot preview.
#[derive(Debug, Clone)]
pub struct SaveScreenshot {
    /// Width in pixels.
    pub width: usize,
    /// Height in pixels.
    pub height: usize,
    /// RGBA8 pixel data.
    pub rgba_pixels: Vec<u8>,
}

/// Save backend error.
#[derive(Debug, Error)]
pub enum SaveEditorError {
    /// Filesystem I/O failure.
    #[error("I/O failure for `{path}`: {source}")]
    Io {
        /// Path involved in failure.
        path: PathBuf,
        /// Source I/O error.
        #[source]
        source: std::io::Error,
    },
    /// Archive parse/write failure.
    #[error(transparent)]
    Archive(#[from] ErfBinaryError),
    /// Missing required resource in archive.
    #[error("missing required resource `{resource}` in save archive")]
    MissingResource {
        /// Required resource name.
        resource: &'static str,
    },
    /// Missing required nested resource in archive.
    #[error("missing required resource `{resource}` in save archive")]
    MissingArchiveResource {
        /// Required nested resource name.
        resource: String,
    },
    /// Missing required sidecar file in split save layout.
    #[error("missing required save directory file `{filename}` in `{directory}`")]
    MissingDirectoryFile {
        /// Expected filename.
        filename: &'static str,
        /// Searched directory path.
        directory: PathBuf,
    },
    /// Input path had no parent folder.
    #[error("selected path has no parent directory: `{path}`")]
    NoParent {
        /// Input path lacking a parent.
        path: PathBuf,
    },
    /// GFF parse failure.
    #[error("failed to parse `{resource}` GFF: {source}")]
    GffParse {
        /// Resource label.
        resource: &'static str,
        /// Source parse error.
        #[source]
        source: GffBinaryError,
    },
    /// GFF serialization failure.
    #[error("failed to serialize `{resource}` GFF: {source}")]
    GffWrite {
        /// Resource label.
        resource: &'static str,
        /// Source serialization error.
        #[source]
        source: GffBinaryError,
    },
    /// Missing required field.
    #[error("missing required field `{field}` in `{resource}`")]
    MissingField {
        /// Resource label.
        resource: &'static str,
        /// Field label.
        field: &'static str,
    },
    /// Field type mismatch.
    #[error("invalid type for `{field}` in `{resource}`: expected {expected}, got {actual}")]
    InvalidFieldType {
        /// Resource label.
        resource: &'static str,
        /// Field label.
        field: &'static str,
        /// Expected type.
        expected: &'static str,
        /// Actual type.
        actual: &'static str,
    },
    /// Global-vars structure mismatch.
    #[error("invalid globals data: {detail}")]
    InvalidGlobalsData {
        /// Validation failure detail.
        detail: String,
    },
    /// Party member count exceeds serialized field capacity.
    #[error("party member count exceeds UInt8 capacity: {count}")]
    TooManyPartyMembers {
        /// Count that exceeded serialized limits.
        count: usize,
    },
    /// Internal invariant failure.
    #[error("internal invariant failure: {detail}")]
    InternalInvariant {
        /// Invariant detail.
        detail: &'static str,
    },
}

pub use read::{open_save, reload};
pub use write::save_in_place_with_backup;
