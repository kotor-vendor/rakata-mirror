//! KEY/BIF extraction primitives.
//!
//! This module binds one parsed KEY index to a filesystem base path and
//! provides convenience lookup helpers that load BIF payload bytes.

use std::fs;
use std::path::{Path, PathBuf};

use thiserror::Error;

use kotor_core::ResRef;
use kotor_formats::{
    read_bif_from_bytes, read_key_from_bytes, Bif, BifBinaryError, Key, KeyBinaryError,
    KeyResourceEntry,
};
use kotor_resource::ResourceTypeCode;

/// Read-only KEY/BIF lookup wrapper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyFile {
    key_path: PathBuf,
    bif_base_path: PathBuf,
    key: Key,
}

impl KeyFile {
    /// Reads a KEY file and binds BIF lookups to the KEY parent directory.
    pub fn read_from_file(key_path: impl AsRef<Path>) -> Result<Self, KeyFileError> {
        let key_path = key_path.as_ref();
        let bif_base_path = key_path
            .parent()
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        Self::read_from_file_with_base(key_path, bif_base_path)
    }

    /// Reads a KEY file and binds BIF lookups to an explicit base directory.
    pub fn read_from_file_with_base(
        key_path: impl AsRef<Path>,
        bif_base_path: impl AsRef<Path>,
    ) -> Result<Self, KeyFileError> {
        let key_path = key_path.as_ref();
        let bif_base_path = bif_base_path.as_ref();
        let bytes = fs::read(key_path).map_err(|source| KeyFileError::Io {
            path: key_path.to_path_buf(),
            source,
        })?;
        Ok(Self {
            key_path: key_path.to_path_buf(),
            bif_base_path: bif_base_path.to_path_buf(),
            key: read_key_from_bytes(&bytes)?,
        })
    }

    /// Returns the KEY path.
    pub fn key_path(&self) -> &Path {
        &self.key_path
    }

    /// Returns the BIF base path used for KEY filename resolution.
    pub fn bif_base_path(&self) -> &Path {
        &self.bif_base_path
    }

    /// Returns the parsed KEY value.
    pub fn key(&self) -> &Key {
        &self.key
    }

    /// Returns the first matching KEY entry for `(resref, type)`.
    pub fn resource_entry(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Option<&KeyResourceEntry> {
        self.key.resource_with_type(resref.as_str(), resource_type)
    }

    /// Resolves one BIF path by KEY BIF index.
    pub fn bif_path_by_index(&self, bif_index: u32) -> Option<PathBuf> {
        let index = usize::try_from(bif_index).ok()?;
        let filename = self.key.bif_entries.get(index)?.filename.as_str();
        Some(self.bif_base_path.join(parse_key_relative_path(filename)))
    }

    /// Reads one BIF archive by KEY BIF index.
    pub fn read_bif_by_index(&self, bif_index: u32) -> Result<Bif, KeyFileError> {
        let path = self
            .bif_path_by_index(bif_index)
            .ok_or(KeyFileError::MissingBifIndex { bif_index })?;
        let bytes = fs::read(&path).map_err(|source| KeyFileError::Io {
            path: path.clone(),
            source,
        })?;
        read_bif_from_bytes(&bytes).map_err(KeyFileError::from)
    }

    /// Resolves one payload by `(resref, type)`.
    ///
    /// Returns `Ok(None)` when the KEY has no matching entry.
    pub fn resource(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Result<Option<Vec<u8>>, KeyFileError> {
        let Some(entry) = self.resource_entry(resref, resource_type) else {
            return Ok(None);
        };

        let bif_index = entry.resource_id.bif_index();
        let bif = self.read_bif_by_index(bif_index)?;
        let Some(data) = bif.resource_by_id(entry.resource_id) else {
            return Err(KeyFileError::MissingBifResource {
                bif_index,
                resource_id: entry.resource_id.raw(),
            });
        };
        Ok(Some(data.to_vec()))
    }
}

fn parse_key_relative_path(filename: &str) -> PathBuf {
    let mut path = PathBuf::new();
    for component in filename.split(['\\', '/']) {
        if !component.is_empty() {
            path.push(component);
        }
    }
    path
}

/// Errors produced by KEY/BIF primitives.
#[derive(Debug, Error)]
pub enum KeyFileError {
    /// I/O failure while reading KEY/BIF files.
    #[error("I/O failure for `{path}`: {source}")]
    Io {
        /// Path being read.
        path: PathBuf,
        /// Underlying OS error.
        #[source]
        source: std::io::Error,
    },
    /// KEY parse failure.
    #[error(transparent)]
    Key(#[from] KeyBinaryError),
    /// BIF parse failure.
    #[error(transparent)]
    Bif(#[from] BifBinaryError),
    /// KEY entry references a BIF index not present in the BIF table.
    #[error("KEY entry references missing BIF index {bif_index}")]
    MissingBifIndex {
        /// BIF index.
        bif_index: u32,
    },
    /// KEY entry exists but referenced BIF does not contain the expected resource.
    #[error("BIF index {bif_index} missing KEY resource id {resource_id:#x}")]
    MissingBifResource {
        /// BIF index from KEY `resource_id`.
        bif_index: u32,
        /// Packed KEY resource ID.
        resource_id: u32,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::time::{SystemTime, UNIX_EPOCH};

    use kotor_formats::{write_bif_to_vec, write_key_to_vec};
    use kotor_resource::{ResourceId, ResourceType};

    fn unique_test_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "kotor_extract_keyfile_test_{}_{}",
            std::process::id(),
            nanos
        ))
    }

    #[test]
    fn resolves_resource_through_key_and_bif() {
        let resource_id = ResourceId::from_parts(0, 0).expect("valid resource id");
        let resource_type = ResourceTypeCode::from(ResourceType::Utc);

        let mut bif = Bif::new();
        bif.push_resource_with_type(resource_id, resource_type, b"npc".to_vec());
        let bif_bytes = write_bif_to_vec(&bif).expect("write bif");

        let mut key = Key::new();
        key.push_bif_entry("data\\templates.bif", bif_bytes.len() as u32, 0);
        key.push_resource_with_type("p_bastila", resource_type, resource_id);
        let key_bytes = write_key_to_vec(&key).expect("write key");

        let root = unique_test_dir();
        let data_dir = root.join("data");
        fs::create_dir_all(&data_dir).expect("create data dir");
        let bif_path = data_dir.join("templates.bif");
        let key_path = root.join("chitin.key");
        fs::write(&bif_path, bif_bytes).expect("write bif");
        fs::write(&key_path, key_bytes).expect("write key");

        let key_file = KeyFile::read_from_file_with_base(&key_path, &root).expect("load keyfile");
        let resref = ResRef::new("p_bastila").expect("valid resref");
        let data = key_file
            .resource(&resref, resource_type)
            .expect("resolve resource")
            .expect("resource exists");
        assert_eq!(data, b"npc");
        assert_eq!(key_file.bif_path_by_index(0), Some(bif_path));

        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn missing_resource_returns_none() {
        let resource_type = ResourceTypeCode::from(ResourceType::Utc);
        let mut key = Key::new();
        key.push_bif_entry("data\\templates.bif", 0, 0);
        let key_bytes = write_key_to_vec(&key).expect("write key");

        let root = unique_test_dir();
        fs::create_dir_all(&root).expect("create root");
        let key_path = root.join("chitin.key");
        fs::write(&key_path, key_bytes).expect("write key");

        let key_file = KeyFile::read_from_file_with_base(&key_path, &root).expect("load keyfile");
        let resref = ResRef::new("missing").expect("valid resref");
        let resolved = key_file
            .resource(&resref, resource_type)
            .expect("lookup should succeed");
        assert_eq!(resolved, None);

        fs::remove_dir_all(root).expect("cleanup");
    }
}
