//! Core primitives used throughout the KotOR Rust workspace.
//!
//! This crate is intentionally small and dependency-light. It holds shared value
//! types that are required by multiple higher-level crates.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// Resource reference (`ResRef`) value type and validation errors.
pub mod resref;
/// Shared text encoding helpers for binary format parsers/writers.
pub mod text;

/// Fixed-length resource reference type used in KotOR binary formats.
pub use resref::{ResRef, ResRefError};
/// Decodes bytes using a supported KotOR text encoding.
pub use text::decode_text;
/// Decodes bytes using strict lossless behavior for supported encodings.
pub use text::decode_text_strict;
/// Encodes text using a supported KotOR text encoding with strict lossless checks.
pub use text::encode_text;
/// Error returned when strict decoding encounters malformed input bytes.
pub use text::DecodeTextError;
/// Error returned when strict encoding cannot represent input text.
pub use text::EncodeTextError;
/// Supported text encodings used by KotOR formats.
pub use text::TextEncoding;
