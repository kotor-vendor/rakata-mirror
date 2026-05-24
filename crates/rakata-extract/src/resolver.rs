//! Shared resource resolver for ordered source families.
//!
//! The resolver composes multiple source families and performs first-match
//! lookups for `(resref, type)` in the provided precedence order.
//!
//! ## Initial Source Families
//! - Override (in-memory source model)
//! - Composite module (`.rim`, `_s.rim`, `_dlg.erf`)
//! - KEY/BIF archive pair
//!
//! ## Texture Sidecar Helper
//! - `Resolver::resolve_texture_with_txi` resolves a texture resource and then
//!   resolves an optional same-`resref` `TXI` sidecar using independent global
//!   source precedence ordering (no same-container/source coupling).
//! - `Resolver::resolve_tpc_with_txi_handoff` resolves and parses TPC container
//!   data, exposing header/payload/footer plus conservative embedded-body hints.
//!
//! ## Model Companion Helper
//! - `Resolver::resolve_mdl_with_mdx` resolves an MDL model resource and then
//!   resolves an optional same-`resref` MDX vertex data companion using
//!   independent global source precedence.
//! - `Resolver::resolve_mdl_with_mdx_handoff` resolves and parses the MDL model
//!   (with MDX vertex data applied if available).
//!
//! ## Case Sensitivity Policy
//! - Queries are case-insensitive via canonical `ResRef` normalization.
//! - Override collision handling is deterministic:
//! - canonical key: `(lowercase_resref, resource_type)`
//! - tie-break: keep first entry after deterministic source-label sorting
//! - later duplicates are retained in collision metadata and ignored for lookup

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rakata_core::fs::find_case_insensitive_directory;

use rakata_core::{ResRef, ResRefError};
use rakata_core::{ResourceId, ResourceType, ResourceTypeCode};
use rakata_formats::{
    read_dds_from_bytes, read_mdl_from_bytes, read_tga_from_bytes, read_tpc_from_bytes, Bif, Key,
    Mdl, MdlError, Tpc, TpcBinaryError,
};
use thiserror::Error;

use crate::composite_module::{CompositeModule, CompositeModuleSource};
use crate::keyfile::KeyFile;

use crate::util::{cmp_ascii_case_insensitive, trace_debug};

/// High-level source family used by the shared resolver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResolverSourceFamily {
    /// Override source family.
    Override,
    /// Composite module source family.
    CompositeModule,
    /// KEY/BIF source family.
    KeyBif,
}

/// Concrete provenance for a resolved resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResolutionProvenance {
    /// Resource came from an override entry.
    Override,
    /// Resource came from one composite module part.
    Composite(CompositeModuleSource),
    /// Resource came from KEY/BIF lookup.
    KeyBif {
        /// BIF index selected from KEY packed resource ID.
        bif_index: u32,
        /// Packed resource ID selected from KEY table.
        resource_id: ResourceId,
    },
}

impl ResolutionProvenance {
    /// Returns the high-level source family for this provenance.
    pub fn family(self) -> ResolverSourceFamily {
        match self {
            Self::Override => ResolverSourceFamily::Override,
            Self::Composite(_) => ResolverSourceFamily::CompositeModule,
            Self::KeyBif { .. } => ResolverSourceFamily::KeyBif,
        }
    }
}

/// Resolver output view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolverResult<'a> {
    /// Concrete source provenance.
    pub provenance: ResolutionProvenance,
    /// Canonical query resref.
    pub resref: ResRef,
    /// Raw on-disk resource type code.
    pub resource_type: ResourceTypeCode,
    /// Payload bytes (borrowed from in-memory sources, owned for seek-based).
    pub data: Cow<'a, [u8]>,
}

/// Resolver output for a texture resource and optional TXI sidecar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureWithTxiResult<'a> {
    /// Resolved texture resource.
    pub texture: ResolverResult<'a>,
    /// Optional resolved TXI sidecar for the same `resref`, resolved through
    /// independent global precedence.
    pub txi: Option<ResolverResult<'a>>,
}

/// Resolver output for a TPC resource, parsed container payload, and optional
/// external TXI sidecar.
#[derive(Debug, Clone, PartialEq)]
pub struct TpcWithTxiHandoffResult<'a> {
    /// Resolved TPC resource plus optional external TXI sidecar.
    pub resolved: TextureWithTxiResult<'a>,
    /// Parsed TPC container with separated header/payload/footer.
    pub tpc: Tpc,
}

/// Conservative interpretation hint for TPC embedded payload bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TpcEmbeddedPayloadHint {
    /// Payload parses as a legacy DDS stream and starts with `DDS ` magic.
    DdsByMagic,
    /// Payload parses as TGA bytes.
    LikelyTga,
    /// Payload does not match currently recognized hints.
    Unknown,
}

impl<'a> TpcWithTxiHandoffResult<'a> {
    /// Returns a conservative hint for interpreting embedded payload bytes.
    pub fn embedded_payload_hint(&self) -> TpcEmbeddedPayloadHint {
        classify_tpc_embedded_payload(&self.tpc.payload)
    }
}

/// Resolver output for an MDL model resource and optional MDX vertex data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MdlWithMdxResult<'a> {
    /// Resolved MDL model resource.
    pub mdl: ResolverResult<'a>,
    /// Optional resolved MDX vertex data for the same `resref`, resolved
    /// through independent global source precedence.
    pub mdx: Option<ResolverResult<'a>>,
}

/// Resolver output for a parsed MDL model with optional MDX vertex data.
#[derive(Debug, Clone, PartialEq)]
pub struct MdlWithMdxHandoffResult<'a> {
    /// Resolved MDL resource plus optional MDX companion.
    pub resolved: MdlWithMdxResult<'a>,
    /// Parsed MDL model (with MDX vertex data applied if MDX was resolved).
    pub model: Mdl,
}

/// One override entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverrideEntry {
    /// Resource name.
    pub resref: ResRef,
    /// Resource type.
    pub resource_type: ResourceTypeCode,
    /// Payload bytes.
    pub data: Vec<u8>,
    /// Stable source label (for deterministic collision tie-breaking).
    pub source_label: String,
}

/// Input model used to build deterministic override sources.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverrideInput {
    /// Resource name (validated to [`ResRef`]).
    pub resref: String,
    /// Resource type.
    pub resource_type: ResourceTypeCode,
    /// Payload bytes.
    pub data: Vec<u8>,
    /// Stable source label used for deterministic ordering.
    pub source_label: String,
}

/// Collision metadata for duplicate canonical override keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverrideCollision {
    /// Canonical key `resref`.
    pub resref: ResRef,
    /// Canonical key resource type.
    pub resource_type: ResourceTypeCode,
    /// Label of kept entry.
    pub kept_source_label: String,
    /// Label of ignored duplicate entry.
    pub ignored_source_label: String,
}

/// In-memory override source with deterministic duplicate handling.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverrideSource {
    entries: Vec<OverrideEntry>,
    key_index: HashMap<(ResRef, ResourceTypeCode), usize>,
    collisions: Vec<OverrideCollision>,
}

impl OverrideSource {
    /// Creates an empty override source.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds an override source from unsorted inputs.
    ///
    /// Inputs are sorted by source label (case-insensitive, then original text)
    /// before insertion to keep collision outcomes deterministic.
    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(level = "debug", skip(inputs))
    )]
    pub fn from_inputs(mut inputs: Vec<OverrideInput>) -> Result<Self, ResolverError> {
        trace_debug!(input_count = inputs.len(), "building override source");
        inputs.sort_by(|a, b| {
            cmp_ascii_case_insensitive(&a.source_label, &b.source_label)
                .then(a.source_label.cmp(&b.source_label))
        });

        let mut source = Self::new();
        for input in inputs {
            source.add_entry(
                &input.resref,
                input.resource_type,
                input.data,
                input.source_label,
            )?;
        }
        trace_debug!(
            entry_count = source.entries.len(),
            collision_count = source.collisions.len(),
            "built override source"
        );
        Ok(source)
    }

    /// Builds an override source by scanning a directory for loose
    /// resource files.
    ///
    /// Reads the top level of `path` only (the K1 engine ignores
    /// subdirectories under `Override/`). Each file's basename
    /// becomes the resref and its extension classifies the
    /// [`ResourceType`]. Files whose basename is not a valid
    /// [`ResRef`] or whose extension does not map to a known
    /// resource type are skipped silently, matching engine
    /// behaviour. Missing or empty directories return
    /// `Ok(Self::new())`; other I/O failures surface as
    /// [`ResolverError::Io`].
    ///
    /// The path itself is matched case-insensitively. If the exact
    /// path does not exist, the function looks for a
    /// case-insensitive sibling under the parent directory (e.g. a
    /// caller asking for `Override/` matches an on-disk
    /// `override/`). This mirrors the engine's case-insensitive
    /// file lookup.
    ///
    /// Per-file source labels are derived from the filename so
    /// deterministic collision ordering is stable across runs on
    /// the same install.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", fields(path = %path.as_ref().display())))]
    pub fn load_from_directory(path: impl AsRef<Path>) -> Result<Self, ResolverError> {
        let path = path.as_ref();

        // Case-insensitively resolve the directory under its parent.
        // An exact-case match wins because exact case matches
        // case-insensitively too; this also handles installs whose
        // `Override/` is cased differently (e.g. `override/` on
        // Linux mod copies).
        let resolved = path
            .parent()
            .zip(path.file_name().and_then(|n| n.to_str()))
            .map(|(parent, name)| {
                find_case_insensitive_directory(parent, name).map_err(|source| ResolverError::Io {
                    path: parent.to_path_buf(),
                    source,
                })
            })
            .transpose()?
            .flatten();

        let Some(resolved) = resolved else {
            trace_debug!("override directory missing; returning empty source");
            return Ok(Self::new());
        };

        let read_dir = std::fs::read_dir(&resolved).map_err(|source| ResolverError::Io {
            path: resolved.clone(),
            source,
        })?;

        let mut inputs = Vec::new();
        for entry in read_dir {
            let entry = entry.map_err(|source| ResolverError::Io {
                path: path.to_path_buf(),
                source,
            })?;
            let file_path = entry.path();
            let file_type = entry.file_type().map_err(|source| ResolverError::Io {
                path: file_path.clone(),
                source,
            })?;
            if !file_type.is_file() {
                continue;
            }

            let Some(extension) = file_path.extension().and_then(|ext| ext.to_str()) else {
                continue;
            };
            let resource_type = ResourceType::from_extension(extension);
            if resource_type == ResourceType::Invalid {
                continue;
            }

            let Some(stem) = file_path.file_stem().and_then(|stem| stem.to_str()) else {
                continue;
            };
            if ResRef::new(stem).is_err() {
                continue;
            }

            let data = std::fs::read(&file_path).map_err(|source| ResolverError::Io {
                path: file_path.clone(),
                source,
            })?;
            let source_label = entry.file_name().to_string_lossy().into_owned();
            inputs.push(OverrideInput {
                resref: stem.to_string(),
                resource_type: ResourceTypeCode::from(resource_type),
                data,
                source_label,
            });
        }

        Self::from_inputs(inputs)
    }

    /// Adds one override entry.
    ///
    /// Duplicate canonical keys are ignored after the first match and recorded
    /// in [`Self::collisions`].
    pub fn add_entry(
        &mut self,
        resref: &str,
        resource_type: ResourceTypeCode,
        data: Vec<u8>,
        source_label: impl Into<String>,
    ) -> Result<(), ResolverError> {
        #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(this, data, source_label), fields(resref = resref, resource_type = resource_type.raw_id())))]
        fn add_entry_inner(
            this: &mut OverrideSource,
            resref: &str,
            resource_type: ResourceTypeCode,
            data: Vec<u8>,
            source_label: impl Into<String>,
        ) -> Result<(), ResolverError> {
            let source_label = source_label.into();
            let canonical = ResRef::new(resref).map_err(|source| ResolverError::InvalidResRef {
                value: resref.to_string(),
                source,
            })?;
            let key = (canonical, resource_type);

            if let Some(kept_index) = this.key_index.get(&key).copied() {
                trace_debug!(
                    kept_source = this.entries[kept_index].source_label.as_str(),
                    ignored_source = source_label.as_str(),
                    "override collision: deterministic keep-first rule applied"
                );
                this.collisions.push(OverrideCollision {
                    resref: canonical,
                    resource_type,
                    kept_source_label: this.entries[kept_index].source_label.clone(),
                    ignored_source_label: source_label,
                });
                return Ok(());
            }

            let index = this.entries.len();
            this.entries.push(OverrideEntry {
                resref: canonical,
                resource_type,
                data,
                source_label,
            });
            this.key_index.insert(key, index);
            Ok(())
        }
        add_entry_inner(self, resref, resource_type, data, source_label)
    }

    /// Returns all collision records.
    pub fn collisions(&self) -> &[OverrideCollision] {
        &self.collisions
    }

    /// Returns the number of entries currently held.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when no entries are held.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Resolves one resource from the override source.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = %resref, resource_type = resource_type.raw_id())))]
    pub fn resolve(&self, resref: &ResRef, resource_type: ResourceTypeCode) -> Option<&[u8]> {
        let resolved = self
            .key_index
            .get(&(*resref, resource_type))
            .and_then(|index| self.entries.get(*index))
            .map(|entry| entry.data.as_slice());
        trace_debug!(resolved = resolved.is_some(), "override lookup complete");
        resolved
    }
}

/// One BIF binding used by [`KeyBifSource`].
#[derive(Debug, Clone, Copy)]
pub struct KeyBifBinding<'a> {
    /// BIF index from KEY `resource_id`.
    pub bif_index: u32,
    /// BIF archive value for that index.
    pub bif: &'a Bif,
}

/// KEY/BIF resolver source family.
///
/// This adapter resolves `(resref, type)` by:
/// 1. looking up the entry in KEY (case-insensitive on resref),
/// 2. extracting `(bif_index, resource_id)` from that key entry,
/// 3. reading payload bytes from the matching BIF.
#[derive(Debug, Clone)]
pub struct KeyBifSource<'a> {
    key: &'a Key,
    bifs: Vec<KeyBifBinding<'a>>,
    /// O(1) KEY resource index: `(lowercase_resref, type) -> Vec index`.
    key_resource_index: HashMap<(ResRef, ResourceTypeCode), usize>,
    /// O(1) BIF binding index: `bif_index -> Vec index` in `self.bifs`.
    bif_binding_index: HashMap<u32, usize>,
}

impl<'a> KeyBifSource<'a> {
    /// Creates a KEY/BIF source bound to one KEY index.
    pub fn new(key: &'a Key) -> Self {
        let key_resource_index = build_key_resource_index_from_key(key);
        Self {
            key,
            bifs: Vec::new(),
            key_resource_index,
            bif_binding_index: HashMap::new(),
        }
    }

    /// Returns the KEY index bound to this source.
    pub fn key(&self) -> &'a Key {
        self.key
    }

    /// Returns all registered BIF bindings.
    pub fn bifs(&self) -> &[KeyBifBinding<'a>] {
        &self.bifs
    }

    /// Appends one BIF binding.
    pub fn push_bif(&mut self, bif_index: u32, bif: &'a Bif) {
        let vec_index = self.bifs.len();
        self.bifs.push(KeyBifBinding { bif_index, bif });
        self.bif_binding_index.entry(bif_index).or_insert(vec_index);
    }

    /// Appends one BIF binding and returns `self`.
    pub fn with_bif(mut self, bif_index: u32, bif: &'a Bif) -> Self {
        self.push_bif(bif_index, bif);
        self
    }

    fn bif_for_index(&self, bif_index: u32) -> Option<&'a Bif> {
        let &vec_index = self.bif_binding_index.get(&bif_index)?;
        self.bifs.get(vec_index).map(|binding| binding.bif)
    }

    /// Resolves one resource using KEY/BIF metadata.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = %resref, resource_type = resource_type.raw_id())))]
    pub fn resolve(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Option<(u32, ResourceId, &'a [u8])> {
        let &key_index = self.key_resource_index.get(&(*resref, resource_type))?;
        let key_entry = self.key.resources.get(key_index)?;
        let bif_index = key_entry.bif_index();
        let bif = self.bif_for_index(bif_index)?;
        let data = bif.resource_by_id(key_entry.resource_id)?;
        trace_debug!(
            bif_index,
            resource_id = key_entry.resource_id.raw(),
            data_len = data.len(),
            "key/bif lookup resolved"
        );
        Some((bif_index, key_entry.resource_id, data))
    }
}

/// Borrowed resolver source reference.
#[derive(Debug, Clone, Copy)]
pub enum ResolverSourceRef<'a> {
    /// Override source reference.
    Override(&'a OverrideSource),
    /// Composite module source reference.
    CompositeModule(&'a CompositeModule),
    /// KEY/BIF in-memory source reference (requires all BIFs loaded in memory).
    KeyBif(&'a KeyBifSource<'a>),
    /// KEY/BIF seek-based source reference (reads individual resources from
    /// disk on demand, without loading entire BIF files into memory).
    KeyFile(&'a KeyFile),
}

/// Shared ordered resolver.
#[derive(Debug, Clone, Default)]
pub struct Resolver<'a> {
    sources: Vec<ResolverSourceRef<'a>>,
}

impl<'a> Resolver<'a> {
    /// Creates an empty resolver.
    pub fn new() -> Self {
        Self {
            sources: Vec::new(),
        }
    }

    /// Returns all configured source references in precedence order.
    pub fn sources(&self) -> &[ResolverSourceRef<'a>] {
        &self.sources
    }

    /// Appends one source reference.
    pub fn push_source(&mut self, source: ResolverSourceRef<'a>) {
        self.sources.push(source);
    }

    /// Appends one source and returns `self`.
    pub fn with_source(mut self, source: ResolverSourceRef<'a>) -> Self {
        self.push_source(source);
        self
    }

    fn resolve_from_source(
        source: ResolverSourceRef<'a>,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Option<ResolverResult<'a>> {
        match source {
            ResolverSourceRef::Override(override_source) => {
                let data = override_source.resolve(resref, resource_type)?;
                trace_debug!(source = "override", data_len = data.len(), "resolver hit");
                Some(ResolverResult {
                    provenance: ResolutionProvenance::Override,
                    resref: *resref,
                    resource_type,
                    data: Cow::Borrowed(data),
                })
            }
            ResolverSourceRef::CompositeModule(composite) => {
                let found = composite.resolve(resref, resource_type)?;
                trace_debug!(
                    source = ?found.source,
                    data_len = found.data.len(),
                    "resolver hit"
                );
                Some(ResolverResult {
                    provenance: ResolutionProvenance::Composite(found.source),
                    resref: found.resref,
                    resource_type: found.resource_type,
                    data: Cow::Borrowed(found.data),
                })
            }
            ResolverSourceRef::KeyBif(key_bif) => {
                let (bif_index, resource_id, data) = key_bif.resolve(resref, resource_type)?;
                trace_debug!(
                    source = "key_bif",
                    bif_index,
                    resource_id = resource_id.raw(),
                    data_len = data.len(),
                    "resolver hit"
                );
                Some(ResolverResult {
                    provenance: ResolutionProvenance::KeyBif {
                        bif_index,
                        resource_id,
                    },
                    resref: *resref,
                    resource_type,
                    data: Cow::Borrowed(data),
                })
            }
            ResolverSourceRef::KeyFile(key_file) => {
                let entry = key_file.resource_entry(resref, resource_type)?;
                let bif_index = entry.resource_id.bif_index();
                let resource_id = entry.resource_id;
                match key_file.read_resource_by_seek(bif_index, resource_id) {
                    Ok(data) => {
                        trace_debug!(
                            source = "key_file",
                            bif_index,
                            resource_id = resource_id.raw(),
                            data_len = data.len(),
                            "resolver hit"
                        );
                        Some(ResolverResult {
                            provenance: ResolutionProvenance::KeyBif {
                                bif_index,
                                resource_id,
                            },
                            resref: *resref,
                            resource_type,
                            data: Cow::Owned(data),
                        })
                    }
                    Err(err) => {
                        #[cfg(feature = "tracing")]
                        tracing::debug!(
                            error = %err,
                            "key_file BIF seek read failed, treating as miss"
                        );
                        let _ = err;
                        None
                    }
                }
            }
        }
    }

    fn resolve_with_source_index(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Option<(usize, ResolverResult<'a>)> {
        for (index, source) in self.sources.iter().copied().enumerate() {
            if let Some(result) = Self::resolve_from_source(source, resref, resource_type) {
                return Some((index, result));
            }
        }
        None
    }

    /// Resolves one resource using configured source precedence.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = %resref, resource_type = resource_type.raw_id())))]
    pub fn resolve(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Option<ResolverResult<'_>> {
        let resolved = self.resolve_with_source_index(resref, resource_type);
        if resolved.is_none() {
            trace_debug!("resolver miss");
        }
        resolved.map(|(_, result)| result)
    }

    /// Resolves one texture resource and optional `TXI` sidecar.
    ///
    /// Resolution behavior:
    /// 1. Resolve the texture using normal source precedence.
    /// 2. Resolve `TXI` with the same `resref` using independent global source
    ///    precedence (not bound to the texture's winning source).
    ///
    /// If texture resolution fails, returns `None` even if a `TXI` exists.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = %resref, texture_type = texture_type.raw_id())))]
    pub fn resolve_texture_with_txi(
        &self,
        resref: &ResRef,
        texture_type: ResourceTypeCode,
    ) -> Option<TextureWithTxiResult<'_>> {
        let texture = self.resolve(resref, texture_type)?;
        let txi_type = ResourceTypeCode::from(ResourceType::Txi);
        let txi = self.resolve(resref, txi_type);
        trace_debug!(
            texture_source = ?texture.provenance.family(),
            txi_resolved = txi.is_some(),
            "texture+txi resolution complete"
        );
        Some(TextureWithTxiResult { texture, txi })
    }

    /// Resolves one resource from raw query values.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = resref, resource_type = resource_type_id)))]
    #[doc(hidden)]
    pub fn resolve_raw(
        &self,
        resref: &str,
        resource_type_id: u16,
    ) -> Result<Option<ResolverResult<'_>>, ResolverError> {
        let resref = ResRef::new(resref).map_err(|source| ResolverError::InvalidResRef {
            value: resref.to_string(),
            source,
        })?;
        Ok(self.resolve(&resref, ResourceTypeCode::from_raw_id(resource_type_id)))
    }

    /// Resolves one texture and optional `TXI` sidecar from raw query values.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = resref, texture_type = texture_type_id)))]
    pub fn resolve_texture_with_txi_raw(
        &self,
        resref: &str,
        texture_type_id: u16,
    ) -> Result<Option<TextureWithTxiResult<'_>>, ResolverError> {
        let resref = ResRef::new(resref).map_err(|source| ResolverError::InvalidResRef {
            value: resref.to_string(),
            source,
        })?;
        Ok(self.resolve_texture_with_txi(&resref, ResourceTypeCode::from_raw_id(texture_type_id)))
    }

    /// Resolves one `TPC` resource, parses it, and returns handoff-ready
    /// container parts plus an optional external `TXI` sidecar.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = %resref)))]
    pub fn resolve_tpc_with_txi_handoff(
        &self,
        resref: &ResRef,
    ) -> Result<Option<TpcWithTxiHandoffResult<'_>>, TpcHandoffError> {
        let resolved = match self
            .resolve_texture_with_txi(resref, ResourceTypeCode::from(ResourceType::Tpc))
        {
            Some(resolved) => resolved,
            None => {
                trace_debug!("tpc handoff miss");
                return Ok(None);
            }
        };
        let tpc = read_tpc_from_bytes(&resolved.texture.data)
            .map_err(|source| TpcHandoffError::ParseTpc { source })?;
        trace_debug!(
            payload_len = tpc.payload.len(),
            txi_footer_len = tpc.txi_footer.len(),
            "tpc handoff parse complete"
        );
        Ok(Some(TpcWithTxiHandoffResult { resolved, tpc }))
    }

    /// Resolves one `TPC` resource and optional `TXI` sidecar from a raw query
    /// `resref`, returning parsed handoff-ready container parts.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = resref)))]
    pub fn resolve_tpc_with_txi_handoff_raw(
        &self,
        resref: &str,
    ) -> Result<Option<TpcWithTxiHandoffResult<'_>>, TpcHandoffError> {
        let resref = ResRef::new(resref).map_err(|source| TpcHandoffError::InvalidResRef {
            value: resref.to_string(),
            source,
        })?;
        self.resolve_tpc_with_txi_handoff(&resref)
    }

    /// Resolves one MDL model resource and optional MDX vertex data companion.
    ///
    /// Resolution behavior:
    /// 1. Resolve the MDL using normal source precedence.
    /// 2. Resolve MDX with the same `resref` using independent global source
    ///    precedence (not bound to the MDL's winning source).
    ///
    /// If MDL resolution fails, returns `None` even if an MDX exists.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = %resref)))]
    pub fn resolve_mdl_with_mdx(&self, resref: &ResRef) -> Option<MdlWithMdxResult<'_>> {
        let mdl = self.resolve(resref, ResourceTypeCode::from(ResourceType::Mdl))?;
        let mdx_type = ResourceTypeCode::from(ResourceType::Mdx);
        let mdx = self.resolve(resref, mdx_type);
        trace_debug!(
            mdl_source = ?mdl.provenance.family(),
            mdx_resolved = mdx.is_some(),
            "mdl+mdx resolution complete"
        );
        Some(MdlWithMdxResult { mdl, mdx })
    }

    /// Resolves one MDL model and optional MDX companion from raw query values.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = resref)))]
    pub fn resolve_mdl_with_mdx_raw(
        &self,
        resref: &str,
    ) -> Result<Option<MdlWithMdxResult<'_>>, ResolverError> {
        let resref = ResRef::new(resref).map_err(|source| ResolverError::InvalidResRef {
            value: resref.to_string(),
            source,
        })?;
        Ok(self.resolve_mdl_with_mdx(&resref))
    }

    /// Resolves one MDL model resource, parses it (with MDX vertex data if
    /// available), and returns a handoff-ready parsed model.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = %resref)))]
    pub fn resolve_mdl_with_mdx_handoff(
        &self,
        resref: &ResRef,
    ) -> Result<Option<MdlWithMdxHandoffResult<'_>>, MdlHandoffError> {
        let resolved = match self.resolve_mdl_with_mdx(resref) {
            Some(resolved) => resolved,
            None => {
                trace_debug!("mdl handoff miss");
                return Ok(None);
            }
        };
        let mdx_data = resolved.mdx.as_ref().map(|r| r.data.as_ref());
        let model = read_mdl_from_bytes(&resolved.mdl.data, mdx_data)
            .map_err(|source| MdlHandoffError::ParseMdl { source })?;
        trace_debug!(
            node_count = model.node_count,
            root_name = model.root_node.name.as_str(),
            has_mdx = mdx_data.is_some(),
            "mdl handoff parse complete"
        );
        Ok(Some(MdlWithMdxHandoffResult { resolved, model }))
    }

    /// Resolves one MDL model and optional MDX companion from a raw query
    /// `resref`, returning a parsed handoff-ready model.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = resref)))]
    pub fn resolve_mdl_with_mdx_handoff_raw(
        &self,
        resref: &str,
    ) -> Result<Option<MdlWithMdxHandoffResult<'_>>, MdlHandoffError> {
        let resref = ResRef::new(resref).map_err(|source| MdlHandoffError::InvalidResRef {
            value: resref.to_string(),
            source,
        })?;
        self.resolve_mdl_with_mdx_handoff(&resref)
    }
}

/// Errors produced by resolver setup/query operations.
#[derive(Debug, Error)]
pub enum ResolverError {
    /// Query/entry resref failed validation.
    #[error("invalid resref `{value}`: {source}")]
    InvalidResRef {
        /// Original invalid value.
        value: String,
        /// Validation details.
        #[source]
        source: ResRefError,
    },
    /// Filesystem error while walking a directory.
    #[error("filesystem error at `{}`: {source}", path.display())]
    Io {
        /// Path that triggered the error.
        path: PathBuf,
        /// Underlying I/O error.
        #[source]
        source: std::io::Error,
    },
}

/// Errors produced by TPC handoff helper operations.
#[derive(Debug, Error)]
pub enum TpcHandoffError {
    /// Query `resref` failed validation.
    #[error("invalid resref `{value}`: {source}")]
    InvalidResRef {
        /// Original invalid value.
        value: String,
        /// Validation details.
        #[source]
        source: ResRefError,
    },
    /// TPC container parsing failed after resource resolution.
    #[error("failed to parse resolved TPC: {source}")]
    ParseTpc {
        /// Underlying TPC parse/validation error.
        #[source]
        source: TpcBinaryError,
    },
}

/// Errors produced by MDL handoff helper operations.
#[derive(Debug, Error)]
pub enum MdlHandoffError {
    /// Query `resref` failed validation.
    #[error("invalid resref `{value}`: {source}")]
    InvalidResRef {
        /// Original invalid value.
        value: String,
        /// Validation details.
        #[source]
        source: ResRefError,
    },
    /// MDL parsing failed after resource resolution.
    #[error("failed to parse resolved MDL: {source}")]
    ParseMdl {
        /// Underlying MDL parse error.
        #[source]
        source: MdlError,
    },
}

/// Builds a `(ResRef, ResourceTypeCode) -> index` HashMap from KEY resources.
///
/// First-match wins for duplicate keys, matching engine linear-scan semantics.
fn build_key_resource_index_from_key(key: &Key) -> HashMap<(ResRef, ResourceTypeCode), usize> {
    let mut index = HashMap::with_capacity(key.resources.len());
    for (i, entry) in key.resources.iter().enumerate() {
        index
            .entry((entry.resref, entry.resource_type))
            .or_insert(i);
    }
    index
}

fn classify_tpc_embedded_payload(payload: &[u8]) -> TpcEmbeddedPayloadHint {
    if payload.starts_with(b"DDS ") && read_dds_from_bytes(payload).is_ok() {
        return TpcEmbeddedPayloadHint::DdsByMagic;
    }
    if read_tga_from_bytes(payload).is_ok() {
        return TpcEmbeddedPayloadHint::LikelyTga;
    }
    TpcEmbeddedPayloadHint::Unknown
}

#[cfg(test)]
mod tests {
    use rakata_core::ResRef;
    use rakata_core::{ResourceId, ResourceType, ResourceTypeCode};
    use rakata_formats::ErfFileType;

    use crate::composite_module::{CompositeModule, CompositeModuleSource};

    use super::{
        classify_tpc_embedded_payload, KeyBifSource, OverrideInput, OverrideSource,
        ResolutionProvenance, Resolver, ResolverError, ResolverSourceRef, TpcEmbeddedPayloadHint,
        TpcHandoffError,
    };

    fn sample_composite(payload: &[u8]) -> CompositeModule {
        let mut erf = rakata_formats::Erf::new(ErfFileType::Erf);
        erf.push_resource(
            ResRef::new("module").expect("valid resref"),
            ResourceTypeCode::from(ResourceType::Dlg),
            payload.to_vec(),
        );
        CompositeModule::from_archives("m01aa", None, None, Some(erf)).expect("composite")
    }

    fn sample_key_bif(payload: &[u8]) -> (rakata_formats::Key, rakata_formats::Bif) {
        let mut key = rakata_formats::Key::new();
        key.push_bif_entry("chitin\\test.bif", 0, 0);
        let resource_id = ResourceId::from_parts(0, 1).expect("resource id");
        key.push_resource(
            ResRef::new("MoDuLe").expect("valid resref"),
            ResourceTypeCode::from(ResourceType::Dlg),
            resource_id,
        );

        let mut bif = rakata_formats::Bif::new();
        bif.push_resource(
            resource_id,
            ResourceTypeCode::from(ResourceType::Dlg),
            payload.to_vec(),
        );

        (key, bif)
    }

    fn sample_tpc_bytes(payload: &[u8], txi_footer: &[u8]) -> Vec<u8> {
        let header = rakata_formats::TpcHeader {
            data_size: 0,
            alpha_test: 0.5,
            width: 2,
            height: 2,
            pixel_type: 4,
            mipmap_count: 1,
            reserved: [0_u8; 114],
        };
        let tpc = rakata_formats::Tpc::new(header, payload.to_vec(), txi_footer.to_vec());
        rakata_formats::write_tpc_to_vec(&tpc).expect("tpc bytes")
    }

    fn sample_tpc_bytes_exact_payload(payload: &[u8]) -> Vec<u8> {
        let width = u16::try_from(payload.len()).expect("payload len fits u16");
        let header = rakata_formats::TpcHeader {
            data_size: 0,
            alpha_test: 0.0,
            width,
            height: 1,
            pixel_type: 1,
            mipmap_count: 1,
            reserved: [0_u8; 114],
        };
        let tpc = rakata_formats::Tpc::new(header, payload.to_vec(), Vec::new());
        rakata_formats::write_tpc_to_vec(&tpc).expect("tpc bytes")
    }

    fn sample_dds_bytes() -> Vec<u8> {
        let mut dds = rakata_formats::Dds::new_d3d(rakata_formats::DdsNewD3dParams {
            height: 4,
            width: 4,
            depth: None,
            format: rakata_formats::DdsD3dFormat::DXT1,
            mipmap_levels: Some(1),
            caps2: None,
        })
        .expect("valid dds");
        dds.data.fill(0x11);
        rakata_formats::write_dds_to_vec(&dds).expect("dds bytes")
    }

    fn sample_tga_bytes() -> Vec<u8> {
        let tga =
            rakata_formats::Tga::new_rgba(1, 1, vec![0x11, 0x22, 0x33, 0x44]).expect("valid tga");
        rakata_formats::write_tga_to_vec(&tga).expect("tga bytes")
    }

    #[test]
    fn resolver_prefers_sources_in_configured_order() {
        let composite = sample_composite(b"composite");
        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".into(),
            resource_type: ResourceTypeCode::from(ResourceType::Dlg),
            data: b"override".to_vec(),
            source_label: "override/Module.dlg".into(),
        }])
        .expect("override source");

        let resolver = Resolver::new()
            .with_source(ResolverSourceRef::Override(&override_source))
            .with_source(ResolverSourceRef::CompositeModule(&composite));

        let resref = ResRef::new("module").expect("resref");
        let resolved = resolver
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("must resolve");
        assert_eq!(resolved.provenance, ResolutionProvenance::Override);
        assert_eq!(&*resolved.data, b"override");
    }

    #[test]
    fn resolver_falls_back_to_key_bif_when_higher_sources_miss() {
        let composite = sample_composite(b"composite");
        let override_source = OverrideSource::new();
        let mut key = rakata_formats::Key::new();
        key.push_bif_entry("chitin\\test.bif", 0, 0);
        let resource_id = ResourceId::from_parts(0, 2).expect("resource id");
        key.push_resource(
            ResRef::new("keyonly").expect("valid resref"),
            ResourceTypeCode::from(ResourceType::Dlg),
            resource_id,
        );
        let mut bif = rakata_formats::Bif::new();
        bif.push_resource(
            resource_id,
            ResourceTypeCode::from(ResourceType::Dlg),
            b"keybif".to_vec(),
        );
        let key_bif = KeyBifSource::new(&key).with_bif(0, &bif);

        let resolver = Resolver::new()
            .with_source(ResolverSourceRef::Override(&override_source))
            .with_source(ResolverSourceRef::CompositeModule(&composite))
            .with_source(ResolverSourceRef::KeyBif(&key_bif));

        let resref = ResRef::new("keyonly").expect("resref");
        let resolved = resolver
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("must resolve");
        assert_eq!(
            resolved.provenance,
            ResolutionProvenance::KeyBif {
                bif_index: 0,
                resource_id,
            }
        );
        assert_eq!(&*resolved.data, b"keybif");

        let missing_resref = ResRef::new("only_in_key").expect("resref");
        assert!(resolver
            .resolve(&missing_resref, ResourceTypeCode::from(ResourceType::Dlg))
            .is_none());
    }

    #[test]
    fn resolver_falls_back_to_composite_when_override_missing() {
        let composite = sample_composite(b"composite");
        let override_source = OverrideSource::new();

        let resolver = Resolver::new()
            .with_source(ResolverSourceRef::Override(&override_source))
            .with_source(ResolverSourceRef::CompositeModule(&composite));

        let resref = ResRef::new("module").expect("resref");
        let resolved = resolver
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("must resolve");
        assert_eq!(
            resolved.provenance,
            ResolutionProvenance::Composite(CompositeModuleSource::DialogErf)
        );
        assert_eq!(&*resolved.data, b"composite");
    }

    #[test]
    fn key_bif_lookup_is_case_insensitive_for_resref() {
        let (key, bif) = sample_key_bif(b"keybif");
        let key_bif = KeyBifSource::new(&key).with_bif(0, &bif);
        let resolver = Resolver::new().with_source(ResolverSourceRef::KeyBif(&key_bif));

        let resref = ResRef::new("module").expect("resref");
        let resolved = resolver
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("must resolve");
        assert_eq!(
            resolved.provenance,
            ResolutionProvenance::KeyBif {
                bif_index: 0,
                resource_id: ResourceId::from_parts(0, 1).expect("resource id"),
            }
        );
        assert_eq!(&*resolved.data, b"keybif");
    }

    #[test]
    fn key_bif_lookup_returns_none_when_bif_binding_missing() {
        let mut key = rakata_formats::Key::new();
        key.push_bif_entry("chitin\\missing.bif", 0, 0);
        let resource_id = ResourceId::from_parts(1, 0).expect("resource id");
        key.push_resource(
            ResRef::new("module").expect("valid resref"),
            ResourceTypeCode::from(ResourceType::Dlg),
            resource_id,
        );
        let bif = rakata_formats::Bif::new();
        let key_bif = KeyBifSource::new(&key).with_bif(0, &bif);
        let resolver = Resolver::new().with_source(ResolverSourceRef::KeyBif(&key_bif));

        let resref = ResRef::new("module").expect("resref");
        assert!(resolver
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .is_none());
    }

    #[test]
    fn key_bif_lookup_prefers_first_duplicate_key_entry() {
        let mut key = rakata_formats::Key::new();
        key.push_bif_entry("chitin\\a.bif", 0, 0);
        key.push_bif_entry("chitin\\b.bif", 0, 0);
        let first_id = ResourceId::from_parts(0, 1).expect("resource id");
        let second_id = ResourceId::from_parts(1, 2).expect("resource id");
        key.push_resource(
            ResRef::new("module").expect("valid resref"),
            ResourceTypeCode::from(ResourceType::Dlg),
            first_id,
        );
        key.push_resource(
            ResRef::new("module").expect("valid resref"),
            ResourceTypeCode::from(ResourceType::Dlg),
            second_id,
        );

        let mut bif_a = rakata_formats::Bif::new();
        bif_a.push_resource(
            first_id,
            ResourceTypeCode::from(ResourceType::Dlg),
            b"first".to_vec(),
        );
        let mut bif_b = rakata_formats::Bif::new();
        bif_b.push_resource(
            second_id,
            ResourceTypeCode::from(ResourceType::Dlg),
            b"second".to_vec(),
        );

        let key_bif = KeyBifSource::new(&key)
            .with_bif(0, &bif_a)
            .with_bif(1, &bif_b);
        let resolver = Resolver::new().with_source(ResolverSourceRef::KeyBif(&key_bif));
        let resref = ResRef::new("module").expect("resref");
        let resolved = resolver
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("must resolve");

        assert_eq!(
            resolved.provenance,
            ResolutionProvenance::KeyBif {
                bif_index: 0,
                resource_id: first_id,
            }
        );
        assert_eq!(&*resolved.data, b"first");
    }

    #[test]
    fn resolver_prefers_override_then_composite_then_key_bif() {
        let composite = sample_composite(b"composite");
        let (key, bif) = sample_key_bif(b"keybif");
        let key_bif = KeyBifSource::new(&key).with_bif(0, &bif);

        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".into(),
            resource_type: ResourceTypeCode::from(ResourceType::Dlg),
            data: b"override".to_vec(),
            source_label: "override/module.dlg".into(),
        }])
        .expect("override source");
        let resolver = Resolver::new()
            .with_source(ResolverSourceRef::Override(&override_source))
            .with_source(ResolverSourceRef::CompositeModule(&composite))
            .with_source(ResolverSourceRef::KeyBif(&key_bif));
        let resref = ResRef::new("module").expect("resref");
        let resolved = resolver
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("must resolve");
        assert_eq!(&*resolved.data, b"override");
        assert_eq!(resolved.provenance, ResolutionProvenance::Override);

        let resolver_without_override = Resolver::new()
            .with_source(ResolverSourceRef::CompositeModule(&composite))
            .with_source(ResolverSourceRef::KeyBif(&key_bif));
        let resolved = resolver_without_override
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("must resolve");
        assert_eq!(&*resolved.data, b"composite");
        assert_eq!(
            resolved.provenance,
            ResolutionProvenance::Composite(CompositeModuleSource::DialogErf)
        );

        let resolver_key_only = Resolver::new().with_source(ResolverSourceRef::KeyBif(&key_bif));
        let resolved = resolver_key_only
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("must resolve");
        assert_eq!(&*resolved.data, b"keybif");
        assert_eq!(
            resolved.provenance,
            ResolutionProvenance::KeyBif {
                bif_index: 0,
                resource_id: ResourceId::from_parts(0, 1).expect("resource id"),
            }
        );
    }

    #[test]
    fn resolver_raw_query_validates_resref() {
        let resolver = Resolver::new();
        // Characters with no Windows-1252 mapping (CJK, emoji) are
        // the only resref inputs the validator still rejects post
        // engine audit. See resref.rs for the full rule set.
        let err = resolver
            .resolve_raw("名前", ResourceType::Dlg.type_id())
            .expect_err("invalid resref should fail");
        assert!(matches!(err, ResolverError::InvalidResRef { .. }));
    }

    #[test]
    fn override_lookup_is_case_insensitive() {
        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "MoDuLe".into(),
            resource_type: ResourceTypeCode::from(ResourceType::Dlg),
            data: b"override".to_vec(),
            source_label: "override/Module.dlg".into(),
        }])
        .expect("override source");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&override_source));

        let resref = ResRef::new("module").expect("resref");
        let resolved = resolver
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("must resolve");
        assert_eq!(&*resolved.data, b"override");
    }

    #[test]
    fn override_collisions_are_deterministic_from_unsorted_inputs() {
        let source = OverrideSource::from_inputs(vec![
            OverrideInput {
                resref: "module".into(),
                resource_type: ResourceTypeCode::from(ResourceType::Dlg),
                data: b"late".to_vec(),
                source_label: "z_override/module.dlg".into(),
            },
            OverrideInput {
                resref: "MoDuLe".into(),
                resource_type: ResourceTypeCode::from(ResourceType::Dlg),
                data: b"early".to_vec(),
                source_label: "a_override/MODULE.dlg".into(),
            },
        ])
        .expect("override source");

        assert_eq!(source.collisions().len(), 1);

        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&source));
        let resref = ResRef::new("module").expect("resref");
        let resolved = resolver
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("must resolve");
        assert_eq!(&*resolved.data, b"early");
    }

    #[test]
    fn texture_with_txi_returns_none_when_texture_is_missing() {
        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".into(),
            resource_type: ResourceTypeCode::from(ResourceType::Txi),
            data: b"mipmap 0".to_vec(),
            source_label: "override/module.txi".into(),
        }])
        .expect("override source");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&override_source));

        let resref = ResRef::new("module").expect("resref");
        assert!(resolver
            .resolve_texture_with_txi(&resref, ResourceTypeCode::from(ResourceType::Tpc))
            .is_none());
    }

    #[test]
    fn texture_with_txi_is_case_insensitive_for_pairing() {
        let override_source = OverrideSource::from_inputs(vec![
            OverrideInput {
                resref: "MoDuLe".into(),
                resource_type: ResourceTypeCode::from(ResourceType::Tpc),
                data: b"texture".to_vec(),
                source_label: "override/module.tpc".into(),
            },
            OverrideInput {
                resref: "module".into(),
                resource_type: ResourceTypeCode::from(ResourceType::Txi),
                data: b"mipmap 0".to_vec(),
                source_label: "override/module.txi".into(),
            },
        ])
        .expect("override source");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&override_source));

        let resref = ResRef::new("MODULE").expect("resref");
        let resolved = resolver
            .resolve_texture_with_txi(&resref, ResourceTypeCode::from(ResourceType::Tpc))
            .expect("must resolve");
        assert_eq!(&*resolved.texture.data, b"texture");
        assert_eq!(&*resolved.txi.expect("txi").data, b"mipmap 0");
    }

    #[test]
    fn texture_with_txi_uses_independent_global_source_order() {
        let mut dialog_erf = rakata_formats::Erf::new(ErfFileType::Erf);
        dialog_erf.push_resource(
            ResRef::new("module").expect("valid resref"),
            ResourceTypeCode::from(ResourceType::Tpc),
            b"composite-texture".to_vec(),
        );
        dialog_erf.push_resource(
            ResRef::new("module").expect("valid resref"),
            ResourceTypeCode::from(ResourceType::Txi),
            b"composite-txi".to_vec(),
        );
        let composite =
            CompositeModule::from_archives("m01aa", None, None, Some(dialog_erf)).expect("module");
        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".into(),
            resource_type: ResourceTypeCode::from(ResourceType::Tpc),
            data: b"override-texture".to_vec(),
            source_label: "override/module.tpc".into(),
        }])
        .expect("override source");

        let resolver = Resolver::new()
            .with_source(ResolverSourceRef::Override(&override_source))
            .with_source(ResolverSourceRef::CompositeModule(&composite));
        let resref = ResRef::new("module").expect("resref");
        let resolved = resolver
            .resolve_texture_with_txi(&resref, ResourceTypeCode::from(ResourceType::Tpc))
            .expect("must resolve");
        assert_eq!(resolved.texture.provenance, ResolutionProvenance::Override);
        assert_eq!(&*resolved.texture.data, b"override-texture");
        let txi = resolved.txi.expect("txi");
        assert_eq!(
            txi.provenance,
            ResolutionProvenance::Composite(CompositeModuleSource::DialogErf)
        );
        assert_eq!(&*txi.data, b"composite-txi");
    }

    #[test]
    fn texture_with_txi_supports_tpc_tga_and_dds_queries() {
        let mut inputs = Vec::new();
        for (label, ty) in [
            ("tpc", ResourceType::Tpc),
            ("tga", ResourceType::Tga),
            ("dds", ResourceType::Dds),
        ] {
            inputs.push(OverrideInput {
                resref: "module".into(),
                resource_type: ResourceTypeCode::from(ty),
                data: label.as_bytes().to_vec(),
                source_label: format!("override/module.{label}"),
            });
        }
        inputs.push(OverrideInput {
            resref: "module".into(),
            resource_type: ResourceTypeCode::from(ResourceType::Txi),
            data: b"mipmap 0".to_vec(),
            source_label: "override/module.txi".into(),
        });

        let override_source = OverrideSource::from_inputs(inputs).expect("override");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&override_source));
        let resref = ResRef::new("module").expect("resref");

        let resolved_tpc = resolver
            .resolve_texture_with_txi(&resref, ResourceTypeCode::from(ResourceType::Tpc))
            .expect("tpc");
        assert_eq!(&*resolved_tpc.texture.data, b"tpc");
        assert_eq!(&*resolved_tpc.txi.expect("txi").data, b"mipmap 0");

        let resolved_tga = resolver
            .resolve_texture_with_txi(&resref, ResourceTypeCode::from(ResourceType::Tga))
            .expect("tga");
        assert_eq!(&*resolved_tga.texture.data, b"tga");
        assert_eq!(&*resolved_tga.txi.expect("txi").data, b"mipmap 0");

        let resolved_dds = resolver
            .resolve_texture_with_txi(&resref, ResourceTypeCode::from(ResourceType::Dds))
            .expect("dds");
        assert_eq!(&*resolved_dds.texture.data, b"dds");
        assert_eq!(&*resolved_dds.txi.expect("txi").data, b"mipmap 0");
    }

    #[test]
    fn tpc_handoff_parses_container_and_preserves_boundaries() {
        let payload = vec![0xAA; 16];
        let embedded_txi = b"cube 1\n".to_vec();
        let tpc_bytes = sample_tpc_bytes(&payload, &embedded_txi);

        let override_source = OverrideSource::from_inputs(vec![
            OverrideInput {
                resref: "module".into(),
                resource_type: ResourceTypeCode::from(ResourceType::Tpc),
                data: tpc_bytes.clone(),
                source_label: "override/module.tpc".into(),
            },
            OverrideInput {
                resref: "module".into(),
                resource_type: ResourceTypeCode::from(ResourceType::Txi),
                data: b"external 1".to_vec(),
                source_label: "override/module.txi".into(),
            },
        ])
        .expect("override source");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&override_source));

        let resref = ResRef::new("module").expect("resref");
        let handoff = resolver
            .resolve_tpc_with_txi_handoff(&resref)
            .expect("handoff parse")
            .expect("resolved");
        assert_eq!(&*handoff.resolved.texture.data, &*tpc_bytes);
        assert_eq!(handoff.tpc.payload, payload);
        assert_eq!(handoff.tpc.txi_footer, embedded_txi);
        assert_eq!(&*handoff.resolved.txi.expect("txi").data, b"external 1");
    }

    #[test]
    fn tpc_handoff_reports_parse_errors_for_invalid_tpc_data() {
        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".into(),
            resource_type: ResourceTypeCode::from(ResourceType::Tpc),
            data: b"bad".to_vec(),
            source_label: "override/module.tpc".into(),
        }])
        .expect("override source");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&override_source));
        let resref = ResRef::new("module").expect("resref");

        let err = resolver
            .resolve_tpc_with_txi_handoff(&resref)
            .expect_err("invalid tpc should fail");
        assert!(matches!(err, TpcHandoffError::ParseTpc { .. }));
    }

    #[test]
    fn tpc_handoff_exposes_embedded_payload_hint() {
        let payload = sample_dds_bytes();
        let tpc_bytes = sample_tpc_bytes_exact_payload(&payload);

        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".into(),
            resource_type: ResourceTypeCode::from(ResourceType::Tpc),
            data: tpc_bytes,
            source_label: "override/module.tpc".into(),
        }])
        .expect("override source");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&override_source));
        let resref = ResRef::new("module").expect("resref");

        let handoff = resolver
            .resolve_tpc_with_txi_handoff(&resref)
            .expect("handoff parse")
            .expect("resolved");
        assert_eq!(
            handoff.embedded_payload_hint(),
            TpcEmbeddedPayloadHint::DdsByMagic
        );
    }

    #[test]
    fn tpc_handoff_raw_query_validates_resref() {
        let resolver = Resolver::new();
        // Characters with no Windows-1252 mapping (CJK, emoji) are
        // the only resref inputs the validator still rejects post
        // engine audit. See resref.rs for the full rule set.
        let err = resolver
            .resolve_tpc_with_txi_handoff_raw("名前")
            .expect_err("invalid resref should fail");
        assert!(matches!(err, TpcHandoffError::InvalidResRef { .. }));
    }

    #[test]
    fn tpc_embedded_payload_hint_detects_dds_magic() {
        let payload = sample_dds_bytes();
        assert_eq!(
            classify_tpc_embedded_payload(payload.as_slice()),
            TpcEmbeddedPayloadHint::DdsByMagic
        );
    }

    #[test]
    fn tpc_embedded_payload_hint_detects_likely_tga() {
        let payload = sample_tga_bytes();
        assert_eq!(
            classify_tpc_embedded_payload(payload.as_slice()),
            TpcEmbeddedPayloadHint::LikelyTga
        );
    }

    #[test]
    fn tpc_embedded_payload_hint_is_unknown_when_no_signature_matches() {
        let payload = [0xFF_u8; 12];
        assert_eq!(
            classify_tpc_embedded_payload(&payload),
            TpcEmbeddedPayloadHint::Unknown
        );
    }

    #[test]
    fn tpc_embedded_payload_hint_requires_valid_dds_parse() {
        let payload = b"DDS not-a-valid-dds-container";
        assert_eq!(
            classify_tpc_embedded_payload(payload),
            TpcEmbeddedPayloadHint::Unknown
        );
    }

    // -- OverrideSource::load_from_directory --

    mod load_from_directory_tests {
        use super::super::OverrideSource;

        use std::fs;

        use rakata_core::{ResRef, ResourceType, ResourceTypeCode};
        use tempfile::TempDir;

        #[test]
        fn missing_directory_returns_empty_source() {
            let temp = TempDir::new().expect("create tempdir");
            let missing = temp.path().join("Override");

            let source = OverrideSource::load_from_directory(&missing)
                .expect("missing directory is not an error");
            assert_eq!(source.len(), 0);
        }

        #[test]
        fn empty_directory_returns_empty_source() {
            let temp = TempDir::new().expect("create tempdir");
            let override_dir = temp.path().join("Override");
            fs::create_dir(&override_dir).expect("create override dir");

            let source = OverrideSource::load_from_directory(&override_dir)
                .expect("empty directory is not an error");
            assert_eq!(source.len(), 0);
        }

        #[test]
        fn directory_name_is_matched_case_insensitively() {
            // On-disk: `override/`. Caller asks for `Override/`.
            let temp = TempDir::new().expect("create tempdir");
            let override_dir = temp.path().join("override");
            fs::create_dir(&override_dir).expect("create override dir");
            fs::write(override_dir.join("g_w_blstr.uti"), b"item bytes").expect("write fixture");

            let asked = temp.path().join("Override");
            let source = OverrideSource::load_from_directory(&asked)
                .expect("case-insensitive directory lookup must succeed");
            assert_eq!(source.len(), 1);
            let resref = ResRef::new("g_w_blstr").expect("valid resref");
            assert_eq!(
                source
                    .resolve(&resref, ResourceTypeCode::from(ResourceType::Uti))
                    .expect("must resolve"),
                b"item bytes",
            );
        }

        #[test]
        fn classifies_files_by_extension_case_insensitively() {
            let temp = TempDir::new().expect("create tempdir");
            let override_dir = temp.path().join("Override");
            fs::create_dir(&override_dir).expect("create override dir");
            fs::write(override_dir.join("g_w_blstr.UTI"), b"upper ext")
                .expect("write upper-cased extension");
            fs::write(override_dir.join("p_bastila.utc"), b"creature bytes")
                .expect("write lower-cased extension");

            let source =
                OverrideSource::load_from_directory(&override_dir).expect("load must succeed");
            assert_eq!(source.len(), 2);

            let blaster = ResRef::new("g_w_blstr").expect("valid resref");
            assert_eq!(
                source
                    .resolve(&blaster, ResourceTypeCode::from(ResourceType::Uti))
                    .expect("uti resolves"),
                b"upper ext",
            );
            let bastila = ResRef::new("p_bastila").expect("valid resref");
            assert_eq!(
                source
                    .resolve(&bastila, ResourceTypeCode::from(ResourceType::Utc))
                    .expect("utc resolves"),
                b"creature bytes",
            );
        }

        #[test]
        fn skips_files_with_unknown_extensions() {
            // Engine ignores files with extensions not in its
            // resource-type table (e.g. notes.txt, .log, .bak).
            let temp = TempDir::new().expect("create tempdir");
            let override_dir = temp.path().join("Override");
            fs::create_dir(&override_dir).expect("create override dir");
            fs::write(override_dir.join("notes.txt"), b"random notes").expect("write fixture");
            fs::write(override_dir.join("mod_backup.bak"), b"backup").expect("write fixture");
            fs::write(override_dir.join("g_w_blstr.uti"), b"real item").expect("write fixture");

            let source =
                OverrideSource::load_from_directory(&override_dir).expect("load must succeed");
            assert_eq!(source.len(), 1);
            let resref = ResRef::new("g_w_blstr").expect("valid resref");
            assert!(source
                .resolve(&resref, ResourceTypeCode::from(ResourceType::Uti))
                .is_some());
        }

        #[test]
        fn skips_files_whose_basename_is_not_a_valid_resref() {
            // Engine's resref validator rejects strings outside the
            // Windows-1252 encodable range. The loader skips silently.
            let temp = TempDir::new().expect("create tempdir");
            let override_dir = temp.path().join("Override");
            fs::create_dir(&override_dir).expect("create override dir");
            // CJK basename: not Windows-1252 encodable -> rejected.
            fs::write(override_dir.join("名前.uti"), b"bad name").expect("write fixture");
            fs::write(override_dir.join("g_w_blstr.uti"), b"good name").expect("write fixture");

            let source =
                OverrideSource::load_from_directory(&override_dir).expect("load must succeed");
            assert_eq!(source.len(), 1);
        }

        #[test]
        fn skips_subdirectories() {
            // Engine reads only the top level of Override/;
            // subdirectory contents are ignored even if they contain
            // valid resource files.
            let temp = TempDir::new().expect("create tempdir");
            let override_dir = temp.path().join("Override");
            fs::create_dir(&override_dir).expect("create override dir");
            let nested = override_dir.join("MyMod");
            fs::create_dir(&nested).expect("create nested dir");
            fs::write(nested.join("g_w_blstr.uti"), b"nested item")
                .expect("write fixture in subdir");
            fs::write(override_dir.join("p_bastila.utc"), b"top-level creature")
                .expect("write fixture at top");

            let source =
                OverrideSource::load_from_directory(&override_dir).expect("load must succeed");
            assert_eq!(source.len(), 1);
            let bastila = ResRef::new("p_bastila").expect("valid resref");
            assert!(source
                .resolve(&bastila, ResourceTypeCode::from(ResourceType::Utc))
                .is_some());
            let blaster = ResRef::new("g_w_blstr").expect("valid resref");
            assert!(source
                .resolve(&blaster, ResourceTypeCode::from(ResourceType::Uti))
                .is_none());
        }
    }
}
