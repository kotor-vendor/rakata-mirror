//! Higher-level typed wrappers around GFF-backed game resources.
//!
//! This crate is scaffolded and will host strongly typed structures such as
//! `ARE`, `UTC`, and related conversion helpers.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// Current implementation status for this crate.
pub const PORT_STATUS: &str = "are-bootstrap";

/// Typed ARE (`.are`) model and conversion helpers.
pub mod are;

/// Reads typed ARE data from a reader.
pub use are::read_are;
/// Reads typed ARE data from bytes.
pub use are::read_are_from_bytes;
/// Writes typed ARE data to a writer.
pub use are::write_are;
/// Writes typed ARE data to bytes.
pub use are::write_are_to_vec;
/// Typed ARE model.
pub use are::Are;
/// Errors produced while reading/writing typed ARE data.
pub use are::AreError;
/// Typed nested map model for ARE resources.
pub use are::AreMap;
/// Typed nested room model for ARE resources.
pub use are::AreRoom;
