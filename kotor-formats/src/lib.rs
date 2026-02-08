//! Binary and text format readers/writers for KotOR resources.
//!
//! Modules in this crate are implementation-focused and designed to support
//! deterministic roundtrip behavior.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// Talk table (TLK) binary support.
pub mod tlk;

/// Reads TLK binary data from a seekable reader.
pub use tlk::read_tlk;
/// Reads TLK binary data directly from bytes.
pub use tlk::read_tlk_from_bytes;
/// Writes TLK binary data to an output writer.
pub use tlk::write_tlk;
/// Serializes TLK binary data into a byte vector.
pub use tlk::write_tlk_to_vec;
/// In-memory TLK container type.
pub use tlk::Tlk;
/// TLK binary parsing/serialization error type.
pub use tlk::TlkBinaryError;
/// In-memory TLK entry type.
pub use tlk::TlkEntry;
