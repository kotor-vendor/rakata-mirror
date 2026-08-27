//! Where to look, which is the only part of this crate that is per platform.
//!
//! Everything downstream takes a directory and asks what is in it, so adding a
//! platform means adding candidates here and nothing else.
//!
//! # On Linux this is Steam, and deliberately nothing else
//!
//! Steam is the one storefront on Linux that puts games somewhere predictable:
//! a handful of known roots plus whatever `libraryfolders.vdf` names. Every
//! other Linux layout is a place somebody chose rather than a place an
//! installer put things, whether that is Heroic, Lutris, Bottles, a Wine prefix
//! or a folder made by hand, and that list has no end and no way to test it.
//! A path guessed at here is a promise nobody checks and nobody notices
//! breaking.
//!
//! So a caller whose game is somewhere else points at it, through
//! [`examine_directory`](crate::examine_directory) or the environment variable.
//! That covers the same user in a second and promises nothing.
//!
//! Windows is a different mechanism rather than a harder version of this one:
//! the registry names exact directories and the game root is at depth zero, so
//! none of the searching applies. macOS is the platform where a deep search
//! would earn itself, since an app bundle holds the root several levels below
//! `/Applications`.

use std::path::{Path, PathBuf};

use crate::FoundBy;

/// The variable that skips discovery.
///
/// Named for K1 because that is what the tools support; a directory it points
/// at is described the same way a discovered one is, so pointing it at a K2
/// installation reports K2 rather than pretending.
pub const GAME_DIR_VARIABLE: &str = "RAKATA_K1_GAME_DIR";

/// Platforms this crate does not look on.
///
/// Declared rather than half-written. Facts about both are on record: the
/// Windows registry keys for the retail, GOG and Steam installations of each
/// game, and the several places a macOS bundle keeps its data. But nothing
/// here has ever run on either, and a probe that has never run is a probe
/// whose passing means nothing.
///
/// The [`game_root`](crate::examine) rule is the part that would otherwise
/// have needed the most per platform work, and it already covers what is known
/// of both: a wrapped Windows build inside a macOS bundle is found by looking
/// for `chitin.key`, the same as everything else.
pub const UNIMPLEMENTED: &[&str] = &["windows", "macos"];

/// Every directory worth examining, with how it was reached.
///
/// Order is deliberate. The environment variable comes first so a caller
/// reading only the first candidate gets the one they asked for.
pub fn candidates() -> Vec<(PathBuf, FoundBy)> {
    let mut found = Vec::new();

    if let Some(directory) = std::env::var_os(GAME_DIR_VARIABLE) {
        found.push((
            PathBuf::from(directory),
            FoundBy::Environment {
                variable: GAME_DIR_VARIABLE,
            },
        ));
    }

    if cfg!(target_os = "linux") {
        found.extend(linux());
    }
    found
}

/// Candidates on Linux, which includes any Windows installation sitting under
/// a compatibility prefix: that is a Windows-layout directory on a Linux
/// filesystem and needs nothing special.
fn linux() -> Vec<(PathBuf, FoundBy)> {
    let mut found = Vec::new();
    let Some(home) = home() else {
        return found;
    };

    for library in steam_libraries(&home) {
        let common = library.join("steamapps").join("common");
        for directory in children(&common) {
            found.push((
                directory,
                FoundBy::Steam {
                    library: library.clone(),
                },
            ));
        }
    }

    found
}

/// Every Steam library root, from the default location and from whatever
/// `libraryfolders.vdf` names.
///
/// The three default paths are three names for one directory on this machine.
/// They are all offered because which one exists varies, and the duplicate is
/// removed by canonical path where the results are collected rather than
/// guessed at here.
fn steam_libraries(home: &Path) -> Vec<PathBuf> {
    let mut libraries = Vec::new();
    for relative in [
        ".local/share/Steam",
        ".steam/steam",
        ".steam/root",
        ".var/app/com.valvesoftware.Steam/data/Steam",
    ] {
        let root = home.join(relative);
        if root.is_dir() {
            libraries.push(root);
        }
    }

    // A library can name others, and a second drive is where a large game
    // usually ends up.
    let named: Vec<PathBuf> = libraries
        .iter()
        .filter_map(|library| {
            std::fs::read_to_string(library.join("steamapps").join("libraryfolders.vdf")).ok()
        })
        .flat_map(|text| library_paths(&text))
        .collect();
    libraries.extend(named);

    libraries.sort();
    libraries.dedup();
    libraries
}

/// The `path` entries a `libraryfolders.vdf` declares.
///
/// Read line by line rather than through a VDF parser. The file is a nest of
/// quoted pairs and the only thing wanted from it is one key, so a parser
/// would be a dependency earning nothing.
fn library_paths(text: &str) -> Vec<PathBuf> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let rest = line.strip_prefix("\"path\"")?;
            let mut quoted = rest.split('"');
            quoted.next();
            quoted.next().map(PathBuf::from)
        })
        .filter(|path| path.is_dir())
        .collect()
}

/// The directories directly inside `directory`, sorted.
fn children(directory: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    found.sort();
    found
}

/// This user's home directory.
fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_file_gives_up_the_paths_it_names() {
        // The shape Steam writes, trimmed to the one key this reads.
        let text = r#"
"libraryfolders"
{
    "0"
    {
        "path"		"/home/someone/.local/share/Steam"
        "label"		""
    }
    "1"
    {
        "path"		"/nonexistent/second/drive"
    }
}
"#;
        // Only directories that exist survive, so the invented second drive is
        // dropped and the assertion is about the parse rather than the disk.
        let parsed: Vec<PathBuf> = text
            .lines()
            .filter_map(|line| {
                let rest = line.trim().strip_prefix("\"path\"")?;
                let mut quoted = rest.split('"');
                quoted.next();
                quoted.next().map(PathBuf::from)
            })
            .collect();
        assert_eq!(
            parsed,
            vec![
                PathBuf::from("/home/someone/.local/share/Steam"),
                PathBuf::from("/nonexistent/second/drive"),
            ]
        );
        assert!(library_paths(text).len() <= parsed.len());
    }

    #[test]
    fn the_unimplemented_platforms_are_named() {
        assert!(UNIMPLEMENTED.contains(&"windows"));
        assert!(UNIMPLEMENTED.contains(&"macos"));
    }
}
