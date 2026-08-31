//! Archive and resource-resolution helpers.
//!
//! This crate hosts higher-level lookup composition built on `rakata-formats`
//! and `rakata-core`.
//!
//! Installation detection/probing is intentionally out of scope for this
//! workspace; downstream consumers own platform-specific discovery.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::missing_errors_doc)]
#![warn(clippy::as_conversions)]

/// `chitin.key` + KEY/BIF extraction primitives.
pub mod chitin;
/// Composite module composition and deterministic per-module resolution.
pub mod composite_module;
/// Loose-file extraction primitives.
pub mod file;
/// Tiered owned game-install VFS.
pub mod game_vfs;
/// Install-backed content source.
pub mod install_content;
/// KEY/BIF extraction primitives.
pub mod keyfile;
/// Save-game archive mounting.
pub mod save_source;
/// Talktable (`TLK`) extraction primitives.
pub mod talktable;
/// The install's `TexturePacks/` archives.
pub mod texture_packs;
/// GameVfs-backed lazy 2DA table cache for decoders.
pub mod twoda_cache;
/// Crate-internal shared utilities.
mod util;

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
/// Per-part read health of a mounted module.
pub use composite_module::PartHealth;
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
/// Which tier held a resource it could not read.
pub use game_vfs::DefectTier;
/// Tiered owned game-install VFS mounted on a game install.
pub use game_vfs::GameVfs;
/// Errors produced by GameVfs operations.
pub use game_vfs::GameVfsError;
/// One GameVfs output view.
pub use game_vfs::GameVfsResult;
/// MDL handoff helper error type.
pub use game_vfs::MdlHandoffError;
/// MDL model resource plus optional MDX companion resolution view.
pub use game_vfs::MdlWithMdxHandoffResult;
/// Parsed MDL handoff view plus optional MDX vertex data.
pub use game_vfs::MdlWithMdxResult;
/// Deterministic in-memory override source for GameVfs APIs.
pub use game_vfs::OverridePayload;
pub use game_vfs::OverrideSource;
/// A tier walk's outcome: what was found, and what was unreadable.
pub use game_vfs::Resolution;
/// A resource a tier holds and could not read.
pub use game_vfs::ResolutionDefect;
/// Concrete provenance for GameVfs results.
pub use game_vfs::ResolutionProvenance;
/// Tier-tagged origin of a resource enumerated by
/// [`GameVfs::for_each_resource`] or
/// [`GameVfs::for_each_resource_pair`].
pub use game_vfs::ResourceOrigin;
/// Saved module state that enumeration leaves out.
pub use game_vfs::SaveEnumerationExclusion;
/// Texture resource plus optional TXI sidecar resolution view.
pub use game_vfs::TextureWithTxiResult;
/// Conservative hint for interpreting TPC embedded payload bytes.
pub use game_vfs::TpcEmbeddedPayloadHint;
/// TPC handoff helper error type.
pub use game_vfs::TpcHandoffError;
/// Parsed TPC handoff view plus optional external TXI sidecar.
pub use game_vfs::TpcWithTxiHandoffResult;
/// Install-backed source for every capability a reader resolves.
pub use install_content::InstallContent;
/// Read-only KEY/BIF lookup wrapper.
pub use keyfile::KeyFile;
/// Errors returned by KEY/BIF primitives.
pub use keyfile::KeyFileError;
/// A nested module archive that could not be indexed.
pub use save_source::SaveModuleDefect;
/// A mounted save game's archive contents.
pub use save_source::SaveSource;
/// Read-only TLK lookup wrapper.
pub use talktable::TalkTable;
/// Errors returned by talktable primitives.
pub use talktable::TalkTableError;
/// GameVfs-backed lazy cache of parsed 2DA tables.
pub use twoda_cache::TwoDaCache;
/// Errors produced by [`TwoDaCache`] operations.
pub use twoda_cache::TwoDaCacheError;
