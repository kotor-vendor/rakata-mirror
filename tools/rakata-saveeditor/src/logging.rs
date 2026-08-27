//! A record of what this tool did to somebody's saves.
//!
//! # Why it is on rather than behind a flag
//!
//! This writes to files a player cannot regenerate. When somebody says it
//! corrupted their save, the answer has to already exist: which save was
//! opened, what was written to it, and where the copy went. A log that only
//! exists if the reporter had rebuilt with a feature flag is not a log, and by
//! the time it would have been useful it is too late to switch on.
//!
//! Standard error is not enough either. Launched from a desktop entry there is
//! nowhere for it to go, and the people most likely to hit a problem are the
//! least likely to have started the program from a terminal.
//!
//! # What it records
//!
//! Chosen so that a report answers itself rather than starting a conversation:
//! the save that was opened and where from, whether an install resolved, every
//! write with the files it replaced, every copy with its path and size, and
//! every error, including the ones the interface turns into a red label and
//! then forgets.
//!
//! Nothing about what a user typed, and nothing sent anywhere. The file sits on
//! their disk and they choose whether to attach it.
//!
//! # The size cap is not a rotation scheme
//!
//! Checked once at startup rather than while running. Over the cap, the
//! existing log is moved aside and a new one started, so the session that hit a
//! problem is still readable after a restart. One generation, no scheduler, no
//! background thread.

use std::path::{Path, PathBuf};

/// How large the log may get before it is set aside at the next start.
///
/// Arbitrary, and it only has to hold long enough to cover the session
/// somebody is reporting on. A save editor writes a handful of lines per user
/// action, so this is many sessions rather than one.
const SIZE_CAP: u64 = 4 * 1024 * 1024;

/// The log's filename inside the per-user state directory.
const LOG_NAME: &str = "rakata-saveeditor.log";

/// The previous log, kept when the current one passes the cap.
const PREVIOUS_NAME: &str = "rakata-saveeditor.log.previous";

/// Where the log goes: the platform's own convention, never a path invented
/// here.
///
/// On Linux that is XDG, so `$XDG_STATE_HOME/rakata-saveeditor` and
/// `~/.local/state/rakata-saveeditor` when the variable is unset. A log is
/// state rather than data or cache: it is not the user's to curate and it is
/// not safe to delete mid-session.
///
/// **A state directory is a Linux-only idea.** macOS and Windows have no
/// equivalent and the crate answers `None` for both, so those fall back to the
/// data directory, which is where their own conventions put this:
/// `~/Library/Application Support/org.rakataproject.rakata-saveeditor` and
/// `%APPDATA%\rakataproject\rakata-saveeditor`.
///
/// The three parts are read differently per platform, which is why they look
/// redundant from any single one of them. macOS wants a reverse-DNS bundle id
/// and joins all three; Windows wants a vendor folder and takes the middle one;
/// Linux keys on the application name alone and drops the rest, which is why
/// the XDG path above carries no vendor level.
///
/// `None` when there is no home directory to hang any of this off. Not an
/// error: the program runs and logs to standard error alone.
pub fn state_directory() -> Option<PathBuf> {
    directories::ProjectDirs::from("org", "rakataproject", "rakata-saveeditor").map(|dirs| {
        dirs.state_dir()
            .unwrap_or_else(|| dirs.data_dir())
            .to_path_buf()
    })
}

/// The file the current session is writing to, once [`start`] has run.
pub fn file() -> Option<PathBuf> {
    state_directory().map(|dir| dir.join(LOG_NAME))
}

/// Sets a log up, and answers where it went.
///
/// Standard error keeps working alongside it, and `RUST_LOG` still selects the
/// level, so a run from a terminal behaves as it did.
///
/// Returns `None` when no file could be opened. That is reported to the user
/// rather than fixed: a tool that could not open its own log should say so
/// before it writes to a save, not after.
pub fn start() -> Option<PathBuf> {
    use tracing_subscriber::layer::SubscriberExt as _;
    use tracing_subscriber::util::SubscriberInitExt as _;

    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("rakata_saveeditor=debug"));

    let path = state_directory().and_then(|dir| {
        std::fs::create_dir_all(&dir).ok()?;
        let path = dir.join(LOG_NAME);
        set_aside_if_large(&path, &dir.join(PREVIOUS_NAME));
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .ok()?;
        Some((path, file))
    });

    let stderr = tracing_subscriber::fmt::layer().with_target(false);
    match path {
        Some((path, file)) => {
            tracing_subscriber::registry()
                .with(filter)
                .with(stderr)
                .with(
                    tracing_subscriber::fmt::layer()
                        .with_ansi(false)
                        .with_writer(file),
                )
                .init();
            Some(path)
        }
        None => {
            tracing_subscriber::registry()
                .with(filter)
                .with(stderr)
                .init();
            None
        }
    }
}

/// Moves an over-large log aside so the next session starts a fresh one.
///
/// The previous file is replaced rather than numbered. Two generations is
/// enough to cover "it broke, I restarted, then I reported it", and counting
/// them upwards is the rotation scheme this deliberately is not.
fn set_aside_if_large(path: &Path, previous: &Path) {
    let Ok(meta) = std::fs::metadata(path) else {
        return;
    };
    if meta.len() < SIZE_CAP {
        return;
    }
    // Discarded rather than reported, and this is the one place that is right:
    // it runs before the subscriber is installed, so there is nowhere to report
    // to. A rename that fails leaves the old log in place and the next start
    // tries again.
    let _ = std::fs::rename(path, previous);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A log under the cap is left alone; one over it is moved aside rather
    /// than truncated, because the session being reported on is the one that
    /// filled it.
    #[test]
    fn an_over_large_log_is_kept_rather_than_thrown_away() {
        let temp = tempfile::TempDir::new().expect("tempdir");
        let path = temp.path().join(LOG_NAME);
        let previous = temp.path().join(PREVIOUS_NAME);

        std::fs::write(&path, b"a short log").expect("write");
        set_aside_if_large(&path, &previous);
        assert!(path.is_file(), "a small log was moved");
        assert!(!previous.exists());

        std::fs::write(
            &path,
            vec![b'x'; usize::try_from(SIZE_CAP).expect("fits") + 1],
        )
        .expect("write");
        set_aside_if_large(&path, &previous);
        assert!(!path.exists(), "the over-large log is out of the way");
        assert!(previous.is_file(), "and it is still readable");
    }

    /// Setting aside twice keeps one previous generation rather than growing a
    /// numbered series.
    #[test]
    fn only_one_previous_log_is_kept() {
        let temp = tempfile::TempDir::new().expect("tempdir");
        let path = temp.path().join(LOG_NAME);
        let previous = temp.path().join(PREVIOUS_NAME);
        let big = vec![b'x'; usize::try_from(SIZE_CAP).expect("fits") + 1];

        for round in 0..2 {
            std::fs::write(&path, &big).expect("write");
            std::fs::write(&path, format!("round {round}")).expect("mark it");
            std::fs::write(&path, &big).expect("write");
            set_aside_if_large(&path, &previous);
        }
        let siblings: Vec<String> = std::fs::read_dir(temp.path())
            .expect("read")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(siblings, [PREVIOUS_NAME], "{siblings:?}");
    }

    /// The log lands where the platform says, and on Linux that is XDG.
    ///
    /// Asserted against the variable rather than against a hardcoded home
    /// path, because honouring `XDG_STATE_HOME` is the part of the convention
    /// a tool is most likely to skip.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_log_goes_where_xdg_says() {
        let found = state_directory().expect("a home directory");
        let home = std::env::var("HOME").expect("a home");

        // Either the variable is set and pointed at, or the documented default
        // under it. Both are checked because a machine may have either.
        let expected = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .unwrap_or_else(|| PathBuf::from(&home).join(".local/state"));
        assert_eq!(
            found,
            expected.join("rakata-saveeditor"),
            "the log is not where XDG puts it"
        );

        // The vendor and the qualifier are for the other two platforms and
        // Linux drops both, so neither may appear here.
        let shown = found.to_string_lossy().into_owned();
        assert!(
            !shown.contains("rakataproject") && !shown.contains("org."),
            "a vendor or qualifier level leaked into the XDG path: {shown}"
        );
    }
}
