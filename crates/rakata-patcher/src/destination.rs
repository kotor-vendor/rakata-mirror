//! Which real directory a kind of file goes in.
//!
//! # Casing varies per directory, not per install
//!
//! A Windows retail copy holds `Override` and `TexturePacks` capitalised and
//! `movies`, `modules` and `lips` lowercase, in one install. So no literal is
//! safe to join, and `movies` being lowercase everywhere anyone has looked is
//! luck rather than a rule.
//!
//! # A joined literal is the bug this crate exists to fix, one level up
//!
//! The tool stops a file landing beside its other spelling. Joining a literal
//! makes the *directory* land beside its other spelling, and a plan built on one
//! is wrong on every install spelled the other way while looking complete.
//!
//! # The plural finder, not the singular one
//!
//! `rakata_core::fs` offers both. The singular takes the first match, which is
//! what a resolver wants because it has to answer. Here several matches is the
//! finding, so this reads the plural and refuses.

use std::path::{Path, PathBuf};

use rakata_core::fs::{find_case_insensitive_directories, find_case_insensitive_file};

/// Where a kind of file belongs in an install.
///
/// The three the destination table names. Anything a payload carries that does
/// not land in one of these is not loose-file content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Place {
    /// The install root, where `dialog.tlk` sits.
    Root,
    /// Where a `.bik` goes.
    Movies,
    /// Where everything else goes.
    Override,
}

impl Place {
    /// The engine's own spelling, for a directory that has to be made.
    ///
    /// Used only where nothing answers to the name. What is already there keeps
    /// whatever casing it has.
    const fn name(self) -> Option<&'static str> {
        match self {
            Self::Root => None,
            Self::Movies => Some("movies"),
            Self::Override => Some("override"),
        }
    }
}

/// A directory a plan writes into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destination {
    /// A directory answers to the name, and this is the casing it really has.
    Existing(PathBuf),
    /// Nothing answers to it, so this is where it would be made.
    ///
    /// Lowercase, which is the spelling to create when there is no existing one
    /// to match.
    Absent(PathBuf),
}

impl Destination {
    /// The path either way, which is what a plan names.
    pub fn path(&self) -> &Path {
        match self {
            Self::Existing(path) | Self::Absent(path) => path,
        }
    }

    /// Whether it is there already, which decides whether applying makes it.
    pub fn exists(&self) -> bool {
        matches!(self, Self::Existing(_))
    }
}

/// An install whose directories could not be resolved.
#[derive(Debug, thiserror::Error)]
pub enum DestinationError {
    /// The install root would not read.
    #[error("`{}` could not be read: {source}", .root.display())]
    Io {
        /// The root that would not read.
        root: PathBuf,
        /// Why.
        source: std::io::Error,
    },
    /// The root is not a directory, or is not there.
    #[error("`{}` is not a directory", .root.display())]
    NotAnInstall {
        /// What was handed in.
        root: PathBuf,
    },
    /// Two or more directories answer to one name.
    ///
    /// Never resolved here. Writing into whichever sorted first is the failure
    /// this crate exists to stop, and which one the engine reads is down to the
    /// order a directory walk hands them back.
    #[error("more than one directory under `{}` answers to `{name}`: {}", .root.display(), .paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", "))]
    Ambiguous {
        /// The install root they sit in.
        root: PathBuf,
        /// The name they share.
        name: String,
        /// Their real paths.
        paths: Vec<PathBuf>,
    },
    /// Something answers to the name and is not a directory.
    ///
    /// A file in the way, which applying would fail on. Named now rather than
    /// at the point of writing, so a plan is refused before anything is
    /// touched.
    #[error("`{}` answers to `{name}` and is not a directory", .path.display())]
    Occupied {
        /// The name it took.
        name: String,
        /// Where it is.
        path: PathBuf,
    },
}

/// Every directory a plan writes into, resolved against one install.
///
/// One walk of the root rather than one per place, since the answer for all
/// three comes out of the same listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destinations {
    root: PathBuf,
    movies: Destination,
    overrides: Destination,
}

impl Destinations {
    /// Resolves each place against the install at `root`.
    ///
    /// # Errors
    ///
    /// [`DestinationError::NotAnInstall`] when `root` is not a directory,
    /// [`DestinationError::Io`] when it will not read,
    /// [`DestinationError::Ambiguous`] when two directories answer to one name,
    /// and [`DestinationError::Occupied`] when something that is not a
    /// directory does.
    pub fn of(root: &Path) -> Result<Self, DestinationError> {
        if !root.is_dir() {
            return Err(DestinationError::NotAnInstall {
                root: root.to_path_buf(),
            });
        }
        Ok(Self {
            movies: resolve(root, Place::Movies)?,
            overrides: resolve(root, Place::Override)?,
            root: root.to_path_buf(),
        })
    }

    /// Where one kind of file goes.
    pub fn place(&self, place: Place) -> Destination {
        match place {
            // The caller named it, so there is nothing to discover and nothing
            // to create.
            Place::Root => Destination::Existing(self.root.clone()),
            Place::Movies => self.movies.clone(),
            Place::Override => self.overrides.clone(),
        }
    }
}

/// The directory under `root` that answers to a place's name.
fn resolve(root: &Path, place: Place) -> Result<Destination, DestinationError> {
    let Some(name) = place.name() else {
        return Ok(Destination::Existing(root.to_path_buf()));
    };
    let io = |source| DestinationError::Io {
        root: root.to_path_buf(),
        source,
    };

    match find_case_insensitive_directories(root, name)
        .map_err(io)?
        .as_slice()
    {
        [only] => Ok(Destination::Existing(only.clone())),
        [] => match find_case_insensitive_file(root, name).map_err(io)? {
            // A file holding the name blocks the directory that would be made
            // there, so it is refused now rather than as a failed write part
            // way through applying.
            Some(path) => Err(DestinationError::Occupied {
                name: name.to_owned(),
                path,
            }),
            None => Ok(Destination::Absent(root.join(name))),
        },
        several => Err(DestinationError::Ambiguous {
            root: root.to_path_buf(),
            name: name.to_owned(),
            paths: several.to_vec(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;

    use tempfile::TempDir;

    /// An install root holding each named directory.
    fn install_of(directories: &[&str]) -> TempDir {
        let temp = TempDir::new().expect("tempdir");
        for name in directories {
            fs::create_dir(temp.path().join(name)).expect("create");
        }
        temp
    }

    /// Each directory keeps whatever casing it really has.
    ///
    /// A Windows retail copy is the case that matters: `Override` capitalised
    /// beside a lowercase `movies`, in one install. Joining either literal is
    /// wrong on some install, and joining a per-install choice is wrong here.
    #[test]
    fn each_directory_is_found_at_its_own_casing() {
        let temp = install_of(&["Override", "movies", "TexturePacks"]);
        let found = Destinations::of(temp.path()).expect("the root reads");

        assert_eq!(
            found.place(Place::Override).path(),
            temp.path().join("Override")
        );
        assert_eq!(
            found.place(Place::Movies).path(),
            temp.path().join("movies")
        );
        assert!(found.place(Place::Override).exists());
        assert!(found.place(Place::Movies).exists());
    }

    /// And the other spelling of each is found just as well.
    #[test]
    fn the_other_spelling_is_found_too() {
        let temp = install_of(&["override", "MOVIES"]);
        let found = Destinations::of(temp.path()).expect("the root reads");

        assert_eq!(
            found.place(Place::Override).path(),
            temp.path().join("override")
        );
        assert_eq!(
            found.place(Place::Movies).path(),
            temp.path().join("MOVIES")
        );
    }

    /// Nothing answering means a lowercase one to make.
    #[test]
    fn a_missing_directory_is_named_lowercase_and_marked_absent() {
        let temp = install_of(&["Override"]);
        let found = Destinations::of(temp.path()).expect("the root reads");
        let movies = found.place(Place::Movies);

        assert_eq!(movies.path(), temp.path().join("movies"));
        assert!(
            !movies.exists(),
            "a directory that is not there reads as there"
        );
    }

    /// Two spellings of one directory are reported rather than chosen between.
    ///
    /// The same finding the file-level report makes, one level up. Writing into
    /// whichever sorted first would put a mod in a directory the engine may not
    /// be the one reading.
    #[test]
    fn two_spellings_of_one_directory_are_an_error() {
        let temp = install_of(&["Override", "override"]);
        let error = Destinations::of(temp.path()).expect_err("two answer to the name");

        let DestinationError::Ambiguous { name, paths, .. } = &error else {
            panic!("{error:?}");
        };
        assert_eq!(name, "override");
        assert_eq!(paths.len(), 2, "{paths:?}");
        assert!(
            error.to_string().contains("Override") && error.to_string().contains("override"),
            "the message does not name both: {error}"
        );
    }

    /// A file holding the name is refused before anything is written.
    #[test]
    fn a_file_in_the_way_is_refused() {
        let temp = install_of(&[]);
        fs::write(temp.path().join("Override"), b"not a directory").expect("write");

        let error = Destinations::of(temp.path()).expect_err("a file answers to the name");
        assert!(
            matches!(&error, DestinationError::Occupied { name, .. } if name == "override"),
            "{error:?}"
        );
    }

    /// The root needs no discovery, since the caller named it.
    #[test]
    fn the_root_is_itself() {
        let temp = install_of(&["Override"]);
        let found = Destinations::of(temp.path()).expect("the root reads");
        let root = found.place(Place::Root);

        assert_eq!(root.path(), temp.path());
        assert!(root.exists());
    }

    /// A root that is not a directory says so rather than reading as empty.
    #[test]
    fn a_root_that_is_not_a_directory_is_refused() {
        let temp = TempDir::new().expect("tempdir");
        let file = temp.path().join("swkotor.exe");
        fs::write(&file, b"not an install").expect("write");

        assert!(matches!(
            Destinations::of(&file),
            Err(DestinationError::NotAnInstall { .. })
        ));
    }
}
