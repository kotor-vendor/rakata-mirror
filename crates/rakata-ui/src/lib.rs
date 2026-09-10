#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![warn(clippy::as_conversions)]

//! The vocabulary the rakata tools share.
//!
//! Colours named for what they mean, controls a user should recognise wherever
//! they meet them, and the one-frame harness their tests draw into. Two tools
//! keeping the same vocabulary in two places is how the same word comes to mean
//! two things, so it lives here instead.

pub mod testing;
pub mod widgets;

pub use widgets::{dirty_marker, find_bar, problem, revert_button, DIRTY, LANDED, NOTE, WRONG};
