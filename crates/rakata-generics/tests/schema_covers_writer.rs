//! Every label a view writes must be declared in its schema, at the level it
//! lands on.
//!
//! The schema and the writer are two descriptions of the same file format
//! maintained by hand, and nothing has been checking that they agree. When
//! they drift, `rakata-lint`'s SCHEMA-003 reports the writer's output as
//! "field not recognized by K1 engine" for a field the view itself reads and
//! writes. That fires per resource, so one missing schema entry becomes one
//! false positive per file in an install.
//!
//! Found on the waypoint list, whose child schema declared four labels while
//! `GitWaypoint` modelled eleven. Seven labels including `Tag` were reported
//! as unrecognized on every waypoint in a retail install, and had been for as
//! long as the type existed.
//!
//! ## The other direction is not checked yet
//!
//! With [`FieldLife`](rakata_formats::gff_schema::FieldLife) in place, the
//! converse is expressible: every schema label should be either written by
//! the view or marked dead, which would catch a live field declared and never
//! modelled. It is deliberately not asserted here. The dead markings are
//! partial, so it would fire on every unmarked dead label and bury the signal
//! it exists for. Once the markings are complete, `writer = schema minus
//! dead` states the invariant in full and this guard should grow the second
//! half.
//!
//! ## What it cannot catch
//!
//! Recursion only happens where a schema entry declares `children`, so a
//! level reached through a `children: None` entry is skipped rather than
//! failed. That keeps the guard honest while child schemas are still being
//! filled in: it covers exactly the levels that claim to be covered, and
//! declaring children is what switches it on.
//!
//! A label written only under a condition is also invisible, because the file
//! this builds comes from the schema and cannot set up a state the schema
//! does not describe. `GitWaypoint` writes `MapNote` only when it has one,
//! and it has one only if the input carried `MapNote`, which a schema missing
//! that label cannot produce. Those went in by hand alongside what the guard
//! caught, and the pattern to watch for is a writer with an `if let Some`
//! around an `upsert_field`.
//!
//! ## Why a static scan does not replace this
//!
//! Scanning the source for every string literal handed to `upsert_field`
//! would close the conditional-write hole, since a static check does not care
//! whether a branch is taken. It is worth having, and it is not a superset of
//! this guard.
//!
//! The two miss opposite things. A static scan reads the view's own source and
//! sees nothing emitted through a helper: `CommonTrapScripts::write` takes an
//! upsert closure and emits its labels from `shared.rs`, so a scan of `utd.rs`
//! finds none of them. Running the writer finds them all, because it does not
//! care where in the crate the `upsert` call lives.
//!
//! That gets more load-bearing rather than less as shared field-group blocks
//! spread, since every label moved into a block is a label a static scan stops
//! seeing at its use site. Both checks stay.

use rakata_formats::gff_schema::{FieldSchema, GffSchema};
use rakata_formats::{GffStruct, GffValue};
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

mod support;
use support::populated_gff;

/// Collects every written label the schema does not declare at its level.
///
/// Collects rather than asserts, because these arrive in families: a child
/// schema that missed one label has usually missed several, and failing on
/// the first turns one fix into one run each.
fn undeclared(structure: &GffStruct, schema: &[FieldSchema], path: &str, found: &mut Vec<String>) {
    for field in &structure.fields {
        let here = format!("{path}.{}", field.label);
        let Some(entry) = schema.iter().find(|f| f.label == field.label.as_str()) else {
            found.push(here);
            continue;
        };
        match (&field.value, entry.children) {
            (GffValue::Struct(inner), Some(children)) => {
                undeclared(inner, children, &here, found);
            }
            (GffValue::List(items), Some(children)) => {
                // One element is enough. Every element of a list comes from
                // the same writer, so a second copy of each finding only
                // makes the failure longer.
                if let Some(first) = items.first() {
                    undeclared(first, children, &format!("{here}[]"), found);
                }
            }
            _ => {}
        }
    }
}

/// Checks what a writer emitted against the schema it belongs to.
fn assert_covered(written: &GffStruct, schema: &[FieldSchema], view: &str) {
    let mut found = Vec::new();
    undeclared(written, schema, view, &mut found);

    assert!(
        found.is_empty(),
        "{view} writes {} label(s) its schema does not declare, which SCHEMA-003 \
         reports as unrecognized once per resource:\n  {}",
        found.len(),
        found.join("\n  ")
    );
}

/// Round-trips a fully-populated file so the writer emits everything it can,
/// including inside lists, then checks what came out.
///
/// A macro rather than a generic function because `from_gff` and `to_gff` are
/// inherent on each view rather than trait methods.
macro_rules! covers {
    ($name:ident, $view:ty) => {
        #[test]
        fn $name() {
            let gff = populated_gff::<$view>();
            let written = <$view>::from_gff(&gff)
                .expect("a file populated from the schema must parse")
                .to_gff();
            assert_covered(&written.root, <$view>::schema(), stringify!($view));
        }
    };
}

covers!(are_writes_only_declared_labels, Are);
covers!(dlg_writes_only_declared_labels, Dlg);
covers!(fac_writes_only_declared_labels, Fac);
covers!(git_writes_only_declared_labels, Git);
covers!(ifo_writes_only_declared_labels, Ifo);
covers!(utc_writes_only_declared_labels, Utc);
covers!(utd_writes_only_declared_labels, Utd);
covers!(ute_writes_only_declared_labels, Ute);
covers!(uti_writes_only_declared_labels, Uti);
covers!(utm_writes_only_declared_labels, Utm);
covers!(utp_writes_only_declared_labels, Utp);
covers!(uts_writes_only_declared_labels, Uts);
covers!(utt_writes_only_declared_labels, Utt);
covers!(utw_writes_only_declared_labels, Utw);
