//! GFF corpus validation across every typed view.
//!
//! Reached through `validate gff`; there is no per-format noun here because
//! the question spans all fourteen views at once.

pub mod absent;
pub mod census;
pub mod corpus;
pub mod struct_ids;
