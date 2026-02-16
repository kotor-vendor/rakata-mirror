//! Internal filesystem case-normalization helpers.

use std::io;
use std::path::{Path, PathBuf};

/// Finds one file in `directory` with ASCII case-insensitive name matching.
///
/// When multiple entries differ only by case, this function returns a
/// deterministic winner by sorting candidates on:
/// 1. lowercase filename
/// 2. original filename bytes
pub(crate) fn find_case_insensitive_file(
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
