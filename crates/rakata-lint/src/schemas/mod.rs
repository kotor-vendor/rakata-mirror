//! Per-type GFF field schemas derived from Phase 0 engine audits.
//!
//! Each submodule exports a `SCHEMA` constant: a static slice of [`FieldSchema`]
//! entries describing every field the K1 engine reads for that GFF type.

pub mod utd;
pub mod uti;
pub mod utm;
pub mod utp;
pub mod uts;
pub mod utt;
pub mod utw;
