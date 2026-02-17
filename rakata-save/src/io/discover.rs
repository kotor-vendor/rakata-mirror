//! Save discovery and indexing helpers.
//!
//! These helpers provide a lightweight scan for candidate KotOR save inputs.
//! They do not parse save contents and are intended for open-dialog indexing UX.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rakata_core::fs::find_case_insensitive_file;

/// Detected save layout kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveLayoutKind {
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
/// - If `root` is a file and is one of `savegame.sav` or required sidecar files,
///   its parent directory is returned as a single candidate.
/// - If `root` is a directory, the scan checks immediate children only:
///   - directories containing `savegame.sav` (case-insensitive) are returned as
///     split-layout candidates.
///
/// Returned entries are sorted by case-insensitive path text for stable display.
pub fn discover_saves(root: &Path) -> Result<Vec<SaveDiscoveryEntry>, io::Error> {
    if root.is_file() {
        let Some(parent) = root.parent().filter(|parent| parent.is_dir()) else {
            return Ok(Vec::new());
        };
        if is_split_save_file(root) && find_case_insensitive_file(parent, "savegame.sav")?.is_some()
        {
            return Ok(vec![SaveDiscoveryEntry {
                input_path: parent.to_path_buf(),
                layout: SaveLayoutKind::Directory,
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

fn is_split_save_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| {
            name.eq_ignore_ascii_case("savegame.sav")
                || name.eq_ignore_ascii_case("savenfo.res")
                || name.eq_ignore_ascii_case("globalvars.res")
                || name.eq_ignore_ascii_case("partytable.res")
        })
        .unwrap_or(false)
}
