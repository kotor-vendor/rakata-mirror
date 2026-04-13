//! `chitin.key` extraction primitives.
//!
//! This module provides a small convenience wrapper that binds the canonical
//! game-root `chitin.key` location to [`crate::keyfile::KeyFile`].

use std::path::{Path, PathBuf};

use thiserror::Error;

use rakata_core::fs::find_case_insensitive_file;
use rakata_core::ResRef;
use rakata_core::ResourceTypeCode;
use rakata_formats::Key;

use crate::keyfile::{KeyFile, KeyFileError};

/// Canonical `chitin.key` wrapper for one game root.
#[derive(Debug, Clone)]
pub struct Chitin {
    game_root: PathBuf,
    key_file: KeyFile,
}

impl Chitin {
    /// Loads `chitin.key` from `<game_root>/chitin.key`.
    pub fn read_from_root(game_root: impl AsRef<Path>) -> Result<Self, ChitinError> {
        let game_root = game_root.as_ref().to_path_buf();
        let key_path = find_case_insensitive_file(&game_root, "chitin.key")
            .ok()
            .flatten()
            .unwrap_or_else(|| game_root.join("chitin.key"));
        let key_file = KeyFile::read_from_file_with_base(&key_path, &game_root)?;
        Ok(Self {
            game_root,
            key_file,
        })
    }

    /// Returns the game root used for path binding.
    pub fn game_root(&self) -> &Path {
        &self.game_root
    }

    /// Returns the underlying KEY/BIF wrapper.
    pub fn key_file(&self) -> &KeyFile {
        &self.key_file
    }

    /// Returns the parsed KEY value.
    pub fn key(&self) -> &Key {
        self.key_file.key()
    }

    /// Resolves one payload through KEY/BIF lookup.
    pub fn resource(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Result<Option<Vec<u8>>, ChitinError> {
        self.key_file
            .resource(resref, resource_type)
            .map_err(ChitinError::from)
    }
}

/// Errors produced by [`Chitin`] operations.
#[derive(Debug, Error)]
pub enum ChitinError {
    /// KEY/BIF loading/lookup failure.
    #[error(transparent)]
    KeyFile(#[from] KeyFileError),
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use rakata_core::{ResourceId, ResourceType};
    use rakata_formats::{write_bif_to_vec, write_key_to_vec, Bif};

    fn unique_test_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "rakata_extract_chitin_test_{}_{}",
            std::process::id(),
            nanos
        ))
    }

    #[test]
    fn loads_chitin_key_and_resolves_resource() {
        let resource_id = ResourceId::from_parts(0, 0).expect("valid resource id");
        let resource_type = ResourceTypeCode::from(ResourceType::Utc);

        let mut bif = Bif::new();
        bif.push_resource_with_type(resource_id, resource_type, b"utc".to_vec());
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
        fs::write(data_dir.join("templates.bif"), bif_bytes).expect("write bif");
        fs::write(root.join("chitin.key"), key_bytes).expect("write key");

        let chitin = Chitin::read_from_root(&root).expect("load chitin");
        let resref = ResRef::new("p_bastila").expect("valid resref");
        let data = chitin
            .resource(&resref, resource_type)
            .expect("resolve")
            .expect("resource exists");
        assert_eq!(data, b"utc");

        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn loads_case_insensitive_chitin_key_name() {
        let resource_id = ResourceId::from_parts(0, 0).expect("valid resource id");
        let resource_type = ResourceTypeCode::from(ResourceType::Utc);

        let mut bif = Bif::new();
        bif.push_resource_with_type(resource_id, resource_type, b"utc".to_vec());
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
        fs::write(data_dir.join("templates.bif"), bif_bytes).expect("write bif");
        fs::write(root.join("ChItIn.KeY"), key_bytes).expect("write key");

        let chitin = Chitin::read_from_root(&root).expect("load chitin");
        let resref = ResRef::new("p_bastila").expect("valid resref");
        let data = chitin
            .resource(&resref, resource_type)
            .expect("resolve")
            .expect("resource exists");
        assert_eq!(data, b"utc");

        fs::remove_dir_all(root).expect("cleanup");
    }
}
