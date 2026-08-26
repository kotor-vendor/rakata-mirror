//! What a save folder consists of, named once.
//!
//! # Why a caller needs this before editing
//!
//! A save is a folder, not a file. Somebody who reasonably assumes it is
//! `SAVEGAME.sav` backs up one file and misses three sidecars, and restoring
//! that partial copy over a save edited since produces the mixed state a
//! commit works hard to avoid: new party gold beside an old creature, with
//! nothing in either file saying the two disagree.
//!
//! That is knowledge a caller cannot derive from the folder, so this layer
//! owes it to them rather than leaving them to guess. It is the reason this
//! module is read-only and lands ahead of anything that writes.
//!
//! # The folder is open, like the archive inside it
//!
//! The table in `known` names the files the engine writes. It is not a filter. A save
//! folder can hold anything a save manager, a screenshot tool or a previous
//! game version left there, and a caller copying a save wants those too, so
//! [`MountedSave::files`](crate::MountedSave::files) reports every entry and
//! marks the ones nobody here recognises rather than dropping them.
//!
//! A file this library was writing when a commit failed is named too, as
//! [`SaveFileKind::Leftover`], because "safe to delete" and "copy this into
//! the backup" are different answers and an unrecognised file gets the second.
//!
//! # Casing
//!
//! The engine's own spelling is mixed and inconsistent: `savenfo.res` beside
//! `PARTYTABLE.res` beside `Screen.tga`. Reads match case-insensitively,
//! because a folder that has been through a save manager or a
//! case-sensitive filesystem may carry any spelling. Writes use the spelling
//! here, so a file this layer produces is one the engine would have written.

use std::path::{Path, PathBuf};

/// What one file in a save folder is to the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SaveFileKind {
    /// `SAVEGAME.sav`: every visited module's state, and the flat session
    /// resources, in one ERF.
    Archive,
    /// A file the engine reads without opening the archive.
    ///
    /// The load menu reads these to draw a save list, which is why they sit
    /// outside: listing saves would otherwise mean opening megabytes per slot.
    Sidecar,
    /// `CORRUPT.res`, which the engine leaves behind when an unpack failed
    /// partway.
    ///
    /// Part of the save rather than debris: a copy taken without it presents a
    /// damaged save as an intact one.
    Marker,
    /// A temp this library was part-way through writing when a commit failed.
    ///
    /// Inert, and safe to delete. Named rather than left unrecognised because
    /// the difference matters to a caller copying the save: an unrecognised
    /// file belongs in the backup and this one does not.
    Leftover,
    /// Something this layer does not recognise.
    ///
    /// Reported rather than hidden. It is still in the folder, a caller
    /// copying the save still wants it, and this layer has no basis for
    /// deciding it does not belong.
    Unrecognised,
}

/// One file a save consists of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveFile {
    /// Where it is, as found on disk rather than as the engine spells it.
    pub path: PathBuf,
    /// What it is.
    pub kind: SaveFileKind,
}

impl SaveFile {
    /// The filename as found on disk.
    ///
    /// Empty only for a path with no final component, which a directory walk
    /// does not produce.
    pub fn name(&self) -> &str {
        self.path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
    }
}

/// The archive every save folder is built around.
pub(crate) const ARCHIVE_NAME: &str = "SAVEGAME.sav";

/// The party staged out at a module boundary, which only the autosave path
/// leaves in the folder.
pub(crate) const PIFO_NAME: &str = "pifo.ifo";

/// The load-menu screenshot.
pub(crate) const SCREENSHOT_NAME: &str = "Screen.tga";

/// Every file the engine itself writes into a save folder, in its own casing.
///
/// `pifo.ifo` is written by the autosave path alone, and `Screen.tga` and
/// `CORRUPT.res` are each conditional, so a save carrying only some of these
/// is ordinary rather than damaged.
pub const fn known() -> &'static [(&'static str, SaveFileKind)] {
    &[
        (ARCHIVE_NAME, SaveFileKind::Archive),
        ("savenfo.res", SaveFileKind::Sidecar),
        ("PARTYTABLE.res", SaveFileKind::Sidecar),
        ("GLOBALVARS.res", SaveFileKind::Sidecar),
        (PIFO_NAME, SaveFileKind::Sidecar),
        (SCREENSHOT_NAME, SaveFileKind::Sidecar),
        ("CORRUPT.res", SaveFileKind::Marker),
    ]
}

/// The engine's own spelling of `name`, or `name` when it writes no such file.
///
/// What a write path uses to name its output, so a file this layer produces is
/// spelled the way one the engine produced would be.
pub fn engine_casing(name: &str) -> &str {
    known()
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(name))
        .map_or(name, |(known, _)| known)
}

/// What the engine calls a file named `name`, matched case-insensitively.
pub fn classify(name: &str) -> SaveFileKind {
    if name.ends_with(crate::commit::TEMP_SUFFIX) {
        return SaveFileKind::Leftover;
    }
    known()
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(name))
        .map_or(SaveFileKind::Unrecognised, |(_, kind)| *kind)
}

/// Lists every file in `folder`, classified.
///
/// Sorted by name so two calls agree and a diff between two saves lines up.
/// Directories are skipped: the engine writes none inside a save folder, and a
/// caller copying one would need its own recursion anyway.
pub(crate) fn walk(folder: &Path) -> Vec<SaveFile> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<SaveFile> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .map(|path| {
            let kind = path
                .file_name()
                .and_then(|name| name.to_str())
                .map_or(SaveFileKind::Unrecognised, classify);
            SaveFile { path, kind }
        })
        .collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engines_own_casing_survives_a_lookup_in_any_other() {
        assert_eq!(engine_casing("savegame.sav"), "SAVEGAME.sav");
        assert_eq!(engine_casing("SAVENFO.RES"), "savenfo.res");
        assert_eq!(engine_casing("screen.tga"), "Screen.tga");
        // A file the engine does not write keeps whatever it was called.
        assert_eq!(engine_casing("notes.txt"), "notes.txt");
    }

    #[test]
    fn a_temp_from_a_failed_commit_is_named_rather_than_unrecognised() {
        assert_eq!(classify("savenfo.res.rakata-new"), SaveFileKind::Leftover);
        assert_eq!(classify("SAVEGAME.sav.rakata-new"), SaveFileKind::Leftover);
        // Not a temp, whatever it looks like.
        assert_eq!(classify("rakata-new"), SaveFileKind::Unrecognised);
    }

    #[test]
    fn a_file_the_engine_does_not_write_is_reported_rather_than_dropped() {
        assert_eq!(classify("SAVEGAME.sav"), SaveFileKind::Archive);
        assert_eq!(classify("pifo.ifo"), SaveFileKind::Sidecar);
        assert_eq!(classify("CORRUPT.res"), SaveFileKind::Marker);
        assert_eq!(classify("backup.zip"), SaveFileKind::Unrecognised);
    }

    /// Every entry has to be reachable by the case-insensitive lookup that
    /// classifies one, or a name could sit in the table and never match.
    #[test]
    fn every_known_name_classifies_as_itself() {
        for (name, kind) in known() {
            assert_eq!(classify(name), *kind, "{name}");
            assert_eq!(engine_casing(&name.to_ascii_uppercase()), *name);
        }
    }
}
