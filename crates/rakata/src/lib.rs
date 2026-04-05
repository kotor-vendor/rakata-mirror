//! Facade crate that re-exports the workspace modules as one API surface.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![warn(clippy::as_conversions)]

/// Re-export of `rakata-core`.
pub use rakata_core as core;
/// Re-export of `rakata-extract`.
pub use rakata_extract as extract;
/// Re-export of `rakata-formats`.
pub use rakata_formats as formats;
/// Re-export of `rakata-generics`.
pub use rakata_generics as generics;
