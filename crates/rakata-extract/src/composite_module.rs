//! Composite module resource resolution.
//!
//! KotOR module content is commonly split across up to three archive files:
//!
//! ```text
//! <root>.rim       (base module resources)
//! <root>_a.rim     (area replacement base resources; replaces <root>.rim)
//! <root>_adx.rim   (extended area replacement base resources; fallback when _a is absent)
//! <root>_s.rim     (supplemental module resources)
//! <root>_dlg.erf   (K2 dialog resources)
//! <root>.mod       (single-file module ERF archive)
//! ```
//!
//! This module provides an idiomatic Rust abstraction for composing those
//! sources and resolving `(resref, type)` lookups with deterministic precedence.
//!
//! ## Default Precedence
//! ```text
//! 1. <root>_dlg.erf
//! 2. <root>_s.rim
//! 3. <root>_a.rim (if present) else <root>_adx.rim (if present) else <root>.rim
//! 4. <root>.mod
//! ```
//!
//! This matches the project's current canonical precedence candidate and keeps
//! conflict behavior explicit and testable.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rakata_core::fs::find_case_insensitive_file;
use rakata_core::ResourceTypeCode;
use rakata_core::{ResRef, ResRefError};
use rakata_formats::{
    read_erf_from_bytes, read_rim_from_bytes, Erf, ErfBinaryError, Rim, RimBinaryError,
};
use thiserror::Error;

use crate::util::trace_debug;

/// Source archive kind inside a composite module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompositeModuleSource {
    /// `<root>_dlg.erf`
    DialogErf,
    /// `<root>_s.rim`
    SupplementalRim,
    /// `<root>_a.rim`
    AreaRim,
    /// `<root>_adx.rim`
    AreaExtendedRim,
    /// `<root>.rim`
    MainRim,
    /// `<root>.mod`
    ModuleMod,
}

impl CompositeModuleSource {
    fn suffix(self) -> &'static str {
        match self {
            Self::DialogErf => "_dlg.erf",
            Self::SupplementalRim => "_s.rim",
            Self::AreaRim => "_a.rim",
            Self::AreaExtendedRim => "_adx.rim",
            Self::MainRim => ".rim",
            Self::ModuleMod => ".mod",
        }
    }
}

/// One resolved resource view returned by [`CompositeModule`] queries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedResource<'a> {
    /// Source archive where this resource was found.
    pub source: CompositeModuleSource,
    /// Canonical query resref.
    pub resref: ResRef,
    /// Raw on-disk resource type code.
    pub resource_type: ResourceTypeCode,
    /// Borrowed payload bytes.
    pub data: &'a [u8],
}

/// Per-archive resource index for O(1) `(resref, type)` lookups.
type ArchiveIndex = HashMap<(ResRef, ResourceTypeCode), usize>;

/// In-memory composite module made of optional RIM/ERF parts.
#[derive(Debug, Clone)]
pub struct CompositeModule {
    module_root: String,
    dialog_erf: Option<Erf>,
    dialog_erf_index: ArchiveIndex,
    supplemental_rim: Option<Rim>,
    supplemental_rim_index: ArchiveIndex,
    main_rim: Option<Rim>,
    main_rim_index: ArchiveIndex,
    main_rim_source: Option<CompositeModuleSource>,
    module_mod: Option<Erf>,
    module_mod_index: ArchiveIndex,
}

impl CompositeModule {
    /// Builds a composite module from parsed archive values.
    ///
    /// At least one source archive must be present.
    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(
            level = "debug",
            skip(module_root, main_rim, supplemental_rim, dialog_erf)
        )
    )]
    pub fn from_archives(
        module_root: impl Into<String>,
        main_rim: Option<Rim>,
        supplemental_rim: Option<Rim>,
        dialog_erf: Option<Erf>,
    ) -> Result<Self, CompositeModuleError> {
        Self::from_archives_with_mod(module_root, main_rim, supplemental_rim, dialog_erf, None)
    }

    /// Builds a composite module from parsed archive values, including optional
    /// `.mod` single-file module archive.
    ///
    /// At least one source archive must be present.
    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(
            level = "debug",
            skip(module_root, main_rim, supplemental_rim, dialog_erf, module_mod)
        )
    )]
    pub fn from_archives_with_mod(
        module_root: impl Into<String>,
        main_rim: Option<Rim>,
        supplemental_rim: Option<Rim>,
        dialog_erf: Option<Erf>,
        module_mod: Option<Erf>,
    ) -> Result<Self, CompositeModuleError> {
        let module_root = module_root.into();
        trace_debug!(
            has_main_rim = main_rim.is_some(),
            has_supplemental_rim = supplemental_rim.is_some(),
            has_dialog_erf = dialog_erf.is_some(),
            has_module_mod = module_mod.is_some(),
            "building composite module from archives"
        );
        if dialog_erf.is_none()
            && supplemental_rim.is_none()
            && main_rim.is_none()
            && module_mod.is_none()
        {
            return Err(CompositeModuleError::MissingAllSources {
                module_root: module_root.clone(),
            });
        }
        let main_rim_source = if main_rim.is_some() {
            Some(CompositeModuleSource::MainRim)
        } else {
            None
        };
        let dialog_erf_index = build_erf_index(dialog_erf.as_ref());
        let supplemental_rim_index = build_rim_index(supplemental_rim.as_ref());
        let main_rim_index = build_rim_index(main_rim.as_ref());
        let module_mod_index = build_erf_index(module_mod.as_ref());
        Ok(Self {
            module_root,
            dialog_erf,
            dialog_erf_index,
            supplemental_rim,
            supplemental_rim_index,
            main_rim,
            main_rim_index,
            main_rim_source,
            module_mod,
            module_mod_index,
        })
    }

    /// Builds a composite module from optional archive byte slices.
    ///
    /// At least one source archive must be provided.
    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(
            level = "debug",
            skip(module_root, main_rim_bytes, supplemental_rim_bytes, dialog_erf_bytes)
        )
    )]
    pub fn from_bytes(
        module_root: impl Into<String>,
        main_rim_bytes: Option<&[u8]>,
        supplemental_rim_bytes: Option<&[u8]>,
        dialog_erf_bytes: Option<&[u8]>,
    ) -> Result<Self, CompositeModuleError> {
        Self::from_bytes_with_mod(
            module_root,
            main_rim_bytes,
            supplemental_rim_bytes,
            dialog_erf_bytes,
            None,
        )
    }

    /// Builds a composite module from optional archive byte slices, including
    /// optional `.mod` single-file module archive bytes.
    ///
    /// At least one source archive must be provided.
    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(
            level = "debug",
            skip(
                module_root,
                main_rim_bytes,
                supplemental_rim_bytes,
                dialog_erf_bytes,
                module_mod_bytes
            )
        )
    )]
    pub fn from_bytes_with_mod(
        module_root: impl Into<String>,
        main_rim_bytes: Option<&[u8]>,
        supplemental_rim_bytes: Option<&[u8]>,
        dialog_erf_bytes: Option<&[u8]>,
        module_mod_bytes: Option<&[u8]>,
    ) -> Result<Self, CompositeModuleError> {
        let module_root = module_root.into();
        let main_rim = main_rim_bytes
            .map(read_rim_from_bytes)
            .transpose()
            .map_err(|source| CompositeModuleError::ParseRim {
                source,
                source_kind: CompositeModuleSource::MainRim,
            })?;
        let supplemental_rim = supplemental_rim_bytes
            .map(read_rim_from_bytes)
            .transpose()
            .map_err(|source| CompositeModuleError::ParseRim {
                source,
                source_kind: CompositeModuleSource::SupplementalRim,
            })?;
        let dialog_erf = dialog_erf_bytes
            .map(read_erf_from_bytes)
            .transpose()
            .map_err(|source| CompositeModuleError::ParseErf {
                source,
                source_kind: CompositeModuleSource::DialogErf,
            })?;
        let module_mod = module_mod_bytes
            .map(read_erf_from_bytes)
            .transpose()
            .map_err(|source| CompositeModuleError::ParseErf {
                source,
                source_kind: CompositeModuleSource::ModuleMod,
            })?;
        trace_debug!(
            has_main_rim = main_rim.is_some(),
            has_supplemental_rim = supplemental_rim.is_some(),
            has_dialog_erf = dialog_erf.is_some(),
            has_module_mod = module_mod.is_some(),
            "parsed composite module parts from bytes"
        );
        Self::from_archives_with_mod(
            module_root,
            main_rim,
            supplemental_rim,
            dialog_erf,
            module_mod,
        )
    }

    /// Loads a composite module from a directory and module root name.
    ///
    /// Missing source files are treated as absent module parts.
    /// At least one of the three canonical part files must exist.
    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(level = "debug", skip(directory, module_root))
    )]
    pub fn load_from_directory(
        directory: impl AsRef<Path>,
        module_root: impl Into<String>,
    ) -> Result<Self, CompositeModuleError> {
        let directory = directory.as_ref();
        let module_root = module_root.into();

        let mut main_rim_source = None;
        let main_rim = if let Some(area_rim) =
            load_optional_rim(directory, &module_root, CompositeModuleSource::AreaRim)?
        {
            main_rim_source = Some(CompositeModuleSource::AreaRim);
            Some(area_rim)
        } else if let Some(area_extended_rim) = load_optional_rim(
            directory,
            &module_root,
            CompositeModuleSource::AreaExtendedRim,
        )? {
            main_rim_source = Some(CompositeModuleSource::AreaExtendedRim);
            Some(area_extended_rim)
        } else if let Some(base_rim) =
            load_optional_rim(directory, &module_root, CompositeModuleSource::MainRim)?
        {
            main_rim_source = Some(CompositeModuleSource::MainRim);
            Some(base_rim)
        } else {
            None
        };
        let module_mod =
            load_optional_erf(directory, &module_root, CompositeModuleSource::ModuleMod)?;
        let supplemental_rim = if module_mod.is_none() {
            load_optional_rim(
                directory,
                &module_root,
                CompositeModuleSource::SupplementalRim,
            )?
        } else {
            trace_debug!(
                source = ?CompositeModuleSource::SupplementalRim,
                "skipping supplemental rim load because module .mod is present"
            );
            None
        };
        let dialog_erf =
            load_optional_erf(directory, &module_root, CompositeModuleSource::DialogErf)?;

        trace_debug!(
            has_main_rim = main_rim.is_some(),
            has_supplemental_rim = supplemental_rim.is_some(),
            has_dialog_erf = dialog_erf.is_some(),
            has_module_mod = module_mod.is_some(),
            chosen_main_source = ?main_rim_source,
            "loaded composite module parts from directory"
        );

        if dialog_erf.is_none()
            && supplemental_rim.is_none()
            && main_rim.is_none()
            && module_mod.is_none()
        {
            return Err(CompositeModuleError::MissingAllSources { module_root });
        }

        let dialog_erf_index = build_erf_index(dialog_erf.as_ref());
        let supplemental_rim_index = build_rim_index(supplemental_rim.as_ref());
        let main_rim_index = build_rim_index(main_rim.as_ref());
        let module_mod_index = build_erf_index(module_mod.as_ref());
        Ok(Self {
            module_root,
            dialog_erf,
            dialog_erf_index,
            supplemental_rim,
            supplemental_rim_index,
            main_rim,
            main_rim_index,
            main_rim_source,
            module_mod,
            module_mod_index,
        })
    }

    /// Returns the module root name used by this composite view.
    pub fn module_root(&self) -> &str {
        &self.module_root
    }

    /// Yields every resource of `resource_type` across all source
    /// archives in composite-precedence order (dialog ERF first, then
    /// supplemental RIM, then main / area RIM, then module mod).
    ///
    /// Each yielded tuple is `(resref, data, source)` where `source`
    /// identifies which archive part contributed the hit. Iteration
    /// does **not** dedup by resref; a resource that appears in
    /// multiple parts yields once per part. Callers that want a
    /// deduplicated view (matching [`Self::resolve`]'s "first hit
    /// wins" semantic) can layer their own seen-set on top.
    pub fn iter_resources(
        &self,
        resource_type: ResourceTypeCode,
    ) -> impl Iterator<Item = (ResRef, &[u8], CompositeModuleSource)> + '_ {
        let dialog = self.dialog_erf.iter().flat_map(move |erf| {
            erf.resources
                .iter()
                .filter(move |r| r.resource_type == resource_type)
                .map(|r| {
                    (
                        r.resref,
                        r.data.as_slice(),
                        CompositeModuleSource::DialogErf,
                    )
                })
        });
        let supplemental = self.supplemental_rim.iter().flat_map(move |rim| {
            rim.resources
                .iter()
                .filter(move |r| r.resource_type == resource_type)
                .map(|r| {
                    (
                        r.resref,
                        r.data.as_slice(),
                        CompositeModuleSource::SupplementalRim,
                    )
                })
        });
        let main_source = self
            .main_rim_source
            .unwrap_or(CompositeModuleSource::MainRim);
        let main = self.main_rim.iter().flat_map(move |rim| {
            rim.resources
                .iter()
                .filter(move |r| r.resource_type == resource_type)
                .map(move |r| (r.resref, r.data.as_slice(), main_source))
        });
        let module_mod = self.module_mod.iter().flat_map(move |erf| {
            erf.resources
                .iter()
                .filter(move |r| r.resource_type == resource_type)
                .map(|r| {
                    (
                        r.resref,
                        r.data.as_slice(),
                        CompositeModuleSource::ModuleMod,
                    )
                })
        });
        dialog.chain(supplemental).chain(main).chain(module_mod)
    }

    /// Returns `true` when the specified source archive is present.
    pub fn has_source(&self, source: CompositeModuleSource) -> bool {
        match source {
            CompositeModuleSource::DialogErf => self.dialog_erf.is_some(),
            CompositeModuleSource::SupplementalRim => self.supplemental_rim.is_some(),
            CompositeModuleSource::AreaRim => {
                self.main_rim_source == Some(CompositeModuleSource::AreaRim)
            }
            CompositeModuleSource::AreaExtendedRim => {
                self.main_rim_source == Some(CompositeModuleSource::AreaExtendedRim)
            }
            CompositeModuleSource::MainRim => {
                self.main_rim_source == Some(CompositeModuleSource::MainRim)
            }
            CompositeModuleSource::ModuleMod => self.module_mod.is_some(),
        }
    }

    /// Resolves a resource using composite precedence.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = %resref, resource_type = resource_type.raw_id())))]
    pub fn resolve(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Option<ResolvedResource<'_>> {
        let key = (*resref, resource_type);

        if let Some(dialog_erf) = &self.dialog_erf {
            if let Some(&i) = self.dialog_erf_index.get(&key) {
                let resource = &dialog_erf.resources[i];
                trace_debug!(source = ?CompositeModuleSource::DialogErf, data_len = resource.data.len(), "composite module hit");
                return Some(ResolvedResource {
                    source: CompositeModuleSource::DialogErf,
                    resref: *resref,
                    resource_type,
                    data: resource.data.as_slice(),
                });
            }
        }

        if let Some(supplemental_rim) = &self.supplemental_rim {
            if let Some(&i) = self.supplemental_rim_index.get(&key) {
                let resource = &supplemental_rim.resources[i];
                trace_debug!(source = ?CompositeModuleSource::SupplementalRim, data_len = resource.data.len(), "composite module hit");
                return Some(ResolvedResource {
                    source: CompositeModuleSource::SupplementalRim,
                    resref: *resref,
                    resource_type,
                    data: resource.data.as_slice(),
                });
            }
        }

        if let Some(main_rim) = &self.main_rim {
            if let Some(&i) = self.main_rim_index.get(&key) {
                let resource = &main_rim.resources[i];
                let source = self
                    .main_rim_source
                    .unwrap_or(CompositeModuleSource::MainRim);
                trace_debug!(source = ?source, data_len = resource.data.len(), "composite module hit");
                return Some(ResolvedResource {
                    source,
                    resref: *resref,
                    resource_type,
                    data: resource.data.as_slice(),
                });
            }
        }

        if let Some(module_mod) = &self.module_mod {
            if let Some(&i) = self.module_mod_index.get(&key) {
                let resource = &module_mod.resources[i];
                trace_debug!(source = ?CompositeModuleSource::ModuleMod, data_len = resource.data.len(), "composite module hit");
                return Some(ResolvedResource {
                    source: CompositeModuleSource::ModuleMod,
                    resref: *resref,
                    resource_type,
                    data: resource.data.as_slice(),
                });
            }
        }

        trace_debug!("composite module miss");
        None
    }

    /// Resolves a resource from raw query values.
    ///
    /// The `resref` value is validated before lookup.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = resref, resource_type = resource_type_id)))]
    #[doc(hidden)]
    pub fn resolve_raw(
        &self,
        resref: &str,
        resource_type_id: u16,
    ) -> Result<Option<ResolvedResource<'_>>, CompositeModuleError> {
        let resref = ResRef::new(resref).map_err(|source| CompositeModuleError::InvalidResRef {
            value: resref.to_string(),
            source,
        })?;
        Ok(self.resolve(&resref, ResourceTypeCode::from_raw_id(resource_type_id)))
    }
}

/// Errors returned by [`CompositeModule`] constructors and lookups.
#[derive(Debug, Error)]
pub enum CompositeModuleError {
    /// A filesystem read failed while loading a module part.
    #[error("failed to read {source_kind:?} at `{}`: {source}", path.display())]
    Io {
        /// Source I/O error.
        #[source]
        source: std::io::Error,
        /// Path that failed to read.
        path: PathBuf,
        /// Source kind being loaded.
        source_kind: CompositeModuleSource,
    },
    /// A RIM source failed to parse.
    #[error("failed to parse {source_kind:?} as RIM: {source}")]
    ParseRim {
        /// Source parse error.
        #[source]
        source: RimBinaryError,
        /// Source kind being parsed.
        source_kind: CompositeModuleSource,
    },
    /// An ERF source failed to parse.
    #[error("failed to parse {source_kind:?} as ERF: {source}")]
    ParseErf {
        /// Source parse error.
        #[source]
        source: ErfBinaryError,
        /// Source kind being parsed.
        source_kind: CompositeModuleSource,
    },
    /// Query `resref` failed validation.
    #[error("invalid resource query resref `{value}`: {source}")]
    InvalidResRef {
        /// Original query value.
        value: String,
        /// Validation error.
        #[source]
        source: ResRefError,
    },
    /// No canonical module source file was present.
    #[error("module `{module_root}` has no available source files (`.rim`, `_a.rim`, `_adx.rim`, `_s.rim`, `_dlg.erf`, `.mod`)")]
    MissingAllSources {
        /// Module root that was requested.
        module_root: String,
    },
}

/// Builds an `(ResRef, ResourceTypeCode) -> index` lookup for ERF resources.
fn build_erf_index(erf: Option<&Erf>) -> ArchiveIndex {
    let Some(erf) = erf else {
        return HashMap::new();
    };
    let mut index = HashMap::with_capacity(erf.resources.len());
    for (i, resource) in erf.resources.iter().enumerate() {
        index
            .entry((resource.resref, resource.resource_type))
            .or_insert(i);
    }
    index
}

/// Builds an `(ResRef, ResourceTypeCode) -> index` lookup for RIM resources.
fn build_rim_index(rim: Option<&Rim>) -> ArchiveIndex {
    let Some(rim) = rim else {
        return HashMap::new();
    };
    let mut index = HashMap::with_capacity(rim.resources.len());
    for (i, resource) in rim.resources.iter().enumerate() {
        index
            .entry((resource.resref, resource.resource_type))
            .or_insert(i);
    }
    index
}

fn load_optional_rim(
    directory: &Path,
    module_root: &str,
    source_kind: CompositeModuleSource,
) -> Result<Option<Rim>, CompositeModuleError> {
    let file_name = format!("{module_root}{}", source_kind.suffix());
    let Some(path) = find_case_insensitive_file(directory, &file_name).map_err(|source| {
        CompositeModuleError::Io {
            source,
            path: directory.join(&file_name),
            source_kind,
        }
    })?
    else {
        trace_debug!(source = ?source_kind, "composite source file not found");
        return Ok(None);
    };
    trace_debug!(source = ?source_kind, path = %path.display(), "reading composite source file");
    let bytes = std::fs::read(&path).map_err(|source| CompositeModuleError::Io {
        source,
        path: path.clone(),
        source_kind,
    })?;
    read_rim_from_bytes(&bytes)
        .map(Some)
        .map_err(|source| CompositeModuleError::ParseRim {
            source,
            source_kind,
        })
}

fn load_optional_erf(
    directory: &Path,
    module_root: &str,
    source_kind: CompositeModuleSource,
) -> Result<Option<Erf>, CompositeModuleError> {
    let file_name = format!("{module_root}{}", source_kind.suffix());
    let Some(path) = find_case_insensitive_file(directory, &file_name).map_err(|source| {
        CompositeModuleError::Io {
            source,
            path: directory.join(&file_name),
            source_kind,
        }
    })?
    else {
        trace_debug!(source = ?source_kind, "composite source file not found");
        return Ok(None);
    };
    trace_debug!(source = ?source_kind, path = %path.display(), "reading composite source file");
    let bytes = std::fs::read(&path).map_err(|source| CompositeModuleError::Io {
        source,
        path: path.clone(),
        source_kind,
    })?;
    read_erf_from_bytes(&bytes)
        .map(Some)
        .map_err(|source| CompositeModuleError::ParseErf {
            source,
            source_kind,
        })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use rakata_core::ResRef;
    use rakata_core::{ResourceType, ResourceTypeCode};
    use rakata_formats::{write_erf_to_vec, write_rim_to_vec, ErfFileType};
    use tempfile::TempDir;

    use super::{CompositeModule, CompositeModuleError, CompositeModuleSource};

    fn sample_main_rim(payload: &[u8]) -> rakata_formats::Rim {
        let mut rim = rakata_formats::Rim::new();
        rim.push_resource(
            ResRef::new("module").expect("valid resref"),
            ResourceTypeCode::from(ResourceType::Dlg),
            payload.to_vec(),
        );
        rim
    }

    fn sample_supplemental_rim(payload: &[u8]) -> rakata_formats::Rim {
        let mut rim = rakata_formats::Rim::new();
        rim.push_resource(
            ResRef::new("module").expect("valid resref"),
            ResourceTypeCode::from(ResourceType::Dlg),
            payload.to_vec(),
        );
        rim
    }

    fn sample_dialog_erf(payload: &[u8]) -> rakata_formats::Erf {
        let mut erf = rakata_formats::Erf::new(ErfFileType::Erf);
        erf.push_resource(
            ResRef::new("module").expect("valid resref"),
            ResourceTypeCode::from(ResourceType::Dlg),
            payload.to_vec(),
        );
        erf
    }

    fn sample_module_mod(payload: &[u8]) -> rakata_formats::Erf {
        let mut erf = rakata_formats::Erf::new(ErfFileType::Mod);
        erf.push_resource(
            ResRef::new("module").expect("valid resref"),
            ResourceTypeCode::from(ResourceType::Dlg),
            payload.to_vec(),
        );
        erf
    }

    fn temp_test_dir() -> TempDir {
        TempDir::new().expect("create tempdir")
    }

    #[test]
    fn resolve_prefers_dialog_over_supplemental_and_main() {
        let module = CompositeModule::from_archives(
            "m01aa",
            Some(sample_main_rim(b"main")),
            Some(sample_supplemental_rim(b"supp")),
            Some(sample_dialog_erf(b"dlg")),
        )
        .expect("composite should build");

        let resref = ResRef::new("module").expect("valid resref");
        let resolved = module
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("resource should resolve");
        assert_eq!(resolved.source, CompositeModuleSource::DialogErf);
        assert_eq!(resolved.data, b"dlg");
    }

    #[test]
    fn resolve_prefers_supplemental_when_dialog_missing() {
        let module = CompositeModule::from_archives(
            "m01aa",
            Some(sample_main_rim(b"main")),
            Some(sample_supplemental_rim(b"supp")),
            None,
        )
        .expect("composite should build");

        let resref = ResRef::new("module").expect("valid resref");
        let resolved = module
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("resource should resolve");
        assert_eq!(resolved.source, CompositeModuleSource::SupplementalRim);
        assert_eq!(resolved.data, b"supp");
    }

    #[test]
    fn resolve_falls_back_to_main() {
        let module =
            CompositeModule::from_archives("m01aa", Some(sample_main_rim(b"main")), None, None)
                .expect("composite should build");

        let resref = ResRef::new("module").expect("valid resref");
        let resolved = module
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("resource should resolve");
        assert_eq!(resolved.source, CompositeModuleSource::MainRim);
        assert_eq!(resolved.data, b"main");
    }

    #[test]
    fn resolve_falls_back_to_mod_when_other_parts_missing() {
        let module = CompositeModule::from_archives_with_mod(
            "m01aa",
            None,
            None,
            None,
            Some(sample_module_mod(b"mod")),
        )
        .expect("composite should build");

        let resref = ResRef::new("module").expect("valid resref");
        let resolved = module
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("resource should resolve");
        assert_eq!(resolved.source, CompositeModuleSource::ModuleMod);
        assert_eq!(resolved.data, b"mod");
    }

    #[test]
    fn resolve_prefers_main_rim_over_mod() {
        let module = CompositeModule::from_archives_with_mod(
            "m01aa",
            Some(sample_main_rim(b"main")),
            None,
            None,
            Some(sample_module_mod(b"mod")),
        )
        .expect("composite should build");

        let resref = ResRef::new("module").expect("valid resref");
        let resolved = module
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("resource should resolve");
        assert_eq!(resolved.source, CompositeModuleSource::MainRim);
        assert_eq!(resolved.data, b"main");
    }

    #[test]
    fn resolve_returns_none_when_not_found() {
        let module =
            CompositeModule::from_archives("m01aa", Some(sample_main_rim(b"main")), None, None)
                .expect("composite should build");

        let resref = ResRef::new("missing").expect("valid resref");
        assert!(module
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .is_none());
    }

    #[test]
    fn resolve_raw_validates_resref() {
        let module =
            CompositeModule::from_archives("m01aa", Some(sample_main_rim(b"main")), None, None)
                .expect("composite should build");

        // Characters with no Windows-1252 mapping (CJK, emoji) are
        // the only resref inputs the validator still rejects post
        // engine audit. See resref.rs for the full rule set.
        let err = module
            .resolve_raw("名前", ResourceType::Dlg.type_id())
            .expect_err("invalid resref must fail");
        assert!(matches!(err, CompositeModuleError::InvalidResRef { .. }));
    }

    #[test]
    fn from_archives_requires_at_least_one_source() {
        let err = CompositeModule::from_archives("m01aa", None, None, None)
            .expect_err("empty sources should fail");
        assert!(matches!(
            err,
            CompositeModuleError::MissingAllSources { .. }
        ));
    }

    #[test]
    fn load_from_directory_parses_present_sources() {
        let temp = temp_test_dir();
        let dir = temp.path();
        let root = "m01aa";
        let main_bytes = write_rim_to_vec(&sample_main_rim(b"main")).expect("main rim bytes");
        let supp_bytes =
            write_rim_to_vec(&sample_supplemental_rim(b"supp")).expect("supplemental rim bytes");
        let dlg_bytes = write_erf_to_vec(&sample_dialog_erf(b"dlg")).expect("dialog erf bytes");

        fs::write(dir.join(format!("{root}.rim")), main_bytes).expect("write main rim");
        fs::write(dir.join(format!("{root}_s.rim")), supp_bytes).expect("write supplemental rim");
        fs::write(dir.join(format!("{root}_dlg.erf")), dlg_bytes).expect("write dialog erf");

        let module = CompositeModule::load_from_directory(dir, root).expect("load composite");
        let resref = ResRef::new("module").expect("valid resref");
        let resolved = module
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("resource should resolve");
        assert_eq!(resolved.source, CompositeModuleSource::DialogErf);
        assert_eq!(resolved.data, b"dlg");
    }

    #[test]
    fn load_from_directory_prefers_mod_over_supplemental_fallback() {
        let temp = temp_test_dir();
        let dir = temp.path();
        let root = "m01aa";
        let main_bytes = write_rim_to_vec(&sample_main_rim(b"main")).expect("main rim bytes");
        let supp_bytes =
            write_rim_to_vec(&sample_supplemental_rim(b"supp")).expect("supplemental rim bytes");
        let mod_bytes = write_erf_to_vec(&sample_module_mod(b"mod")).expect("module mod bytes");

        fs::write(dir.join(format!("{root}.rim")), main_bytes).expect("write main rim");
        fs::write(dir.join(format!("{root}_s.rim")), supp_bytes).expect("write supplemental rim");
        fs::write(dir.join(format!("{root}.mod")), mod_bytes).expect("write module mod");

        let module = CompositeModule::load_from_directory(dir, root).expect("load composite");
        assert!(module.has_source(CompositeModuleSource::ModuleMod));
        assert!(!module.has_source(CompositeModuleSource::SupplementalRim));

        let resref = ResRef::new("module").expect("valid resref");
        let resolved = module
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("resource should resolve");
        assert_eq!(resolved.source, CompositeModuleSource::MainRim);
        assert_eq!(resolved.data, b"main");
    }

    #[test]
    fn load_from_directory_prefers_area_rim_over_main_rim() {
        let temp = temp_test_dir();
        let dir = temp.path();
        let root = "m01aa";
        let main_bytes = write_rim_to_vec(&sample_main_rim(b"main")).expect("main rim bytes");
        let area_bytes = write_rim_to_vec(&sample_main_rim(b"area")).expect("area rim bytes");

        fs::write(dir.join(format!("{root}.rim")), main_bytes).expect("write main rim");
        fs::write(dir.join(format!("{root}_a.rim")), area_bytes).expect("write area rim");

        let module = CompositeModule::load_from_directory(dir, root).expect("load composite");
        assert!(module.has_source(CompositeModuleSource::AreaRim));
        assert!(!module.has_source(CompositeModuleSource::MainRim));

        let resref = ResRef::new("module").expect("valid resref");
        let resolved = module
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("resource should resolve");
        assert_eq!(resolved.source, CompositeModuleSource::AreaRim);
        assert_eq!(resolved.data, b"area");
    }

    #[test]
    fn load_from_directory_uses_area_extended_when_area_missing() {
        let temp = temp_test_dir();
        let dir = temp.path();
        let root = "m01aa";
        let main_bytes = write_rim_to_vec(&sample_main_rim(b"main")).expect("main rim bytes");
        let area_extended_bytes =
            write_rim_to_vec(&sample_main_rim(b"adx")).expect("area-extended rim bytes");

        fs::write(dir.join(format!("{root}.rim")), main_bytes).expect("write main rim");
        fs::write(dir.join(format!("{root}_adx.rim")), area_extended_bytes)
            .expect("write area-extended rim");

        let module = CompositeModule::load_from_directory(dir, root).expect("load composite");
        assert!(module.has_source(CompositeModuleSource::AreaExtendedRim));
        assert!(!module.has_source(CompositeModuleSource::AreaRim));
        assert!(!module.has_source(CompositeModuleSource::MainRim));

        let resref = ResRef::new("module").expect("valid resref");
        let resolved = module
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("resource should resolve");
        assert_eq!(resolved.source, CompositeModuleSource::AreaExtendedRim);
        assert_eq!(resolved.data, b"adx");
    }

    #[test]
    fn load_from_directory_prefers_area_over_area_extended() {
        let temp = temp_test_dir();
        let dir = temp.path();
        let root = "m01aa";
        let area_bytes = write_rim_to_vec(&sample_main_rim(b"area")).expect("area rim bytes");
        let area_extended_bytes =
            write_rim_to_vec(&sample_main_rim(b"adx")).expect("area-extended rim bytes");

        fs::write(dir.join(format!("{root}_a.rim")), area_bytes).expect("write area rim");
        fs::write(dir.join(format!("{root}_adx.rim")), area_extended_bytes)
            .expect("write area-extended rim");

        let module = CompositeModule::load_from_directory(dir, root).expect("load composite");
        assert!(module.has_source(CompositeModuleSource::AreaRim));
        assert!(!module.has_source(CompositeModuleSource::AreaExtendedRim));

        let resref = ResRef::new("module").expect("valid resref");
        let resolved = module
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("resource should resolve");
        assert_eq!(resolved.source, CompositeModuleSource::AreaRim);
        assert_eq!(resolved.data, b"area");
    }

    #[test]
    fn load_from_directory_matches_source_files_case_insensitively() {
        let temp = temp_test_dir();
        let dir = temp.path();
        let root = "m01aa";
        let main_bytes = write_rim_to_vec(&sample_main_rim(b"main")).expect("main rim bytes");

        fs::write(dir.join("M01AA.RIM"), main_bytes).expect("write upper-case source file");

        let module = CompositeModule::load_from_directory(dir, root).expect("load composite");
        let resref = ResRef::new("module").expect("valid resref");
        let resolved = module
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("resource should resolve");
        assert_eq!(resolved.source, CompositeModuleSource::MainRim);
        assert_eq!(resolved.data, b"main");
    }

    #[test]
    fn load_from_directory_uses_deterministic_case_collision_tiebreak() {
        let temp = temp_test_dir();
        let dir = temp.path();
        let root = "m01aa";
        let lower_bytes = write_rim_to_vec(&sample_main_rim(b"lower")).expect("lower bytes");
        let upper_bytes = write_rim_to_vec(&sample_main_rim(b"upper")).expect("upper bytes");

        fs::write(dir.join("m01aa.rim"), lower_bytes).expect("write lower-case source file");
        // Some filesystems are case-insensitive and cannot store both names.
        if fs::write(dir.join("M01AA.RIM"), upper_bytes).is_err() {
            return;
        }

        let module = CompositeModule::load_from_directory(dir, root).expect("load composite");
        let resref = ResRef::new("module").expect("valid resref");
        let resolved = module
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("resource should resolve");

        // Tie-break rule prefers lexicographically-first original name when
        // lowercase keys are equal (`M01AA.RIM` before `m01aa.rim`).
        assert_eq!(resolved.data, b"upper");
    }
}
