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

/// Composite KotOR module abstraction.
pub use composite_module::CompositeModule;
/// Composite module loading and query errors.
pub use composite_module::CompositeModuleError;
/// Source part where a resolved resource was found.
pub use composite_module::CompositeModuleSource;
/// Resolved resource view with source provenance.
pub use composite_module::ResolvedResource;
