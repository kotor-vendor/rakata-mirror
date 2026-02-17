//! Public save I/O data types.

use std::path::PathBuf;

use rakata_formats::Erf;

use crate::model::SaveEditorModel;

/// Opened save state and editable model.
#[derive(Debug)]
pub struct OpenedSave {
    /// Input path used to open the save.
    pub path: PathBuf,
    /// Canonical save archive (`savegame.sav`).
    pub archive: Erf,
    /// Editable typed model.
    pub model: SaveEditorModel,
    /// Save layout metadata.
    pub layout: SaveLayout,
    /// Optional screenshot preview payload.
    pub screenshot: Option<SaveScreenshot>,
}

/// Backing split-save directory layout.
#[derive(Debug, Clone)]
pub struct SaveLayout {
    /// Save directory root.
    pub save_dir: PathBuf,
    /// Path to `savegame.sav`.
    pub savegame_path: PathBuf,
    /// Path to `savenfo.res`.
    pub savenfo_path: PathBuf,
    /// Path to `globalvars.res`.
    pub globalvars_path: PathBuf,
    /// Path to `partytable.res`.
    pub partytable_path: PathBuf,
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
