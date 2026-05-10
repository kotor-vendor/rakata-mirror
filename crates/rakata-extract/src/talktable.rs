//! Talktable (`dialog.tlk`) primitives.
//!
//! This module provides a lightweight read-only wrapper around parsed TLK data
//! for string/sound lookup by `StrRef`.

use std::fs;
use std::path::{Path, PathBuf};

use thiserror::Error;

use rakata_core::{LanguageId, ResRef, StrRef};
use rakata_formats::{read_tlk_from_bytes, Tlk, TlkBinaryError, TlkEntry};

/// Read-only TLK lookup wrapper.
#[derive(Debug, Clone, PartialEq)]
pub struct TalkTable {
    path: Option<PathBuf>,
    tlk: Tlk,
}

impl TalkTable {
    /// Reads a talktable from in-memory bytes.
    pub fn read_from_bytes(bytes: &[u8]) -> Result<Self, TalkTableError> {
        Ok(Self {
            path: None,
            tlk: read_tlk_from_bytes(bytes)?,
        })
    }

    /// Reads a talktable from disk.
    pub fn read_from_file(path: impl AsRef<Path>) -> Result<Self, TalkTableError> {
        let path = path.as_ref();
        let bytes = fs::read(path).map_err(|source| TalkTableError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let mut table = Self::read_from_bytes(&bytes)?;
        table.path = Some(path.to_path_buf());
        Ok(table)
    }

    /// Returns the source path when loaded from disk.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Returns the parsed TLK value.
    pub fn tlk(&self) -> &Tlk {
        &self.tlk
    }

    /// Returns the talktable language identifier.
    pub fn language_id(&self) -> LanguageId {
        self.tlk.language_id
    }

    /// Returns the number of entries in the table.
    pub fn len(&self) -> usize {
        self.tlk.entries.len()
    }

    /// Returns `true` when the table has no entries.
    pub fn is_empty(&self) -> bool {
        self.tlk.entries.is_empty()
    }

    /// Returns one TLK entry by `StrRef`.
    pub fn entry(&self, strref: StrRef) -> Option<&TlkEntry> {
        let index = usize::try_from(strref.index()?).ok()?;
        self.tlk.entries.get(index)
    }

    /// Returns one string by `StrRef`.
    pub fn string(&self, strref: StrRef) -> Option<&str> {
        self.entry(strref).map(|entry| entry.text.as_str())
    }

    /// Returns one voiceover `ResRef` by `StrRef`.
    pub fn sound(&self, strref: StrRef) -> Option<&ResRef> {
        self.entry(strref).map(|entry| &entry.voiceover)
    }
}

/// Errors produced by talktable primitives.
#[derive(Debug, Error)]
pub enum TalkTableError {
    /// I/O failure while reading an on-disk TLK file.
    #[error("I/O failure for `{path}`: {source}")]
    Io {
        /// Path being read.
        path: PathBuf,
        /// Underlying OS error.
        #[source]
        source: std::io::Error,
    },
    /// TLK parse failure.
    #[error(transparent)]
    Tlk(#[from] TlkBinaryError),
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::time::{SystemTime, UNIX_EPOCH};

    use rakata_formats::{write_tlk_to_vec, TlkEntry};

    fn unique_test_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "rakata_extract_talktable_test_{}_{}",
            std::process::id(),
            nanos
        ))
    }

    #[test]
    fn reads_from_bytes_and_resolves_entries() {
        let mut tlk = Tlk::new(LanguageId::from_raw(0));
        tlk.entries.push(TlkEntry::new(
            "hello there",
            ResRef::new("n_gend001").expect("valid resref"),
        ));
        tlk.entries.push(TlkEntry::new("", ResRef::blank()));
        let bytes = write_tlk_to_vec(&tlk).expect("write tlk");

        let table = TalkTable::read_from_bytes(&bytes).expect("read talktable");
        assert_eq!(table.language_id(), LanguageId::from_raw(0));
        assert_eq!(table.len(), 2);
        assert_eq!(table.string(StrRef::from_raw(0)), Some("hello there"));
        assert_eq!(
            table
                .sound(StrRef::from_raw(0))
                .expect("entry has sound")
                .as_bytes(),
            b"n_gend001"
        );
        assert_eq!(table.string(StrRef::from_raw(-1)), None);
        assert_eq!(table.string(StrRef::from_raw(9999)), None);
    }

    #[test]
    fn reads_from_file_and_sets_path() {
        let mut tlk = Tlk::new(LanguageId::from_raw(0));
        tlk.entries.push(TlkEntry::new(
            "text",
            ResRef::new("vo_line").expect("valid resref"),
        ));
        let bytes = write_tlk_to_vec(&tlk).expect("write tlk");

        let root = unique_test_dir();
        fs::create_dir_all(&root).expect("create test dir");
        let path = root.join("dialog.tlk");
        fs::write(&path, bytes).expect("write fixture");

        let table = TalkTable::read_from_file(&path).expect("read talktable");
        assert_eq!(table.path(), Some(path.as_path()));

        fs::remove_dir_all(root).expect("cleanup");
    }
}
