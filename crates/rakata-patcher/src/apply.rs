//! Carrying out a plan, and keeping what it displaces.
//!
//! # Bytes and a path, never a value
//!
//! [`place`] takes something to read from and somewhere to put it. It cannot be
//! handed a parsed resource, so it cannot write one, and that holds however far
//! this crate grows into a patcher that parses for other reasons. Copy the
//! bytes or leave the file alone.
//!
//! # A copy before a write, and a temp before a replace
//!
//! What a step displaces is copied out before the step writes, so a failure
//! taking the copy costs the write rather than the file. The write itself goes
//! to a temp beside the target and is renamed over it, so a failure part way
//! through leaves the target as it was and a
//! [`TEMP_SUFFIX`](rakata_core::fs::TEMP_SUFFIX) file beside it.
//!
//! Across steps there is no such guarantee. A plan that fails on its fourth
//! file has written three, which is why the failure carries them: an apply that
//! reported only the error would leave three files installed, their displaced
//! copies on disk, and nothing recording either.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use rakata_core::fs::TEMP_SUFFIX;

use crate::plan::Plan;
use crate::record::{stamp_now, Applied, Checksum, Displaced, Wrote};

/// A plan that could not be carried out.
#[derive(Debug, thiserror::Error)]
pub enum ApplyError {
    /// The plan holds something a person has to settle first.
    #[error("this plan has concerns that have to be settled before it is applied")]
    Blocked,
    /// A file would not be read, written or moved.
    ///
    /// Carries what was already done. Those files are installed and their
    /// displaced copies are on disk, so a caller that discards this loses the
    /// only record of both.
    #[error("`{}` could not be written: {source}", .path.display())]
    Io {
        /// What failed.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
        /// The steps that had already been carried out.
        done: Box<Applied>,
    },
}

/// Copies what `bytes` yields to `at`, answering what landed there.
///
/// Writes a temp beside `at` and renames it over, so `at` is either what it was
/// or what was copied, never half of each.
///
/// The checksum is taken from the same pass as the copy. A second read to
/// compute it would be a second pass over files that run to hundreds of
/// megabytes, and would describe the file as it is afterwards rather than as it
/// was written.
///
/// # Errors
///
/// Whatever stopped the read, the write or the rename.
pub fn place(bytes: &mut impl Read, at: &Path) -> std::io::Result<Checksum> {
    let temp = temp_beside(at);
    let checksum = {
        let mut out = std::io::BufWriter::new(std::fs::File::create(&temp)?);
        let mut hasher = crc32fast::Hasher::new();
        let mut block = vec![0_u8; 64 * 1024];
        loop {
            let took = bytes.read(&mut block)?;
            if took == 0 {
                break;
            }
            hasher.update(&block[..took]);
            out.write_all(&block[..took])?;
        }
        out.flush()?;
        // Flushed to the device before the rename, so the name never points at
        // a file the write had not finished.
        out.into_inner()
            .map_err(std::io::IntoInnerError::into_error)?
            .sync_all()?;
        Checksum::from_raw(hasher.finalize())
    };
    match std::fs::rename(&temp, at) {
        Ok(()) => Ok(checksum),
        Err(error) => {
            // The target is untouched, so the temp is the only thing left to
            // tidy. A failure removing it is not worth losing the real error.
            let _ = std::fs::remove_file(&temp);
            Err(error)
        }
    }
}

/// Makes a folder of its own for one application's displaced copies.
///
/// Named by a stamp for somebody reading the folder, and made rather than
/// merely named, so two applications cannot share one. Sharing would mean the
/// second's copy of a destination overwriting the first's, leaving the first's
/// record naming bytes that are not the ones it displaced.
///
/// A stamp alone is not enough. It carries milliseconds and two applications
/// still land in one when a build order is followed by a script rather than by
/// somebody clicking, so a taken name takes a discriminator instead of failing.
fn folder_for(displaced_into: &Path, stamp: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(displaced_into)?;
    for attempt in 0..MOST_IN_ONE_MILLISECOND {
        let folder = match attempt {
            0 => displaced_into.join(stamp),
            n => displaced_into.join(format!("{stamp}-{n}")),
        };
        match std::fs::create_dir(&folder) {
            Ok(()) => return Ok(folder),
            // Taken by another application in the same millisecond, or by a
            // previous run. The next name is tried rather than the folder
            // reused, since what is in it is somebody's only copy.
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "every name for this application's displaced copies is taken",
    ))
}

/// The stamp a folder is named from.
///
/// Compact and to the millisecond, so it is legal as a path on every platform.
/// Taken apart from [`folder_for`] so a test can hand it one twice and see what
/// happens, which waiting on the clock cannot do.
fn folder_stamp() -> String {
    chrono::Utc::now().format("%Y%m%dT%H%M%S%3fZ").to_string()
}

/// How many applications may share one millisecond before this gives up.
///
/// Arbitrary, and only has to be more than anything a real build reaches. A
/// build is an ordered list somebody assembled, so this is a guard against a
/// loop that never ends rather than a limit anyone will meet.
const MOST_IN_ONE_MILLISECOND: u32 = 1000;

/// The temp a write to `at` goes through.
fn temp_beside(at: &Path) -> PathBuf {
    let mut name = at.as_os_str().to_os_string();
    name.push(TEMP_SUFFIX);
    PathBuf::from(name)
}

/// Carries out `plan`, keeping what it displaces under `displaced_into`.
///
/// `label` is what the person doing the install calls this mod, and is what the
/// record shows. Nothing is derived from it: two applications may share a label
/// and are still two applications.
///
/// # Errors
///
/// [`ApplyError::Blocked`] when the plan holds a concern that blocks, before
/// anything is touched. [`ApplyError::Io`] when a file will not be read,
/// written or moved, carrying the steps already carried out.
pub fn apply(plan: &Plan, label: &str, displaced_into: &Path) -> Result<Applied, ApplyError> {
    if plan.is_blocked() {
        return Err(ApplyError::Blocked);
    }
    let at = stamp_now();
    let keep_in = match folder_for(displaced_into, &folder_stamp()) {
        Ok(folder) => folder,
        Err(source) => {
            return Err(ApplyError::Io {
                path: displaced_into.to_path_buf(),
                source,
                done: Box::new(Applied {
                    label: label.to_owned(),
                    at,
                    wrote: Vec::new(),
                }),
            })
        }
    };
    let mut done = Applied {
        label: label.to_owned(),
        at,
        wrote: Vec::new(),
    };

    for step in plan.steps() {
        match carry_out(step, &keep_in) {
            Ok(wrote) => done.wrote.push(wrote),
            Err((path, source)) => {
                return Err(ApplyError::Io {
                    path,
                    source,
                    done: Box::new(done),
                })
            }
        }
    }
    Ok(done)
}

/// One step, answering what it wrote or which path stopped it.
fn carry_out(step: &crate::plan::Step, keep_in: &Path) -> Result<Wrote, (PathBuf, std::io::Error)> {
    let fail = |path: &Path| {
        let path = path.to_path_buf();
        move |source| (path, source)
    };

    if let Some(parent) = step.destination.parent() {
        std::fs::create_dir_all(parent).map_err(fail(parent))?;
    }

    // Taken before the write, so a copy that fails costs the write rather than
    // the file it would have replaced.
    let displaced = match step.replaces.as_deref() {
        Some(existing) => Some(keep(existing, keep_in)?),
        None => None,
    };

    let mut source = std::fs::File::open(&step.source).map_err(fail(&step.source))?;
    let checksum = place(&mut source, &step.destination).map_err(fail(&step.destination))?;
    Ok(Wrote {
        destination: step.destination.clone(),
        checksum,
        displaced,
    })
}

/// Copies the file at `existing` into `keep_in`, answering where it went.
fn keep(existing: &Path, keep_in: &Path) -> Result<Displaced, (PathBuf, std::io::Error)> {
    let fail = |path: &Path| {
        let path = path.to_path_buf();
        move |source| (path, source)
    };
    let name = existing.file_name().unwrap_or(existing.as_os_str());
    let kept_at = keep_in.join(name);
    let mut from = std::fs::File::open(existing).map_err(fail(existing))?;
    let checksum = place(&mut from, &kept_at).map_err(fail(&kept_at))?;
    Ok(Displaced { kept_at, checksum })
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;

    use tempfile::TempDir;

    use crate::destination::Destinations;
    use crate::record::Standing;
    use crate::Record;

    /// An install whose override holds each named file with that name as its
    /// content.
    fn install(existing: &[&str]) -> TempDir {
        let temp = TempDir::new().expect("tempdir");
        let over = temp.path().join("Override");
        fs::create_dir(&over).expect("create");
        for name in existing {
            fs::write(over.join(name), name.as_bytes()).expect("write");
        }
        temp
    }

    /// A payload of files whose content is their own path text.
    fn payload(names: &[&str]) -> (TempDir, Vec<PathBuf>) {
        let temp = TempDir::new().expect("tempdir");
        let mut sources = Vec::new();
        for name in names {
            let path = temp.path().join(name);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).expect("create");
            }
            fs::write(&path, format!("payload {name}").as_bytes()).expect("write");
            sources.push(path);
        }
        (temp, sources)
    }

    /// A file lands at the casing already there, and what it replaced is kept.
    #[test]
    fn a_replaced_file_is_written_and_its_predecessor_kept() {
        let install = install(&["Appearance.2da"]);
        let (_payload, sources) = payload(&["appearance.2da"]);
        let kept = TempDir::new().expect("tempdir");
        let destinations = Destinations::of(install.path()).expect("resolves");
        let plan = Plan::of(&sources, &destinations).expect("plans");

        let applied = apply(&plan, "a mod", kept.path()).expect("applies");
        let wrote = &applied.wrote[0];

        assert_eq!(
            fs::read(&wrote.destination).expect("reads"),
            b"payload appearance.2da",
            "the payload did not land"
        );
        assert!(
            wrote.destination.ends_with("Appearance.2da"),
            "the existing casing was not kept: {}",
            wrote.destination.display()
        );
        let displaced = wrote.displaced.as_ref().expect("something was replaced");
        assert_eq!(
            fs::read(&displaced.kept_at).expect("reads"),
            b"Appearance.2da",
            "the displaced bytes are not what was there"
        );
    }

    /// What the record says was written is what the interlock finds.
    ///
    /// The join between applying and recording. A checksum taken over anything
    /// but the bytes that landed would read as changed the moment it was
    /// checked, and the interlock would refuse every uninstall.
    #[test]
    fn what_was_written_reads_back_as_ours() {
        let install = install(&[]);
        let (_payload, sources) = payload(&["heads.2da", "appearance.2da"]);
        let kept = TempDir::new().expect("tempdir");
        let destinations = Destinations::of(install.path()).expect("resolves");
        let plan = Plan::of(&sources, &destinations).expect("plans");

        let applied = apply(&plan, "a mod", kept.path()).expect("applies");
        let record = Record::new(install.path(), kept.path());
        for wrote in &applied.wrote {
            assert_eq!(
                record.standing(wrote),
                Standing::AsWritten,
                "{} does not read back as ours",
                wrote.destination.display()
            );
        }
        assert_eq!(applied.wrote.len(), 2);
    }

    /// A file nothing was at is written with no displaced copy.
    #[test]
    fn a_new_file_displaces_nothing() {
        let install = install(&[]);
        let (_payload, sources) = payload(&["heads.2da"]);
        let kept = TempDir::new().expect("tempdir");
        let destinations = Destinations::of(install.path()).expect("resolves");
        let plan = Plan::of(&sources, &destinations).expect("plans");

        let applied = apply(&plan, "a mod", kept.path()).expect("applies");
        assert_eq!(applied.wrote[0].displaced, None);
    }

    /// A destination directory that is not there is made.
    #[test]
    fn a_missing_destination_directory_is_created() {
        let install = install(&[]);
        let (_payload, sources) = payload(&["intro.bik"]);
        let kept = TempDir::new().expect("tempdir");
        let destinations = Destinations::of(install.path()).expect("resolves");
        let plan = Plan::of(&sources, &destinations).expect("plans");

        let applied = apply(&plan, "a movie mod", kept.path()).expect("applies");
        assert!(
            install.path().join("movies").join("intro.bik").is_file(),
            "the movies directory was not made"
        );
        assert_eq!(applied.wrote.len(), 1);
    }

    /// A blocked plan is refused before anything is touched.
    #[test]
    fn a_blocked_plan_writes_nothing() {
        let install = install(&[]);
        let (_payload, sources) = payload(&["one/appearance.2da", "two/Appearance.2da"]);
        let kept = TempDir::new().expect("tempdir");
        let destinations = Destinations::of(install.path()).expect("resolves");
        let plan = Plan::of(&sources, &destinations).expect("plans");

        assert!(matches!(
            apply(&plan, "a variant mod", kept.path()),
            Err(ApplyError::Blocked)
        ));
        let left: Vec<_> = fs::read_dir(install.path().join("Override"))
            .expect("reads")
            .flatten()
            .collect();
        assert!(left.is_empty(), "a blocked plan wrote something");
    }

    /// One stamp twice makes two folders.
    ///
    /// Applications sharing a folder means the second's copy of a destination
    /// overwrites the first's, and the first's record then names bytes that are
    /// not the ones it displaced. The stamp is handed in rather than read off
    /// the clock, since a test racing the clock passes by not arriving.
    #[test]
    fn one_stamp_twice_makes_two_folders() {
        let kept = TempDir::new().expect("tempdir");
        let stamp = "20260909T155354642Z";

        let first = folder_for(kept.path(), stamp).expect("makes one");
        let second = folder_for(kept.path(), stamp).expect("makes another");

        assert_ne!(first, second, "two applications share one folder");
        assert!(first.is_dir() && second.is_dir());
    }

    /// And the copies from two applications sharing a moment both survive.
    #[test]
    fn two_applications_keep_their_own_displaced_copies() {
        let root = install(&["appearance.2da"]);
        let kept = TempDir::new().expect("tempdir");
        let destinations = Destinations::of(root.path()).expect("resolves");

        let one = payload(&["appearance.2da"]);
        let first = apply(
            &Plan::of(&one.1, &destinations).expect("plans"),
            "first",
            kept.path(),
        )
        .expect("applies");
        let two = payload(&["appearance.2da"]);
        let second = apply(
            &Plan::of(&two.1, &destinations).expect("plans"),
            "second",
            kept.path(),
        )
        .expect("applies");

        let kept_by = |applied: &Applied| {
            applied.wrote[0]
                .displaced
                .as_ref()
                .expect("something was displaced")
                .kept_at
                .clone()
        };
        assert_eq!(
            fs::read(kept_by(&first)).expect("reads"),
            b"appearance.2da",
            "the first application's displaced bytes are gone"
        );
        assert_eq!(
            fs::read(kept_by(&second)).expect("reads"),
            b"payload appearance.2da"
        );
    }

    /// A failure part way carries what was already written.
    ///
    /// Those files are installed and their displaced copies are on disk. An
    /// error that named only the failure would leave both unrecorded, so
    /// nothing could put them back.
    #[test]
    fn a_failure_carries_the_steps_already_done() {
        let install = install(&[]);
        let (payload, mut sources) = payload(&["heads.2da"]);
        // A source that is not there, so the second step fails on open.
        sources.push(payload.path().join("appearance.2da"));
        let kept = TempDir::new().expect("tempdir");
        let destinations = Destinations::of(install.path()).expect("resolves");
        let plan = Plan::of(&sources, &destinations).expect("plans");

        let error = apply(&plan, "a mod", kept.path()).expect_err("the second source is missing");
        let ApplyError::Io { done, .. } = error else {
            panic!("{error:?}");
        };
        assert_eq!(done.wrote.len(), 1, "the first step was not reported");
        assert!(
            done.wrote[0].destination.is_file(),
            "the first step was reported and did not happen"
        );
    }

    /// A write that fails leaves the target as it was.
    #[test]
    fn a_failed_write_leaves_the_target_alone() {
        let temp = TempDir::new().expect("tempdir");
        let target = temp.path().join("appearance.2da");
        fs::write(&target, b"what was there").expect("write");

        // A reader that fails part way, so the copy dies mid-write.
        struct Breaks(usize);
        impl Read for Breaks {
            fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
                if self.0 == 0 {
                    return Err(std::io::Error::other("the source stopped reading"));
                }
                self.0 -= 1;
                buffer[..4].copy_from_slice(b"junk");
                Ok(4)
            }
        }

        assert!(place(&mut Breaks(1), &target).is_err());
        assert_eq!(
            fs::read(&target).expect("reads"),
            b"what was there",
            "a failed write changed the target"
        );
    }
}
