//! KEY/BIF extraction primitives.
//!
//! This module binds one parsed KEY index to a filesystem base path and
//! provides convenience lookup helpers that load BIF payload bytes.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use thiserror::Error;

use rakata_core::{ResRef, ResourceId, ResourceTypeCode};
use rakata_formats::bif::BifIndex;
use rakata_formats::{
    read_bif_from_bytes, read_key_from_bytes, Bif, BifBinaryError, Key, KeyBinaryError,
    KeyResourceEntry,
};

use crate::util::cmp_ascii_case_insensitive;

/// Read-only KEY/BIF lookup wrapper.
///
/// Cloning shares the BIF index cache rather than duplicating it: clones
/// describe the same files on disk, so re-parsing their tables per clone
/// would be pure waste.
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
    /// BIF indexes opened on first use, keyed by KEY BIF index.
    ///
    /// One KEY points into a couple of dozen BIFs and a play session touches
    /// the same handful repeatedly, so the entry tables are parsed once and
    /// then shared.
    bif_cache: Arc<Mutex<HashMap<u32, Arc<BifIndex<fs::File>>>>>,
}

impl KeyFile {
    /// Reads a KEY file and binds BIF lookups to the KEY parent directory.
    ///
    /// A `key_path` with no parent binds to the working directory.
    ///
    /// # Errors
    ///
    /// [`KeyFileError::Io`] when the file will not read, and
    /// [`KeyFileError::Key`] when it is not a KEY. The BIFs it names are not
    /// opened here, so one that is missing surfaces at first lookup.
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
    ///
    /// For a layout where the BIFs do not sit beside the key.
    ///
    /// # Errors
    ///
    /// [`KeyFileError::Io`] when the file will not read, and
    /// [`KeyFileError::Key`] when it is not a KEY. `bif_base_path` is not
    /// checked here, so a wrong one surfaces at first lookup.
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
            bif_cache: Arc::new(Mutex::new(HashMap::new())),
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
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = %resref, resource_type = resource_type.raw_id())))]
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
    ///
    /// Loads the whole archive. [`Self::read_resource_by_seek`] is the way to
    /// reach one resource without doing that.
    ///
    /// # Errors
    ///
    /// [`KeyFileError::MissingBifIndex`] when the KEY's BIF table has no such
    /// index or the file it names is not on disk, [`KeyFileError::Io`] when it
    /// is there and will not read, and [`KeyFileError::Bif`] when it reads and
    /// is not a BIF.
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
    ///
    /// # Errors
    ///
    /// Only once the KEY has named an entry, so an error here is a broken
    /// install rather than a miss: [`KeyFileError::MissingBifIndex`] when the
    /// BIF it points at is absent, [`KeyFileError::Io`] when that file will
    /// not read, and [`KeyFileError::Bif`] or
    /// [`KeyFileError::MissingBifResource`] when it reads and does not hold
    /// what the KEY promised.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = %resref, resource_type = resource_type.raw_id())))]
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

    /// Returns the BIF index for `bif_index`, opening it on first use.
    ///
    /// Repeat requests share one parsed table through the cache rather than
    /// re-reading it.
    ///
    /// # Errors
    ///
    /// [`KeyFileError::MissingBifIndex`] when the KEY's BIF table has no such
    /// index or the file it names is not on disk, and [`KeyFileError::Bif`]
    /// when the file is there and its entry table will not open. A failed
    /// open is not cached.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self)))]
    pub fn bif_index(&self, bif_index: u32) -> Result<Arc<BifIndex<fs::File>>, KeyFileError> {
        // A poisoned lock means another thread panicked mid-cache-update. The
        // map is a plain cache of immutable indexes, so a partially-applied
        // insert cannot leave a wrong entry behind: recovering is safe.
        let mut cache = self
            .bif_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(index) = cache.get(&bif_index) {
            return Ok(Arc::clone(index));
        }

        let path = self
            .bif_path_by_index(bif_index)
            .ok_or(KeyFileError::MissingBifIndex { bif_index })?;
        let index = Arc::new(BifIndex::open(&path).map_err(KeyFileError::Bif)?);
        cache.insert(bif_index, Arc::clone(&index));
        Ok(index)
    }

    /// Reads a single resource out of a BIF without loading the archive.
    ///
    /// The BIF's entry table is parsed once and cached, so this costs a hash
    /// lookup plus one seek and read for every request after the first.
    ///
    /// # Errors
    ///
    /// Whatever [`Self::bif_index`] reports, plus [`KeyFileError::Bif`] when
    /// the archive holds no entry for `resource_id` or its payload will not
    /// read at the offset the table gives.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resource_id = resource_id.raw())))]
    pub fn read_resource_by_seek(
        &self,
        bif_index: u32,
        resource_id: ResourceId,
    ) -> Result<Vec<u8>, KeyFileError> {
        let index = self.bif_index(bif_index)?;
        index
            .resolve_by_id(resource_id)
            .map_err(KeyFileError::Bif)?
            .ok_or(KeyFileError::MissingBifResource {
                bif_index,
                resource_id,
            })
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
        /// Typed KEY resource ID.
        resource_id: ResourceId,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_core::{ResourceId, ResourceType};
    use rakata_formats::{write_bif_to_vec, write_key_to_vec};
    use tempfile::TempDir;

    #[test]
    fn resolves_resource_through_key_and_bif() {
        let resource_id = ResourceId::from_parts(0, 0).expect("valid resource id");
        let resource_type = ResourceTypeCode::from(ResourceType::Utc);

        let mut bif = Bif::new();
        bif.push_resource(resource_id, resource_type, b"npc".to_vec());
        let bif_bytes = write_bif_to_vec(&bif).expect("write bif");

        let mut key = Key::new();
        key.push_bif_entry(
            "data\\templates.bif",
            u32::try_from(bif_bytes.len()).expect("test BIF size fits in u32"),
            0,
        );
        key.push_resource(
            ResRef::new("p_bastila").expect("valid resref"),
            resource_type,
            resource_id,
        );
        let key_bytes = write_key_to_vec(&key).expect("write key");

        let temp = TempDir::new().expect("create tempdir");
        let root = temp.path();
        let data_dir = root.join("data");
        fs::create_dir_all(&data_dir).expect("create data dir");
        let bif_path = data_dir.join("templates.bif");
        let key_path = root.join("chitin.key");
        fs::write(&bif_path, bif_bytes).expect("write bif");
        fs::write(&key_path, key_bytes).expect("write key");

        let key_file = KeyFile::read_from_file_with_base(&key_path, root).expect("load keyfile");
        let resref = ResRef::new("p_bastila").expect("valid resref");
        let data = key_file
            .resource(&resref, resource_type)
            .expect("resolve resource")
            .expect("resource exists");
        assert_eq!(data, b"npc");
        assert_eq!(key_file.bif_path_by_index(0), Some(bif_path));
    }

    /// Builds a two-resource KEY/BIF pair in a temp dir and loads it.
    fn two_resource_keyfile(temp: &TempDir) -> (KeyFile, ResourceTypeCode) {
        let resource_type = ResourceTypeCode::from(ResourceType::Utc);
        let first = ResourceId::from_parts(0, 0).expect("valid resource id");
        let second = ResourceId::from_parts(0, 1).expect("valid resource id");

        let mut bif = Bif::new();
        bif.push_resource(first, resource_type, b"alpha".to_vec());
        bif.push_resource(second, resource_type, b"beta".to_vec());
        let bif_bytes = write_bif_to_vec(&bif).expect("write bif");

        let mut key = Key::new();
        key.push_bif_entry(
            "data\\templates.bif",
            u32::try_from(bif_bytes.len()).expect("test BIF size fits in u32"),
            0,
        );
        key.push_resource(
            ResRef::new("first").expect("valid resref"),
            resource_type,
            first,
        );
        key.push_resource(
            ResRef::new("second").expect("valid resref"),
            resource_type,
            second,
        );
        let key_bytes = write_key_to_vec(&key).expect("write key");

        let root = temp.path();
        let data_dir = root.join("data");
        fs::create_dir_all(&data_dir).expect("create data dir");
        fs::write(data_dir.join("templates.bif"), bif_bytes).expect("write bif");
        let key_path = root.join("chitin.key");
        fs::write(&key_path, key_bytes).expect("write key");

        (
            KeyFile::read_from_file_with_base(&key_path, root).expect("load keyfile"),
            resource_type,
        )
    }

    #[test]
    fn a_bif_table_is_parsed_once_and_shared() {
        let temp = TempDir::new().expect("create tempdir");
        let (key_file, _) = two_resource_keyfile(&temp);

        let first = key_file.bif_index(0).expect("open bif");
        let second = key_file.bif_index(0).expect("reuse bif");

        assert!(
            Arc::ptr_eq(&first, &second),
            "the second request must reuse the cached index, not re-parse it"
        );
    }

    #[test]
    fn clones_share_one_bif_cache() {
        let temp = TempDir::new().expect("create tempdir");
        let (key_file, _) = two_resource_keyfile(&temp);

        // Populate through the clone, then read through the original: a clone
        // describes the same files, so re-parsing per clone is waste.
        let clone = key_file.clone();
        let via_clone = clone.bif_index(0).expect("open bif via clone");
        let via_original = key_file.bif_index(0).expect("open bif via original");

        assert!(Arc::ptr_eq(&via_clone, &via_original));
    }

    #[test]
    fn resources_sharing_a_bif_resolve_independently() {
        let temp = TempDir::new().expect("create tempdir");
        let (key_file, resource_type) = two_resource_keyfile(&temp);

        let alpha = key_file
            .resource(&ResRef::new("first").expect("valid resref"), resource_type)
            .expect("resolve first")
            .expect("first exists");
        let beta = key_file
            .resource(&ResRef::new("second").expect("valid resref"), resource_type)
            .expect("resolve second")
            .expect("second exists");

        assert_eq!(alpha, b"alpha");
        assert_eq!(beta, b"beta");
    }

    #[test]
    fn missing_resource_returns_none() {
        let resource_type = ResourceTypeCode::from(ResourceType::Utc);
        let mut key = Key::new();
        key.push_bif_entry("data\\templates.bif", 0, 0);
        let key_bytes = write_key_to_vec(&key).expect("write key");

        let temp = TempDir::new().expect("create tempdir");
        let root = temp.path();
        let key_path = root.join("chitin.key");
        fs::write(&key_path, key_bytes).expect("write key");

        let key_file = KeyFile::read_from_file_with_base(&key_path, root).expect("load keyfile");
        let resref = ResRef::new("missing").expect("valid resref");
        let resolved = key_file
            .resource(&resref, resource_type)
            .expect("lookup should succeed");
        assert_eq!(resolved, None);
    }

    #[test]
    fn resolves_bif_from_data_directory_when_key_stores_basename() {
        let resource_id = ResourceId::from_parts(0, 0).expect("valid resource id");
        let resource_type = ResourceTypeCode::from(ResourceType::Utc);

        let mut bif = Bif::new();
        bif.push_resource(resource_id, resource_type, b"npc".to_vec());
        let bif_bytes = write_bif_to_vec(&bif).expect("write bif");

        let mut key = Key::new();
        key.push_bif_entry(
            "templates.bif",
            u32::try_from(bif_bytes.len()).expect("test BIF size fits in u32"),
            0,
        );
        key.push_resource(
            ResRef::new("p_bastila").expect("valid resref"),
            resource_type,
            resource_id,
        );
        let key_bytes = write_key_to_vec(&key).expect("write key");

        let temp = TempDir::new().expect("create tempdir");
        let root = temp.path();
        let data_dir = root.join("data");
        fs::create_dir_all(&data_dir).expect("create data dir");
        let bif_path = data_dir.join("templates.bif");
        let key_path = root.join("chitin.key");
        fs::write(&bif_path, bif_bytes).expect("write bif");
        fs::write(&key_path, key_bytes).expect("write key");

        let key_file = KeyFile::read_from_file_with_base(&key_path, root).expect("load keyfile");
        assert_eq!(key_file.bif_path_by_index(0), Some(bif_path));
    }

    #[test]
    fn resolves_bif_case_insensitively_from_path_index() {
        let resource_id = ResourceId::from_parts(0, 0).expect("valid resource id");
        let resource_type = ResourceTypeCode::from(ResourceType::Utc);

        let mut bif = Bif::new();
        bif.push_resource(resource_id, resource_type, b"npc".to_vec());
        let bif_bytes = write_bif_to_vec(&bif).expect("write bif");

        let mut key = Key::new();
        key.push_bif_entry(
            "data\\templates.bif",
            u32::try_from(bif_bytes.len()).expect("test BIF size fits in u32"),
            0,
        );
        key.push_resource(
            ResRef::new("p_bastila").expect("valid resref"),
            resource_type,
            resource_id,
        );
        let key_bytes = write_key_to_vec(&key).expect("write key");

        let temp = TempDir::new().expect("create tempdir");
        let root = temp.path();
        let data_dir = root.join("Data");
        fs::create_dir_all(&data_dir).expect("create data dir");
        let bif_path = data_dir.join("Templates.BIF");
        let key_path = root.join("chitin.key");
        fs::write(&bif_path, bif_bytes).expect("write bif");
        fs::write(&key_path, key_bytes).expect("write key");

        let key_file = KeyFile::read_from_file_with_base(&key_path, root).expect("load keyfile");
        assert_eq!(key_file.bif_path_by_index(0), Some(bif_path));
    }
}
