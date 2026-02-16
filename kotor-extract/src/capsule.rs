//! Capsule archive primitives.
//!
//! Capsules are single archive files used in KotOR content workflows:
//! ERF-family archives (`.erf`, `.mod`, `.sav`, `.hak`) and RIM (`.rim`).
//!
//! ## Scope
//! - Read one capsule from bytes or disk.
//! - Query `(resref, type)` payloads case-insensitively through format-layer APIs.
//! - Enumerate contained resources with lightweight metadata views.

use std::fs;
use std::path::{Path, PathBuf};

use thiserror::Error;

use kotor_core::ResRef;
use kotor_formats::{
    read_erf_from_bytes, read_rim_from_bytes, read_save_archive_from_bytes, Erf, ErfBinaryError,
    ErfResource, Rim, RimBinaryError, RimResource,
};
use kotor_resource::ResourceTypeCode;

/// Read-only capsule resource view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapsuleResourceRef<'a> {
    /// Resource name.
    pub resref: &'a str,
    /// Raw on-disk type code.
    pub resource_type: ResourceTypeCode,
    /// Borrowed payload bytes.
    pub data: &'a [u8],
}

/// In-memory capsule representation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capsule {
    path: Option<PathBuf>,
    archive: CapsuleArchive,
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
        Ok(Self {
            path: None,
            archive,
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
        match &self.archive {
            CapsuleArchive::Erf(erf) => erf.resource_with_type(resref.as_str(), resource_type),
            CapsuleArchive::Rim(rim) => rim.resource_with_type(resref.as_str(), resource_type),
        }
    }

    /// Enumerates all resources in container order.
    pub fn resources(&self) -> Vec<CapsuleResourceRef<'_>> {
        match &self.archive {
            CapsuleArchive::Erf(erf) => erf
                .resources
                .iter()
                .map(erf_resource_ref)
                .collect::<Vec<_>>(),
            CapsuleArchive::Rim(rim) => rim
                .resources
                .iter()
                .map(rim_resource_ref)
                .collect::<Vec<_>>(),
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

    use kotor_formats::{write_erf_to_vec, write_rim_to_vec, ErfFileType};
    use kotor_resource::ResourceType;

    #[test]
    fn reads_erf_capsule_and_queries_resource() {
        let mut erf = Erf::new(ErfFileType::Erf);
        let dlg_type = ResourceTypeCode::from(ResourceType::Dlg);
        erf.push_resource_with_type("module", dlg_type, b"dialog".to_vec());
        let bytes = write_erf_to_vec(&erf).expect("write erf");

        let capsule = Capsule::read_from_bytes(&bytes).expect("read capsule");
        let resref = ResRef::new("module").expect("valid resref");
        assert_eq!(capsule.resource(&resref, dlg_type), Some(&b"dialog"[..]));
        assert_eq!(capsule.resources().len(), 1);
    }

    #[test]
    fn reads_rim_capsule_and_queries_resource() {
        let mut rim = Rim::new();
        let git_type = ResourceTypeCode::from(ResourceType::Git);
        rim.push_resource_with_type("module", git_type, b"git".to_vec());
        let bytes = write_rim_to_vec(&rim).expect("write rim");

        let capsule = Capsule::read_from_bytes(&bytes).expect("read capsule");
        let resref = ResRef::new("module").expect("valid resref");
        assert_eq!(capsule.resource(&resref, git_type), Some(&b"git"[..]));
        assert_eq!(capsule.resources().len(), 1);
    }

    #[test]
    fn rejects_unknown_capsule_magic() {
        let err = Capsule::read_from_bytes(b"ABCDpayload").expect_err("must fail");
        assert!(matches!(err, CapsuleError::InvalidMagic { .. }));
    }
}
