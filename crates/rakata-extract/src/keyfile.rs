//! KEY/BIF extraction primitives.
//!
//! This module binds one parsed KEY index to a filesystem base path and
//! provides convenience lookup helpers that load BIF payload bytes.

use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use thiserror::Error;

use rakata_core::{ResRef, ResourceId, ResourceTypeCode};
use rakata_formats::{
    read_bif_from_bytes, read_key_from_bytes, Bif, BifBinaryError, Key, KeyBinaryError,
    KeyResourceEntry,
};

use crate::util::cmp_ascii_case_insensitive;

/// Read-only KEY/BIF lookup wrapper.
#[derive(Debug, Clone)]
pub struct KeyFile {
    key_path: PathBuf,
    bif_base_path: PathBuf,
    bif_path_index: BifPathIndex,
    key: Key,
    /// O(1) lookup index: `(lowercase_resref, type) -> Vec index`.
    ///
    /// Keeps the first entry for each key, matching the engine's first-match
    /// semantics for duplicate KEY entries.
    resource_index: HashMap<(ResRef, ResourceTypeCode), usize>,
}

impl KeyFile {
    /// Reads a KEY file and binds BIF lookups to the KEY parent directory.
    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(level = "debug", skip(key_path))
    )]
    pub fn read_from_file(key_path: impl AsRef<Path>) -> Result<Self, KeyFileError> {
        let key_path = key_path.as_ref();
        let bif_base_path = key_path
            .parent()
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        Self::read_from_file_with_base(key_path, bif_base_path)
    }

    /// Reads a KEY file and binds BIF lookups to an explicit base directory.
    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(level = "debug", skip(key_path, bif_base_path))
    )]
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
        let key = read_key_from_bytes(&bytes)?;
        let resource_index = build_key_resource_index(&key);
        Ok(Self {
            key_path: key_path.to_path_buf(),
            bif_base_path: bif_base_path.to_path_buf(),
            bif_path_index: BifPathIndex::build(bif_base_path),
            key,
            resource_index,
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
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = resref.as_str(), resource_type = resource_type.raw_id())))]
    pub fn resource_entry(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Option<&KeyResourceEntry> {
        let &index = self.resource_index.get(&(*resref, resource_type))?;
        self.key.resources.get(index)
    }

    /// Resolves one BIF path by KEY BIF index.
    ///
    /// Resolution order:
    /// 1. direct `<base>/<key-relative-path>`
    /// 2. `<base>/data/<key-relative-path>`
    /// 3. case-insensitive indexed relative path match
    /// 4. case-insensitive indexed basename match
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self)))]
    pub fn bif_path_by_index(&self, bif_index: u32) -> Option<PathBuf> {
        let index = usize::try_from(bif_index).ok()?;
        let filename = self.key.bif_entries.get(index)?.filename.as_str();
        self.resolve_bif_path(filename)
    }

    fn resolve_bif_path(&self, key_filename: &str) -> Option<PathBuf> {
        let normalized = normalize_key_bif_name(key_filename);
        if normalized.is_empty() {
            return None;
        }

        let relative = parse_key_relative_path(&normalized);
        let direct = self.bif_base_path.join(&relative);
        if direct.exists() {
            return Some(direct);
        }

        let direct_data = self.bif_base_path.join("data").join(&relative);
        if direct_data.exists() {
            return Some(direct_data);
        }

        let relative_key = normalized.to_ascii_lowercase();
        if let Some(path) = self.bif_path_index.by_relposix.get(&relative_key) {
            if path.exists() {
                return Some(path.clone());
            }
        }

        let basename = Path::new(&normalized)
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_ascii_lowercase)?;
        self.bif_path_index
            .by_basename
            .get(&basename)
            .filter(|path| path.exists())
            .cloned()
    }

    /// Reads one BIF archive by KEY BIF index.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self)))]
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
    ///
    /// This uses seek-based I/O to read only the requested resource from the
    /// BIF file, avoiding loading the entire (often hundreds of MB) BIF into
    /// memory.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = resref.as_str(), resource_type = resource_type.raw_id())))]
    pub fn resource(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Result<Option<Vec<u8>>, KeyFileError> {
        let Some(entry) = self.resource_entry(resref, resource_type) else {
            return Ok(None);
        };

        let bif_index = entry.resource_id.bif_index();
        let data = self.read_resource_by_seek(bif_index, entry.resource_id)?;
        Ok(Some(data))
    }

    /// Reads a single resource from a BIF file using seek-based I/O.
    ///
    /// Instead of loading the entire BIF into memory, this reads only the BIF
    /// variable table header (a few KB) and then seeks directly to the
    /// requested resource's data. This is dramatically more memory-efficient
    /// for large BIF files.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resource_id = resource_id.raw())))]
    pub fn read_resource_by_seek(
        &self,
        bif_index: u32,
        resource_id: ResourceId,
    ) -> Result<Vec<u8>, KeyFileError> {
        let path = self
            .bif_path_by_index(bif_index)
            .ok_or(KeyFileError::MissingBifIndex { bif_index })?;

        let mut file = fs::File::open(&path).map_err(|source| KeyFileError::Io {
            path: path.clone(),
            source,
        })?;

        // Read BIF header: signature (8) + var_count (4) + fixed_count (4) + var_table_offset (4)
        let mut header = [0u8; 20];
        file.read_exact(&mut header)
            .map_err(|source| KeyFileError::Io {
                path: path.clone(),
                source,
            })?;

        if &header[0..4] != b"BIFF" {
            let mut signature = [0u8; 4];
            signature.copy_from_slice(&header[0..4]);
            return Err(KeyFileError::BifSignatureMismatch {
                path: path.clone(),
                signature,
            });
        }

        let var_count =
            u32::from_le_bytes(header[8..12].try_into().expect("4-byte slice is [u8; 4]"));
        let var_table_offset =
            u32::from_le_bytes(header[16..20].try_into().expect("4-byte slice is [u8; 4]"));

        // Seek to variable table and scan for matching resource_id
        file.seek(SeekFrom::Start(u64::from(var_table_offset)))
            .map_err(|source| KeyFileError::Io {
                path: path.clone(),
                source,
            })?;

        let target_id = resource_id.raw();
        let mut entry_buf = [0u8; 16];
        let mut found: Option<(u32, u32)> = None;

        for _ in 0..var_count {
            file.read_exact(&mut entry_buf)
                .map_err(|source| KeyFileError::Io {
                    path: path.clone(),
                    source,
                })?;

            let entry_id = u32::from_le_bytes(
                entry_buf[0..4]
                    .try_into()
                    .expect("4-byte slice of 12-byte buffer"),
            );
            if entry_id == target_id {
                let data_offset = u32::from_le_bytes(
                    entry_buf[4..8]
                        .try_into()
                        .expect("4-byte slice of 12-byte buffer"),
                );
                let data_size = u32::from_le_bytes(
                    entry_buf[8..12]
                        .try_into()
                        .expect("4-byte slice of 12-byte buffer"),
                );
                found = Some((data_offset, data_size));
                break;
            }
        }

        let (data_offset, data_size) = found.ok_or(KeyFileError::MissingBifResource {
            bif_index,
            resource_id: target_id,
        })?;

        // Seek to data and read
        file.seek(SeekFrom::Start(u64::from(data_offset)))
            .map_err(|source| KeyFileError::Io {
                path: path.clone(),
                source,
            })?;

        let data_len =
            usize::try_from(data_size).map_err(|_| KeyFileError::MissingBifResource {
                bif_index,
                resource_id: target_id,
            })?;
        let mut data = vec![0u8; data_len];
        file.read_exact(&mut data)
            .map_err(|source| KeyFileError::Io {
                path: path.clone(),
                source,
            })?;

        Ok(data)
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

fn normalize_key_bif_name(filename: &str) -> String {
    filename
        .replace('\\', "/")
        .trim_start_matches('/')
        .trim_start_matches("./")
        .to_string()
}

/// Builds a `(ResRef, ResourceTypeCode) -> index` HashMap from KEY resources.
///
/// First-match wins when duplicate keys exist, matching the engine's
/// linear-scan semantics.
fn build_key_resource_index(key: &Key) -> HashMap<(ResRef, ResourceTypeCode), usize> {
    let mut index = HashMap::with_capacity(key.resources.len());
    for (i, entry) in key.resources.iter().enumerate() {
        index
            .entry((entry.resref, entry.resource_type))
            .or_insert(i);
    }
    index
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct BifPathIndex {
    by_basename: HashMap<String, PathBuf>,
    by_relposix: HashMap<String, PathBuf>,
}

impl BifPathIndex {
    fn build(base_path: &Path) -> Self {
        let mut files = Vec::new();
        collect_bif_files_recursive(base_path, &mut files);

        files.sort_by(|a, b| {
            let a_rel = a.strip_prefix(base_path).unwrap_or(a).to_string_lossy();
            let b_rel = b.strip_prefix(base_path).unwrap_or(b).to_string_lossy();
            cmp_ascii_case_insensitive(&a_rel, &b_rel).then(a.cmp(b))
        });

        let mut index = Self::default();
        for path in files {
            let Ok(relative) = path.strip_prefix(base_path) else {
                continue;
            };
            let rel_key = relative
                .to_string_lossy()
                .replace('\\', "/")
                .to_ascii_lowercase();
            index
                .by_relposix
                .entry(rel_key)
                .or_insert_with(|| path.clone());

            let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            index
                .by_basename
                .entry(file_name.to_ascii_lowercase())
                .or_insert(path);
        }
        index
    }
}

fn collect_bif_files_recursive(directory: &Path, output: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            collect_bif_files_recursive(&path, output);
            continue;
        }
        if !path.is_file() {
            continue;
        }
        let is_bif = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("bif"));
        if is_bif {
            output.push(path);
        }
    }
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
    /// BIF file has an invalid signature (expected `BIFF`).
    #[error("BIF signature mismatch in `{path}`: expected BIFF, got {signature:?}")]
    BifSignatureMismatch {
        /// Path to the BIF file.
        path: PathBuf,
        /// Actual first four bytes.
        signature: [u8; 4],
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::time::{SystemTime, UNIX_EPOCH};

    use rakata_core::{ResourceId, ResourceType};
    use rakata_formats::{write_bif_to_vec, write_key_to_vec};

    fn unique_test_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "rakata_extract_keyfile_test_{}_{}",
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
        key.push_bif_entry(
            "data\\templates.bif",
            u32::try_from(bif_bytes.len()).expect("test BIF size fits in u32"),
            0,
        );
        key.push_resource_with_type(
            ResRef::new("p_bastila").expect("valid resref"),
            resource_type,
            resource_id,
        );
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

    #[test]
    fn resolves_bif_from_data_directory_when_key_stores_basename() {
        let resource_id = ResourceId::from_parts(0, 0).expect("valid resource id");
        let resource_type = ResourceTypeCode::from(ResourceType::Utc);

        let mut bif = Bif::new();
        bif.push_resource_with_type(resource_id, resource_type, b"npc".to_vec());
        let bif_bytes = write_bif_to_vec(&bif).expect("write bif");

        let mut key = Key::new();
        key.push_bif_entry(
            "templates.bif",
            u32::try_from(bif_bytes.len()).expect("test BIF size fits in u32"),
            0,
        );
        key.push_resource_with_type(
            ResRef::new("p_bastila").expect("valid resref"),
            resource_type,
            resource_id,
        );
        let key_bytes = write_key_to_vec(&key).expect("write key");

        let root = unique_test_dir();
        let data_dir = root.join("data");
        fs::create_dir_all(&data_dir).expect("create data dir");
        let bif_path = data_dir.join("templates.bif");
        let key_path = root.join("chitin.key");
        fs::write(&bif_path, bif_bytes).expect("write bif");
        fs::write(&key_path, key_bytes).expect("write key");

        let key_file = KeyFile::read_from_file_with_base(&key_path, &root).expect("load keyfile");
        assert_eq!(key_file.bif_path_by_index(0), Some(bif_path));

        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn resolves_bif_case_insensitively_from_path_index() {
        let resource_id = ResourceId::from_parts(0, 0).expect("valid resource id");
        let resource_type = ResourceTypeCode::from(ResourceType::Utc);

        let mut bif = Bif::new();
        bif.push_resource_with_type(resource_id, resource_type, b"npc".to_vec());
        let bif_bytes = write_bif_to_vec(&bif).expect("write bif");

        let mut key = Key::new();
        key.push_bif_entry(
            "data\\templates.bif",
            u32::try_from(bif_bytes.len()).expect("test BIF size fits in u32"),
            0,
        );
        key.push_resource_with_type(
            ResRef::new("p_bastila").expect("valid resref"),
            resource_type,
            resource_id,
        );
        let key_bytes = write_key_to_vec(&key).expect("write key");

        let root = unique_test_dir();
        let data_dir = root.join("Data");
        fs::create_dir_all(&data_dir).expect("create data dir");
        let bif_path = data_dir.join("Templates.BIF");
        let key_path = root.join("chitin.key");
        fs::write(&bif_path, bif_bytes).expect("write bif");
        fs::write(&key_path, key_bytes).expect("write key");

        let key_file = KeyFile::read_from_file_with_base(&key_path, &root).expect("load keyfile");
        assert_eq!(key_file.bif_path_by_index(0), Some(bif_path));

        fs::remove_dir_all(root).expect("cleanup");
    }
}
