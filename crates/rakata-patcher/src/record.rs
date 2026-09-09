//! What this tool wrote, so it can be put back.
//!
//! # A receipt, not a manifest
//!
//! This says what we wrote, when, and over what. It says nothing about what is
//! installed, and it must never be read as though it did. Files reach an
//! override three ways: this tool, a patcher, and somebody copying them in. A
//! file listing one of the three while reading like the whole picture is worse
//! than no file, because it will be trusted.
//!
//! What is installed is answered by reading the install. That is a different
//! question with a different source, and merging the two is how a receipt starts
//! lying.
//!
//! # The unit is a destination, with what it held before and after
//!
//! Not a file copied, which would be a fact about the payload. The destination
//! is what a later run has to reason about, and both sides of it are what an
//! uninstall needs: the bytes to put back, and enough to recognise that what is
//! there now is still ours.
//!
//! A patch fits the same unit. Modifying a file in place still turns old bytes
//! into new ones, and in-place against wholesale replacement describes how they
//! were made rather than what happened to the destination, so putting one back
//! is the same operation either way.
//!
//! The axis this does not cover is a destination that is not a path at all, but
//! something inside a container. That is left open deliberately and is not
//! guessed at here.
//!
//! # Nothing is put back silently
//!
//! [`Standing`] is what the interlock answers. A destination holding something
//! other than what we left is not ours to overwrite: a patcher may have written
//! it since, or a person may have. Uninstall declines and says what it found.

use std::io::Read as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// A file's contents reduced to a number, for telling change from sameness.
///
/// CRC32, which detects a file being replaced or edited. It is not a defence
/// against a crafted collision and is not used as one: everything this compares
/// is a file some other tool or person wrote by accident of ordering, not an
/// attacker's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checksum(u32);

impl Checksum {
    /// The checksum of a file's contents, read in blocks.
    ///
    /// # Errors
    ///
    /// Whatever stopped the file being read.
    pub fn of(path: &Path) -> std::io::Result<Self> {
        let mut file = std::io::BufReader::new(std::fs::File::open(path)?);
        let mut hasher = crc32fast::Hasher::new();
        // Sized for a payload that runs to hundreds of megabytes: the movie
        // packs ship single `.bik` files near a gigabyte.
        let mut block = vec![0_u8; 64 * 1024];
        loop {
            let took = file.read(&mut block)?;
            if took == 0 {
                return Ok(Self(hasher.finalize()));
            }
            hasher.update(&block[..took]);
        }
    }

    /// The checksum of bytes already in hand.
    pub fn of_bytes(bytes: &[u8]) -> Self {
        Self(crc32fast::hash(bytes))
    }

    /// A checksum from a value a hasher already produced.
    pub(crate) const fn from_raw(value: u32) -> Self {
        Self(value)
    }
}

impl std::fmt::Display for Checksum {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:08x}", self.0)
    }
}

/// What was at a destination before we wrote over it, and where it was kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Displaced {
    /// Where the bytes were put, inside the folder the record names.
    pub kept_at: PathBuf,
    /// What they were, so a restore can check it is putting back the right
    /// thing.
    pub checksum: Checksum,
}

/// One destination this tool wrote, and what it held before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wrote {
    /// The path written, at the casing the install really uses.
    pub destination: PathBuf,
    /// What we left there.
    ///
    /// The half an uninstall needs to know it is not about to overwrite
    /// somebody else's work. Recording only the displaced bytes would leave it
    /// able to restore and unable to tell whether it should.
    pub checksum: Checksum,
    /// What was there before, when anything was.
    pub displaced: Option<Displaced>,
}

/// One mod applied, in the order it was applied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Applied {
    /// What the person doing the install called it.
    pub label: String,
    /// When, in UTC.
    pub at: String,
    /// Every destination it wrote.
    pub wrote: Vec<Wrote>,
}

/// Everything this tool has written to one install.
///
/// Ordered by application, which is the order a build is followed in. Gaps are
/// expected and are not recorded: a patcher step between two of these leaves
/// nothing here, which is why this cannot describe a build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// The install these writes went into.
    pub install: PathBuf,
    /// Where displaced bytes were kept.
    ///
    /// Named here because a record without them can say what happened and
    /// cannot undo it. Moving one without the other leaves an uninstall that
    /// knows what to restore and has nothing to restore from.
    pub displaced_into: PathBuf,
    applied: Vec<Applied>,
}

/// Whether what is at a destination now is what was left there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Unchanged since this tool wrote it.
    AsWritten,
    /// Something is there and it is not what was written.
    ///
    /// A patcher or a person has been through since. An uninstall declines
    /// rather than putting the old bytes over whatever this is.
    Changed,
    /// Nothing is there any more.
    Gone,
    /// It could not be read, so nothing can be said about it.
    Unreadable,
    /// The destination is still ours, and the copy kept to put back is not.
    ///
    /// Its own answer rather than one of the others, because a destination
    /// somebody else has written and a saved copy that is no longer what was
    /// saved want different words. The first means an undo would trample
    /// somebody's work; this means an undo has nothing it can honestly lay
    /// down.
    ///
    /// Covers a copy that will not read at all, including one that has been
    /// moved or deleted, since the folder holding these is the user's to point
    /// somewhere and therefore theirs to lose.
    KeptCopyChanged,
}

/// A record that could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum RecordError {
    /// The file would not read or write.
    #[error("`{}` could not be read or written: {source}", .path.display())]
    Io {
        /// Which file.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
    /// The file is not a record this build understands.
    #[error("`{}` is not a readable record: {source}", .path.display())]
    Malformed {
        /// Which file.
        path: PathBuf,
        /// Why.
        source: serde_json::Error,
    },
}

impl Record {
    /// An empty record for one install, keeping displaced bytes in `folder`.
    pub fn new(install: impl Into<PathBuf>, folder: impl Into<PathBuf>) -> Self {
        Self {
            install: install.into(),
            displaced_into: folder.into(),
            applied: Vec::new(),
        }
    }

    /// Every application, oldest first.
    pub fn applied(&self) -> &[Applied] {
        &self.applied
    }

    /// Appends one application.
    ///
    /// Only ever appends. The order is the order the person installed in, which
    /// is the one thing about a build this can honestly report.
    pub fn append(&mut self, applied: Applied) {
        self.applied.push(applied);
    }

    /// Whether a destination still holds what was written there.
    ///
    /// Answers about `wrote` alone, which is the only thing this file knows.
    pub fn standing(&self, wrote: &Wrote) -> Standing {
        if !wrote.destination.exists() {
            return Standing::Gone;
        }
        match Checksum::of(&wrote.destination) {
            Ok(found) if found == wrote.checksum => Standing::AsWritten,
            Ok(_) => Standing::Changed,
            Err(_) => Standing::Unreadable,
        }
    }

    /// Whether the copy kept for `wrote` is still the one that was kept.
    ///
    /// [`Standing::AsWritten`] when it is, and [`Standing::KeptCopyChanged`]
    /// when it differs or will not read. A destination that displaced nothing
    /// has no copy and answers `AsWritten`, since there is nothing to be wrong.
    pub fn kept_copy(wrote: &Wrote) -> Standing {
        let Some(displaced) = &wrote.displaced else {
            return Standing::AsWritten;
        };
        match Checksum::of(&displaced.kept_at) {
            Ok(found) if found == displaced.checksum => Standing::AsWritten,
            _ => Standing::KeptCopyChanged,
        }
    }

    /// Reads a record from `path`, or `None` when there is not one yet.
    ///
    /// # Errors
    ///
    /// [`RecordError::Io`] when the file exists and will not read, and
    /// [`RecordError::Malformed`] when it will not parse. Neither is treated as
    /// an absent record: a receipt that will not read is not the same as never
    /// having installed anything, and quietly starting a new one would lose
    /// every displaced file it pointed at.
    pub fn read_from(path: &Path) -> Result<Option<Self>, RecordError> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(source) => {
                return Err(RecordError::Io {
                    path: path.to_path_buf(),
                    source,
                })
            }
        };
        serde_json::from_str(&text)
            .map(Some)
            .map_err(|source| RecordError::Malformed {
                path: path.to_path_buf(),
                source,
            })
    }

    /// Writes the record to `path`, creating the directory if needed.
    ///
    /// # Errors
    ///
    /// [`RecordError::Io`] when the directory or the file will not be written,
    /// and [`RecordError::Malformed`] when the record will not serialise.
    pub fn write_to(&self, path: &Path) -> Result<(), RecordError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| RecordError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|source| RecordError::Malformed {
            path: path.to_path_buf(),
            source,
        })?;
        // Through a temp and a rename, for the reason every write here goes
        // that way: a record truncated part way through naming its displaced
        // copies leaves every one of them orphaned, with nothing left that
        // knows what they were for.
        crate::apply::place(&mut text.as_bytes(), path)
            .map(|_| ())
            .map_err(|source| RecordError::Io {
                path: path.to_path_buf(),
                source,
            })
    }
}

/// The timestamp an application is recorded with.
///
/// UTC, so a record read on another machine or after a timezone change still
/// sorts the way the install happened.
pub fn stamp_now() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;

    use tempfile::TempDir;

    fn wrote_at(path: &Path) -> Wrote {
        Wrote {
            checksum: Checksum::of(path).expect("it reads"),
            destination: path.to_path_buf(),
            displaced: None,
        }
    }

    /// A record survives being written and read back.
    #[test]
    fn a_record_round_trips() {
        let temp = TempDir::new().expect("tempdir");
        let file = temp.path().join("appearance.2da");
        fs::write(&file, b"2DA V2.b").expect("write");

        let mut record = Record::new(temp.path(), temp.path().join("displaced"));
        record.append(Applied {
            label: "JC's Minor Fixes".to_owned(),
            at: stamp_now(),
            wrote: vec![wrote_at(&file)],
        });

        let path = temp.path().join("state").join("record.json");
        record.write_to(&path).expect("writes");
        let read = Record::read_from(&path).expect("reads").expect("is there");

        assert_eq!(read, record);
        assert_eq!(read.applied()[0].label, "JC's Minor Fixes");
    }

    /// A record is written through a temp, so a write that cannot finish
    /// leaves the last one intact.
    ///
    /// A truncated record orphans every displaced copy it named, with nothing
    /// left that knows what they were for. Blocked here by putting a directory
    /// where the temp goes, since a write that never reaches the rename is not
    /// otherwise reachable from outside.
    #[test]
    fn a_record_that_cannot_be_written_leaves_the_last_one() {
        let temp = TempDir::new().expect("tempdir");
        let path = temp.path().join("record.json");

        let mut record = Record::new(temp.path(), temp.path().join("displaced"));
        record.append(Applied {
            label: "first".to_owned(),
            at: stamp_now(),
            wrote: Vec::new(),
        });
        record.write_to(&path).expect("writes");

        let mut blocked = path.clone().into_os_string();
        blocked.push(rakata_core::fs::TEMP_SUFFIX);
        fs::create_dir(std::path::PathBuf::from(blocked)).expect("block the temp");

        record.append(Applied {
            label: "second".to_owned(),
            at: stamp_now(),
            wrote: Vec::new(),
        });
        assert!(
            record.write_to(&path).is_err(),
            "the write did not go through a temp"
        );

        let read = Record::read_from(&path).expect("reads").expect("is there");
        assert_eq!(
            read.applied().len(),
            1,
            "the record that was there was replaced by a failed write"
        );
    }

    /// No record yet is not an error.
    #[test]
    fn an_absent_record_reads_as_nothing() {
        let temp = TempDir::new().expect("tempdir");
        assert_eq!(
            Record::read_from(&temp.path().join("record.json")).expect("reads"),
            None
        );
    }

    /// A record that will not parse is an error rather than an empty one.
    ///
    /// Starting fresh would orphan every displaced file the old one pointed at,
    /// so the uninstall for everything already installed would be gone with no
    /// way to notice.
    #[test]
    fn a_broken_record_is_refused_rather_than_replaced() {
        let temp = TempDir::new().expect("tempdir");
        let path = temp.path().join("record.json");
        fs::write(&path, b"{ this is not a record").expect("write");

        assert!(matches!(
            Record::read_from(&path),
            Err(RecordError::Malformed { .. })
        ));
    }

    /// The interlock tells the three states apart.
    ///
    /// The whole reason a checksum of what was written is kept. Without it an
    /// uninstall can restore and cannot tell whether it should, so it would put
    /// old bytes over a patcher's work.
    #[test]
    fn the_interlock_sees_our_file_a_changed_one_and_a_missing_one() {
        let temp = TempDir::new().expect("tempdir");
        let file = temp.path().join("appearance.2da");
        fs::write(&file, b"ours").expect("write");

        let record = Record::new(temp.path(), temp.path().join("displaced"));
        let wrote = wrote_at(&file);
        assert_eq!(record.standing(&wrote), Standing::AsWritten);

        fs::write(&file, b"a patcher was here").expect("write");
        assert_eq!(record.standing(&wrote), Standing::Changed);

        fs::remove_file(&file).expect("remove");
        assert_eq!(record.standing(&wrote), Standing::Gone);
    }

    /// A change that keeps the same length is still a change.
    ///
    /// Comparing sizes would miss it, and a patcher rewriting a field in place
    /// is exactly the case that keeps the length.
    #[test]
    fn a_same_length_change_is_still_a_change() {
        let temp = TempDir::new().expect("tempdir");
        let file = temp.path().join("heads.2da");
        fs::write(&file, b"aaaaaaaa").expect("write");

        let record = Record::new(temp.path(), temp.path().join("displaced"));
        let wrote = wrote_at(&file);

        fs::write(&file, b"aaaaaaab").expect("write");
        assert_eq!(
            fs::metadata(&file).expect("stat").len(),
            8,
            "the test no longer holds the length constant"
        );
        assert_eq!(record.standing(&wrote), Standing::Changed);
    }
}
