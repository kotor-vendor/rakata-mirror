//! Filesystem helpers shared across KotOR crates.
//!
//! This module provides deterministic case-insensitive file-name lookup
//! utilities for cross-platform behavior.

use std::io;
use std::path::{Path, PathBuf};

use crate::ascii::cmp_ascii_case_insensitive;

/// Finds one file in `directory` with ASCII case-insensitive name matching.
///
/// When multiple entries differ only by case, this function returns a
/// deterministic winner by sorting candidates on:
/// 1. lowercase filename
/// 2. original filename bytes
///
/// # Errors
///
/// Propagates the [`io::Error`] from reading `directory` or one of its
/// entries. A directory that exists and holds no match is `Ok(None)`.
pub fn find_case_insensitive_file(
    directory: &Path,
    expected_file_name: &str,
) -> io::Result<Option<PathBuf>> {
    let mut matches = Vec::new();
    let entries = std::fs::read_dir(directory)?;
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.eq_ignore_ascii_case(expected_file_name) {
            matches.push(path);
        }
    }

    if matches.is_empty() {
        return Ok(None);
    }

    matches.sort_by(|a, b| {
        let a_name = a
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let b_name = b
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        cmp_ascii_case_insensitive(a_name, b_name).then(a_name.cmp(b_name))
    });

    Ok(matches.into_iter().next())
}

/// Finds one subdirectory in `directory` with ASCII case-insensitive
/// name matching.
///
/// Same deterministic tie-break as [`find_case_insensitive_file`].
/// Used for resolving canonical install paths like `Override/`,
/// `modules/`, and `lips/` that mods or platform copies frequently
/// case-fold differently.
///
/// # Errors
///
/// Propagates the [`io::Error`] from reading `directory` or one of its
/// entries. A directory that exists and holds no match is `Ok(None)`.
pub fn find_case_insensitive_directory(
    directory: &Path,
    expected_name: &str,
) -> io::Result<Option<PathBuf>> {
    let mut matches = Vec::new();
    let entries = std::fs::read_dir(directory)?;
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.eq_ignore_ascii_case(expected_name) {
            matches.push(path);
        }
    }

    if matches.is_empty() {
        return Ok(None);
    }

    matches.sort_by(|a, b| {
        let a_name = a
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let b_name = b
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        cmp_ascii_case_insensitive(a_name, b_name).then(a_name.cmp(b_name))
    });

    Ok(matches.into_iter().next())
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
