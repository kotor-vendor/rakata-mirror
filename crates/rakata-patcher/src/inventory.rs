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
//! An ASCII-folded stem and extension, and nothing else: no resource-type
//! lookup and no length rule. Two files answering one key are the same file to
//! a case-insensitive filesystem, which is exactly the population this tool
//! exists to find.
//!
//! [`ResourceIdentifier`](rakata_core::ResourceIdentifier) is the workspace's
//! key for the resolving case and cannot serve here. It maps the extension
//! through [`ResourceType`](rakata_core::ResourceType), and an extension with
//! no row becomes `Invalid`, whose canonical form drops the extension entirely:
//! `notes.txt`, `notes.doc` and `notes` are one identifier under it. Installing
//! by that key would overwrite one with another.
//!
//! # A key is a name, and a collision is a key
//!
//! One key can name any number of files. So a count of collisions counts keys,
//! and the files involved are the larger number: a report saying either without
//! the unit is read as the other.
//!
//! # The top level only, and this is the override side
//!
//! The engine reads no deeper in an override, so a subdirectory there holds
//! files nothing will load. One is reported as its own thing rather than walked
//! into.
//!
//! A mod's payload is the opposite case: most ship subdirectories, and
//! flattening them into the override is the point, so that walk recurses. The
//! two are close enough to look interchangeable and are not, so the source side
//! wants its own walk rather than a flag on this one.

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
            // ASCII folding, matching the engine's. Unicode lowering merges
            // names the engine keeps apart, and the Kelvin sign is the case: it
            // lowers to an ASCII `k`, so `K.2da` and `k.2da` would answer to one
            // key and report a collision that is not one. On an internal
            // collision that blocks an install.
            //
            // A dotfile like `.gitignore` is all stem and no extension, which
            // is what `Path` already answers and what the engine sees too.
            stem: path.file_stem()?.to_str()?.to_ascii_lowercase(),
            extension: path
                .extension()
                .and_then(|extension| extension.to_str())
                .map(str::to_ascii_lowercase),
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

/// Whether the files under one key are copies of each other.
///
/// Two findings with different remedies, so a report keeps them apart. A key
/// whose files differ is a mod that did not land: two versions of one resource
/// are installed and the engine takes whichever the directory walk reaches
/// first. A key whose files agree costs nothing today.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    /// Every spelling holds the same bytes.
    Same,
    /// At least two hold different bytes.
    Different,
}

impl Collision {
    /// Whether the files under this key hold the same bytes.
    ///
    /// Sizes first, and bytes only across files whose sizes match. Across a
    /// measured override every differing key was settled on size alone, so the
    /// read is the uncommon path rather than the usual one.
    ///
    /// Separate from the walk, and reads only the files that already collided
    /// by name. Inside the walk this would be an I/O cost over the whole
    /// directory that a caller could not see, bound or defer.
    ///
    /// # Errors
    ///
    /// [`InventoryError::Io`] naming the file that would not be read or
    /// measured. Not folded into an answer: a key nobody could compare is a
    /// third thing, and reporting it as either of the two would be a guess.
    pub fn content(&self) -> Result<Content, InventoryError> {
        let mut sizes = Vec::with_capacity(self.paths.len());
        for path in &self.paths {
            let metadata = std::fs::metadata(path).map_err(|source| InventoryError::Io {
                path: path.clone(),
                source,
            })?;
            sizes.push(metadata.len());
        }
        if sizes.windows(2).any(|pair| pair[0] != pair[1]) {
            return Ok(Content::Different);
        }

        let Some((first, rest)) = self.paths.split_first() else {
            return Ok(Content::Same);
        };
        for other in rest {
            if !same_bytes(first, other)? {
                return Ok(Content::Different);
            }
        }
        Ok(Content::Same)
    }
}

/// Whether two files hold the same bytes, read in blocks.
///
/// Streamed rather than read whole. An override holds textures running to
/// megabytes and this compares several at once.
fn same_bytes(one: &Path, other: &Path) -> Result<bool, InventoryError> {
    use std::io::Read as _;

    let open = |path: &Path| {
        std::fs::File::open(path)
            .map(std::io::BufReader::new)
            .map_err(|source| InventoryError::Io {
                path: path.to_path_buf(),
                source,
            })
    };
    let read = |reader: &mut std::io::BufReader<std::fs::File>, buffer: &mut [u8], path: &Path| {
        // `read` may stop short of the buffer without being at the end, which
        // would put the two readers at different offsets and compare the wrong
        // bytes against each other.
        let mut filled = 0;
        while filled < buffer.len() {
            let took = reader
                .read(&mut buffer[filled..])
                .map_err(|source| InventoryError::Io {
                    path: path.to_path_buf(),
                    source,
                })?;
            if took == 0 {
                break;
            }
            filled += took;
        }
        Ok::<usize, InventoryError>(filled)
    };

    let mut ours = open(one)?;
    let mut theirs = open(other)?;
    // 64 KiB, which is arbitrary. It wants to be large enough that the syscall
    // is not the cost and small enough to sit on the stack of a walk comparing
    // several files.
    let mut here = vec![0_u8; 64 * 1024];
    let mut there = vec![0_u8; 64 * 1024];
    loop {
        let took = read(&mut ours, &mut here, one)?;
        let got = read(&mut theirs, &mut there, other)?;
        if took != got || here[..took] != there[..got] {
            return Ok(false);
        }
        if took == 0 {
            return Ok(true);
        }
    }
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

    /// Case folds as ASCII, because the engine's does.
    ///
    /// Unicode lowering merges names the engine keeps apart. The Kelvin sign
    /// lowers to an ASCII `k`, so under it `K.2da` and `k.2da` answer to one
    /// key and report a collision that is not one, which on an internal
    /// collision would block an install over nothing.
    #[test]
    fn folding_is_ascii_so_unicode_does_not_invent_a_collision() {
        let kelvin = "\u{212A}.2da";
        assert_eq!(
            kelvin.to_lowercase(),
            "k.2da",
            "the Kelvin sign no longer folds onto ASCII, so this proves nothing"
        );

        let temp = directory_of(&[kelvin, "k.2da"]);
        let inventory = Inventory::of(temp.path()).expect("the directory reads");

        assert!(
            inventory.collisions().is_empty(),
            "two names the engine keeps apart were reported as one: {:?}",
            inventory.collisions()
        );
        let keys: Vec<String> = inventory
            .entries()
            .iter()
            .filter_map(|entry| entry.key.as_ref().map(FileKey::to_string))
            .collect();
        assert_eq!(keys.len(), 2, "{keys:?}");
    }

    /// Two spellings holding the same bytes are told apart from two holding
    /// different ones.
    ///
    /// The remedies differ. A key whose files differ is a mod that did not
    /// land; one whose files agree costs nothing yet.
    #[test]
    fn a_collision_says_whether_its_files_agree() {
        let temp = TempDir::new().expect("tempdir");
        fs::write(temp.path().join("Heads.2da"), b"same").expect("write");
        fs::write(temp.path().join("heads.2da"), b"same").expect("write");
        fs::write(temp.path().join("Appearance.2da"), b"one version").expect("write");
        fs::write(temp.path().join("appearance.2da"), b"another version!").expect("write");

        let collisions = Inventory::of(temp.path())
            .expect("the directory reads")
            .collisions();
        let answers: Vec<(String, Content)> = collisions
            .iter()
            .map(|collision| {
                (
                    collision.key.to_string(),
                    collision.content().expect("both files read"),
                )
            })
            .collect();

        assert_eq!(
            answers,
            vec![
                ("appearance.2da".to_owned(), Content::Different),
                ("heads.2da".to_owned(), Content::Same),
            ]
        );
    }

    /// Files of one size holding different bytes are still different.
    ///
    /// Size settles most of a real override, so the byte comparison is the
    /// path least likely to be exercised and most likely to be wrong.
    #[test]
    fn one_size_is_not_taken_for_one_file() {
        let temp = TempDir::new().expect("tempdir");
        fs::write(temp.path().join("Appearance.2da"), b"aaaaaaaa").expect("write");
        fs::write(temp.path().join("appearance.2da"), b"aaaaaaab").expect("write");

        let collisions = Inventory::of(temp.path())
            .expect("the directory reads")
            .collisions();
        assert_eq!(
            collisions[0].content().expect("both read"),
            Content::Different
        );
    }

    /// And a difference past the first block is found.
    ///
    /// The comparison reads in blocks, so a pair agreeing for the first of them
    /// is what would pass a comparison that stopped early.
    #[test]
    fn a_difference_past_the_first_block_is_found() {
        let temp = TempDir::new().expect("tempdir");
        let mut ours = vec![b'a'; 200 * 1024];
        let mut theirs = ours.clone();
        let last = theirs.len() - 1;
        theirs[last] = b'b';
        fs::write(temp.path().join("Lda_sky0001.tpc"), &ours).expect("write");
        fs::write(temp.path().join("lda_sky0001.tpc"), &theirs).expect("write");
        ours.clear();

        let collisions = Inventory::of(temp.path())
            .expect("the directory reads")
            .collisions();
        assert_eq!(
            collisions[0].content().expect("both read"),
            Content::Different
        );
    }

    /// A file that will not read is reported rather than answered for.
    #[test]
    fn a_file_that_vanished_is_an_error_not_an_answer() {
        let temp = directory_of(&["Appearance.2da", "appearance.2da"]);
        let collisions = Inventory::of(temp.path())
            .expect("the directory reads")
            .collisions();
        fs::remove_file(temp.path().join("appearance.2da")).expect("remove");

        let error = collisions[0]
            .content()
            .expect_err("a file that is not there cannot be compared");
        assert!(
            error.to_string().contains("appearance.2da"),
            "the error does not name the file: {error}"
        );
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
