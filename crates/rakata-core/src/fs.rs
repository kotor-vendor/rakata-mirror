//! Filesystem helpers shared across KotOR crates.
//!
//! This module provides deterministic case-insensitive file-name lookup
//! utilities for cross-platform behavior.

use std::io;
use std::path::{Path, PathBuf};

use crate::ascii::cmp_ascii_case_insensitive;

/// Every file in `directory` whose name matches `expected_file_name`
/// ASCII case-insensitively.
///
/// Sorted on lowercase name then original bytes, so the order is the same
/// twice.
///
/// A caller that has to produce an answer wants
/// [`find_case_insensitive_file`], which takes the first. A caller for which
/// several matches is itself the finding wants this: on a case-sensitive
/// filesystem two entries differing only by case are two real files, and which
/// one the engine reads depends on the order a directory walk hands them back.
///
/// # Errors
///
/// Propagates the [`io::Error`] from reading `directory` or one of its entries.
pub fn find_case_insensitive_files(
    directory: &Path,
    expected_file_name: &str,
) -> io::Result<Vec<PathBuf>> {
    matching(directory, expected_file_name, Kind::File)
}

/// Every subdirectory of `directory` matching `expected_name` ASCII
/// case-insensitively.
///
/// The directory half of [`find_case_insensitive_files`], with the same reason
/// to prefer it over [`find_case_insensitive_directory`].
///
/// # Errors
///
/// Propagates the [`io::Error`] from reading `directory` or one of its entries.
pub fn find_case_insensitive_directories(
    directory: &Path,
    expected_name: &str,
) -> io::Result<Vec<PathBuf>> {
    matching(directory, expected_name, Kind::Directory)
}

/// Which of the two a walk is looking for.
#[derive(Clone, Copy)]
enum Kind {
    File,
    Directory,
}

impl Kind {
    /// Whether a path is the kind being looked for.
    fn matches(self, path: &Path) -> bool {
        match self {
            Self::File => path.is_file(),
            Self::Directory => path.is_dir(),
        }
    }
}

/// Every entry of one kind whose name matches, in a stable order.
fn matching(directory: &Path, expected: &str, kind: Kind) -> io::Result<Vec<PathBuf>> {
    let mut matches = Vec::new();
    for entry in std::fs::read_dir(directory)? {
        let path = entry?.path();
        if !kind.matches(&path) {
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.eq_ignore_ascii_case(expected) {
            matches.push(path);
        }
    }
    matches.sort_by(|a, b| {
        let name_of = |path: &Path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default()
                .to_owned()
        };
        let (a, b) = (name_of(a), name_of(b));
        cmp_ascii_case_insensitive(&a, &b).then(a.cmp(&b))
    });
    Ok(matches)
}

/// Finds one file in `directory` with ASCII case-insensitive name matching.
///
/// Where several entries differ only by case this takes a deterministic winner:
/// the first of [`find_case_insensitive_files`]. A caller that should report
/// rather than resolve wants that one instead.
///
/// # Errors
///
/// Propagates the [`io::Error`] from reading `directory` or one of its
/// entries. A directory that exists and holds no match is `Ok(None)`.
pub fn find_case_insensitive_file(
    directory: &Path,
    expected_file_name: &str,
) -> io::Result<Option<PathBuf>> {
    Ok(find_case_insensitive_files(directory, expected_file_name)?
        .into_iter()
        .next())
}

/// Finds one subdirectory in `directory` with ASCII case-insensitive name
/// matching.
///
/// The same deterministic tie-break as [`find_case_insensitive_file`], and the
/// same caveat: [`find_case_insensitive_directories`] is what to reach for when
/// several matches is the answer rather than a tie to break.
///
/// Used for resolving canonical install paths like `Override/`, `modules/` and
/// `lips/` that mods or platform copies frequently case-fold differently.
///
/// # Errors
///
/// Propagates the [`io::Error`] from reading `directory` or one of its
/// entries. A directory that exists and holds no match is `Ok(None)`.
pub fn find_case_insensitive_directory(
    directory: &Path,
    expected_name: &str,
) -> io::Result<Option<PathBuf>> {
    Ok(find_case_insensitive_directories(directory, expected_name)?
        .into_iter()
        .next())
}

#[cfg(test)]
mod tests {
    use super::{find_case_insensitive_directory, find_case_insensitive_file};

    use std::fs;

    use tempfile::TempDir;

    #[test]
    fn resolves_case_insensitive_match() {
        let temp = TempDir::new().expect("create tempdir");
        let root = temp.path();
        let path = root.join("ChItIn.KeY");
        fs::write(&path, b"key").expect("write fixture");

        let found = find_case_insensitive_file(root, "chitin.key")
            .expect("lookup should succeed")
            .expect("file should be found");
        assert_eq!(found, path);
    }

    #[test]
    fn returns_none_when_no_match() {
        let temp = TempDir::new().expect("create tempdir");

        let found =
            find_case_insensitive_file(temp.path(), "missing.txt").expect("lookup should run");
        assert!(found.is_none());
    }

    #[test]
    fn resolves_case_insensitive_directory_match() {
        let temp = TempDir::new().expect("create tempdir");
        let root = temp.path();
        let path = root.join("OvErRiDe");
        fs::create_dir(&path).expect("create fixture dir");

        let found = find_case_insensitive_directory(root, "override")
            .expect("lookup should succeed")
            .expect("dir should be found");
        assert_eq!(found, path);
    }

    #[test]
    fn directory_lookup_ignores_files_with_matching_name() {
        // A file named "override" must not satisfy a directory lookup.
        let temp = TempDir::new().expect("create tempdir");
        let root = temp.path();
        fs::write(root.join("override"), b"not a directory").expect("write fixture");

        let found = find_case_insensitive_directory(root, "override").expect("lookup should run");
        assert!(found.is_none());
    }

    #[test]
    fn directory_lookup_returns_none_when_no_match() {
        let temp = TempDir::new().expect("create tempdir");

        let found =
            find_case_insensitive_directory(temp.path(), "missing").expect("lookup should run");
        assert!(found.is_none());
    }
}
