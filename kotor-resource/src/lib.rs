//! Resource typing, identification, and lightweight format detection.
//!
//! This crate provides the shared metadata layer used by format readers/writers
//! and higher-level extract logic.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// Binary signature and extension-based resource type detection.
pub mod detect;
/// Packed KEY/BIF resource ID wrapper and helpers.
pub mod resource_id;
/// Case-insensitive `(resname, restype)` identifier abstraction.
pub mod resource_identifier;
/// Canonical resource type definitions and extension mapping.
pub mod resource_type;

/// Detects the most likely resource type for byte data.
pub use detect::detect_resource_type;
/// Packed KEY/BIF resource identifier.
pub use resource_id::ResourceId;
/// Error for invalid packed resource ID parts.
pub use resource_id::ResourceIdError;
/// Canonical resource identifier type.
pub use resource_identifier::ResourceIdentifier;
/// Resource type enum.
pub use resource_type::ResourceType;
/// Lossless resource type code wrapper for raw on-disk type IDs.
pub use resource_type::ResourceTypeCode;
