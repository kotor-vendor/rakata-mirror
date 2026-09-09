//! What is in a directory, and what each file answers to.
//!
//! # Why this is not `OverrideSource`
//!
//! The resolver in `rakata-extract` walks an override too, and skips a file
//! with no extension, one whose extension names no resource type, and one whose
//! stem is not a valid `ResRef`. That is right for something answering "what
//! does this resref resolve to", because the engine will never load any of them.
//!
//! An installer asks a different question. A file it cannot see is one it will
//! not back up, will not report, and cannot uninstall, so this sees everything
//! and records what each file answers to separately from whether it is there.
//!
//! # The key is a name, not a resource
//!
//! Lowercased stem and extension, and nothing else: no resource-type lookup and
//! no length rule. Two files answering one key are the same file to a
//! case-insensitive filesystem, which is exactly the population this tool
//! exists to find, and deciding that on top of a table of known extensions
//! would miss the ones the table has no row for.
//!
//! # The top level only
//!
//! The engine reads no deeper in an override, so a subdirectory there holds
//! files nothing will load. They are reported as their own thing rather than
//! walked into.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What a file answers to, with case folded away.
///
/// Ordered so a report comes out the same way twice.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FileKey {
    /// The name before the final dot, lowercased.
    pub stem: String,
    /// The name after it, lowercased. `None` for a file carrying no dot.
    pub extension: Option<String>,
}

impl FileKey {
    /// The key a file name answers to, or `None` when the name is not UTF-8.
    ///
    /// The one way to fail. Lowercasing bytes this crate cannot interpret would
    /// invent a key, and two names that are different could then collide with
    /// each other under it.
    fn of(name: &std::ffi::OsStr) -> Option<Self> {
        let name = name.to_str()?;
        let path = Path::new(name);
        Some(Self {
            // A dotfile like `.gitignore` is all stem and no extension, which
            // is what `Path` already answers and what the engine sees too.
            stem: path.file_stem()?.to_str()?.to_lowercase(),
            extension: path
                .extension()
                .and_then(|extension| extension.to_str())
                .map(str::to_lowercase),
        })
    }
}

impl std::fmt::Display for FileKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.extension {
            Some(extension) => write!(f, "{}.{extension}", self.stem),
            None => write!(f, "{}", self.stem),
        }
    }
}

/// One thing the walk found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Where it is.
    pub path: PathBuf,
    /// What it answers to, absent when the name is not UTF-8.
    ///
    /// An entry with no key is still an entry. It is a file this tool must back
    /// up and be able to remove, and one it cannot install over or report a
    /// collision for, which are separate facts.
    pub key: Option<FileKey>,
    /// Its size, or `None` for a directory.
    pub bytes: Option<u64>,
    /// Whether it is a directory.
    ///
    /// Kept rather than filtered out: the engine loads nothing from a
    /// subdirectory of an override, so one sitting there is usually a mod
    /// extracted without flattening and is worth saying so.
    pub is_directory: bool,
}

/// Two or more files one case-insensitive name reaches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collision {
    /// The name they share.
    pub key: FileKey,
    /// Where they are, in the order the walk sorted them.
    pub paths: Vec<PathBuf>,
}

/// Everything in one directory, and what each file answers to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Inventory {
    entries: Vec<Entry>,
}

/// A directory that could not be read.
#[derive(Debug, thiserror::Error)]
pub enum InventoryError {
    /// The directory itself, or one of its entries, would not read.
    ///
    /// Not skipped. An inventory missing a file is the defect this type exists
    /// to avoid, so a file that cannot be looked at stops the walk rather than
    /// leaving a gap nothing reports.
    #[error("`{}` could not be read: {source}", .path.display())]
    Io {
        /// What would not read.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
}

impl Inventory {
    /// Everything at the top level of `directory`.
    ///
    /// Sorted by path, so two runs agree and a report diffs against itself.
    ///
    /// # Errors
    ///
    /// [`InventoryError::Io`] when the directory or any entry in it will not
    /// read, naming the path that failed.
    pub fn of(directory: &Path) -> Result<Self, InventoryError> {
        let read = std::fs::read_dir(directory).map_err(|source| InventoryError::Io {
            path: directory.to_path_buf(),
            source,
        })?;

        let mut entries = Vec::new();
        for entry in read {
            let entry = entry.map_err(|source| InventoryError::Io {
                path: directory.to_path_buf(),
                source,
            })?;
            let path = entry.path();
            let metadata = entry.metadata().map_err(|source| InventoryError::Io {
                path: path.clone(),
                source,
            })?;
            let is_directory = metadata.is_dir();
            entries.push(Entry {
                key: FileKey::of(&entry.file_name()),
                bytes: (!is_directory).then_some(metadata.len()),
                is_directory,
                path,
            });
        }
        entries.sort_by(|one, other| one.path.cmp(&other.path));
        Ok(Self { entries })
    }

    /// Everything found, in path order.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The files whose names differ only by case.
    ///
    /// Reported and never resolved. Which of two spellings the engine loads is
    /// down to the order a directory walk hands them back, so a tool picking
    /// one would be guessing at the very thing the user needs told.
    ///
    /// Directories take part. Two of those differing only by case are the same
    /// hazard one level up, and an installer flattening into the override would
    /// merge them.
    pub fn collisions(&self) -> Vec<Collision> {
        let mut by_key: BTreeMap<&FileKey, Vec<PathBuf>> = BTreeMap::new();
        for entry in &self.entries {
            if let Some(key) = &entry.key {
                by_key.entry(key).or_default().push(entry.path.clone());
            }
        }
        by_key
            .into_iter()
            .filter(|(_, paths)| paths.len() > 1)
            .map(|(key, paths)| Collision {
                key: key.clone(),
                paths,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;

    use tempfile::TempDir;

    /// A directory holding each named file, with the name as its content so a
    /// test can tell two apart.
    fn directory_of(names: &[&str]) -> TempDir {
        let temp = TempDir::new().expect("tempdir");
        for name in names {
            fs::write(temp.path().join(name), name.as_bytes()).expect("write");
        }
        temp
    }

    /// Every file is seen, including the three a resolver skips.
    ///
    /// The whole reason this is not `OverrideSource`. Those three are skipped
    /// there because the engine will never load them, which is right for
    /// something resolving a resref and wrong here: a file nothing recorded is
    /// one no backup holds and no uninstall removes.
    #[test]
    fn the_walk_sees_the_files_a_resolver_would_skip() {
        let temp = directory_of(&[
            // No extension at all.
            "readme",
            // An extension no resource type claims.
            "notes.txt",
            // A stem past the sixteen bytes a resref allows.
            "a_very_long_file_name_indeed.2da",
            // Ordinary, for contrast.
            "appearance.2da",
        ]);

        let inventory = Inventory::of(temp.path()).expect("the directory reads");
        let seen: Vec<String> = inventory
            .entries()
            .iter()
            .filter_map(|entry| entry.key.as_ref().map(FileKey::to_string))
            .collect();
        assert_eq!(
            seen,
            vec![
                "a_very_long_file_name_indeed.2da",
                "appearance.2da",
                "notes.txt",
                "readme",
            ]
        );
    }

    /// A key folds case and keeps the two halves apart.
    #[test]
    fn a_key_is_the_lowercased_stem_and_extension() {
        let temp = directory_of(&["Appearance.2DA"]);
        let inventory = Inventory::of(temp.path()).expect("the directory reads");
        let key = inventory.entries()[0].key.clone().expect("a UTF-8 name");

        assert_eq!(key.stem, "appearance");
        assert_eq!(key.extension.as_deref(), Some("2da"));
        assert_eq!(key.to_string(), "appearance.2da");
    }

    /// A dotfile is all stem, which is what the engine sees too.
    #[test]
    fn a_leading_dot_is_part_of_the_stem() {
        let temp = directory_of(&[".gitignore"]);
        let inventory = Inventory::of(temp.path()).expect("the directory reads");
        let key = inventory.entries()[0].key.clone().expect("a UTF-8 name");

        assert_eq!(key.stem, ".gitignore");
        assert_eq!(key.extension, None);
    }

    /// Two spellings of one name are reported together.
    ///
    /// The population this exists to find. Both files are really there, the
    /// engine loads whichever the directory walk reaches first, and no prompt
    /// ever told anyone the second mod did not land on the first.
    #[test]
    fn two_files_differing_only_by_case_are_one_collision() {
        let temp = directory_of(&["Appearance.2da", "appearance.2da", "heads.2da"]);

        let collisions = Inventory::of(temp.path())
            .expect("the directory reads")
            .collisions();

        assert_eq!(collisions.len(), 1, "{collisions:?}");
        assert_eq!(collisions[0].key.to_string(), "appearance.2da");
        assert_eq!(
            collisions[0]
                .paths
                .iter()
                .filter_map(|path| path.file_name())
                .filter_map(|name| name.to_str())
                .collect::<Vec<_>>(),
            vec!["Appearance.2da", "appearance.2da"],
            "a collision does not name both spellings"
        );
    }

    /// The extension counts, so two stems that match and extensions that do not
    /// are two files.
    #[test]
    fn one_stem_under_two_extensions_is_not_a_collision() {
        let temp = directory_of(&["k_hen_dialog.ncs", "k_hen_dialog.nss"]);
        assert!(Inventory::of(temp.path())
            .expect("the directory reads")
            .collisions()
            .is_empty());
    }

    /// A directory in an override is recorded rather than walked into.
    ///
    /// The engine loads nothing from one, so a mod extracted without
    /// flattening leaves its files invisible to the game. Recording it is how
    /// the tool can say so.
    #[test]
    fn a_subdirectory_is_an_entry_and_is_not_descended_into() {
        let temp = TempDir::new().expect("tempdir");
        let inside = temp.path().join("Some Mod");
        fs::create_dir(&inside).expect("create");
        fs::write(inside.join("appearance.2da"), b"hidden").expect("write");
        fs::write(temp.path().join("heads.2da"), b"visible").expect("write");

        let inventory = Inventory::of(temp.path()).expect("the directory reads");
        let entries = inventory.entries();

        assert_eq!(entries.len(), 2, "{entries:?}");
        let folder = entries
            .iter()
            .find(|entry| entry.is_directory)
            .expect("the subdirectory is an entry");
        assert_eq!(folder.bytes, None, "a directory reported a size");
        assert!(
            !entries
                .iter()
                .any(|entry| entry.path.ends_with("Some Mod/appearance.2da")),
            "the walk descended into a subdirectory"
        );
    }

    /// An empty directory is an inventory of nothing, not a failure.
    #[test]
    fn an_empty_directory_reads_as_empty() {
        let temp = TempDir::new().expect("tempdir");
        let inventory = Inventory::of(temp.path()).expect("the directory reads");
        assert!(inventory.entries().is_empty());
        assert!(inventory.collisions().is_empty());
    }

    /// A directory that is not there says which one.
    #[test]
    fn a_missing_directory_names_itself() {
        let temp = TempDir::new().expect("tempdir");
        let missing = temp.path().join("Override");
        let error = Inventory::of(&missing).expect_err("there is nothing there");
        assert!(
            error.to_string().contains("Override"),
            "the error does not name the directory: {error}"
        );
    }
}
