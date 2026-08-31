//! Loose-file resource primitives.
//!
//! This module provides a minimal typed wrapper around one on-disk resource
//! file (`*.utc`, `*.tga`, etc.) without any archive/container semantics.
//!
//! ## Scope
//! - Canonical path + identifier extraction.
//! - Byte loading for downstream format parsing.
//! - No installation discovery or search-order logic.

use std::fs;
use std::path::{Path, PathBuf};

use thiserror::Error;

use rakata_core::ResourceIdentifier;

/// One loose resource file on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceFile {
    path: PathBuf,
    identifier: ResourceIdentifier,
}

impl ResourceFile {
    /// Creates a resource-file wrapper from an existing path.
    ///
    /// Reads no bytes. The identifier comes off the filename, so a path whose
    /// extension names no resource type still opens.
    ///
    /// # Errors
    ///
    /// [`FileResourceError::Io`] when the path cannot be stat'd, and
    /// [`FileResourceError::NotAFile`] for a directory or a symlink to one.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, FileResourceError> {
        let path = path.as_ref();
        let metadata = fs::metadata(path).map_err(|source| FileResourceError::io(path, source))?;
        if !metadata.is_file() {
            return Err(FileResourceError::NotAFile {
                path: path.to_path_buf(),
            });
        }
        Ok(Self {
            path: path.to_path_buf(),
            identifier: ResourceIdentifier::from_path(path),
        })
    }

    /// Returns the filesystem path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Returns the canonical `(resname, restype)` identifier.
    pub fn identifier(&self) -> &ResourceIdentifier {
        &self.identifier
    }

    /// Returns the file contents.
    ///
    /// # Errors
    ///
    /// [`FileResourceError::Io`] when the read fails. The file was there when
    /// [`Self::open`] ran and may not be now.
    pub fn read_bytes(&self) -> Result<Vec<u8>, FileResourceError> {
        fs::read(&self.path).map_err(|source| FileResourceError::io(&self.path, source))
    }
}

/// Reads one resource file and returns identifier + payload bytes.
///
/// # Errors
///
/// Whatever [`ResourceFile::open`] and [`ResourceFile::read_bytes`] report:
/// [`FileResourceError::NotAFile`] for a directory, and
/// [`FileResourceError::Io`] for anything the filesystem refuses.
pub fn read_resource_file(path: impl AsRef<Path>) -> Result<ResourceFileData, FileResourceError> {
    let file = ResourceFile::open(path)?;
    let data = file.read_bytes()?;
    Ok(ResourceFileData {
        path: file.path,
        identifier: file.identifier,
        data,
    })
}

/// Loaded loose resource-file payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceFileData {
    /// Filesystem path.
    pub path: PathBuf,
    /// Canonical `(resname, restype)` identifier.
    pub identifier: ResourceIdentifier,
    /// Raw file bytes.
    pub data: Vec<u8>,
}

/// Errors produced by loose-file primitives.
#[derive(Debug, Error)]
pub enum FileResourceError {
    /// I/O failure while reading metadata or file bytes.
    #[error("I/O failure for `{path}`: {source}")]
    Io {
        /// Path being accessed.
        path: PathBuf,
        /// Underlying OS error.
        #[source]
        source: std::io::Error,
    },
    /// Path exists but is not a regular file.
    #[error("path is not a regular file: `{path}`")]
    NotAFile {
        /// Non-file path.
        path: PathBuf,
    },
}

impl FileResourceError {
    fn io(path: &Path, source: std::io::Error) -> Self {
        Self::Io {
            path: path.to_path_buf(),
            source,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use tempfile::TempDir;

    #[test]
    fn reads_loose_resource_file() {
        let temp = TempDir::new().expect("create tempdir");
        let path = temp.path().join("p_bastila.utc");
        fs::write(&path, b"abc").expect("write fixture");

        let file = ResourceFile::open(&path).expect("open file");
        assert_eq!(file.identifier().resname(), "p_bastila");
        assert_eq!(file.identifier().to_string(), "p_bastila.utc");
        assert_eq!(file.read_bytes().expect("read bytes"), b"abc");
    }

    #[test]
    fn read_resource_file_returns_data_and_identifier() {
        let temp = TempDir::new().expect("create tempdir");
        let path = temp.path().join("dialog.tlk");
        fs::write(&path, b"tlk").expect("write fixture");

        let loaded = read_resource_file(&path).expect("read resource file");
        assert_eq!(loaded.identifier.resname(), "dialog");
        assert_eq!(loaded.data, b"tlk");
    }
}
