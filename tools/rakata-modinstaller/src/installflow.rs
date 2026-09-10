//! Carrying out an install and recording it, in that order and both ways.
//!
//! # The record is written whether or not the install finished
//!
//! [`rakata_patcher::apply`] hands its entry back rather than writing
//! it, and on failure hands back what it had already done. Those files are
//! installed and their displaced copies are on disk, so a caller that records
//! only the success path leaves them with nothing naming them: the files are
//! there, the copies are there, and no uninstall can reach either.
//!
//! So the entry is appended and persisted on both paths, and the failure is
//! reported afterwards. This is the tool's to get right because the crate hands
//! over the entry rather than owning the file.
//!
//! # A record that will not persist is a failed install
//!
//! Reported as such rather than shrugged at. An install whose record did not
//! land is one nobody can undo, which is the thing this tool is for, so
//! finishing quietly would be the worst of both.

use std::path::{Path, PathBuf};

use rakata_patcher::{apply, Applied, ApplyError, Plan, Record, RecordError};

/// What an install did, including one that stopped part way.
#[derive(Debug)]
pub struct Installed {
    /// The entry that was appended, whether the install finished or not.
    pub applied: Applied,
    /// Why it stopped, when it did.
    pub stopped: Option<Stopped>,
    /// Why the record did not persist, when it did not.
    pub unrecorded: Option<RecordError>,
}

impl Installed {
    /// Whether everything the plan named was written and the record landed.
    pub fn is_complete(&self) -> bool {
        self.stopped.is_none() && self.unrecorded.is_none()
    }
}

/// The file an install stopped on.
///
/// The error's own shape carries the work already done, which is taken out and
/// recorded, so what is left to report is which file and why.
#[derive(Debug, thiserror::Error)]
#[error("`{}` could not be written: {source}", .path.display())]
pub struct Stopped {
    /// What failed.
    pub path: PathBuf,
    /// Why.
    pub source: std::io::Error,
}

/// An install that could not be started.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    /// The plan holds something a person has to settle first.
    #[error("this plan has something to settle before it can be applied")]
    Blocked,
    /// The record for this install would not be read.
    ///
    /// Refused before anything is written. A record that will not read is not
    /// an empty one, and installing over it would orphan every displaced copy
    /// the old one named.
    #[error(transparent)]
    Record(#[from] RecordError),
    /// There is nowhere to keep the record.
    #[error("this platform gave no state directory to keep the record in")]
    Homeless,
}

/// Applies `plan`, appends what it did to the install's record, and persists.
///
/// `label` is what the record shows this install as. `displaced_into` is where
/// the files it replaces are kept.
///
/// A blocked plan is refused before anything is touched. Everything after that
/// is reported rather than refused, because past the first write there is
/// always something worth recording.
///
/// # Errors
///
/// [`InstallError::Blocked`] when the plan is not ready, and
/// [`InstallError::Record`] when the existing record will not read. Both leave
/// the install untouched.
pub fn install(
    plan: &Plan,
    label: &str,
    install_root: &Path,
    displaced_into: &Path,
    record_path: &Path,
) -> Result<Installed, InstallError> {
    if plan.is_blocked() {
        return Err(InstallError::Blocked);
    }
    // Read before writing anything, so a record that will not parse stops the
    // install rather than being replaced by one that starts from nothing.
    let mut record = Record::read_from(record_path)?
        .unwrap_or_else(|| Record::new(install_root, displaced_into));

    let (applied, stopped) = match apply(plan, label, displaced_into) {
        Ok(applied) => (applied, None),
        // The work already done comes out of the error and is recorded; what is
        // left to report is the file it stopped on.
        Err(ApplyError::Io { path, source, done }) => (*done, Some(Stopped { path, source })),
        // Refused before the first write, so there is nothing to record.
        Err(ApplyError::Blocked) => return Err(InstallError::Blocked),
    };

    record.append(applied.clone());
    let unrecorded = record.write_to(record_path).err();
    Ok(Installed {
        applied,
        stopped,
        unrecorded,
    })
}

/// Where the record for `install_root` lives.
///
/// # Errors
///
/// [`InstallError::Homeless`] where the platform names no state directory.
pub fn record_path_for(install_root: &Path) -> Result<PathBuf, InstallError> {
    crate::settings::record_path(install_root).ok_or(InstallError::Homeless)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;

    use rakata_patcher::Destinations;
    use tempfile::TempDir;

    /// An install root whose override holds each named file.
    fn install_root(existing: &[&str]) -> TempDir {
        let temp = TempDir::new().expect("tempdir");
        let over = temp.path().join("Override");
        fs::create_dir(&over).expect("create");
        for name in existing {
            fs::write(over.join(name), name.as_bytes()).expect("write");
        }
        temp
    }

    /// A payload holding each named file.
    fn payload(names: &[&str]) -> (TempDir, Vec<PathBuf>) {
        let temp = TempDir::new().expect("tempdir");
        let sources = names
            .iter()
            .map(|name| {
                let path = temp.path().join(name);
                fs::write(&path, format!("payload {name}")).expect("write");
                path
            })
            .collect();
        (temp, sources)
    }

    /// A finished install lands in the record.
    #[test]
    fn a_finished_install_is_recorded() {
        let root = install_root(&["appearance.2da"]);
        let kept = TempDir::new().expect("tempdir");
        let record = root.path().join("record.json");
        let (_payload, sources) = payload(&["appearance.2da", "heads.2da"]);
        let destinations = Destinations::of(root.path()).expect("resolves");
        let plan = Plan::of(&sources, &destinations).expect("plans");

        let done = install(&plan, "a mod", root.path(), kept.path(), &record).expect("installs");
        assert!(done.is_complete(), "{done:?}");

        let read = Record::read_from(&record)
            .expect("reads")
            .expect("is there");
        assert_eq!(read.applied().len(), 1);
        assert_eq!(read.applied()[0].wrote.len(), 2);
    }

    /// An install that stops part way records what it managed to write.
    ///
    /// Those files are installed and their displaced copies are on disk. A
    /// caller recording only the success path leaves nothing naming either, so
    /// no uninstall can reach them.
    #[test]
    fn an_install_that_fails_records_what_it_wrote() {
        let root = install_root(&["appearance.2da"]);
        let kept = TempDir::new().expect("tempdir");
        let record = root.path().join("record.json");
        let (payload_dir, mut sources) = payload(&["appearance.2da"]);
        // A second source that is not there, so the install stops on it.
        sources.push(payload_dir.path().join("missing.2da"));
        let destinations = Destinations::of(root.path()).expect("resolves");
        let plan = Plan::of(&sources, &destinations).expect("plans");

        let done = install(&plan, "a mod", root.path(), kept.path(), &record).expect("starts");
        assert!(!done.is_complete(), "a failed install reported as finished");
        assert!(done.stopped.is_some());

        let read = Record::read_from(&record)
            .expect("reads")
            .expect("is there");
        assert_eq!(
            read.applied()[0].wrote.len(),
            1,
            "the file that was written is not in the record"
        );
        let wrote = &read.applied()[0].wrote[0];
        assert!(wrote.destination.is_file(), "the record names no real file");
        assert!(
            wrote.displaced.is_some(),
            "the displaced copy is on disk and unnamed"
        );
    }

    /// A record that will not parse stops the install before anything is
    /// written.
    ///
    /// Starting a fresh one would orphan every displaced copy the old one
    /// named, so the uninstall for everything already installed would be gone.
    #[test]
    fn a_broken_record_stops_the_install() {
        let root = install_root(&[]);
        let kept = TempDir::new().expect("tempdir");
        let record = root.path().join("record.json");
        fs::write(&record, b"{ not a record").expect("write");
        let (_payload, sources) = payload(&["heads.2da"]);
        let destinations = Destinations::of(root.path()).expect("resolves");
        let plan = Plan::of(&sources, &destinations).expect("plans");

        assert!(matches!(
            install(&plan, "a mod", root.path(), kept.path(), &record),
            Err(InstallError::Record(_))
        ));
        assert!(
            !root.path().join("Override").join("heads.2da").exists(),
            "a refused install wrote a file"
        );
    }

    /// A blocked plan is refused and writes nothing.
    #[test]
    fn a_blocked_plan_is_refused() {
        let root = install_root(&[]);
        let kept = TempDir::new().expect("tempdir");
        let record = root.path().join("record.json");
        let temp = TempDir::new().expect("tempdir");
        for folder in ["one", "two"] {
            let dir = temp.path().join(folder);
            fs::create_dir(&dir).expect("create");
            fs::write(dir.join("appearance.2da"), folder).expect("write");
        }
        let sources = vec![
            temp.path().join("one").join("appearance.2da"),
            temp.path().join("two").join("appearance.2da"),
        ];
        let destinations = Destinations::of(root.path()).expect("resolves");
        let plan = Plan::of(&sources, &destinations).expect("plans");

        assert!(matches!(
            install(&plan, "a mod", root.path(), kept.path(), &record),
            Err(InstallError::Blocked)
        ));
        assert!(!record.exists(), "a refused install wrote a record");
    }

    /// Two installs append rather than replace.
    #[test]
    fn a_second_install_joins_the_first_in_the_record() {
        let root = install_root(&[]);
        let kept = TempDir::new().expect("tempdir");
        let record = root.path().join("record.json");
        let destinations = Destinations::of(root.path()).expect("resolves");

        for (label, name) in [("first", "heads.2da"), ("second", "appearance.2da")] {
            let (_payload, sources) = payload(&[name]);
            let plan = Plan::of(&sources, &destinations).expect("plans");
            install(&plan, label, root.path(), kept.path(), &record).expect("installs");
        }

        let read = Record::read_from(&record)
            .expect("reads")
            .expect("is there");
        let labels: Vec<&str> = read
            .applied()
            .iter()
            .map(|applied| applied.label.as_str())
            .collect();
        assert_eq!(labels, vec!["first", "second"]);
    }
}
