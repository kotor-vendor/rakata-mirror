//! GFF resource validation for KotOR modding.
//!
//! `rakata-lint` validates raw GFF files against engine-derived field schemas
//! produced by Phase 0 Ghidra audits of `swkotor.exe`. It operates on parsed
//! [`Gff`](rakata_formats::gff::Gff) data — not typed generics — so it sees
//! every field in the binary, including unmodeled ones.
//!
//! # Usage
//!
//! ```no_run
//! use rakata_formats::read_gff_from_bytes;
//! use rakata_lint::lint;
//!
//! let gff = read_gff_from_bytes(include_bytes!("../../../fixtures/test.utw"))
//!     .expect("valid GFF");
//! let diagnostics = lint(&gff);
//! for d in &diagnostics {
//!     println!("{d}");
//! }
//! ```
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

use rakata_formats::gff::Gff;
use schema::validate_schema;

/// Lint a parsed GFF resource, returning all diagnostics.
///
/// Dispatches to the appropriate per-type schema based on `gff.file_type`.
/// Returns an empty `Vec` for unrecognized file types (no schema available).
pub fn lint(gff: &Gff) -> Vec<LintDiagnostic> {
    let schema = match &gff.file_type {
        b"ARE " => schemas::are::SCHEMA,
        b"DLG " => schemas::dlg::SCHEMA,
        b"GIT " => schemas::git::SCHEMA,
        b"IFO " => schemas::ifo::SCHEMA,
        b"UTC " => schemas::utc::SCHEMA,
        b"UTD " => schemas::utd::SCHEMA,
        b"UTI " => schemas::uti::SCHEMA,
        b"UTM " => schemas::utm::SCHEMA,
        b"UTP " => schemas::utp::SCHEMA,
        b"UTS " => schemas::uts::SCHEMA,
        b"UTT " => schemas::utt::SCHEMA,
        b"UTE " => schemas::ute::SCHEMA,
        b"UTW " => schemas::utw::SCHEMA,
        _ => return Vec::new(),
    };

    let type_str = std::str::from_utf8(&gff.file_type).unwrap_or("????").trim();

    validate_schema(&gff.root, schema, type_str)
}
