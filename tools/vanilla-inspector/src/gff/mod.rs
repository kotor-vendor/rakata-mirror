//! GFF corpus validation across every typed view.
//!
//! Reached through `validate gff`; there is no per-format noun here because
//! the question spans all fourteen views at once.

pub mod absent;
pub mod census;
pub mod corpus;
/// `validate bytes`: does a GFF re-serialise to the bytes it was read from?
pub mod fidelity;
pub mod struct_ids;
