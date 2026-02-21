//! GFF resource validation for KotOR modding.
//!
//! `rakata-lint` validates raw GFF files against engine-derived field schemas
//! produced by Phase 0 Ghidra audits of `swkotor.exe`. It operates on parsed
//! [`Gff`](rakata_formats::gff::Gff) data — not typed generics — so it sees
//! every field in the binary, including unmodeled ones.
//!
//! # Phases
//!
//! - **Phase 1** (current): Schema validation — field type checks, required
//!   field checks, unrecognized field reporting.
//! - **Phase 2** (planned): Range and reference validation — 2DA lookups,
//!   ResRef resolution.
//! - **Phase 3** (planned): Cross-resource consistency — linked tags, inventory
//!   items, conversations.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod diagnostic;
mod schema;
mod schemas;

pub use diagnostic::{LintDiagnostic, Severity};
pub use schema::{FieldSchema, GffType};
