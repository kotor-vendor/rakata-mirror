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
//!   resolves an optional same-`resref` `TXI` sidecar using the same source
//!   precedence ordering.
//! - `Resolver::txi_coupling` controls whether `TXI` uses independent global
//!   precedence (current default) or must come from the same winning source as
//!   the texture resource.
//! - `Resolver::resolve_tpc_with_txi_handoff` resolves and parses TPC container
//!   data, exposing header/payload/footer plus conservative embedded-body hints.
//!
//! ## Case Sensitivity Policy
//! - Queries are case-insensitive via canonical `ResRef` normalization.
//! - Override collision handling is deterministic:
//!   - canonical key: `(lowercase_resref, resource_type)`
//!   - tie-break: keep first entry after deterministic source-label sorting
//!   - later duplicates are retained in collision metadata and ignored for lookup

use std::collections::HashMap;

use kotor_core::{ResRef, ResRefError};
use kotor_formats::{read_tpc_from_bytes, Bif, Key, Tpc, TpcBinaryError};
use kotor_resource::{ResourceId, ResourceType, ResourceTypeCode};
use thiserror::Error;

use crate::composite_module::{CompositeModule, CompositeModuleSource};

#[cfg(feature = "tracing")]
macro_rules! trace_debug {
    ($($arg:tt)*) => {
        tracing::debug!($($arg)*);
    };
}

#[cfg(not(feature = "tracing"))]
macro_rules! trace_debug {
    ($($arg:tt)*) => {};
}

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
    /// Borrowed payload bytes.
    pub data: &'a [u8],
}

/// Resolver output for a texture resource and optional TXI sidecar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureWithTxiResult<'a> {
    /// Resolved texture resource.
    pub texture: ResolverResult<'a>,
    /// Optional resolved TXI sidecar for the same `resref`.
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
    /// Payload starts with `DDS ` magic.
    DdsByMagic,
    /// Payload matches a plausible TGA header layout.
    LikelyTga,
    /// Payload does not match currently recognized hints.
    Unknown,
}

/// TXI sidecar lookup policy for texture resolver helpers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum TxiCouplingMode {
    /// Resolve TXI independently using normal global source precedence.
    ///
    /// This matches the resolver's current behavior baseline and existing
    /// parity tests.
    #[default]
    IndependentGlobal,
    /// Resolve TXI only from the same source that provided the texture.
    ///
    /// This mode is exposed to support engine-evidence validation for TXI
    /// coupling semantics without changing call-site APIs.
    CoupledToTextureSource,
}

impl<'a> TpcWithTxiHandoffResult<'a> {
    /// Returns a conservative hint for interpreting embedded payload bytes.
    pub fn embedded_payload_hint(&self) -> TpcEmbeddedPayloadHint {
        classify_tpc_embedded_payload(&self.tpc.payload)
    }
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
            a.source_label
                .to_ascii_lowercase()
                .cmp(&b.source_label.to_ascii_lowercase())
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
            let key = (canonical.clone(), resource_type);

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
                resref: canonical.clone(),
                resource_type,
                data,
                source_label,
            });
            this.key_index.insert((canonical, resource_type), index);
            Ok(())
        }
        add_entry_inner(self, resref, resource_type, data, source_label)
    }

    /// Returns all collision records.
    pub fn collisions(&self) -> &[OverrideCollision] {
        &self.collisions
    }

    /// Resolves one resource from the override source.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = resref.as_str(), resource_type = resource_type.raw_id())))]
    pub fn resolve(&self, resref: &ResRef, resource_type: ResourceTypeCode) -> Option<&[u8]> {
        let resolved = self
            .key_index
            .get(&(resref.clone(), resource_type))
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
}

impl<'a> KeyBifSource<'a> {
    /// Creates a KEY/BIF source bound to one KEY index.
    pub fn new(key: &'a Key) -> Self {
        Self {
            key,
            bifs: Vec::new(),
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
        self.bifs.push(KeyBifBinding { bif_index, bif });
    }

    /// Appends one BIF binding and returns `self`.
    pub fn with_bif(mut self, bif_index: u32, bif: &'a Bif) -> Self {
        self.push_bif(bif_index, bif);
        self
    }

    fn bif_for_index(&self, bif_index: u32) -> Option<&'a Bif> {
        self.bifs
            .iter()
            .find(|binding| binding.bif_index == bif_index)
            .map(|binding| binding.bif)
    }

    /// Resolves one resource using KEY/BIF metadata.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = resref.as_str(), resource_type = resource_type.raw_id())))]
    pub fn resolve(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Option<(u32, ResourceId, &'a [u8])> {
        let key_entry = self
            .key
            .resource_with_type(resref.as_str(), resource_type)?;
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
    /// KEY/BIF source reference.
    KeyBif(&'a KeyBifSource<'a>),
}

/// Shared ordered resolver.
#[derive(Debug, Clone, Default)]
pub struct Resolver<'a> {
    sources: Vec<ResolverSourceRef<'a>>,
    txi_coupling: TxiCouplingMode,
}

impl<'a> Resolver<'a> {
    /// Creates an empty resolver.
    pub fn new() -> Self {
        Self {
            sources: Vec::new(),
            txi_coupling: TxiCouplingMode::IndependentGlobal,
        }
    }

    /// Returns all configured source references in precedence order.
    pub fn sources(&self) -> &[ResolverSourceRef<'a>] {
        &self.sources
    }

    /// Returns the configured TXI lookup coupling mode.
    pub fn txi_coupling(&self) -> TxiCouplingMode {
        self.txi_coupling
    }

    /// Sets the TXI lookup coupling mode.
    pub fn set_txi_coupling(&mut self, txi_coupling: TxiCouplingMode) {
        self.txi_coupling = txi_coupling;
    }

    /// Sets the TXI lookup coupling mode and returns `self`.
    pub fn with_txi_coupling(mut self, txi_coupling: TxiCouplingMode) -> Self {
        self.set_txi_coupling(txi_coupling);
        self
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
                    resref: resref.clone(),
                    resource_type,
                    data,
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
                    data: found.data,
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
                    resref: resref.clone(),
                    resource_type,
                    data,
                })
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
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = resref.as_str(), resource_type = resource_type.raw_id())))]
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
    /// 2. Resolve `TXI` with the same `resref` using [`Self::txi_coupling`].
    ///
    /// If texture resolution fails, returns `None` even if a `TXI` exists.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = resref.as_str(), texture_type = texture_type.raw_id())))]
    pub fn resolve_texture_with_txi(
        &self,
        resref: &ResRef,
        texture_type: ResourceTypeCode,
    ) -> Option<TextureWithTxiResult<'_>> {
        let (texture_source_index, texture) =
            self.resolve_with_source_index(resref, texture_type)?;
        let txi_type = ResourceTypeCode::from(ResourceType::Txi);
        let txi = match self.txi_coupling {
            TxiCouplingMode::IndependentGlobal => self.resolve(resref, txi_type),
            TxiCouplingMode::CoupledToTextureSource => {
                let source = self.sources[texture_source_index];
                Self::resolve_from_source(source, resref, txi_type)
            }
        };
        // TODO(txi-parity): Promote one TXI coupling mode to canonical default
        // once engine-native evidence is collected and documented.
        trace_debug!(
            txi_coupling = ?self.txi_coupling,
            texture_source = ?texture.provenance.family(),
            txi_resolved = txi.is_some(),
            "texture+txi resolution complete"
        );
        Some(TextureWithTxiResult { texture, txi })
    }

    /// Resolves one resource from raw query values.
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = resref, resource_type = resource_type_id)))]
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
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(self), fields(resref = resref.as_str())))]
    pub fn resolve_tpc_with_txi_handoff(
        &self,
        resref: &ResRef,
    ) -> Result<Option<TpcWithTxiHandoffResult<'_>>, TpcHandoffError> {
        // TODO(tpc-handoff): Validate and refine embedded-body hint heuristics
        // (DDS magic vs likely TGA vs unknown) with fixture/disassembly
        // evidence, especially for ambiguous compressed payload cases.
        let resolved = match self
            .resolve_texture_with_txi(resref, ResourceTypeCode::from(ResourceType::Tpc))
        {
            Some(resolved) => resolved,
            None => {
                trace_debug!("tpc handoff miss");
                return Ok(None);
            }
        };
        let tpc = read_tpc_from_bytes(resolved.texture.data)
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

fn classify_tpc_embedded_payload(payload: &[u8]) -> TpcEmbeddedPayloadHint {
    if payload.starts_with(b"DDS ") {
        return TpcEmbeddedPayloadHint::DdsByMagic;
    }
    if is_likely_tga_payload(payload) {
        return TpcEmbeddedPayloadHint::LikelyTga;
    }
    TpcEmbeddedPayloadHint::Unknown
}

fn is_likely_tga_payload(payload: &[u8]) -> bool {
    if payload.len() < 18 {
        return false;
    }
    let color_map_type = payload[1];
    if !matches!(color_map_type, 0 | 1) {
        return false;
    }
    let image_type = payload[2];
    if !matches!(image_type, 1 | 2 | 3 | 9 | 10 | 11) {
        return false;
    }
    let width = u16::from_le_bytes([payload[12], payload[13]]);
    let height = u16::from_le_bytes([payload[14], payload[15]]);
    if width == 0 || height == 0 {
        return false;
    }
    let pixel_depth = payload[16];
    matches!(pixel_depth, 8 | 16 | 24 | 32)
}

#[cfg(test)]
mod tests {
    use kotor_core::ResRef;
    use kotor_formats::ErfFileType;
    use kotor_resource::{ResourceId, ResourceType, ResourceTypeCode};

    use crate::composite_module::{CompositeModule, CompositeModuleSource};

    use super::{
        classify_tpc_embedded_payload, KeyBifSource, OverrideInput, OverrideSource,
        ResolutionProvenance, Resolver, ResolverError, ResolverSourceRef, TpcEmbeddedPayloadHint,
        TpcHandoffError, TxiCouplingMode,
    };

    fn sample_composite(payload: &[u8]) -> CompositeModule {
        let mut erf = kotor_formats::Erf::new(ErfFileType::Erf);
        erf.push_resource_with_type(
            "module",
            ResourceTypeCode::from(ResourceType::Dlg),
            payload.to_vec(),
        );
        CompositeModule::from_archives("m01aa", None, None, Some(erf)).expect("composite")
    }

    fn sample_key_bif(payload: &[u8]) -> (kotor_formats::Key, kotor_formats::Bif) {
        let mut key = kotor_formats::Key::new();
        key.push_bif_entry("chitin\\test.bif", 0, 0);
        let resource_id = ResourceId::from_parts(0, 1).expect("resource id");
        key.push_resource_with_type(
            "MoDuLe",
            ResourceTypeCode::from(ResourceType::Dlg),
            resource_id,
        );

        let mut bif = kotor_formats::Bif::new();
        bif.push_resource_with_type(
            resource_id,
            ResourceTypeCode::from(ResourceType::Dlg),
            payload.to_vec(),
        );

        (key, bif)
    }

    fn sample_tpc_bytes(payload: &[u8], txi_footer: &[u8]) -> Vec<u8> {
        let header = kotor_formats::TpcHeader {
            data_size: 0,
            alpha_test: 0.5,
            width: 2,
            height: 2,
            pixel_type: 4,
            mipmap_count: 1,
            reserved: [0_u8; 114],
        };
        let tpc = kotor_formats::Tpc::new(header, payload.to_vec(), txi_footer.to_vec());
        kotor_formats::write_tpc_to_vec(&tpc).expect("tpc bytes")
    }

    #[test]
    fn resolver_prefers_sources_in_configured_order() {
        let composite = sample_composite(b"composite");
        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".to_string(),
            resource_type: ResourceTypeCode::from(ResourceType::Dlg),
            data: b"override".to_vec(),
            source_label: "override/Module.dlg".to_string(),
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
        assert_eq!(resolved.data, b"override");
    }

    #[test]
    fn resolver_falls_back_to_key_bif_when_higher_sources_miss() {
        let composite = sample_composite(b"composite");
        let override_source = OverrideSource::new();
        let mut key = kotor_formats::Key::new();
        key.push_bif_entry("chitin\\test.bif", 0, 0);
        let resource_id = ResourceId::from_parts(0, 2).expect("resource id");
        key.push_resource_with_type(
            "keyonly",
            ResourceTypeCode::from(ResourceType::Dlg),
            resource_id,
        );
        let mut bif = kotor_formats::Bif::new();
        bif.push_resource_with_type(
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
        assert_eq!(resolved.data, b"keybif");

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
        assert_eq!(resolved.data, b"composite");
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
        assert_eq!(resolved.data, b"keybif");
    }

    #[test]
    fn resolver_prefers_override_then_composite_then_key_bif() {
        let composite = sample_composite(b"composite");
        let (key, bif) = sample_key_bif(b"keybif");
        let key_bif = KeyBifSource::new(&key).with_bif(0, &bif);

        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".to_string(),
            resource_type: ResourceTypeCode::from(ResourceType::Dlg),
            data: b"override".to_vec(),
            source_label: "override/module.dlg".to_string(),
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
        assert_eq!(resolved.data, b"override");
        assert_eq!(resolved.provenance, ResolutionProvenance::Override);

        let resolver_without_override = Resolver::new()
            .with_source(ResolverSourceRef::CompositeModule(&composite))
            .with_source(ResolverSourceRef::KeyBif(&key_bif));
        let resolved = resolver_without_override
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("must resolve");
        assert_eq!(resolved.data, b"composite");
        assert_eq!(
            resolved.provenance,
            ResolutionProvenance::Composite(CompositeModuleSource::DialogErf)
        );

        let resolver_key_only = Resolver::new().with_source(ResolverSourceRef::KeyBif(&key_bif));
        let resolved = resolver_key_only
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("must resolve");
        assert_eq!(resolved.data, b"keybif");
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
        let err = resolver
            .resolve_raw("bad-name", ResourceType::Dlg.type_id())
            .expect_err("invalid resref should fail");
        assert!(matches!(err, ResolverError::InvalidResRef { .. }));
    }

    #[test]
    fn override_lookup_is_case_insensitive() {
        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "MoDuLe".to_string(),
            resource_type: ResourceTypeCode::from(ResourceType::Dlg),
            data: b"override".to_vec(),
            source_label: "override/Module.dlg".to_string(),
        }])
        .expect("override source");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&override_source));

        let resref = ResRef::new("module").expect("resref");
        let resolved = resolver
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("must resolve");
        assert_eq!(resolved.data, b"override");
    }

    #[test]
    fn override_collisions_are_deterministic_from_unsorted_inputs() {
        let source = OverrideSource::from_inputs(vec![
            OverrideInput {
                resref: "module".to_string(),
                resource_type: ResourceTypeCode::from(ResourceType::Dlg),
                data: b"late".to_vec(),
                source_label: "z_override/module.dlg".to_string(),
            },
            OverrideInput {
                resref: "MoDuLe".to_string(),
                resource_type: ResourceTypeCode::from(ResourceType::Dlg),
                data: b"early".to_vec(),
                source_label: "a_override/MODULE.dlg".to_string(),
            },
        ])
        .expect("override source");

        assert_eq!(source.collisions().len(), 1);

        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&source));
        let resref = ResRef::new("module").expect("resref");
        let resolved = resolver
            .resolve(&resref, ResourceTypeCode::from(ResourceType::Dlg))
            .expect("must resolve");
        assert_eq!(resolved.data, b"early");
    }

    #[test]
    fn texture_with_txi_returns_none_when_texture_is_missing() {
        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".to_string(),
            resource_type: ResourceTypeCode::from(ResourceType::Txi),
            data: b"mipmap 0".to_vec(),
            source_label: "override/module.txi".to_string(),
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
                resref: "MoDuLe".to_string(),
                resource_type: ResourceTypeCode::from(ResourceType::Tpc),
                data: b"texture".to_vec(),
                source_label: "override/module.tpc".to_string(),
            },
            OverrideInput {
                resref: "module".to_string(),
                resource_type: ResourceTypeCode::from(ResourceType::Txi),
                data: b"mipmap 0".to_vec(),
                source_label: "override/module.txi".to_string(),
            },
        ])
        .expect("override source");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&override_source));

        let resref = ResRef::new("MODULE").expect("resref");
        let resolved = resolver
            .resolve_texture_with_txi(&resref, ResourceTypeCode::from(ResourceType::Tpc))
            .expect("must resolve");
        assert_eq!(resolved.texture.data, b"texture");
        assert_eq!(resolved.txi.expect("txi").data, b"mipmap 0");
    }

    #[test]
    fn texture_with_txi_uses_same_source_order_for_txi_fallback() {
        let mut dialog_erf = kotor_formats::Erf::new(ErfFileType::Erf);
        dialog_erf.push_resource_with_type(
            "module",
            ResourceTypeCode::from(ResourceType::Tpc),
            b"composite-texture".to_vec(),
        );
        dialog_erf.push_resource_with_type(
            "module",
            ResourceTypeCode::from(ResourceType::Txi),
            b"composite-txi".to_vec(),
        );
        let composite =
            CompositeModule::from_archives("m01aa", None, None, Some(dialog_erf)).expect("module");
        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".to_string(),
            resource_type: ResourceTypeCode::from(ResourceType::Tpc),
            data: b"override-texture".to_vec(),
            source_label: "override/module.tpc".to_string(),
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
        assert_eq!(resolved.texture.data, b"override-texture");
        let txi = resolved.txi.expect("txi");
        assert_eq!(
            txi.provenance,
            ResolutionProvenance::Composite(CompositeModuleSource::DialogErf)
        );
        assert_eq!(txi.data, b"composite-txi");
    }

    #[test]
    fn texture_with_txi_can_couple_txi_to_texture_source() {
        let mut dialog_erf = kotor_formats::Erf::new(ErfFileType::Erf);
        dialog_erf.push_resource_with_type(
            "module",
            ResourceTypeCode::from(ResourceType::Tpc),
            b"composite-texture".to_vec(),
        );
        dialog_erf.push_resource_with_type(
            "module",
            ResourceTypeCode::from(ResourceType::Txi),
            b"composite-txi".to_vec(),
        );
        let composite =
            CompositeModule::from_archives("m01aa", None, None, Some(dialog_erf)).expect("module");

        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".to_string(),
            resource_type: ResourceTypeCode::from(ResourceType::Txi),
            data: b"override-txi".to_vec(),
            source_label: "override/module.txi".to_string(),
        }])
        .expect("override source");

        let resolver = Resolver::new()
            .with_source(ResolverSourceRef::Override(&override_source))
            .with_source(ResolverSourceRef::CompositeModule(&composite))
            .with_txi_coupling(TxiCouplingMode::CoupledToTextureSource);

        let resref = ResRef::new("module").expect("resref");
        let resolved = resolver
            .resolve_texture_with_txi(&resref, ResourceTypeCode::from(ResourceType::Tpc))
            .expect("must resolve");
        assert_eq!(
            resolved.texture.provenance,
            ResolutionProvenance::Composite(CompositeModuleSource::DialogErf)
        );
        let txi = resolved.txi.expect("txi");
        assert_eq!(
            txi.provenance,
            ResolutionProvenance::Composite(CompositeModuleSource::DialogErf)
        );
        assert_eq!(txi.data, b"composite-txi");
    }

    #[test]
    fn texture_with_txi_coupled_mode_returns_none_when_source_lacks_txi() {
        let mut dialog_erf = kotor_formats::Erf::new(ErfFileType::Erf);
        dialog_erf.push_resource_with_type(
            "module",
            ResourceTypeCode::from(ResourceType::Tpc),
            b"composite-texture".to_vec(),
        );
        let composite =
            CompositeModule::from_archives("m01aa", None, None, Some(dialog_erf)).expect("module");

        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".to_string(),
            resource_type: ResourceTypeCode::from(ResourceType::Txi),
            data: b"override-txi".to_vec(),
            source_label: "override/module.txi".to_string(),
        }])
        .expect("override source");

        let resolver = Resolver::new()
            .with_source(ResolverSourceRef::Override(&override_source))
            .with_source(ResolverSourceRef::CompositeModule(&composite))
            .with_txi_coupling(TxiCouplingMode::CoupledToTextureSource);

        let resref = ResRef::new("module").expect("resref");
        let resolved = resolver
            .resolve_texture_with_txi(&resref, ResourceTypeCode::from(ResourceType::Tpc))
            .expect("must resolve");
        assert_eq!(
            resolved.texture.provenance,
            ResolutionProvenance::Composite(CompositeModuleSource::DialogErf)
        );
        assert!(resolved.txi.is_none());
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
                resref: "module".to_string(),
                resource_type: ResourceTypeCode::from(ty),
                data: label.as_bytes().to_vec(),
                source_label: format!("override/module.{label}"),
            });
        }
        inputs.push(OverrideInput {
            resref: "module".to_string(),
            resource_type: ResourceTypeCode::from(ResourceType::Txi),
            data: b"mipmap 0".to_vec(),
            source_label: "override/module.txi".to_string(),
        });

        let override_source = OverrideSource::from_inputs(inputs).expect("override");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&override_source));
        let resref = ResRef::new("module").expect("resref");

        let resolved_tpc = resolver
            .resolve_texture_with_txi(&resref, ResourceTypeCode::from(ResourceType::Tpc))
            .expect("tpc");
        assert_eq!(resolved_tpc.texture.data, b"tpc");
        assert_eq!(resolved_tpc.txi.expect("txi").data, b"mipmap 0");

        let resolved_tga = resolver
            .resolve_texture_with_txi(&resref, ResourceTypeCode::from(ResourceType::Tga))
            .expect("tga");
        assert_eq!(resolved_tga.texture.data, b"tga");
        assert_eq!(resolved_tga.txi.expect("txi").data, b"mipmap 0");

        let resolved_dds = resolver
            .resolve_texture_with_txi(&resref, ResourceTypeCode::from(ResourceType::Dds))
            .expect("dds");
        assert_eq!(resolved_dds.texture.data, b"dds");
        assert_eq!(resolved_dds.txi.expect("txi").data, b"mipmap 0");
    }

    #[test]
    fn tpc_handoff_parses_container_and_preserves_boundaries() {
        let payload = vec![0xAA; 16];
        let embedded_txi = b"cube 1\n".to_vec();
        let tpc_bytes = sample_tpc_bytes(&payload, &embedded_txi);

        let override_source = OverrideSource::from_inputs(vec![
            OverrideInput {
                resref: "module".to_string(),
                resource_type: ResourceTypeCode::from(ResourceType::Tpc),
                data: tpc_bytes.clone(),
                source_label: "override/module.tpc".to_string(),
            },
            OverrideInput {
                resref: "module".to_string(),
                resource_type: ResourceTypeCode::from(ResourceType::Txi),
                data: b"external 1".to_vec(),
                source_label: "override/module.txi".to_string(),
            },
        ])
        .expect("override source");
        let resolver = Resolver::new().with_source(ResolverSourceRef::Override(&override_source));

        let resref = ResRef::new("module").expect("resref");
        let handoff = resolver
            .resolve_tpc_with_txi_handoff(&resref)
            .expect("handoff parse")
            .expect("resolved");
        assert_eq!(handoff.resolved.texture.data, tpc_bytes);
        assert_eq!(handoff.tpc.payload, payload);
        assert_eq!(handoff.tpc.txi_footer, embedded_txi);
        assert_eq!(handoff.resolved.txi.expect("txi").data, b"external 1");
    }

    #[test]
    fn tpc_handoff_reports_parse_errors_for_invalid_tpc_data() {
        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".to_string(),
            resource_type: ResourceTypeCode::from(ResourceType::Tpc),
            data: b"bad".to_vec(),
            source_label: "override/module.tpc".to_string(),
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
        let mut payload = vec![0_u8; 16];
        payload[..4].copy_from_slice(b"DDS ");
        let tpc_bytes = sample_tpc_bytes(&payload, &[]);

        let override_source = OverrideSource::from_inputs(vec![OverrideInput {
            resref: "module".to_string(),
            resource_type: ResourceTypeCode::from(ResourceType::Tpc),
            data: tpc_bytes,
            source_label: "override/module.tpc".to_string(),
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
        let err = resolver
            .resolve_tpc_with_txi_handoff_raw("bad-name")
            .expect_err("invalid resref should fail");
        assert!(matches!(err, TpcHandoffError::InvalidResRef { .. }));
    }

    #[test]
    fn tpc_embedded_payload_hint_detects_dds_magic() {
        let payload = b"DDS \x01\x02\x03\x04";
        assert_eq!(
            classify_tpc_embedded_payload(payload),
            TpcEmbeddedPayloadHint::DdsByMagic
        );
    }

    #[test]
    fn tpc_embedded_payload_hint_detects_likely_tga() {
        let mut payload = [0_u8; 18];
        payload[1] = 0; // no color map
        payload[2] = 2; // uncompressed true-color
        payload[12] = 1; // width
        payload[14] = 1; // height
        payload[16] = 32; // bpp
        assert_eq!(
            classify_tpc_embedded_payload(&payload),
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
}
