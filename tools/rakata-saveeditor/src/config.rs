//! What the editor remembers between runs.
//!
//! # Configuration is not state
//!
//! This goes in the platform's config directory, which is a different place
//! from the log's. The two are different kinds of thing: a log is written by
//! the program and is not the user's to curate, while this is a record of
//! choices they made and is theirs to read, edit or delete.
//!
//! # A file that will not read is not a reason to refuse to start
//!
//! Absent and unparseable both come back as "nothing was chosen", which is
//! where a first run starts anyway. That is the right answer for
//! configuration and the wrong one for save data: losing a preference costs a
//! click, and the alternative is a tool that will not open because a file it
//! wrote is malformed.
//!
//! Writing is the other way round. A failure there is reported, because a
//! choice that silently fails to stick is one the user makes again every
//! session without ever being told why.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The file inside the per-user config directory.
const FILE_NAME: &str = "config.json";

/// Choices that outlive a run.
///
/// Serialised with every field optional and unknown fields ignored, so a file
/// written by a newer build still loads here and one written here still loads
/// there.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// The installation saves are resolved against.
    ///
    /// The game root, meaning the directory holding `chitin.key`, rather than
    /// the directory a store installed. Absent until somebody picks one, and
    /// absent is a working state: a save opens and edits either way, and what
    /// is missing without an installation is the names layered over the
    /// identifiers a save carries.
    pub install: Option<PathBuf>,
    /// How many backups to keep per slot.
    ///
    /// `None` until somebody chooses, which is not the same as a number: it
    /// means the editor's own answer applies and a later build may change it,
    /// where a stored `10` says a person decided on ten.
    ///
    /// Read through [`backups_per_slot`](Self::backups_per_slot) rather than
    /// directly, so the floor of one is applied in one place.
    pub backups_per_slot: Option<usize>,
    /// The save folder that was open when the editor was last used.
    ///
    /// Offered on the landing page so a second session is one click rather
    /// than a search and two dialogs. Not opened automatically: reopening a
    /// save writes nothing, but a tool that reaches into somebody's save
    /// folder before they have asked for anything is one they cannot start
    /// without.
    pub last_save: Option<PathBuf>,
}

impl Config {
    /// How many backups a slot should keep, with the floor applied.
    ///
    /// Never zero: retention keeps the newest copy whatever it is told, so a
    /// zero would be a setting nothing honours.
    pub fn backups_per_slot(&self) -> usize {
        self.backups_per_slot
            .unwrap_or(crate::backup::DEFAULT_KEEP_PER_SLOT)
            .max(1)
    }
}

/// Where the config file lives: the platform's own convention.
///
/// `~/.config/rakata-saveeditor` on Linux, honouring `XDG_CONFIG_HOME`;
/// `~/Library/Application Support/org.rakataproject.rakata-saveeditor` on
/// macOS; `%APPDATA%\rakataproject\rakata-saveeditor` on Windows.
///
/// `None` when there is no home directory to hang it off, in which case the
/// editor runs and forgets its choices between sessions.
pub fn directory() -> Option<PathBuf> {
    directories::ProjectDirs::from("org", "rakataproject", "rakata-saveeditor")
        .map(|dirs| dirs.config_dir().to_path_buf())
}

/// The config file itself, whether or not it exists yet.
pub fn file() -> Option<PathBuf> {
    directory().map(|dir| dir.join(FILE_NAME))
}

/// Reads the config, answering the default when there is nothing usable.
///
/// Never fails. A missing file is a first run, and a file that will not parse
/// is reported to the log and then treated as a first run, so a malformed
/// config costs the choices in it rather than the session.
pub fn load() -> Config {
    let Some(path) = file() else {
        return Config::default();
    };
    read_from(&path).unwrap_or_else(|| {
        // Not an error at this level: `read_from` has already said which of
        // the two it was.
        Config::default()
    })
}

/// Writes the config to `path`, creating the directory if it is not there.
///
/// The destination is the caller's rather than looked up here, so a test can
/// point a program at a directory of its own. A test that wrote to the real
/// path would replace the configuration of whoever ran the suite.
///
/// # Errors
///
/// Whatever stopped the write. The caller reports it, because a preference
/// that quietly fails to persist is one the user sets again every session.
pub fn store_at(path: &Path, config: &Config) -> Result<(), ConfigError> {
    let parent = path.parent().ok_or(ConfigError::NoHome)?;
    std::fs::create_dir_all(parent).map_err(|source| ConfigError::Write {
        path: path.to_path_buf(),
        source,
    })?;
    let json = serde_json::to_string_pretty(config).map_err(ConfigError::Encode)?;
    std::fs::write(path, json).map_err(|source| ConfigError::Write {
        path: path.to_path_buf(),
        source,
    })
}

/// A config that could not be written.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// There is no home directory, so there is nowhere to put it.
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
    /// The config would not serialise, which no user input should cause.
    #[error("the configuration could not be encoded: {0}")]
    Encode(#[source] serde_json::Error),
}

/// Reads one path, or `None` when there is nothing usable there.
///
/// Split out so a test can point it at a file of its own: the real path is a
/// per-user directory, and a test that wrote to it would trample whatever the
/// person running it had configured.
fn read_from(path: &Path) -> Option<Config> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        Err(error) => {
            tracing::warn!(path = %path.display(), %error, "the configuration would not read");
            return None;
        }
    };
    match serde_json::from_str(&text) {
        Ok(config) => Some(config),
        Err(error) => {
            // Left on disk rather than repaired or deleted. A person who hand
            // edited it can fix their typo; overwriting it would throw away
            // whatever else they had put there.
            tracing::warn!(path = %path.display(), %error, "the configuration would not parse");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file that is not there is a first run rather than a failure.
    #[test]
    fn a_missing_config_reads_as_nothing_chosen() {
        let temp = tempfile::TempDir::new().expect("tempdir");
        assert_eq!(read_from(&temp.path().join("config.json")), None);
    }

    /// A file that will not parse costs the choices in it and not the session.
    #[test]
    fn a_malformed_config_reads_as_nothing_chosen() {
        let temp = tempfile::TempDir::new().expect("tempdir");
        let path = temp.path().join("config.json");
        std::fs::write(&path, b"{ this is not json").expect("write");

        assert_eq!(read_from(&path), None);
        assert!(
            path.is_file(),
            "the unreadable file was removed, taking whatever else was in it"
        );
    }

    /// What the last session chose survives a round trip.
    #[test]
    fn what_was_chosen_is_what_is_read_back() {
        let temp = tempfile::TempDir::new().expect("tempdir");
        let path = temp.path().join("config.json");
        let config = Config {
            install: Some(PathBuf::from("/games/kotor")),
            backups_per_slot: Some(3),
            last_save: Some(PathBuf::from("/games/kotor/Saves/000000 - QUICKSAVE")),
        };

        std::fs::write(
            &path,
            serde_json::to_string_pretty(&config).expect("it encodes"),
        )
        .expect("write");

        assert_eq!(read_from(&path), Some(config));
    }

    /// One key present and the other absent loads, which is every session
    /// between choosing an installation and opening a save.
    #[test]
    fn either_key_stands_on_its_own() {
        let temp = tempfile::TempDir::new().expect("tempdir");

        let install_only = temp.path().join("install.json");
        std::fs::write(&install_only, br#"{"install": "/games/kotor"}"#).expect("write");
        let read = read_from(&install_only).expect("it loads");
        assert_eq!(read.install, Some(PathBuf::from("/games/kotor")));
        assert_eq!(read.last_save, None);

        let save_only = temp.path().join("save.json");
        std::fs::write(&save_only, br#"{"last_save": "/elsewhere/QUICKSAVE"}"#).expect("write");
        let read = read_from(&save_only).expect("it loads");
        assert_eq!(read.install, None);
        assert_eq!(read.last_save, Some(PathBuf::from("/elsewhere/QUICKSAVE")));
    }

    /// A file from a build that knows more keys still loads, and one written
    /// here does not depend on a key being present.
    #[test]
    fn unknown_keys_and_absent_keys_both_load() {
        let temp = tempfile::TempDir::new().expect("tempdir");

        let newer = temp.path().join("newer.json");
        std::fs::write(
            &newer,
            br#"{"install": "/games/kotor", "somethingElse": {"a": 1}}"#,
        )
        .expect("write");
        assert_eq!(
            read_from(&newer).expect("it loads").install,
            Some(PathBuf::from("/games/kotor"))
        );

        let empty = temp.path().join("empty.json");
        std::fs::write(&empty, b"{}").expect("write");
        assert_eq!(read_from(&empty), Some(Config::default()));
    }

    /// The config goes where the platform says, and on Linux that is XDG's
    /// config directory rather than the state directory the log uses.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_config_goes_where_xdg_says() {
        let found = directory().expect("a home directory");
        let home = std::env::var("HOME").expect("a home");
        let expected = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .unwrap_or_else(|| PathBuf::from(&home).join(".config"));
        assert_eq!(found, expected.join("rakata-saveeditor"));

        // And it is not where the log goes. Config and state are different
        // directories on this platform and putting one in the other's home is
        // the mistake worth a test.
        assert_ne!(
            Some(found),
            crate::logging::state_directory(),
            "the configuration landed in the log's directory"
        );
    }
}
