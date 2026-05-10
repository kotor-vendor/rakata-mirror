//! Capsule archive primitives.
//!
//! Capsules are single archive files used in KotOR content workflows:
//! ERF-family archives (`.erf`, `.mod`, `.sav`, `.hak`) and RIM (`.rim`).
//!
//! ## Scope
//! - Read one capsule from bytes or disk.
//! - Query `(resref, type)` payloads case-insensitively through indexed lookups.
//! - Enumerate contained resources with lightweight metadata views.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use thiserror::Error;

use rakata_core::ResRef;
use rakata_core::ResourceTypeCode;
use rakata_formats::{
    read_erf_from_bytes, read_rim_from_bytes, read_save_archive_from_bytes, Erf, ErfBinaryError,
    ErfResource, Rim, RimBinaryError, RimResource,
};

/// Read-only capsule resource view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapsuleResourceRef<'a> {
    /// Resource name (borrowed). Use `.as_bytes()` for raw byte access
    /// or the Display impl (`format!("{resref}")`) for a string view.
    pub resref: &'a ResRef,
    /// Raw on-disk type code.
    pub resource_type: ResourceTypeCode,
    /// Borrowed payload bytes.
    pub data: &'a [u8],
}

/// In-memory capsule representation.
#[derive(Debug, Clone)]
pub struct Capsule {
    path: Option<PathBuf>,
    archive: CapsuleArchive,
    /// O(1) lookup index: `(lowercase_resref, type) -> Vec index`.
    resource_index: HashMap<(ResRef, ResourceTypeCode), usize>,
}

/// Supported capsule archive families.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CapsuleArchive {
    /// ERF-family archive container.
    Erf(Erf),
    /// RIM archive container.
    Rim(Rim),
}

impl Capsule {
    /// Reads a capsule from bytes.
    pub fn read_from_bytes(bytes: &[u8]) -> Result<Self, CapsuleError> {
        if bytes.len() < 4 {
            return Err(CapsuleError::InvalidMagic {
                magic: [0, 0, 0, 0],
            });
        }
        let magic = [bytes[0], bytes[1], bytes[2], bytes[3]];
        let archive = match &magic {
            b"RIM " => CapsuleArchive::Rim(read_rim_from_bytes(bytes)?),
            b"ERF " | b"MOD " | b"HAK " => CapsuleArchive::Erf(read_erf_from_bytes(bytes)?),
            // Save helpers intentionally accept either MOD or SAV signatures and
            // normalize the in-memory type for canonical usage.
            b"SAV " => CapsuleArchive::Erf(read_save_archive_from_bytes(bytes)?),
            _ => return Err(CapsuleError::InvalidMagic { magic }),
        };
        let resource_index = build_capsule_index(&archive);
        Ok(Self {
            path: None,
            archive,
            resource_index,
        })
    }

    /// Reads a capsule from a file path.
    pub fn read_from_file(path: impl AsRef<Path>) -> Result<Self, CapsuleError> {
        let path = path.as_ref();
        let bytes = fs::read(path).map_err(|source| CapsuleError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let mut capsule = Self::read_from_bytes(&bytes)?;
        capsule.path = Some(path.to_path_buf());
        Ok(capsule)
    }

    /// Returns the source path when loaded from disk.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Returns the underlying archive value.
    pub fn archive(&self) -> &CapsuleArchive {
        &self.archive
    }

    /// Returns the first matching payload for `(resref, type)`.
    pub fn resource(&self, resref: &ResRef, resource_type: ResourceTypeCode) -> Option<&[u8]> {
        let &i = self.resource_index.get(&(*resref, resource_type))?;
        match &self.archive {
            CapsuleArchive::Erf(erf) => Some(erf.resources.get(i)?.data.as_slice()),
            CapsuleArchive::Rim(rim) => Some(rim.resources.get(i)?.data.as_slice()),
        }
    }

    /// Enumerates all resources in container order.
    pub fn resources(&self) -> impl Iterator<Item = CapsuleResourceRef<'_>> {
        let (erf_iter, rim_iter) = match &self.archive {
            CapsuleArchive::Erf(erf) => (Some(erf.resources.iter().map(erf_resource_ref)), None),
            CapsuleArchive::Rim(rim) => (None, Some(rim.resources.iter().map(rim_resource_ref))),
        };
        erf_iter
            .into_iter()
            .flatten()
            .chain(rim_iter.into_iter().flatten())
    }

    /// Returns the number of resources in the capsule.
    pub fn resource_count(&self) -> usize {
        match &self.archive {
            CapsuleArchive::Erf(erf) => erf.resources.len(),
            CapsuleArchive::Rim(rim) => rim.resources.len(),
        }
    }
}

/// Builds an `(ResRef, ResourceTypeCode) -> index` lookup for a capsule archive.
fn build_capsule_index(archive: &CapsuleArchive) -> HashMap<(ResRef, ResourceTypeCode), usize> {
    match archive {
        CapsuleArchive::Erf(erf) => {
            let mut index = HashMap::with_capacity(erf.resources.len());
            for (i, resource) in erf.resources.iter().enumerate() {
                index
                    .entry((resource.resref, resource.resource_type))
                    .or_insert(i);
            }
            index
        }
        CapsuleArchive::Rim(rim) => {
            let mut index = HashMap::with_capacity(rim.resources.len());
            for (i, resource) in rim.resources.iter().enumerate() {
                index
                    .entry((resource.resref, resource.resource_type))
                    .or_insert(i);
            }
            index
        }
    }
}

fn erf_resource_ref(resource: &ErfResource) -> CapsuleResourceRef<'_> {
    CapsuleResourceRef {
        resref: &resource.resref,
        resource_type: resource.resource_type,
        data: &resource.data,
    }
}

fn rim_resource_ref(resource: &RimResource) -> CapsuleResourceRef<'_> {
    CapsuleResourceRef {
        resref: &resource.resref,
        resource_type: resource.resource_type,
        data: &resource.data,
    }
}

/// Errors produced by capsule primitives.
#[derive(Debug, Error)]
pub enum CapsuleError {
    /// I/O failure while reading an on-disk capsule.
    #[error("I/O failure for `{path}`: {source}")]
    Io {
        /// Path being read.
        path: PathBuf,
        /// Underlying OS error.
        #[source]
        source: std::io::Error,
    },
    /// Capsule signature is unsupported.
    #[error("unsupported capsule magic: {magic:?}")]
    InvalidMagic {
        /// First four bytes of the file.
        magic: [u8; 4],
    },
    /// ERF-family parse error.
    #[error(transparent)]
    Erf(#[from] ErfBinaryError),
    /// RIM parse error.
    #[error(transparent)]
    Rim(#[from] RimBinaryError),
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_core::ResourceType;
    use rakata_formats::{write_erf_to_vec, write_rim_to_vec, ErfFileType};

    #[test]
    fn reads_erf_capsule_and_queries_resource() {
        let mut erf = Erf::new(ErfFileType::Erf);
        let dlg_type = ResourceTypeCode::from(ResourceType::Dlg);
        erf.push_resource(
            ResRef::new("module").expect("valid resref"),
            dlg_type,
            b"dialog".to_vec(),
        );
        let bytes = write_erf_to_vec(&erf).expect("write erf");

        let capsule = Capsule::read_from_bytes(&bytes).expect("read capsule");
        let resref = ResRef::new("module").expect("valid resref");
        assert_eq!(capsule.resource(&resref, dlg_type), Some(&b"dialog"[..]));
        assert_eq!(capsule.resource_count(), 1);
    }

    #[test]
    fn reads_rim_capsule_and_queries_resource() {
        let mut rim = Rim::new();
        let git_type = ResourceTypeCode::from(ResourceType::Git);
        rim.push_resource(
            ResRef::new("module").expect("valid resref"),
            git_type,
            b"git".to_vec(),
        );
        let bytes = write_rim_to_vec(&rim).expect("write rim");

        let capsule = Capsule::read_from_bytes(&bytes).expect("read capsule");
        let resref = ResRef::new("module").expect("valid resref");
        assert_eq!(capsule.resource(&resref, git_type), Some(&b"git"[..]));
        assert_eq!(capsule.resource_count(), 1);
    }

    #[test]
    fn rejects_unknown_capsule_magic() {
        let err = Capsule::read_from_bytes(b"ABCDpayload").expect_err("must fail");
        assert!(matches!(err, CapsuleError::InvalidMagic { .. }));
    }
}
