//! Error types for save I/O operations.

use std::path::PathBuf;

use rakata_formats::{ErfBinaryError, GffBinaryError};
use thiserror::Error;

/// Save backend error.
#[derive(Debug, Error)]
pub enum SaveEditorError {
    /// Filesystem I/O failure.
    #[error("I/O failure for `{path}`: {source}")]
    Io {
        /// Path involved in failure.
        path: PathBuf,
        /// Source I/O error.
        #[source]
        source: std::io::Error,
    },
    /// Archive parse/write failure.
    #[error(transparent)]
    Archive(#[from] ErfBinaryError),
    /// Missing required resource in archive.
    #[error("missing required resource `{resource}` in save archive")]
    MissingResource {
        /// Required resource name.
        resource: &'static str,
    },
    /// Missing required nested resource in archive.
    #[error("missing required resource `{resource}` in save archive")]
    MissingArchiveResource {
        /// Required nested resource name.
        resource: String,
    },
    /// Missing required sidecar file in split save layout.
    #[error("missing required save directory file `{filename}` in `{directory}`")]
    MissingDirectoryFile {
        /// Expected filename.
        filename: &'static str,
        /// Searched directory path.
        directory: PathBuf,
    },
    /// Input path had no parent folder.
    #[error("selected path has no parent directory: `{path}`")]
    NoParent {
        /// Input path lacking a parent.
        path: PathBuf,
    },
    /// Input path does not map to canonical split-save layout.
    #[error("unsupported save input path `{path}`: {detail}")]
    UnsupportedInputPath {
        /// Path provided by caller.
        path: PathBuf,
        /// Why this path is unsupported.
        detail: &'static str,
    },
    /// GFF parse failure.
    #[error("failed to parse `{resource}` GFF: {source}")]
    GffParse {
        /// Resource label.
        resource: &'static str,
        /// Source parse error.
        #[source]
        source: GffBinaryError,
    },
    /// GFF serialization failure.
    #[error("failed to serialize `{resource}` GFF: {source}")]
    GffWrite {
        /// Resource label.
        resource: &'static str,
        /// Source serialization error.
        #[source]
        source: GffBinaryError,
    },
    /// Missing required field.
    #[error("missing required field `{field}` in `{resource}`")]
    MissingField {
        /// Resource label.
        resource: &'static str,
        /// Field label.
        field: &'static str,
    },
    /// Field type mismatch.
    #[error("invalid type for `{field}` in `{resource}`: expected {expected}, got {actual}")]
    InvalidFieldType {
        /// Resource label.
        resource: &'static str,
        /// Field label.
        field: &'static str,
        /// Expected type.
        expected: &'static str,
        /// Actual type.
        actual: &'static str,
    },
    /// Global-vars structure mismatch.
    #[error("invalid globals data: {detail}")]
    InvalidGlobalsData {
        /// Validation failure detail.
        detail: String,
    },
    /// Leader player-list index exceeded available entries.
    #[error("leader player-list index {index} is out of range for `{resource}` length {len}")]
    LeaderListIndexOutOfRange {
        /// Resource label.
        resource: &'static str,
        /// Requested player-list index.
        index: usize,
        /// Player-list length.
        len: usize,
    },
    /// Party member count exceeds serialized field capacity.
    #[error("party member count exceeds UInt8 capacity: {count}")]
    TooManyPartyMembers {
        /// Count that exceeded serialized limits.
        count: usize,
    },
    /// Internal invariant failure.
    #[error("internal invariant failure: {detail}")]
    InternalInvariant {
        /// Invariant detail.
        detail: &'static str,
    },
}
