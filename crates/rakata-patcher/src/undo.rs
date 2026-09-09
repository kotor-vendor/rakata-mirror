//! Taking back one application, as far as it is still ours to take back.
//!
//! # What it restores is what was there
//!
//! Not a clean install and not the shipped file. What goes back is whatever the
//! destination held when this tool wrote over it, which may be vanilla, may be
//! a patcher's work, and may be an earlier mod's. Saying otherwise would
//! promise a state this has no way to reach.
//!
//! # Decided before it is done, like an install
//!
//! [`undo_plan`] answers what would happen and touches nothing. Nothing is
//! restored or removed without that having been available to look at first,
//! which is the same property the install side has.
//!
//! # A destination that is no longer ours is left alone
//!
//! Between the write and the undo, a patcher may have replaced the file, a
//! person may have edited it, or a later application of this tool may have
//! written over it. In every case the bytes there are not the ones this
//! application left, so putting the old ones back would destroy work this
//! record knows nothing about. Those are declined and said out loud.
//!
//! Undoing an application that a later one wrote over is the ordinary case
//! rather than an odd one, and it needs no special handling: the destination
//! holds the later application's bytes, which are not this one's, so the
//! interlock declines it for the same reason it declines a patcher's.

use std::path::PathBuf;

use crate::record::{Applied, Record, Standing, Wrote};

/// What taking back one written destination would do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Undo {
    /// Put the displaced bytes back over what is there.
    Restore {
        /// The file to write.
        destination: PathBuf,
        /// The copy to write from.
        from: PathBuf,
    },
    /// Remove the file, because nothing was displaced to put back.
    Remove {
        /// The file to remove.
        destination: PathBuf,
    },
    /// Leave it alone, and say why.
    Decline {
        /// The file left as it is.
        destination: PathBuf,
        /// What was found there instead.
        found: Standing,
    },
}

impl Undo {
    /// The destination this is about, whichever it is.
    pub fn destination(&self) -> &PathBuf {
        match self {
            Self::Restore { destination, .. }
            | Self::Remove { destination }
            | Self::Decline { destination, .. } => destination,
        }
    }

    /// Whether this would touch the file.
    pub fn touches(&self) -> bool {
        !matches!(self, Self::Decline { .. })
    }
}

/// What taking back `applied` would do, touching nothing.
///
/// One answer per destination the application wrote, in the order it wrote
/// them.
pub fn undo_plan(record: &Record, applied: &Applied) -> Vec<Undo> {
    applied
        .wrote
        .iter()
        .map(|wrote| decide(record, wrote))
        .collect()
}

/// What to do about one destination.
///
/// Two things have to hold before anything is put back: the destination is
/// still what this application left, and the copy kept for it is still what was
/// kept. Either failing declines, and they decline with different answers
/// because they are different problems for whoever reads them.
fn decide(record: &Record, wrote: &Wrote) -> Undo {
    let destination = wrote.destination.clone();
    let found = record.standing(wrote);
    // Gone is not a refusal. The file this application wrote is already not
    // there, so removing it is done and restoring over nothing is what a
    // restore does anyway.
    if !matches!(found, Standing::AsWritten | Standing::Gone) {
        return Undo::Decline { destination, found };
    }
    let Some(displaced) = &wrote.displaced else {
        return match found {
            Standing::Gone => Undo::Decline {
                destination,
                found: Standing::Gone,
            },
            _ => Undo::Remove { destination },
        };
    };
    match Record::kept_copy(wrote) {
        Standing::AsWritten => Undo::Restore {
            destination,
            from: displaced.kept_at.clone(),
        },
        found => Undo::Decline { destination, found },
    }
}

/// An undo that could not be carried out.
#[derive(Debug, thiserror::Error)]
pub enum UndoError {
    /// A file would not be restored or removed.
    ///
    /// Carries what had already been taken back, for the same reason applying
    /// does: those destinations have changed and something has to know.
    #[error("`{}` could not be put back: {source}", .path.display())]
    Io {
        /// What failed.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
        /// What had already been done.
        done: Vec<Undo>,
    },
}

/// Carries out `steps`, answering what it did.
///
/// A [`Undo::Decline`] does nothing and is reported back unchanged, so a caller
/// can show every destination it would not touch and why.
///
/// # Errors
///
/// [`UndoError::Io`] when a restore or a removal fails, carrying the steps
/// already carried out.
pub fn undo(steps: Vec<Undo>) -> Result<Vec<Undo>, UndoError> {
    let mut done: Vec<Undo> = Vec::new();
    for step in steps {
        let outcome = match &step {
            Undo::Restore { destination, from } => std::fs::File::open(from)
                .and_then(|mut bytes| crate::apply::place(&mut bytes, destination).map(|_| ())),
            Undo::Remove { destination } => match std::fs::remove_file(destination) {
                // Already gone is the state the removal wanted.
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
                other => other,
            },
            Undo::Decline { .. } => Ok(()),
        };
        match outcome {
            Ok(()) => done.push(step),
            Err(source) => {
                return Err(UndoError::Io {
                    path: step.destination().clone(),
                    source,
                    done,
                })
            }
        }
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;
    use std::path::Path;

    use tempfile::TempDir;

    use crate::apply::apply;
    use crate::destination::Destinations;
    use crate::plan::Plan;

    /// An install root with an override holding each named file.
    fn install(existing: &[&str]) -> TempDir {
        let temp = TempDir::new().expect("tempdir");
        let over = temp.path().join("Override");
        fs::create_dir(&over).expect("create");
        for name in existing {
            fs::write(over.join(name), name.as_bytes()).expect("write");
        }
        temp
    }

    /// A payload whose files hold their own name, prefixed.
    fn payload(tag: &str, names: &[&str]) -> (TempDir, Vec<PathBuf>) {
        let temp = TempDir::new().expect("tempdir");
        let mut sources = Vec::new();
        for name in names {
            let path = temp.path().join(name);
            fs::write(&path, format!("{tag} {name}").as_bytes()).expect("write");
            sources.push(path);
        }
        (temp, sources)
    }

    /// Installs one payload, answering what it did.
    fn install_payload(root: &Path, kept: &Path, tag: &str, names: &[&str]) -> Applied {
        let (_payload, sources) = payload(tag, names);
        let destinations = Destinations::of(root).expect("resolves");
        let plan = Plan::of(&sources, &destinations).expect("plans");
        // The payload is dropped on return, which apply has already copied
        // out of, so an undo restoring from the record cannot be reading it.
        apply(&plan, tag, kept).expect("applies")
    }

    /// What was displaced comes back, byte for byte.
    #[test]
    fn an_undo_puts_back_what_was_there() {
        let root = install(&["appearance.2da"]);
        let kept = TempDir::new().expect("tempdir");
        let applied = install_payload(root.path(), kept.path(), "a mod", &["appearance.2da"]);
        let record = Record::new(root.path(), kept.path());

        let target = root.path().join("Override").join("appearance.2da");
        assert_eq!(fs::read(&target).expect("reads"), b"a mod appearance.2da");

        let steps = undo_plan(&record, &applied);
        assert!(matches!(steps[0], Undo::Restore { .. }), "{steps:?}");
        undo(steps).expect("undoes");

        assert_eq!(
            fs::read(&target).expect("reads"),
            b"appearance.2da",
            "what was there did not come back"
        );
    }

    /// A file the application added is removed rather than restored.
    #[test]
    fn a_file_that_displaced_nothing_is_removed() {
        let root = install(&[]);
        let kept = TempDir::new().expect("tempdir");
        let applied = install_payload(root.path(), kept.path(), "a mod", &["heads.2da"]);
        let record = Record::new(root.path(), kept.path());

        let target = root.path().join("Override").join("heads.2da");
        assert!(target.is_file());

        let steps = undo_plan(&record, &applied);
        assert!(matches!(steps[0], Undo::Remove { .. }), "{steps:?}");
        undo(steps).expect("undoes");
        assert!(!target.exists(), "the file was not removed");
    }

    /// A destination something else has written since is left alone.
    ///
    /// The interlock's whole purpose. Putting the old bytes back would destroy
    /// work this record knows nothing about.
    #[test]
    fn a_destination_someone_else_changed_is_declined() {
        let root = install(&["appearance.2da"]);
        let kept = TempDir::new().expect("tempdir");
        let applied = install_payload(root.path(), kept.path(), "a mod", &["appearance.2da"]);
        let record = Record::new(root.path(), kept.path());

        let target = root.path().join("Override").join("appearance.2da");
        fs::write(&target, b"a patcher was here").expect("write");

        let steps = undo_plan(&record, &applied);
        assert!(
            matches!(
                steps[0],
                Undo::Decline {
                    found: Standing::Changed,
                    ..
                }
            ),
            "{steps:?}"
        );
        assert!(!steps[0].touches());

        undo(steps).expect("undoes");
        assert_eq!(
            fs::read(&target).expect("reads"),
            b"a patcher was here",
            "a declined destination was touched anyway"
        );
    }

    /// Undoing an earlier application that a later one wrote over is declined.
    ///
    /// The case that makes a middle uninstall safe. Restoring here would put
    /// the first mod's file back over the second's, silently reverting a mod
    /// nobody asked to remove.
    #[test]
    fn undoing_an_application_a_later_one_overwrote_is_declined() {
        let root = install(&["appearance.2da"]);
        let kept = TempDir::new().expect("tempdir");
        let first = install_payload(root.path(), kept.path(), "first", &["appearance.2da"]);
        let second = install_payload(root.path(), kept.path(), "second", &["appearance.2da"]);
        let record = Record::new(root.path(), kept.path());

        let target = root.path().join("Override").join("appearance.2da");
        assert_eq!(fs::read(&target).expect("reads"), b"second appearance.2da");

        let steps = undo_plan(&record, &first);
        assert!(
            matches!(steps[0], Undo::Decline { .. }),
            "undoing the first application would revert the second: {steps:?}"
        );

        // And the later one, which is still on top, comes back to the first's.
        let steps = undo_plan(&record, &second);
        undo(steps).expect("undoes");
        assert_eq!(
            fs::read(&target).expect("reads"),
            b"first appearance.2da",
            "undoing the top application did not restore the one below it"
        );
    }

    /// A kept copy that is no longer what was kept declines, and says so in
    /// its own words.
    ///
    /// The checksum of the displaced bytes was recorded and never read, so a
    /// restore would lay down whatever is at that path now. The folder holding
    /// these is the user's to point wherever they like, which is exactly why
    /// what is in it cannot be assumed.
    #[test]
    fn a_kept_copy_that_changed_declines_on_its_own_terms() {
        let root = install(&["appearance.2da"]);
        let kept = TempDir::new().expect("tempdir");
        let applied = install_payload(root.path(), kept.path(), "a mod", &["appearance.2da"]);
        let record = Record::new(root.path(), kept.path());

        let copy = &applied.wrote[0]
            .displaced
            .as_ref()
            .expect("something was displaced")
            .kept_at;
        fs::write(copy, b"not what was kept").expect("write");

        let steps = undo_plan(&record, &applied);
        assert!(
            matches!(
                steps[0],
                Undo::Decline {
                    found: Standing::KeptCopyChanged,
                    ..
                }
            ),
            "{steps:?}"
        );

        let target = root.path().join("Override").join("appearance.2da");
        undo(steps).expect("undoes");
        assert_eq!(
            fs::read(&target).expect("reads"),
            b"a mod appearance.2da",
            "a copy that could not be trusted was laid down anyway"
        );
    }

    /// And a kept copy that is not there at all is the same refusal.
    #[test]
    fn a_kept_copy_that_vanished_declines() {
        let root = install(&["appearance.2da"]);
        let kept = TempDir::new().expect("tempdir");
        let applied = install_payload(root.path(), kept.path(), "a mod", &["appearance.2da"]);
        let record = Record::new(root.path(), kept.path());

        fs::remove_file(
            &applied.wrote[0]
                .displaced
                .as_ref()
                .expect("something was displaced")
                .kept_at,
        )
        .expect("remove");

        assert!(matches!(
            undo_plan(&record, &applied)[0],
            Undo::Decline {
                found: Standing::KeptCopyChanged,
                ..
            }
        ));
    }

    /// A file already gone is restored where there is something to restore.
    #[test]
    fn a_destination_already_gone_is_restored_rather_than_declined() {
        let root = install(&["appearance.2da"]);
        let kept = TempDir::new().expect("tempdir");
        let applied = install_payload(root.path(), kept.path(), "a mod", &["appearance.2da"]);
        let record = Record::new(root.path(), kept.path());

        let target = root.path().join("Override").join("appearance.2da");
        fs::remove_file(&target).expect("remove");

        let steps = undo_plan(&record, &applied);
        assert!(matches!(steps[0], Undo::Restore { .. }), "{steps:?}");
        undo(steps).expect("undoes");
        assert_eq!(fs::read(&target).expect("reads"), b"appearance.2da");
    }
}
