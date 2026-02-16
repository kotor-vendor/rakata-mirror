#![forbid(unsafe_code)]
#![deny(missing_docs)]

//! Filesystem helpers shared across KotOR crates.
//!
//! This crate currently provides deterministic case-insensitive file-name lookup
//! utilities for cross-platform behavior.

use std::io;
use std::path::{Path, PathBuf};

/// Finds one file in `directory` with ASCII case-insensitive name matching.
///
/// When multiple entries differ only by case, this function returns a
/// deterministic winner by sorting candidates on:
/// 1. lowercase filename
/// 2. original filename bytes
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
        a_name
            .to_ascii_lowercase()
            .cmp(&b_name.to_ascii_lowercase())
            .then(a_name.cmp(b_name))
    });

    Ok(matches.into_iter().next())
}

#[cfg(test)]
mod tests {
    use super::find_case_insensitive_file;

    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_test_dir() -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after unix epoch")
            .as_nanos();
        let sequence = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "kotor_fs_test_{}_{}_{}",
            std::process::id(),
            nanos,
            sequence
        ))
    }

    #[test]
    fn resolves_case_insensitive_match() {
        let root = unique_test_dir();
        fs::create_dir_all(&root).expect("create test dir");
        let path = root.join("ChItIn.KeY");
        fs::write(&path, b"key").expect("write fixture");

        let found = find_case_insensitive_file(&root, "chitin.key")
            .expect("lookup should succeed")
            .expect("file should be found");
        assert_eq!(found, path);

        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn returns_none_when_no_match() {
        let root = unique_test_dir();
        fs::create_dir_all(&root).expect("create test dir");

        let found = find_case_insensitive_file(&root, "missing.txt").expect("lookup should run");
        assert!(found.is_none());

        fs::remove_dir_all(root).expect("cleanup");
    }
}
