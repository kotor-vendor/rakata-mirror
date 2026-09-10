//! What this tool remembers, and where it keeps what it makes.
//!
//! # Two directories, for two kinds of thing
//!
//! Choices the user made go in the platform's config directory and are theirs
//! to read, edit or delete. What this tool writes about its own work goes in
//! the state directory beside the log, because it is not a choice and hand
//! editing it would break an uninstall rather than change a preference.
//!
//! # The backup folder is the user's to name
//!
//! A build's worth of backups against an override running to gigabytes is not
//! something to put under a state directory unasked, and it may want a different
//! disk. So the folder is a setting, and the record names which folder its
//! copies went to: moving one without the other leaves an uninstall that knows
//! what to restore and has nothing to restore from.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The file inside the per-user config directory.
const FILE_NAME: &str = "settings.json";

/// Choices that outlive a run.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The installation mods are installed into.
    pub install: Option<PathBuf>,
    /// Where a file is backed up to before a mod overwrites it.
    ///
    /// Absent until chosen, and nothing is installed without one: an install
    /// that overwrote a file and kept no backup cannot be taken back, and this
    /// tool exists for builds that get redone.
    pub backup_into: Option<PathBuf>,
    /// The payload directory last opened, offered on the next run.
    pub last_payload: Option<PathBuf>,
}

/// Where this tool's own directories are, by the platform's convention.
fn directories() -> Option<directories::ProjectDirs> {
    directories::ProjectDirs::from("org", "rakataproject", "rakata-modinstaller")
}

/// The settings file, whether or not it exists yet.
pub fn file() -> Option<PathBuf> {
    directories().map(|dirs| dirs.config_dir().join(FILE_NAME))
}

/// Where the log and the install records go.
///
/// Not the config directory. These are written by the program rather than
/// chosen by anybody.
pub fn state_directory() -> Option<PathBuf> {
    directories().map(|dirs| {
        dirs.state_dir()
            .unwrap_or_else(|| dirs.data_dir())
            .to_path_buf()
    })
}

/// The record for one installation.
///
/// One file per install rather than one for the tool, since somebody with two
/// game copies asking what was done to one of them should not have to filter.
/// Named from the install's own path so two copies cannot share a record.
pub fn record_path(install: &Path) -> Option<PathBuf> {
    let name = install
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("install");
    // Folded and stripped of separators, so a path becomes one legal filename.
    let stem: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    state_directory().map(|dir| dir.join("records").join(format!("{stem}.json")))
}

/// Reads the settings, answering the default where there is nothing usable.
///
/// Never fails. A missing file is a first run, and one that will not parse is
/// reported to the log and then treated as a first run: losing a preference
/// costs a click, and refusing to start because a file this tool wrote is
/// malformed costs the session.
pub fn load() -> Settings {
    let Some(path) = file() else {
        return Settings::default();
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Settings::default();
    };
    serde_json::from_str(&text).unwrap_or_else(|error| {
        tracing::warn!(path = %path.display(), %error, "the settings would not parse");
        Settings::default()
    })
}

/// Writes the settings to `path`.
///
/// # Errors
///
/// Whatever stopped the write. Reported by the caller, because a choice that
/// silently fails to stick is one somebody makes again every session.
pub fn store_at(path: &Path, settings: &Settings) -> Result<(), SettingsError> {
    let parent = path.parent().ok_or(SettingsError::NoHome)?;
    std::fs::create_dir_all(parent).map_err(|source| SettingsError::Write {
        path: path.to_path_buf(),
        source,
    })?;
    let json = serde_json::to_string_pretty(settings).map_err(SettingsError::Encode)?;
    std::fs::write(path, json).map_err(|source| SettingsError::Write {
        path: path.to_path_buf(),
        source,
    })
}

/// Settings that could not be written.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    /// There is no home directory, so there is nowhere to put them.
    #[error("this platform gave no configuration directory to write to")]
    NoHome,
    /// The file would not write.
    #[error("`{}` could not be written: {source}", .path.display())]
    Write {
        /// Where it was going.
        path: PathBuf,
        /// Why it did not get there.
        source: std::io::Error,
    },
    /// The settings would not serialise, which no user input should cause.
    #[error("the settings could not be encoded: {0}")]
    Encode(#[source] serde_json::Error),
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two installs get two records, and a path becomes a legal filename.
    #[test]
    fn each_install_has_a_record_of_its_own() {
        let one = record_path(Path::new("/games/swkotor")).expect("a home directory");
        let other = record_path(Path::new("/games/swkotor.modded")).expect("a home directory");

        assert_ne!(one, other, "two installs share one record");
        let name = other
            .file_name()
            .and_then(|name| name.to_str())
            .expect("a name");
        assert_eq!(name, "swkotor-modded.json");
    }

    /// What was chosen survives a round trip.
    #[test]
    fn what_was_chosen_is_what_is_read_back() {
        let temp = tempfile::TempDir::new().expect("tempdir");
        let path = temp.path().join("settings.json");
        let settings = Settings {
            install: Some(PathBuf::from("/games/swkotor")),
            backup_into: Some(PathBuf::from("/backups/kotor")),
            last_payload: None,
        };

        store_at(&path, &settings).expect("writes");
        let read: Settings =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("reads")).expect("parses");

        assert_eq!(read, settings);
    }
}
