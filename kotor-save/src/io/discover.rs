//! Save discovery and indexing helpers.
//!
//! These helpers provide a lightweight scan for candidate KotOR save inputs.
//! They do not parse save contents and are intended for open-dialog indexing UX.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use kotor_fs::find_case_insensitive_file;

/// Detected save layout kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveLayoutKind {
    /// A single-file archive save (`*.sav`).
    EmbeddedInSav,
    /// A split save directory containing `savegame.sav`.
    Directory,
}

/// A discovered save candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveDiscoveryEntry {
    /// Path that should be passed into [`crate::open_save`].
    pub input_path: PathBuf,
    /// Detected layout kind.
    pub layout: SaveLayoutKind,
}

/// Discover save candidates under `root`.
///
/// Rules:
/// - If `root` is a file and has a `.sav` extension, it is returned as a single
///   candidate.
/// - If `root` is a directory, the scan checks immediate children only:
///   - `.sav` files are returned as embedded candidates.
///   - directories containing `savegame.sav` (case-insensitive) are returned as
///     split-layout candidates.
///
/// Returned entries are sorted by case-insensitive path text for stable display.
pub fn discover_saves(root: &Path) -> Result<Vec<SaveDiscoveryEntry>, io::Error> {
    if root.is_file() {
        if has_sav_extension(root) {
            return Ok(vec![SaveDiscoveryEntry {
                input_path: root.to_path_buf(),
                layout: SaveLayoutKind::EmbeddedInSav,
            }]);
        }
        return Ok(Vec::new());
    }

    if !root.is_dir() {
        return Ok(Vec::new());
    }

    let mut entries = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();

        if path.is_file() && has_sav_extension(&path) {
            entries.push(SaveDiscoveryEntry {
                input_path: path,
                layout: SaveLayoutKind::EmbeddedInSav,
            });
            continue;
        }

        if path.is_dir() && find_case_insensitive_file(&path, "savegame.sav")?.is_some() {
            entries.push(SaveDiscoveryEntry {
                input_path: path,
                layout: SaveLayoutKind::Directory,
            });
        }
    }

    entries.sort_by_key(|entry| entry.input_path.to_string_lossy().to_ascii_lowercase());
    Ok(entries)
}

fn has_sav_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("sav"))
        .unwrap_or(false)
}
