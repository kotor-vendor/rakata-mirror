//! Facade crate that re-exports the workspace modules as one API surface.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// Re-export of `kotor-core`.
pub use kotor_core as core;
/// Re-export of `kotor-extract`.
pub use kotor_extract as extract;
/// Re-export of `kotor-formats`.
pub use kotor_formats as formats;
/// Re-export of `kotor-generics`.
pub use kotor_generics as generics;
/// Re-export of `kotor-resource`.
pub use kotor_resource as resource;
