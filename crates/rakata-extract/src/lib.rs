//! Archive and resource-resolution helpers.
//!
//! This crate hosts higher-level lookup composition built on `rakata-formats`
//! and `rakata-core`.
//!
//! Installation detection/probing is intentionally out of scope for this
//! workspace; downstream consumers own platform-specific discovery.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![warn(clippy::as_conversions)]

/// Capsule archive (`ERF`/`RIM`) extraction primitives.
pub mod capsule;
/// `chitin.key` + KEY/BIF extraction primitives.
pub mod chitin;
/// Composite module composition and deterministic per-module resolution.
pub mod composite_module;
/// Loose-file extraction primitives.
pub mod file;
/// Unified game-installation resource access (RIM + KEY/BIF).
pub mod game_resources;
/// KEY/BIF extraction primitives.
pub mod keyfile;
/// Shared ordered resource resolver across source families.
pub mod resolver;
/// Talktable (`TLK`) extraction primitives.
pub mod talktable;
/// Resolver-backed lazy 2DA table cache for decoders.
pub mod twoda_cache;
/// Crate-internal shared utilities.
mod util;

/// In-memory capsule representation.
pub use capsule::Capsule;
/// Capsule archive family enum.
pub use capsule::CapsuleArchive;
/// Errors returned by capsule primitives.
pub use capsule::CapsuleError;
/// Borrowed capsule resource view.
pub use capsule::CapsuleResourceRef;
/// Canonical `chitin.key` wrapper for one game root.
pub use chitin::Chitin;
/// Errors returned by `chitin.key` primitives.
pub use chitin::ChitinError;
/// Composite KotOR module abstraction.
pub use composite_module::CompositeModule;
/// Composite module loading and query errors.
pub use composite_module::CompositeModuleError;
/// Source part where a resolved resource was found.
pub use composite_module::CompositeModuleSource;
/// Resolved resource view with source provenance.
pub use composite_module::ResolvedResource;
/// Reads one loose resource file and returns identifier + payload bytes.
pub use file::read_resource_file;
/// Errors returned by loose-file primitives.
pub use file::FileResourceError;
/// One loose on-disk resource file.
pub use file::ResourceFile;
/// Loaded loose-file payload.
pub use file::ResourceFileData;
/// Unified resource accessor for a game installation directory.
pub use game_resources::GameResources;
/// Errors produced by game-wide resource access.
pub use game_resources::GameResourcesError;
/// Result type for paired resource lookups.
pub use game_resources::ResourcePair;
/// Read-only KEY/BIF lookup wrapper.
pub use keyfile::KeyFile;
/// Errors returned by KEY/BIF primitives.
pub use keyfile::KeyFileError;
/// One KEY/BIF BIF-index binding.
pub use resolver::KeyBifBinding;
/// KEY/BIF source adapter for resolver APIs.
pub use resolver::KeyBifSource;
/// MDL handoff helper error type.
pub use resolver::MdlHandoffError;
/// MDL model resource plus optional MDX companion resolution view.
pub use resolver::MdlWithMdxHandoffResult;
/// Parsed MDL handoff view plus optional MDX vertex data.
pub use resolver::MdlWithMdxResult;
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
/// Read-only TLK lookup wrapper.
pub use talktable::TalkTable;
/// Errors returned by talktable primitives.
pub use talktable::TalkTableError;
/// Compile-time-validated [`TwoDaName`] constants for vanilla K1 2DAs.
pub use twoda_cache::tables;
/// Resolver-backed lazy cache of parsed 2DA tables.
pub use twoda_cache::TwoDaCache;
/// Errors produced by [`TwoDaCache`] operations.
pub use twoda_cache::TwoDaCacheError;
/// Validated 2DA table name (cache key).
pub use twoda_cache::TwoDaName;
