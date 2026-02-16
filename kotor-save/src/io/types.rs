//! Public save I/O data types.

use std::path::PathBuf;

use kotor_formats::Erf;

use crate::model::SaveEditorModel;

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
