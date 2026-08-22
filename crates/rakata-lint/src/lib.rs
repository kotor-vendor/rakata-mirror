//! GFF resource validation for KotOR modding.
//!
//! `rakata-lint` validates raw GFF files against engine-derived field
//! schemas drawn from Ghidra audits of `swkotor.exe`. It operates on
//! parsed [`Gff`] data -- not typed generics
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

/// The field schema for a GFF file type, or `None` where this crate has none.
fn schema_for(file_type: &[u8; 4]) -> Option<&'static [FieldSchema]> {
    match file_type {
        b"ARE " => Some(Are::schema()),
        b"DLG " => Some(Dlg::schema()),
        b"GIT " => Some(Git::schema()),
        b"IFO " => Some(Ifo::schema()),
        b"UTC " => Some(Utc::schema()),
        b"UTE " => Some(Ute::schema()),
        b"UTP " => Some(Utp::schema()),
        b"UTT " => Some(Utt::schema()),
        // A view that has moved to `rakata_formats::schema::Field` is not
        // here, because this validator cannot walk that slice. Its per-format
        // rules still run; the field checks come back when the validator moves
        // over, which is when the last view does. Until then those types
        // report LINT-001.
        _ => None,
    }
}

/// Lint a parsed GFF resource, returning all diagnostics.
///
/// Dispatches to the appropriate per-type schema based on `gff.file_type`.
///
/// A file type this crate has no schema for yields a `LINT-001` diagnostic
/// saying so, rather than an empty list. An empty list means the file was
/// checked and nothing was wrong; those are different results and used to be
/// the same one. The per-format rules still run, since they read the typed
/// view rather than the schema.
pub fn lint(gff: &Gff) -> Vec<LintDiagnostic> {
    let mut diagnostics = match schema_for(&gff.file_type) {
        Some(schema) => validate_schema(&gff.root, schema, ""),
        // Not silence. An empty result is what a clean file returns, so
        // returning it here would report a file nothing examined as a file
        // with nothing wrong. Say which of the two it is, and carry on to the
        // per-format rules: they read the typed view rather than the schema,
        // so a type with rules and no schema still gets checked by them.
        None => vec![LintDiagnostic {
            rule_id: "LINT-001",
            fields: Vec::new(),
            severity: Severity::Info,
            message: format!(
                "no field schema for file type '{}'; its fields were not checked",
                String::from_utf8_lossy(&gff.file_type).trim_end()
            ),
        }],
    };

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
            diagnostics.extend(rules::utp::lint(&utp, &gff.root));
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
            diagnostics.extend(rules::uti::lint(&uti, &gff.root));
        }
    } else if &gff.file_type == b"GIT " {
        if let Ok(git) = Git::from_gff(gff) {
            diagnostics.extend(rules::git::lint(&git, &gff.root));
        }
    } else if &gff.file_type == b"IFO " {
        if let Ok(ifo) = Ifo::from_gff(gff) {
            diagnostics.extend(rules::ifo::lint(&ifo, &gff.root));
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
    use rakata_extract::GameVfs;
    use rakata_formats::gff_label;
    use rakata_formats::read_gff_from_bytes;

    const TEST_UTW: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.utw"
    ));

    /// A GFF-backed format with no schema must say so rather than look clean.
    ///
    /// `GUI` is GFF-backed, is documented in the manual, and has no schema
    /// here. Before this, `lint` answered for it with an empty list, which is
    /// what it also answers for a file it checked and found nothing wrong.
    #[test]
    fn a_type_with_no_rules_says_so_instead_of_reporting_clean() {
        use rakata_formats::{gff::Gff, GffStruct};

        let gff = Gff::new(*b"GUI ", GffStruct::new(-1));
        let diagnostics = lint(&gff);

        assert_eq!(diagnostics.len(), 1, "got {diagnostics:?}");
        assert_eq!(diagnostics[0].rule_id, "LINT-001");
        assert_eq!(diagnostics[0].severity, Severity::Info);
        assert!(
            diagnostics[0].message.contains("GUI"),
            "the message has to name the type: {}",
            diagnostics[0].message
        );
    }

    /// The counterpart, and the one that makes the test above mean something.
    ///
    /// Without it, `lint` could emit `LINT-001` for every file and the
    /// assertion above would still pass.
    #[test]
    fn a_supported_type_does_not_claim_it_was_unchecked() {
        // Any type the validator still has a schema for. This has been
        // retargeted twice as views moved, which is the point: the assertion
        // is about the branch, not about the type that happens to reach it.
        let mut gff = read_gff_from_bytes(TEST_UTI).expect("fixture parses");
        gff.file_type = *b"UTC ";
        assert!(
            schema_for(&gff.file_type).is_some(),
            "the fixture has to name a type the validator still covers"
        );
        assert!(
            !lint(&gff).iter().any(|d| d.rule_id == "LINT-001"),
            "a type with a schema must not report as unchecked"
        );
    }

    /// A view whose schema has moved to the new vocabulary reports the gap
    /// rather than passing quietly, and its own rules keep running.
    ///
    /// Delete this with the arm it covers, once the validator walks the new
    /// entries and `.utw` gets its field checks back.
    #[test]
    fn a_migrated_view_says_its_fields_were_not_checked() {
        let gff = read_gff_from_bytes(TEST_UTW).expect("fixture parses");
        let diagnostics = lint(&gff);
        assert!(
            diagnostics.iter().any(|d| d.rule_id == "LINT-001"),
            "UTW has no field schema this validator can walk yet"
        );
        assert!(
            !diagnostics.iter().any(|d| d.rule_id.starts_with("SCHEMA-")),
            "and nothing pretends it does"
        );
    }

    const TEST_UTI: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.uti"
    ));

    /// The UTI property rules read the raw tree, which `lint` has to hand them
    /// separately from the typed view. Their own unit tests call the rule
    /// directly and so cannot tell whether that wiring exists, which is what
    /// this covers.
    #[test]
    fn uti_property_rules_are_reachable_through_lint() {
        use rakata_formats::{GffStruct, GffValue};

        let mut gff = read_gff_from_bytes(TEST_UTI).expect("fixture parses");
        assert!(
            !lint(&gff)
                .iter()
                .any(|d| d.rule_id == "UTI-008" || d.rule_id == "UTI-009"),
            "the fixture is well-formed, so neither rule should fire on it"
        );

        // One empty entry and one carrying a single gated scalar: one trigger
        // for each rule, arriving through the public entry point. The existing
        // list is dropped first, because `field` returns the first match and
        // appending a second would leave the rule reading the fixture's own.
        gff.root
            .fields
            .retain(|f| f.label.as_str() != "PropertiesList");
        gff.root.push_field(
            gff_label!("PropertiesList"),
            GffValue::List(vec![GffStruct::new(0), {
                let mut partial = GffStruct::new(0);
                partial.push_field(gff_label!("PropertyName"), GffValue::UInt16(1));
                partial
            }]),
        );

        let ids: Vec<&str> = lint(&gff).iter().map(|d| d.rule_id).collect();
        assert!(ids.contains(&"UTI-009"), "got {ids:?}");
        assert!(ids.contains(&"UTI-008"), "got {ids:?}");
    }

    #[test]
    fn lint_with_context_matches_lint_for_unsupported_phase2_fixtures() {
        // The UTW fixture has no Phase 2 rules dispatched against it,
        // so lint_with_context's output should match plain lint(). UTC
        // fixtures need their own coverage in rules::utc_range::tests.
        let gff = read_gff_from_bytes(TEST_UTW).expect("fixture parses");
        let resolver = GameVfs::new();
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
        let resolver = GameVfs::new();
        let mut ctx = LintContext::new(&resolver);

        let first = lint_with_context(&gff, &mut ctx);
        let second = lint_with_context(&gff, &mut ctx);
        assert_eq!(first, second);
    }
}
