//! Core primitives used throughout the KotOR Rust workspace.
//!
//! This crate is intentionally small and dependency-light. It holds shared value
//! types that are required by multiple higher-level crates.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// Language ID wrapper used by localized/text-bearing formats.
pub mod language_id;
/// Resource reference (`ResRef`) value type and validation errors.
pub mod resref;
/// TLK string-reference (`StrRef`) value type and conversion helpers.
pub mod strref;
/// Shared text encoding helpers for binary format parsers/writers.
pub mod text;

/// Language ID wrapper used for TLK and localized-string metadata.
pub use language_id::LanguageId;
/// Fixed-length resource reference type used in KotOR binary formats.
pub use resref::{ResRef, ResRefError};
/// TLK string-reference wrapper used by cross-format structures.
pub use strref::{StrRef, StrRefError, INVALID_STRREF_RAW};
/// Decodes bytes using a supported KotOR text encoding.
pub use text::decode_text;
/// Decodes bytes using strict lossless behavior for supported encodings.
pub use text::decode_text_strict;
/// Encodes text using a supported KotOR text encoding with strict lossless checks.
pub use text::encode_text;
/// Resolves a KotOR language ID to its configured text encoding.
pub use text::text_encoding_for_language;
/// Error returned when strict decoding encounters malformed input bytes.
pub use text::DecodeTextError;
/// Error returned when strict encoding cannot represent input text.
pub use text::EncodeTextError;
/// Error returned when a language ID does not map to a supported encoding.
pub use text::LanguageEncodingError;
/// Supported text encodings used by KotOR formats.
pub use text::TextEncoding;
