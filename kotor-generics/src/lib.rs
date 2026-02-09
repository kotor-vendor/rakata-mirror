//! Higher-level typed wrappers around GFF-backed game resources.
//!
//! This crate is scaffolded and will host strongly typed structures such as
//! `ARE`, `UTC`, and related conversion helpers.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// Current implementation status for this crate.
pub const PORT_STATUS: &str = "are-utc-uti-bootstrap";

/// Typed ARE (`.are`) model and conversion helpers.
pub mod are;
/// Typed UTC (`.utc`) model and conversion helpers.
pub mod utc;
/// Typed UTI (`.uti`) model and conversion helpers.
pub mod uti;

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
/// Reads typed UTC data from a reader.
pub use utc::read_utc;
/// Reads typed UTC data from bytes.
pub use utc::read_utc_from_bytes;
/// Writes typed UTC data to a writer.
pub use utc::write_utc;
/// Writes typed UTC data to bytes.
pub use utc::write_utc_to_vec;
/// Typed UTC model.
pub use utc::Utc;
/// Typed UTC class entry model.
pub use utc::UtcClass;
/// Errors produced while reading/writing typed UTC data.
pub use utc::UtcError;
/// Typed UTC skill set model.
pub use utc::UtcSkills;
/// Reads typed UTI data from a reader.
pub use uti::read_uti;
/// Reads typed UTI data from bytes.
pub use uti::read_uti_from_bytes;
/// Writes typed UTI data to a writer.
pub use uti::write_uti;
/// Writes typed UTI data to bytes.
pub use uti::write_uti_to_vec;
/// Typed UTI model.
pub use uti::Uti;
/// Errors produced while reading/writing typed UTI data.
pub use uti::UtiError;
/// Typed UTI property entry model.
pub use uti::UtiProperty;
