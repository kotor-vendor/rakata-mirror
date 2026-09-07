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
pub use rakata_formats::schema::Field;
pub use rakata_formats::schema::GffType;

use rakata_formats::gff::{Gff, GffPath};
use rakata_formats::schema::HasSchema;
use rakata_generics::{
    are::Are, dlg::Dlg, fac::Fac, git::Git, ifo::Ifo, utc::Utc, utd::Utd, ute::Ute, uti::Uti,
    utm::Utm, utp::Utp, uts::Uts, utt::Utt, utw::Utw,
};
use schema::validate_schema;

/// The field schema for a GFF file type, or `None` where this crate has none.
///
/// The four-byte type is the only thing a raw GFF carries saying what it is,
/// so this is where a resource meets its schema. A type absent from this match
/// is one no view models, which is a different answer from a type that passed:
/// see [`lint`].
fn schema_for(file_type: &[u8; 4]) -> Option<&'static [Field]> {
    match file_type {
        b"ARE " => Some(Are::schema()),
        b"DLG " => Some(Dlg::schema()),
        b"FAC " => Some(Fac::schema()),
        b"GIT " => Some(Git::schema()),
        b"IFO " => Some(Ifo::schema()),
        b"UTC " => Some(Utc::schema()),
        b"UTD " => Some(Utd::schema()),
        b"UTE " => Some(Ute::schema()),
        b"UTI " => Some(Uti::schema()),
        b"UTM " => Some(Utm::schema()),
        b"UTP " => Some(Utp::schema()),
        b"UTS " => Some(Uts::schema()),
        b"UTT " => Some(Utt::schema()),
        b"UTW " => Some(Utw::schema()),
        // Every GFF type a view models is above. A GFF this crate has no view
        // for reaches here: a `.bic`, a `.pth`, a save's `.res` sidecars.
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
        Some(schema) => validate_schema(&gff.root, schema, &GffPath::default()),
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
            diagnostics.extend(rules::utm::lint(&utm, &gff.root));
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
    use rakata_core::ResourceType;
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

    /// The GFF-backed types with no schema are exactly the ones we know about.
    ///
    /// Built from `ResourceType::GFF_BACKED` rather than from the views this
    /// crate models, which is the whole point. A list assembled from the views
    /// can only report the views it was assembled from, so the test this
    /// replaced could not fail for a format nobody had written a view for.
    /// This one starts from what the workspace says a GFF is, so the answer
    /// can be no.
    ///
    /// Both directions. A new GFF-backed format with no schema fails it by
    /// appearing, and closing one of the three below fails it by leaving a
    /// name behind: `lint` answers `LINT-001` for an uncovered type, and that
    /// answer stops being true the moment the type is covered. When the list
    /// empties, the fallthrough arm in `schema_for` is unreachable and this
    /// becomes the guard that keeps it that way.
    ///
    /// `Gff` is excluded and is the only exclusion: it is the generic
    /// container with no type of its own, which a `.res` sidecar and a `.bic`
    /// both present as, so there is nothing for one schema to describe.
    #[test]
    fn the_gff_types_without_a_schema_are_the_three_we_know_about() {
        // Each has a page under `docs/src/formats/gff/` and no typed view.
        const KNOWN_GAP: &[&str] = &["GUI", "JRL", "PTH"];

        let mut uncovered = Vec::new();
        let mut checked = 0;
        for kind in ResourceType::GFF_BACKED {
            if *kind == ResourceType::Gff {
                continue;
            }
            let magic = kind.gff_magic().expect("a GFF-backed type has a magic");
            checked += 1;
            if schema_for(&magic).is_none_or(<[Field]>::is_empty) {
                uncovered.push(kind.extension().to_uppercase());
            }
        }

        // The population, so a run that filtered everything out cannot pass by
        // having nothing left to disagree with.
        assert_eq!(
            checked,
            ResourceType::GFF_BACKED.len() - 1,
            "the loop reached {checked} of the GFF-backed types"
        );
        assert_eq!(
            uncovered, KNOWN_GAP,
            "the uncovered set moved. A name that appeared needs a schema or a \
             line here saying why not; a name that vanished needs removing"
        );
    }

    /// And the dispatch reaching a schema has to mean the fields get walked.
    ///
    /// `schema_for` answering `Some` is necessary and not sufficient: the
    /// walk could still be handed an empty slice, or `lint` could report
    /// LINT-001 beside it. This checks the outcome on a real file.
    #[test]
    fn a_modelled_type_is_checked_rather_than_reported_unchecked() {
        let gff = read_gff_from_bytes(TEST_UTW).expect("fixture parses");
        let diagnostics = lint(&gff);

        assert!(
            !diagnostics.iter().any(|d| d.rule_id == "LINT-001"),
            "UTW has a schema, so nothing should say its fields went unchecked: {diagnostics:?}"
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
