//! Shared resource resolver for ordered source families.
//!
//! The resolver composes multiple source families and performs first-match
//! lookups for `(resref, type)` in the provided precedence order.
//!
//! ## Initial Source Families
//! - Override (in-memory source model)
//! - Composite module (`.rim`, `_s.rim`, `_dlg.erf`)
//!
//! ## Case Sensitivity Policy
//! - Queries are case-insensitive via canonical `ResRef` normalization.
//! - Override collision handling is deterministic:
//!   - canonical key: `(lowercase_resref, resource_type)`
//!   - tie-break: keep first entry after deterministic source-label sorting
//!   - later duplicates are retained in collision metadata and ignored for lookup

use std::collections::HashMap;
use std::fmt::{Display, Formatter};

use kotor_core::{ResRef, ResRefError};
use kotor_resource::ResourceTypeCode;

use crate::composite_module::{CompositeModule, CompositeModuleSource};

/// High-level source family used by the shared resolver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResolverSourceFamily {
    /// Override source family.
    Override,
    /// Composite module source family.
    CompositeModule,
}

/// Concrete provenance for a resolved resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResolutionProvenance {
    /// Resource came from an override entry.
    Override,
    /// Resource came from one composite module part.
    Composite(CompositeModuleSource),
}

impl ResolutionProvenance {
    /// Returns the high-level source family for this provenance.
    pub fn family(self) -> ResolverSourceFamily {
        match self {
            Self::Override => ResolverSourceFamily::Override,
            Self::Composite(_) => ResolverSourceFamily::CompositeModule,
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
    pub fn from_inputs(mut inputs: Vec<OverrideInput>) -> Result<Self, ResolverError> {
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
        let source_label = source_label.into();
        let canonical = ResRef::new(resref).map_err(|source| ResolverError::InvalidResRef {
            value: resref.to_string(),
            source,
        })?;
        let key = (canonical.clone(), resource_type);

        if let Some(kept_index) = self.key_index.get(&key).copied() {
            self.collisions.push(OverrideCollision {
                resref: canonical,
                resource_type,
                kept_source_label: self.entries[kept_index].source_label.clone(),
                ignored_source_label: source_label,
            });
            return Ok(());
        }

        let index = self.entries.len();
        self.entries.push(OverrideEntry {
            resref: canonical.clone(),
            resource_type,
            data,
            source_label,
        });
        self.key_index.insert((canonical, resource_type), index);
        Ok(())
    }

    /// Returns all collision records.
    pub fn collisions(&self) -> &[OverrideCollision] {
        &self.collisions
    }

    /// Resolves one resource from the override source.
    pub fn resolve(&self, resref: &ResRef, resource_type: ResourceTypeCode) -> Option<&[u8]> {
        self.key_index
            .get(&(resref.clone(), resource_type))
            .and_then(|index| self.entries.get(*index))
            .map(|entry| entry.data.as_slice())
    }
}

/// Borrowed resolver source reference.
#[derive(Debug, Clone, Copy)]
pub enum ResolverSourceRef<'a> {
    /// Override source reference.
    Override(&'a OverrideSource),
    /// Composite module source reference.
    CompositeModule(&'a CompositeModule),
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

    /// Resolves one resource using configured source precedence.
    pub fn resolve(
        &self,
        resref: &ResRef,
        resource_type: ResourceTypeCode,
    ) -> Option<ResolverResult<'_>> {
        for source in &self.sources {
            match source {
                ResolverSourceRef::Override(override_source) => {
                    if let Some(data) = override_source.resolve(resref, resource_type) {
                        return Some(ResolverResult {
                            provenance: ResolutionProvenance::Override,
                            resref: resref.clone(),
                            resource_type,
                            data,
                        });
                    }
                }
                ResolverSourceRef::CompositeModule(composite) => {
                    if let Some(found) = composite.resolve(resref, resource_type) {
                        return Some(ResolverResult {
                            provenance: ResolutionProvenance::Composite(found.source),
                            resref: found.resref,
                            resource_type: found.resource_type,
                            data: found.data,
                        });
                    }
                }
            }
        }
        None
    }

    /// Resolves one resource from raw query values.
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
}

/// Errors produced by resolver setup/query operations.
#[derive(Debug)]
pub enum ResolverError {
    /// Query/entry resref failed validation.
    InvalidResRef {
        /// Original invalid value.
        value: String,
        /// Validation details.
        source: ResRefError,
    },
}

impl Display for ResolverError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidResRef { value, source } => {
                write!(f, "invalid resref `{value}`: {source}")
            }
        }
    }
}

impl std::error::Error for ResolverError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidResRef { source, .. } => Some(source),
        }
    }
}

#[cfg(test)]
mod tests {
    use kotor_core::ResRef;
    use kotor_formats::ErfFileType;
    use kotor_resource::{ResourceType, ResourceTypeCode};

    use crate::composite_module::{CompositeModule, CompositeModuleSource};

    use super::{
        OverrideInput, OverrideSource, ResolutionProvenance, Resolver, ResolverError,
        ResolverSourceRef,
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
}
