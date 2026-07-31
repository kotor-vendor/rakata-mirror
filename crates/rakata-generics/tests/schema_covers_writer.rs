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

use rakata_core::ResRef;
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

/// `Git` twice, once down each side of its `UseTemplates` dispatch.
///
/// The generic case cannot cover this view, and the way it failed is worth
/// keeping. `populated_gff` fills each field with a distinct value, and
/// `UseTemplates` is a `BYTE`, so it arrived as an arbitrary non-zero and the
/// whole file parsed as static placements. The seven `Saved*` types were not
/// under-checked on that path; their readers and writers were never called,
/// and nothing about the run looked wrong.
///
/// So the flag is pinned explicitly, both ways, and the run asserts both forms
/// were actually produced. The assertion is against the two `GitObjects`
/// variants rather than against `UseTemplates`, because the next mode switch
/// will not be that field: `Mod_IsSaveGame`, `MapResX`'s gating sentinel and
/// `Static`'s plot forcing are all the same shape, and a generated fixture
/// picks one side of each of them arbitrarily.
#[test]
fn git_writes_only_declared_labels_down_both_branches() {
    let mut saw_static = false;
    let mut saw_saved = false;
    let mut saw_portrait_resref = false;
    let mut saw_portrait_id = false;

    for use_templates in [0u8, 1] {
        for carries_portrait in [false, true] {
            let mut gff = populated_gff::<Git>();
            gff.root.fields.retain(|f| f.label != "UseTemplates");
            gff.root
                .push_field("UseTemplates", GffValue::UInt8(use_templates));
            // Injected rather than left to `populated_gff`, which fills from
            // the schema under test. Relying on generation makes the input
            // circular: a type that fails to declare `Portrait` never has one
            // generated, so it never takes the resref branch, so the missing
            // declaration stays invisible to the check meant to find it. That
            // is how this gap survived in all four saved types at once.
            strip_label(&mut gff.root, "Portrait");
            if carries_portrait {
                let portrait = ResRef::new("po_probe").expect("a valid resref literal");
                inject_label(&mut gff.root, "Portrait", &GffValue::ResRef(portrait));
            }

            let git = Git::from_gff(&gff).expect("a file populated from the schema must parse");
            if git.creatures.uses_templates() {
                saw_static = true;
            } else {
                saw_saved = true;
            }

            let written = git.to_gff().root;
            saw_portrait_resref |= writes_label(&written, "Portrait");
            saw_portrait_id |= writes_label(&written, "PortraitId");
            assert_covered(&written, Git::schema(), "Git");
        }
    }

    assert!(
        saw_static && saw_saved,
        "the dispatch produced only one form: static seen {saw_static}, saved seen {saw_saved}. \
         Without this the run passes when the dispatch stops dispatching, which is how the \
         single-case version reported success across every saved-form label in the view."
    );
    assert!(
        saw_portrait_resref && saw_portrait_id,
        "the portrait fork produced only one form: resref seen {saw_portrait_resref}, \
         id seen {saw_portrait_id}"
    );
}

/// Drops every field named `label`, at every depth.
fn strip_label(structure: &mut GffStruct, label: &str) {
    structure.fields.retain(|field| field.label != label);
    for field in &mut structure.fields {
        match &mut field.value {
            GffValue::Struct(inner) => strip_label(inner, label),
            GffValue::List(elements) => {
                for element in elements {
                    strip_label(element, label);
                }
            }
            _ => {}
        }
    }
}

/// Adds `label` to every struct at every depth.
///
/// Blanket rather than targeted: a struct whose reader ignores the label is
/// unaffected, and naming the paths that do read it would put the schema back
/// in charge of the input.
fn inject_label(structure: &mut GffStruct, label: &str, value: &GffValue) {
    for field in &mut structure.fields {
        match &mut field.value {
            GffValue::Struct(inner) => inject_label(inner, label, value),
            GffValue::List(elements) => {
                for element in elements {
                    inject_label(element, label, value);
                }
            }
            _ => {}
        }
    }
    structure.push_field(label, value.clone());
}

/// Whether `label` appears anywhere in the written tree.
fn writes_label(structure: &GffStruct, label: &str) -> bool {
    structure.fields.iter().any(|field| {
        field.label == label
            || match &field.value {
                GffValue::Struct(inner) => writes_label(inner, label),
                GffValue::List(elements) => {
                    elements.iter().any(|element| writes_label(element, label))
                }
                _ => false,
            }
    })
}

/// Two things about a declaration that `assert_covered` cannot see.
///
/// It answers "is this label declared", and a label can be declared wrongly in
/// two ways it accepts. A container declared with no children stops the walk
/// there, which is the silent halt `gff_schema::walk` exists to prevent and
/// which nothing downstream reports. And a declared `expected_type` is checked
/// against real files by the corpus tooling, so for the saved forms, whose
/// content no vanilla file carries, nothing checks it at all.
///
/// Both matter most immediately after a bulk declaration, since the
/// absent-default pass populates against whatever these say.
#[test]
fn git_declarations_match_what_the_writer_emits() {
    use rakata_formats::gff_schema::gff_value_type;

    fn walk(
        structure: &GffStruct,
        schema: &[FieldSchema],
        path: &str,
        as_leaf: &mut Vec<String>,
        mistyped: &mut Vec<String>,
    ) {
        for field in &structure.fields {
            let here = format!("{path}.{}", field.label);
            let Some(entry) = schema.iter().find(|e| e.label == field.label.as_str()) else {
                continue;
            };
            let written = gff_value_type(&field.value);
            if written != entry.expected_type {
                mistyped.push(format!(
                    "  {here}: declared {}, writer emits {}",
                    entry.expected_type.name(),
                    written.name()
                ));
            }
            match (&field.value, entry.children) {
                (GffValue::Struct(inner), Some(children)) => {
                    walk(inner, children, &here, as_leaf, mistyped)
                }
                (GffValue::List(items), Some(children)) => {
                    if let Some(first) = items.first() {
                        walk(first, children, &here, as_leaf, mistyped)
                    }
                }
                (GffValue::Struct(_) | GffValue::List(_), None) => {
                    as_leaf.push(format!("  {here} is a {}", written.name()))
                }
                _ => {}
            }
        }
    }

    let (mut as_leaf, mut mistyped) = (Vec::new(), Vec::new());
    for use_templates in [0u8, 1] {
        let mut gff = populated_gff::<Git>();
        gff.root.fields.retain(|f| f.label != "UseTemplates");
        gff.root
            .push_field("UseTemplates", GffValue::UInt8(use_templates));
        let git = Git::from_gff(&gff).expect("a file populated from the schema must parse");
        walk(
            &git.to_gff().root,
            Git::schema(),
            "Git",
            &mut as_leaf,
            &mut mistyped,
        );
    }
    as_leaf.sort();
    as_leaf.dedup();
    mistyped.sort();
    mistyped.dedup();

    assert!(
        as_leaf.is_empty(),
        "{} container(s) declared without children, so the walk stops there:\n{}",
        as_leaf.len(),
        as_leaf.join("\n")
    );
    assert!(
        mistyped.is_empty(),
        "{} declaration(s) disagree with the type the writer emits:\n{}",
        mistyped.len(),
        mistyped.join("\n")
    );
}
