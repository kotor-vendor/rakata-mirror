//! GFF resource validation for KotOR modding.
//!
//! `rakata-lint` validates raw GFF files against engine-derived field schemas
//! produced by Phase 0 Ghidra audits of `swkotor.exe`. It operates on parsed
//! [`Gff`](rakata_formats::gff::Gff) data - not typed generics - so it sees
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
//! - **Phase 1** (current): Schema validation - field type checks, required
//!   field checks, unrecognized field reporting, recursive sub-list validation.
//! - **Phase 2** (planned): Range and reference validation - 2DA lookups,
//!   ResRef resolution.
//! - **Phase 3** (planned): Cross-resource consistency - linked tags, inventory
//!   items, conversations.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![warn(clippy::as_conversions)]

// Phase 2A staging: the context module is fully internal until
// commit A5 introduces `lint_with_context`. The module-level
// `dead_code` allow keeps the foundation commits self-contained
// without per-item attribute churn; remove this allow when A5 lands.
#[allow(dead_code)]
mod context;
mod diagnostic;
mod rules;
mod schema;

pub use diagnostic::{LintDiagnostic, Severity};
pub use rakata_formats::gff_schema::{FieldSchema, GffType};

use rakata_formats::gff::Gff;
use rakata_formats::gff_schema::GffSchema;
use rakata_generics::{
    are::Are, dlg::Dlg, git::Git, ifo::Ifo, utc::Utc, utd::Utd, ute::Ute, uti::Uti, utm::Utm,
    utp::Utp, uts::Uts, utt::Utt, utw::Utw,
};
use schema::validate_schema;

/// Lint a parsed GFF resource, returning all diagnostics.
///
/// Dispatches to the appropriate per-type schema based on `gff.file_type`.
/// Returns an empty `Vec` for unrecognized file types (no schema available).
pub fn lint(gff: &Gff) -> Vec<LintDiagnostic> {
    let schema = match &gff.file_type {
        b"ARE " => Are::schema(),
        b"DLG " => Dlg::schema(),
        b"GIT " => Git::schema(),
        b"IFO " => Ifo::schema(),
        b"UTC " => Utc::schema(),
        b"UTD " => Utd::schema(),
        b"UTE " => Ute::schema(),
        b"UTI " => Uti::schema(),
        b"UTM " => Utm::schema(),
        b"UTP " => Utp::schema(),
        b"UTS " => Uts::schema(),
        b"UTT " => Utt::schema(),
        b"UTW " => Utw::schema(),
        _ => return Vec::new(),
    };

    let mut diagnostics = validate_schema(&gff.root, schema, "");

    // Dispatch type-specific contextual rules relying on decentralized rulesets
    if &gff.file_type == b"ARE " {
        if let Ok(are) = Are::from_gff(gff) {
            diagnostics.extend(rules::are::lint(&are));
        }
    } else if &gff.file_type == b"UTC " {
        if let Ok(utc) = Utc::from_gff(gff) {
            diagnostics.extend(rules::utc::lint(&utc));
        }
    } else if &gff.file_type == b"UTW " {
        if let Ok(utw) = Utw::from_gff(gff) {
            diagnostics.extend(rules::utw::lint(&utw));
        }
    } else if &gff.file_type == b"UTP " {
        if let Ok(utp) = Utp::from_gff(gff) {
            diagnostics.extend(rules::utp::lint(&utp));
        }
    } else if &gff.file_type == b"UTD " {
        if let Ok(utd) = Utd::from_gff(gff) {
            diagnostics.extend(rules::utd::lint(&utd));
        }
    } else if &gff.file_type == b"UTT " {
        if let Ok(utt) = Utt::from_gff(gff) {
            diagnostics.extend(rules::utt::lint(&utt));
        }
    } else if &gff.file_type == b"UTI " {
        if let Ok(uti) = Uti::from_gff(gff) {
            diagnostics.extend(rules::uti::lint(&uti));
        }
    } else if &gff.file_type == b"GIT " {
        if let Ok(git) = Git::from_gff(gff) {
            diagnostics.extend(rules::git::lint(&git));
        }
    } else if &gff.file_type == b"IFO " {
        if let Ok(ifo) = Ifo::from_gff(gff) {
            diagnostics.extend(rules::ifo::lint(&ifo));
        }
    } else if &gff.file_type == b"UTE " {
        if let Ok(ute) = Ute::from_gff(gff) {
            diagnostics.extend(rules::ute::lint(&ute));
        }
    } else if &gff.file_type == b"UTM " {
        if let Ok(utm) = Utm::from_gff(gff) {
            diagnostics.extend(rules::utm::lint(&utm));
        }
    } else if &gff.file_type == b"UTS " {
        if let Ok(uts) = Uts::from_gff(gff) {
            diagnostics.extend(rules::uts::lint(&uts));
        }
    }

    diagnostics
}
