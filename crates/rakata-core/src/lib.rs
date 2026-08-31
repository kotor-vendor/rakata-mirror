//! Core primitives used throughout the KotOR Rust workspace.
//!
//! This crate holds shared value types (`ResRef`, `ResourceType`, `ResourceId`)
//! and core utilities (`fs`, `text`, `detect`) required by multiple higher-level crates.
//!
//! It is intentionally dependency-light, serving as the foundational layer for
//! the workspace.

#![warn(clippy::as_conversions)]
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::missing_errors_doc)]

/// ASCII string utilities shared across KotOR crates.
pub mod ascii;
/// Binary signature and extension-based resource type detection.
pub mod detect;
/// Filesystem helpers shared across KotOR crates.
pub mod fs;
/// Language ID wrapper used by localized/text-bearing formats.
pub mod language_id;
/// Packed KEY/BIF resource ID wrapper and helpers.
pub mod resource_id;
/// Case-insensitive `(resname, restype)` identifier abstraction.
pub mod resource_identifier;
/// Canonical resource type definitions and extension mapping.
pub mod resource_type;
/// Resource reference (`ResRef`) value type and validation errors.
pub mod resref;
/// TLK string-reference (`StrRef`) value type and conversion helpers.
pub mod strref;
/// Shared text encoding helpers for binary format parsers/writers.
pub mod text;
/// Validated 2DA table names and the known vanilla table set.
pub mod twoda_name;

/// Zero-allocation ASCII case-insensitive string ordering.
pub use ascii::cmp_ascii_case_insensitive;
/// Detects the most likely resource type for byte data.
pub use detect::detect_resource_type;
/// Language ID wrapper used for TLK and localized-string metadata.
pub use language_id::LanguageId;
/// Packed KEY/BIF resource identifier.
pub use resource_id::{ResourceId, ResourceIdError};
/// Canonical resource identifier type.
pub use resource_identifier::ResourceIdentifier;
/// Resource type enum.
pub use resource_type::{ResourceType, ResourceTypeCode};
/// Fixed-length resource reference type used in KotOR binary formats.
pub use resref::{ResRef, ResRefError, MAX_RESREF_LEN};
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
/// Compile-time-validated `TwoDaName` constants for vanilla K1 2DAs.
pub use twoda_name::tables;
/// Validated 2DA table name.
pub use twoda_name::TwoDaName;
