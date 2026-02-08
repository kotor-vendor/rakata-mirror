//! Core primitives used throughout the KotOR Rust workspace.
//!
//! This crate is intentionally small and dependency-light. It holds shared value
//! types that are required by multiple higher-level crates.

#![forbid(unsafe_code)]
#![allow(clippy::module_name_repetitions)]
#![deny(missing_docs)]

/// Resource reference (`ResRef`) value type and validation errors.
pub mod resref;

/// Fixed-length resource reference type used in KotOR binary formats.
pub use resref::{ResRef, ResRefError};
