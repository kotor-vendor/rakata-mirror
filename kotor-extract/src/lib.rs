//! Archive and resource-resolution helpers.
//!
//! This crate hosts higher-level lookup composition built on `kotor-formats`
//! and `kotor-resource`.
//!
//! Installation detection/probing is intentionally out of scope for this
//! workspace; downstream consumers own platform-specific discovery.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// Composite module composition and deterministic per-module resolution.
pub mod composite_module;
/// Shared ordered resource resolver across source families.
pub mod resolver;

/// Composite KotOR module abstraction.
pub use composite_module::CompositeModule;
/// Composite module loading and query errors.
pub use composite_module::CompositeModuleError;
/// Source part where a resolved resource was found.
pub use composite_module::CompositeModuleSource;
/// Resolved resource view with source provenance.
pub use composite_module::ResolvedResource;
/// One KEY/BIF BIF-index binding.
pub use resolver::KeyBifBinding;
/// KEY/BIF source adapter for resolver APIs.
pub use resolver::KeyBifSource;
/// Deterministic in-memory override source for resolver APIs.
pub use resolver::OverrideSource;
/// Concrete provenance for resolver results.
pub use resolver::ResolutionProvenance;
/// Shared ordered resource resolver.
pub use resolver::Resolver;
/// Errors produced by resolver operations.
pub use resolver::ResolverError;
/// One resolver output view.
pub use resolver::ResolverResult;
/// High-level source family classification.
pub use resolver::ResolverSourceFamily;
/// Borrowed source reference for resolver composition.
pub use resolver::ResolverSourceRef;
/// Texture resource plus optional TXI sidecar resolution view.
pub use resolver::TextureWithTxiResult;
/// Conservative hint for interpreting TPC embedded payload bytes.
pub use resolver::TpcEmbeddedPayloadHint;
/// TPC handoff helper error type.
pub use resolver::TpcHandoffError;
/// Parsed TPC handoff view plus optional external TXI sidecar.
pub use resolver::TpcWithTxiHandoffResult;
/// TXI sidecar lookup mode for texture resolver helpers.
pub use resolver::TxiCouplingMode;
