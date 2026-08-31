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

use std::fs::File;
use std::path::{Path, PathBuf};

use rakata_core::fs::find_case_insensitive_file;
use rakata_core::ResourceTypeCode;
use rakata_core::{ResRef, ResRefError};
use rakata_formats::erf::ErfIndex;
use rakata_formats::rim::RimIndex;
use rakata_formats::{ErfBinaryError, RimBinaryError};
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
pub struct ResolvedResource {
    /// Source archive where this resource was found.
    pub source: CompositeModuleSource,
    /// Canonical query resref.
    pub resref: ResRef,
    /// Raw on-disk resource type code.
    pub resource_type: ResourceTypeCode,
    /// Payload bytes, read on demand from the source archive.
    pub data: Vec<u8>,
}

/// Read health of one archive part inside a mounted module.
///
/// Reports counts only. Whether `unreadable == total` means a misdetected
/// container rather than scattered damage is the consumer's call: a mount
/// that reports every entry unreadable is describing a systemic problem, one
/// that reports a handful is describing local corruption, and this type
/// deliberately does not decide which.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartHealth {
    /// Which archive part this describes.
    pub source: CompositeModuleSource,
    /// Entries whose declared bytes cannot be read.
    pub unreadable: usize,
    /// Entries the part declares in total.
    pub total: usize,
}

impl PartHealth {
    /// Returns whether every entry in the part is unreadable.
    ///
    /// True only for a non-empty part, so an empty archive does not read as
    /// systemically broken.
    pub fn is_wholly_unreadable(&self) -> bool {
        self.total > 0 && self.unreadable == self.total
    }
}

/// In-memory composite module made of optional RIM/ERF parts.
// Not Clone: the archive indexes own file handles, and nothing clones a
// mounted module. Sharing one would want an Arc, not a duplicate table.
#[derive(Debug)]
pub struct CompositeModule {
    module_root: String,
    dialog_erf: Option<ErfIndex<File>>,
    supplemental_rim: Option<RimIndex<File>>,
    main_rim: Option<RimIndex<File>>,
    main_rim_source: Option<CompositeModuleSource>,
    module_mod: Option<ErfIndex<File>>,
}

impl CompositeModule {
    /// Loads a composite module from a directory and module root name.
    ///
    /// Missing source files are treated as absent module parts.
    /// At least one of the three canonical part files must exist.
    ///
    /// # Errors
    ///
    /// [`CompositeModuleError::MissingAllSources`] when none of the three
    /// parts is there, which is how a name that is not a module reports
    /// itself.
    /// [`CompositeModuleError::Io`] when a part exists and will not read, and
    /// [`ParseRim`](CompositeModuleError::ParseRim) or
    /// [`ParseErf`](CompositeModuleError::ParseErf) when one reads and is not
    /// the archive its extension claims. Each names the part that failed, so
    /// one damaged file does not read as a missing module.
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

        Ok(Self {
            module_root,
            dialog_erf,
            supplemental_rim,
            main_rim,
            main_rim_source,
            module_mod,
        })
    }

    /// Returns the module root name used by this composite view.
    pub fn module_root(&self) -> &str {
        &self.module_root
    }

    /// Reports, per present part, how many entries cannot be read.
    ///
    /// Whatever mounts a module is expected to surface this rather than let a
    /// partially-readable module pass as intact.
    pub fn health(&self) -> Vec<PartHealth> {
        let main_source = self
            .main_rim_source
            .unwrap_or(CompositeModuleSource::MainRim);
        let mut health = Vec::new();
        if let Some(index) = &self.dialog_erf {
            health.push(PartHealth {
                source: CompositeModuleSource::DialogErf,
                unreadable: index.defects().count(),
                total: index.len(),
            });
        }
        if let Some(index) = &self.supplemental_rim {
            health.push(PartHealth {
                source: CompositeModuleSource::SupplementalRim,
                unreadable: index.defects().count(),
                total: index.len(),
            });
        }
        if let Some(index) = &self.main_rim {
            health.push(PartHealth {
                source: main_source,
                unreadable: index.defects().count(),
                total: index.len(),
            });
        }
        if let Some(index) = &self.module_mod {
            health.push(PartHealth {
                source: CompositeModuleSource::ModuleMod,
                unreadable: index.defects().count(),
                total: index.len(),
            });
        }
        health
    }

    /// Returns whether any part holds an entry that cannot be read.
    pub fn has_unreadable_entries(&self) -> bool {
        self.health().iter().any(|part| part.unreadable > 0)
    }

    /// Yields every resource of `resource_type` across all source
    /// archives in composite-precedence order (dialog ERF first, then
    /// supplemental RIM, then main / area RIM, then module mod).
    ///
    /// Each item is `(resref, data, source)` where `source` identifies which
    /// archive part contributed the hit, and `data` is read from disk as the
    /// item is yielded. Iteration does **not** dedup by resref; a resource
    /// present in several parts yields once per part. Callers wanting the
    /// deduplicated view (matching [`Self::resolve`]'s first-hit-wins rule)
    /// layer their own seen-set on top.
    ///
    /// An item is `Err` when its bytes cannot be read; iteration continues,
    /// so one damaged entry does not truncate the walk.
    pub fn iter_resources(
        &self,
        resource_type: ResourceTypeCode,
    ) -> impl Iterator<Item = Result<(ResRef, Vec<u8>, CompositeModuleSource), CompositeModuleError>> + '_
    {
        let main_source = self
            .main_rim_source
            .unwrap_or(CompositeModuleSource::MainRim);

        let dialog = erf_items(
            self.dialog_erf.as_ref(),
            resource_type,
            CompositeModuleSource::DialogErf,
        );
        let supplemental = rim_items(
            self.supplemental_rim.as_ref(),
            resource_type,
            CompositeModuleSource::SupplementalRim,
        );
        let main = rim_items(self.main_rim.as_ref(), resource_type, main_source);
        let module_mod = erf_items(
            self.module_mod.as_ref(),
            resource_type,
            CompositeModuleSource::ModuleMod,
        );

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
    ///
    /// Returns `Ok(None)` when no source archive holds it.
    ///
    /// # Errors
    ///
    /// Only when a matching entry exists and its bytes cannot be read, so an
    /// error here means a damaged archive rather than a miss.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = %resref, resource_type = resource_type.raw_id())))]
    pub fn resolve(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Result<Option<ResolvedResource>, CompositeModuleError> {
        if let Some(erf) = &self.dialog_erf {
            if let Some(data) =
                read_erf(erf, resref, resource_type, CompositeModuleSource::DialogErf)?
            {
                return Ok(Some(hit(
                    CompositeModuleSource::DialogErf,
                    resref,
                    resource_type,
                    data,
                )));
            }
        }
        if let Some(rim) = &self.supplemental_rim {
            if let Some(data) = read_rim(
                rim,
                resref,
                resource_type,
                CompositeModuleSource::SupplementalRim,
            )? {
                return Ok(Some(hit(
                    CompositeModuleSource::SupplementalRim,
                    resref,
                    resource_type,
                    data,
                )));
            }
        }
        if let Some(rim) = &self.main_rim {
            let source = self
                .main_rim_source
                .unwrap_or(CompositeModuleSource::MainRim);
            if let Some(data) = read_rim(rim, resref, resource_type, source)? {
                return Ok(Some(hit(source, resref, resource_type, data)));
            }
        }
        if let Some(erf) = &self.module_mod {
            if let Some(data) =
                read_erf(erf, resref, resource_type, CompositeModuleSource::ModuleMod)?
            {
                return Ok(Some(hit(
                    CompositeModuleSource::ModuleMod,
                    resref,
                    resource_type,
                    data,
                )));
            }
        }
        trace_debug!("composite module miss");
        Ok(None)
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
    ) -> Result<Option<ResolvedResource>, CompositeModuleError> {
        let resref = ResRef::new(resref).map_err(|source| CompositeModuleError::InvalidResRef {
            value: resref.to_string(),
            source,
        })?;
        self.resolve(&resref, ResourceTypeCode::from_raw_id(resource_type_id))
    }
}

/// Builds a resolution hit.
fn hit(
    source: CompositeModuleSource,
    resref: &ResRef,
    resource_type: ResourceTypeCode,
    data: Vec<u8>,
) -> ResolvedResource {
    trace_debug!(source = ?source, data_len = data.len(), "composite module hit");
    ResolvedResource {
        source,
        resref: *resref,
        resource_type,
        data,
    }
}

/// Reads one resource out of an ERF part.
fn read_erf(
    index: &ErfIndex<File>,
    resref: &ResRef,
    resource_type: ResourceTypeCode,
    source_kind: CompositeModuleSource,
) -> Result<Option<Vec<u8>>, CompositeModuleError> {
    index
        .resolve(resref, resource_type)
        .map_err(|source| CompositeModuleError::ParseErf {
            source,
            source_kind,
        })
}

/// Reads one resource out of a RIM part.
fn read_rim(
    index: &RimIndex<File>,
    resref: &ResRef,
    resource_type: ResourceTypeCode,
    source_kind: CompositeModuleSource,
) -> Result<Option<Vec<u8>>, CompositeModuleError> {
    index
        .resolve(resref, resource_type)
        .map_err(|source| CompositeModuleError::ParseRim {
            source,
            source_kind,
        })
}

/// Yields typed items out of an optional ERF part.
fn erf_items(
    index: Option<&ErfIndex<File>>,
    resource_type: ResourceTypeCode,
    source_kind: CompositeModuleSource,
) -> impl Iterator<Item = Result<(ResRef, Vec<u8>, CompositeModuleSource), CompositeModuleError>> + '_
{
    index.into_iter().flat_map(move |index| {
        index
            .entries()
            .iter()
            .enumerate()
            .filter(move |(_, entry)| entry.resource_type == resource_type)
            .map(move |(position, entry)| {
                index
                    .read_entry(position)
                    .map(|data| (entry.resref, data, source_kind))
                    .map_err(|source| CompositeModuleError::ParseErf {
                        source,
                        source_kind,
                    })
            })
    })
}

/// Yields typed items out of an optional RIM part.
fn rim_items(
    index: Option<&RimIndex<File>>,
    resource_type: ResourceTypeCode,
    source_kind: CompositeModuleSource,
) -> impl Iterator<Item = Result<(ResRef, Vec<u8>, CompositeModuleSource), CompositeModuleError>> + '_
{
    index.into_iter().flat_map(move |index| {
        index
            .entries()
            .iter()
            .enumerate()
            .filter(move |(_, entry)| entry.resource_type == resource_type)
            .map(move |(position, entry)| {
                index
                    .read_entry(position)
                    .map(|data| (entry.resref, data, source_kind))
                    .map_err(|source| CompositeModuleError::ParseRim {
                        source,
                        source_kind,
                    })
            })
    })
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
/// Builds an `(ResRef, ResourceTypeCode) -> index` lookup for RIM resources.
fn load_optional_rim(
    directory: &Path,
    module_root: &str,
    source_kind: CompositeModuleSource,
) -> Result<Option<RimIndex<File>>, CompositeModuleError> {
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
    RimIndex::open(&path)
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
) -> Result<Option<ErfIndex<File>>, CompositeModuleError> {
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
    ErfIndex::open(&path)
        .map(Some)
        .map_err(|source| CompositeModuleError::ParseErf {
            source,
            source_kind,
        })
}

#[cfg(test)]
mod tests {
    use super::PartHealth;
    use std::fs;
    use std::path::Path;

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

    /// Writes the given module parts into `dir` under `root` and loads them.
    ///
    /// A composite module is defined by what sits on disk beside it, so tests
    /// build that layout rather than handing over pre-parsed archives.
    fn module_on_disk(
        dir: &Path,
        root: &str,
        main_rim: Option<rakata_formats::Rim>,
        supplemental_rim: Option<rakata_formats::Rim>,
        dialog_erf: Option<rakata_formats::Erf>,
        module_mod: Option<rakata_formats::Erf>,
    ) -> Result<CompositeModule, CompositeModuleError> {
        if let Some(rim) = main_rim {
            let bytes = write_rim_to_vec(&rim).expect("main rim bytes");
            fs::write(dir.join(format!("{root}.rim")), bytes).expect("write main rim");
        }
        if let Some(rim) = supplemental_rim {
            let bytes = write_rim_to_vec(&rim).expect("supplemental rim bytes");
            fs::write(dir.join(format!("{root}_s.rim")), bytes).expect("write supplemental rim");
        }
        if let Some(erf) = dialog_erf {
            let bytes = write_erf_to_vec(&erf).expect("dialog erf bytes");
            fs::write(dir.join(format!("{root}_dlg.erf")), bytes).expect("write dialog erf");
        }
        if let Some(erf) = module_mod {
            let bytes = write_erf_to_vec(&erf).expect("module mod bytes");
            fs::write(dir.join(format!("{root}.mod")), bytes).expect("write module mod");
        }
        CompositeModule::load_from_directory(dir, root)
    }

    #[test]
    fn resolve_prefers_dialog_over_supplemental_and_main() {
        let temp = temp_test_dir();
        let module = module_on_disk(
            temp.path(),
            "m01aa",
            Some(sample_main_rim(b"main")),
            Some(sample_supplemental_rim(b"supp")),
            Some(sample_dialog_erf(b"dlg")),
            None,
        )
        .expect("composite should build");

        let resref = ResRef::new("module").expect("valid resref");
        let resolved = module
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("read should succeed")
            .expect("resource should resolve");
        assert_eq!(resolved.source, CompositeModuleSource::DialogErf);
        assert_eq!(resolved.data, b"dlg");
    }

    #[test]
    fn resolve_prefers_supplemental_when_dialog_missing() {
        let temp = temp_test_dir();
        let module = module_on_disk(
            temp.path(),
            "m01aa",
            Some(sample_main_rim(b"main")),
            Some(sample_supplemental_rim(b"supp")),
            None,
            None,
        )
        .expect("composite should build");

        let resref = ResRef::new("module").expect("valid resref");
        let resolved = module
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("read should succeed")
            .expect("resource should resolve");
        assert_eq!(resolved.source, CompositeModuleSource::SupplementalRim);
        assert_eq!(resolved.data, b"supp");
    }

    #[test]
    fn resolve_falls_back_to_main() {
        let temp = temp_test_dir();
        let module = module_on_disk(
            temp.path(),
            "m01aa",
            Some(sample_main_rim(b"main")),
            None,
            None,
            None,
        )
        .expect("composite should build");

        let resref = ResRef::new("module").expect("valid resref");
        let resolved = module
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("read should succeed")
            .expect("resource should resolve");
        assert_eq!(resolved.source, CompositeModuleSource::MainRim);
        assert_eq!(resolved.data, b"main");
    }

    #[test]
    fn resolve_falls_back_to_mod_when_other_parts_missing() {
        let temp = temp_test_dir();
        let module = module_on_disk(
            temp.path(),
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
            .expect("read should succeed")
            .expect("resource should resolve");
        assert_eq!(resolved.source, CompositeModuleSource::ModuleMod);
        assert_eq!(resolved.data, b"mod");
    }

    #[test]
    fn resolve_prefers_main_rim_over_mod() {
        let temp = temp_test_dir();
        let module = module_on_disk(
            temp.path(),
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
            .expect("read should succeed")
            .expect("resource should resolve");
        assert_eq!(resolved.source, CompositeModuleSource::MainRim);
        assert_eq!(resolved.data, b"main");
    }

    #[test]
    fn resolve_returns_none_when_not_found() {
        let temp = temp_test_dir();
        let module = module_on_disk(
            temp.path(),
            "m01aa",
            Some(sample_main_rim(b"main")),
            None,
            None,
            None,
        )
        .expect("composite should build");

        let resref = ResRef::new("missing").expect("valid resref");
        assert!(module
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("read should succeed")
            .is_none());
    }

    #[test]
    fn resolve_raw_validates_resref() {
        let temp = temp_test_dir();
        let module = module_on_disk(
            temp.path(),
            "m01aa",
            Some(sample_main_rim(b"main")),
            None,
            None,
            None,
        )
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
    fn a_full_layout_with_a_mod_keeps_precedence_and_drops_supplemental() {
        // Every part present at once, built on disk rather than from parts
        // handed in directly: that shortcut can assemble combinations the
        // loader never produces, so it pins nothing about real behaviour.
        let temp = temp_test_dir();
        let module = module_on_disk(
            temp.path(),
            "m01aa",
            Some(sample_main_rim(b"main")),
            Some(sample_supplemental_rim(b"supp")),
            Some(sample_dialog_erf(b"dlg")),
            Some(sample_module_mod(b"mod")),
        )
        .expect("composite should build");

        assert!(module.has_source(CompositeModuleSource::DialogErf));
        assert!(module.has_source(CompositeModuleSource::MainRim));
        assert!(module.has_source(CompositeModuleSource::ModuleMod));
        assert!(
            !module.has_source(CompositeModuleSource::SupplementalRim),
            "a present .mod suppresses the supplemental rim"
        );

        let resref = ResRef::new("module").expect("valid resref");
        let resolved = module
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("read should succeed")
            .expect("resource should resolve");
        assert_eq!(resolved.source, CompositeModuleSource::DialogErf);
        assert_eq!(resolved.data, b"dlg");
    }

    #[test]
    fn enumeration_yields_every_surviving_part_of_a_mod_layout() {
        let temp = temp_test_dir();
        let module = module_on_disk(
            temp.path(),
            "m01aa",
            Some(sample_main_rim(b"main")),
            Some(sample_supplemental_rim(b"supp")),
            Some(sample_dialog_erf(b"dlg")),
            Some(sample_module_mod(b"mod")),
        )
        .expect("composite should build");

        let items = module
            .iter_resources(ResourceTypeCode::from(ResourceType::Dlg))
            .collect::<Result<Vec<_>, _>>()
            .expect("enumeration should succeed");

        // One hit per surviving part, in precedence order, undeduplicated.
        let seen: Vec<_> = items
            .iter()
            .map(|(_, data, source)| (*source, data.clone()))
            .collect();
        assert_eq!(
            seen,
            vec![
                (CompositeModuleSource::DialogErf, b"dlg".to_vec()),
                (CompositeModuleSource::MainRim, b"main".to_vec()),
                (CompositeModuleSource::ModuleMod, b"mod".to_vec()),
            ]
        );
    }

    /// Points RIM key entry `index` at an offset past the end of the file.
    fn poison_rim_entry(bytes: &mut [u8], index: usize) {
        let keys_offset = usize::try_from(u32::from_le_bytes(
            bytes[16..20].try_into().expect("4-byte slice"),
        ))
        .expect("RIM key table offset fits in usize on any supported target");
        let field = keys_offset + index * 32 + 24;
        bytes[field..field + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    }

    #[test]
    fn a_healthy_module_reports_no_unreadable_entries() {
        let temp = temp_test_dir();
        let module = module_on_disk(
            temp.path(),
            "m01aa",
            Some(sample_main_rim(b"main")),
            None,
            None,
            None,
        )
        .expect("composite should build");

        let health = module.health();
        assert_eq!(health.len(), 1);
        assert_eq!(health[0].source, CompositeModuleSource::MainRim);
        assert_eq!(health[0].unreadable, 0);
        assert_eq!(health[0].total, 1);
        assert!(!health[0].is_wholly_unreadable());
        assert!(!module.has_unreadable_entries());
    }

    #[test]
    fn health_separates_systemic_breakage_from_scattered_damage() {
        // The distinction this reporting exists for: a part where every entry
        // is unreadable is describing a wrong-format read, not local damage.
        // Both look identical without the totals beside the counts.
        let temp = temp_test_dir();
        let dir = temp.path();
        let root = "m01aa";

        let mut main_bytes = write_rim_to_vec(&sample_main_rim(b"main")).expect("main rim bytes");
        poison_rim_entry(&mut main_bytes, 0);
        fs::write(dir.join(format!("{root}.rim")), main_bytes).expect("write main rim");

        let dlg_bytes = write_erf_to_vec(&sample_dialog_erf(b"dlg")).expect("dialog erf bytes");
        fs::write(dir.join(format!("{root}_dlg.erf")), dlg_bytes).expect("write dialog erf");

        let module = CompositeModule::load_from_directory(dir, root).expect("load composite");
        let health = module.health();

        let main = health
            .iter()
            .find(|part| part.source == CompositeModuleSource::MainRim)
            .expect("main rim reported");
        assert_eq!((main.unreadable, main.total), (1, 1));
        assert!(
            main.is_wholly_unreadable(),
            "a part with nothing readable must be distinguishable from partial damage"
        );

        let dialog = health
            .iter()
            .find(|part| part.source == CompositeModuleSource::DialogErf)
            .expect("dialog erf reported");
        assert_eq!((dialog.unreadable, dialog.total), (0, 1));
        assert!(!dialog.is_wholly_unreadable());

        // The module still mounts and the healthy part still serves.
        assert!(module.has_unreadable_entries());
        let resolved = module
            .resolve(
                &ResRef::new("module").expect("valid resref"),
                ResourceTypeCode::from(ResourceType::Dlg),
            )
            .expect("read should succeed")
            .expect("dialog part still resolves");
        assert_eq!(resolved.source, CompositeModuleSource::DialogErf);
    }

    #[test]
    fn an_empty_part_is_not_reported_as_wholly_unreadable() {
        let health = PartHealth {
            source: CompositeModuleSource::MainRim,
            unreadable: 0,
            total: 0,
        };

        assert!(!health.is_wholly_unreadable());
    }

    #[test]
    fn loading_requires_at_least_one_source() {
        let temp = temp_test_dir();
        let err = CompositeModule::load_from_directory(temp.path(), "m01aa")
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
            .expect("read should succeed")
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
            .expect("read should succeed")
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
            .expect("read should succeed")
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
            .expect("read should succeed")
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
            .expect("read should succeed")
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
            .expect("read should succeed")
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
            .expect("read should succeed")
            .expect("resource should resolve");

        // Tie-break rule prefers lexicographically-first original name when
        // lowercase keys are equal (`M01AA.RIM` before `m01aa.rim`).
        assert_eq!(resolved.data, b"upper");
    }
}
