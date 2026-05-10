//! GFF resource validation for KotOR modding.
//!
//! `rakata-lint` validates raw GFF files against engine-derived field
//! schemas drawn from Ghidra audits of `swkotor.exe`. It operates on
//! parsed [`Gff`](rakata_formats::gff::Gff) data -- not typed generics
//! -- so it sees every field in the binary, including unmodeled ones.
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
//! # Rule Layers
//!
//! - **Schema rules** (always run via [`lint`]): type checks, required
//!   field checks, unrecognized field reporting, recursive sub-list
//!   validation, and constraint bounds. Emit `SCHEMA-*` diagnostics.
//! - **Phase 1 -- intra-resource behavioral rules** (also via [`lint`]):
//!   per-format engine-derived value rules, dead-data detection,
//!   context-aware field rules. Emit `<TYPE>-NNN` diagnostics
//!   (e.g. `UTC-001`).
//! - **Phase 2 -- range / 2DA / resref-existence rules** (via
//!   [`lint_with_context`]): 2DA row-count checks, portrait bounds,
//!   ResRef resolution against the configured resolver. Need a
//!   [`LintContext`].
//! - **Phase 3 -- cross-resource consistency** (planned): linked
//!   tags, inventory items, conversations, StrRef -> TLK validation.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![warn(clippy::as_conversions)]

mod context;
mod diagnostic;
mod rules;
mod schema;

pub use context::LintContext;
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

    // Phase 1 dispatch: per-format intra-resource rule sets.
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
    } else if &gff.file_type == b"DLG " {
        if let Ok(dlg) = Dlg::from_gff(gff) {
            diagnostics.extend(rules::dlg::lint(&dlg));
        }
    }

    diagnostics
}

/// Lint a parsed GFF resource with access to external context (2DA
/// tables, module resource resolution).
///
/// Runs the full Phase 1 pass (`[lint]`) and then dispatches Phase 2
/// rules that require the supplied [`LintContext`]. Any diagnostics
/// the context itself accumulated during the pass (e.g. notices about
/// missing 2DAs that prevented downstream rules from running) are
/// folded into the returned vector.
///
/// Reuse a single [`LintContext`] across multiple calls to share the
/// 2DA cache; per-call accumulated context diagnostics are drained at
/// the end of each call so the result reflects only the current GFF.
pub fn lint_with_context(gff: &Gff, ctx: &mut LintContext<'_>) -> Vec<LintDiagnostic> {
    let mut diagnostics = lint(gff);

    if &gff.file_type == b"UTC " {
        if let Ok(utc) = Utc::from_gff(gff) {
            diagnostics.extend(rules::utc_range::lint(&utc, ctx));
        }
    } else if &gff.file_type == b"UTI " {
        if let Ok(uti) = Uti::from_gff(gff) {
            diagnostics.extend(rules::uti_range::lint(&uti, ctx));
        }
    } else if &gff.file_type == b"UTD " {
        if let Ok(utd) = Utd::from_gff(gff) {
            diagnostics.extend(rules::utd_range::lint(&utd, ctx));
        }
    } else if &gff.file_type == b"UTP " {
        if let Ok(utp) = Utp::from_gff(gff) {
            diagnostics.extend(rules::utp_range::lint(&utp, ctx));
        }
    } else if &gff.file_type == b"UTT " {
        if let Ok(utt) = Utt::from_gff(gff) {
            diagnostics.extend(rules::utt_range::lint(&utt, ctx));
        }
    } else if &gff.file_type == b"UTS " {
        if let Ok(uts) = Uts::from_gff(gff) {
            diagnostics.extend(rules::uts_range::lint(&uts, ctx));
        }
    } else if &gff.file_type == b"UTM " {
        if let Ok(utm) = Utm::from_gff(gff) {
            diagnostics.extend(rules::utm_range::lint(&utm, ctx));
        }
    } else if &gff.file_type == b"GIT " {
        if let Ok(git) = Git::from_gff(gff) {
            diagnostics.extend(rules::git_range::lint(&git, ctx));
        }
    } else if &gff.file_type == b"UTE " {
        if let Ok(ute) = Ute::from_gff(gff) {
            diagnostics.extend(rules::ute_range::lint(&ute, ctx));
        }
    } else if &gff.file_type == b"DLG " {
        if let Ok(dlg) = Dlg::from_gff(gff) {
            diagnostics.extend(rules::dlg_range::lint(&dlg, ctx));
        }
    } else if &gff.file_type == b"ARE " {
        if let Ok(are) = Are::from_gff(gff) {
            diagnostics.extend(rules::are_range::lint(&are, ctx));
        }
    } else if &gff.file_type == b"IFO " {
        if let Ok(ifo) = Ifo::from_gff(gff) {
            diagnostics.extend(rules::ifo_range::lint(&ifo, ctx));
        }
    }

    diagnostics.extend(ctx.take_context_diagnostics());
    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_extract::Resolver;
    use rakata_formats::read_gff_from_bytes;

    const TEST_UTW: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.utw"
    ));

    #[test]
    fn lint_with_context_matches_lint_for_unsupported_phase2_fixtures() {
        // The UTW fixture has no Phase 2 rules dispatched against it,
        // so lint_with_context's output should match plain lint(). UTC
        // fixtures need their own coverage in rules::utc_range::tests.
        let gff = read_gff_from_bytes(TEST_UTW).expect("fixture parses");
        let resolver = Resolver::new();
        let mut ctx = LintContext::new(&resolver);

        let baseline = lint(&gff);
        let with_ctx = lint_with_context(&gff, &mut ctx);
        assert_eq!(baseline, with_ctx);
    }

    #[test]
    fn lint_with_context_drains_per_call_diagnostics() {
        // Repeat calls must not accumulate context diagnostics across
        // passes; the drain at the end of each call keeps the result
        // scoped to the current GFF.
        let gff = read_gff_from_bytes(TEST_UTW).expect("fixture parses");
        let resolver = Resolver::new();
        let mut ctx = LintContext::new(&resolver);

        let first = lint_with_context(&gff, &mut ctx);
        let second = lint_with_context(&gff, &mut ctx);
        assert_eq!(first, second);
    }
}
