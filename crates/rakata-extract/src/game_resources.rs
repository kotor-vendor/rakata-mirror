//! Unified resource accessor for a game installation directory.
//!
//! [`GameResources`] searches `modules/*.rim` files and `KEY/BIF` archives
//! to find or enumerate resources across an entire game installation.
//! RIM resources take precedence over KEY/BIF for the same resref.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use rakata_core::ResourceType;
use rakata_formats::key::KeyResourceEntry;
use rakata_formats::rim::{read_rim_from_bytes, RimResource};

use crate::chitin::ChitinError;
use crate::keyfile::KeyFileError;
use crate::Chitin;

/// Result of [`GameResources::find_pair`]: `(primary_data, companion_data, source_label)`.
pub type ResourcePair = (Vec<u8>, Option<Vec<u8>>, String);

/// Errors produced by [`GameResources`] operations.
#[derive(Debug, thiserror::Error)]
pub enum GameResourcesError {
    /// Failed to read or parse `chitin.key` / BIF archives.
    #[error(transparent)]
    Chitin(#[from] ChitinError),
    /// Failed during KEY/BIF seek-read.
    #[error(transparent)]
    KeyFile(#[from] KeyFileError),
    /// Filesystem I/O error (reading RIM files, enumerating directories).
    #[error("I/O error for `{path}`: {source}")]
    Io {
        /// Path that caused the error.
        path: PathBuf,
        /// Underlying I/O error.
        source: std::io::Error,
    },
    /// Failed to parse a RIM archive.
    #[error("RIM parse error for `{path}`: {source}")]
    Rim {
        /// Path to the RIM file.
        path: PathBuf,
        /// Underlying RIM parse error.
        source: rakata_formats::rim::RimBinaryError,
    },
}

/// Unified resource accessor for a game installation directory.
///
/// Searches `modules/*.rim` files and KEY/BIF archives. RIM resources
/// take precedence over KEY/BIF for the same resref. Supports both
/// single-resource lookup and bulk enumeration.
///
/// # Examples
///
/// ```no_run
/// use rakata_core::ResourceType;
/// use rakata_extract::GameResources;
///
/// let game = GameResources::open("/path/to/game")?;
///
/// // Find a single resource
/// if let Some((data, source)) = game.find("c_humanoid01", ResourceType::Mdl)? {
///     println!("Found in {source}, {} bytes", data.len());
/// }
/// # Ok::<(), rakata_extract::GameResourcesError>(())
/// ```
pub struct GameResources {
    chitin: Chitin,
    rim_paths: Vec<PathBuf>,
}

impl GameResources {
    /// Open a game installation directory.
    ///
    /// Loads `chitin.key` and enumerates `modules/*.rim` paths (sorted).
    /// RIM contents are read lazily during find/iteration calls.
    pub fn open(game_root: impl AsRef<Path>) -> Result<Self, GameResourcesError> {
        let game_root = game_root.as_ref();
        let chitin = Chitin::read_from_root(game_root)?;

        let modules_dir = game_root.join("modules");
        let rim_paths = enumerate_rim_files(&modules_dir)?;

        Ok(Self { chitin, rim_paths })
    }

    /// Check whether a resource exists anywhere in the installation.
    pub fn exists(
        &self,
        resref: &str,
        resource_type: ResourceType,
    ) -> Result<bool, GameResourcesError> {
        Ok(self.find(resref, resource_type)?.is_some())
    }

    /// Find and extract a single resource by resref.
    ///
    /// Searches RIM files first, then KEY/BIF. Returns `(data, source_label)`
    /// or `None` if not found.
    pub fn find(
        &self,
        resref: &str,
        resource_type: ResourceType,
    ) -> Result<Option<(Vec<u8>, String)>, GameResourcesError> {
        let type_code = resource_type.into();

        // Search RIM files first.
        for rim_path in &self.rim_paths {
            let rim = read_rim_file(rim_path)?;
            let resref_parsed = resref.parse().unwrap_or_default();
            if let Some(data) = rim.resource(&resref_parsed, type_code) {
                let label = rim_label(rim_path);
                return Ok(Some((data.to_vec(), label)));
            }
        }

        // Fall back to KEY/BIF.
        if let Some(data) = self
            .chitin
            .key_file()
            .resource(&resref.parse().unwrap_or_default(), type_code)?
        {
            return Ok(Some((data, "KEY/BIF".into())));
        }

        Ok(None)
    }

    /// Find a resource and its companion (e.g., MDL + MDX, TPC + TXI).
    ///
    /// Returns `(data, companion_data, source_label)` or `None` if the
    /// primary resource is not found. The companion may be `None` even when
    /// the primary exists.
    pub fn find_pair(
        &self,
        resref: &str,
        primary_type: ResourceType,
        companion_type: ResourceType,
    ) -> Result<Option<ResourcePair>, GameResourcesError> {
        let primary_code = primary_type.into();
        let companion_code = companion_type.into();

        // Search RIM files first.
        for rim_path in &self.rim_paths {
            let rim = read_rim_file(rim_path)?;
            let resref_parsed = resref.parse().unwrap_or_default();
            if let Some(primary_data) = rim.resource(&resref_parsed, primary_code) {
                let companion_data = rim
                    .resource(&resref_parsed, companion_code)
                    .map(|d| d.to_vec());
                let label = rim_label(rim_path);
                return Ok(Some((primary_data.to_vec(), companion_data, label)));
            }
        }

        // Fall back to KEY/BIF.
        let resref_parsed = resref.parse().unwrap_or_default();
        if let Some(primary_data) = self
            .chitin
            .key_file()
            .resource(&resref_parsed, primary_code)?
        {
            let companion_data = self
                .chitin
                .key_file()
                .resource(&resref_parsed, companion_code)?;
            return Ok(Some((primary_data, companion_data, "KEY/BIF".into())));
        }

        Ok(None)
    }

    /// Iterate all unique resources of a given type across the installation.
    ///
    /// Calls `f(resref, data, source_label)` for each unique resource.
    /// RIM resources are yielded first and take precedence -- if a resref
    /// appears in both a RIM and KEY/BIF, only the RIM version is yielded.
    pub fn for_each<F>(
        &self,
        resource_type: ResourceType,
        mut f: F,
    ) -> Result<(), GameResourcesError>
    where
        F: FnMut(&str, Vec<u8>, &str),
    {
        let type_code = resource_type.into();
        let mut seen: BTreeSet<String> = BTreeSet::new();

        // RIM files first.
        for rim_path in &self.rim_paths {
            let rim = read_rim_file(rim_path)?;
            let label = rim_label(rim_path);
            for res in &rim.resources {
                if res.resource_type == type_code {
                    let key = res.resref.as_str().to_string();
                    if seen.insert(key) {
                        f(res.resref.as_str(), res.data.clone(), &label);
                    }
                }
            }
        }

        // KEY/BIF resources.
        for_each_key_resource(
            &self.chitin,
            type_code,
            &mut seen,
            &mut |resref, data, label| f(resref, data, label),
        )?;

        Ok(())
    }

    /// Iterate all unique resources with a companion type.
    ///
    /// Calls `f(resref, data, companion_data, source_label)` for each unique
    /// primary resource. The companion may be `None`.
    pub fn for_each_pair<F>(
        &self,
        primary_type: ResourceType,
        companion_type: ResourceType,
        mut f: F,
    ) -> Result<(), GameResourcesError>
    where
        F: FnMut(&str, Vec<u8>, Option<Vec<u8>>, &str),
    {
        let primary_code = primary_type.into();
        let companion_code = companion_type.into();
        let mut seen: BTreeSet<String> = BTreeSet::new();

        // RIM files first.
        for rim_path in &self.rim_paths {
            let rim = read_rim_file(rim_path)?;
            let label = rim_label(rim_path);
            for_each_pair_in_rim(
                &rim,
                primary_code,
                companion_code,
                &label,
                &mut seen,
                &mut f,
            );
        }

        // KEY/BIF resources.
        for_each_key_resource_pair(
            &self.chitin,
            primary_code,
            companion_code,
            &mut seen,
            &mut |resref, data, companion, label| f(resref, data, companion, label),
        )?;

        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

/// Enumerate and sort `.rim` files in the modules directory.
fn enumerate_rim_files(modules_dir: &Path) -> Result<Vec<PathBuf>, GameResourcesError> {
    let entries = match std::fs::read_dir(modules_dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => {
            return Err(GameResourcesError::Io {
                path: modules_dir.to_path_buf(),
                source: e,
            })
        }
    };

    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let ext = path.extension()?.to_str()?;
            if ext.eq_ignore_ascii_case("rim") {
                Some(path)
            } else {
                None
            }
        })
        .collect();

    paths.sort();
    Ok(paths)
}

/// Read and parse a RIM file.
fn read_rim_file(path: &Path) -> Result<rakata_formats::rim::Rim, GameResourcesError> {
    let bytes = std::fs::read(path).map_err(|e| GameResourcesError::Io {
        path: path.to_path_buf(),
        source: e,
    })?;
    read_rim_from_bytes(&bytes).map_err(|e| GameResourcesError::Rim {
        path: path.to_path_buf(),
        source: e,
    })
}

/// Extract a human-readable label from a RIM path (just the filename).
fn rim_label(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_string()
}

/// Yield matching resources from a parsed RIM with companion lookup.
fn for_each_pair_in_rim(
    rim: &rakata_formats::rim::Rim,
    primary_code: rakata_core::ResourceTypeCode,
    companion_code: rakata_core::ResourceTypeCode,
    label: &str,
    seen: &mut BTreeSet<String>,
    f: &mut impl FnMut(&str, Vec<u8>, Option<Vec<u8>>, &str),
) {
    // Collect primary resources first to avoid borrow conflicts.
    let primaries: Vec<&RimResource> = rim
        .resources
        .iter()
        .filter(|r| r.resource_type == primary_code)
        .collect();

    for primary in primaries {
        let key = primary.resref.as_str().to_string();
        if !seen.insert(key) {
            continue;
        }
        let companion = rim
            .resource(&primary.resref, companion_code)
            .map(|d| d.to_vec());
        f(
            primary.resref.as_str(),
            primary.data.clone(),
            companion,
            label,
        );
    }
}

/// Iterate KEY/BIF resources of a given type, skipping already-seen resrefs.
fn for_each_key_resource(
    chitin: &Chitin,
    type_code: rakata_core::ResourceTypeCode,
    seen: &mut BTreeSet<String>,
    f: &mut impl FnMut(&str, Vec<u8>, &str),
) -> Result<(), GameResourcesError> {
    let key = chitin.key();
    let entries: Vec<&KeyResourceEntry> = key
        .resources
        .iter()
        .filter(|e| e.resource_type == type_code)
        .collect();

    for entry in entries {
        let lc = entry.resref.as_str().to_string();
        if !seen.insert(lc) {
            continue;
        }
        let data = chitin
            .key_file()
            .read_resource_by_seek(entry.resource_id.bif_index(), entry.resource_id)?;
        f(entry.resref.as_str(), data, "KEY/BIF");
    }

    Ok(())
}

/// Iterate KEY/BIF resource pairs, skipping already-seen resrefs.
fn for_each_key_resource_pair(
    chitin: &Chitin,
    primary_code: rakata_core::ResourceTypeCode,
    companion_code: rakata_core::ResourceTypeCode,
    seen: &mut BTreeSet<String>,
    f: &mut impl FnMut(&str, Vec<u8>, Option<Vec<u8>>, &str),
) -> Result<(), GameResourcesError> {
    let key = chitin.key();
    let entries: Vec<&KeyResourceEntry> = key
        .resources
        .iter()
        .filter(|e| e.resource_type == primary_code)
        .collect();

    for entry in entries {
        let lc = entry.resref.as_str().to_string();
        if !seen.insert(lc) {
            continue;
        }
        let data = chitin
            .key_file()
            .read_resource_by_seek(entry.resource_id.bif_index(), entry.resource_id)?;

        // Look up companion in KEY.
        let companion = chitin.key_file().resource(&entry.resref, companion_code)?;

        f(entry.resref.as_str(), data, companion, "KEY/BIF");
    }

    Ok(())
}
