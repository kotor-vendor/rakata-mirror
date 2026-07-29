//! Every schema label must be a label a GFF file can actually hold.
//!
//! GFF labels are capped at 16 bytes. A schema entry naming something longer
//! can never match a field in any file, so a linter rule keyed on it is
//! silently dead: it does not fire, does not error, and reads as passing.
//!
//! This is a static check with no fixtures behind it, and it has already found
//! two: `Utc`'s `ScriptEndDialogue` (17) and `Utd`'s `TransitionDestination`
//! (21). Both are truncations the engine performs and the schema did not.

use rakata_formats::gff::GffLabel;
use rakata_formats::gff_schema::{FieldSchema, GffSchema};
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

/// Walks a schema and its nested children, reporting labels no GFF can hold.
fn oversized(schema: &'static [FieldSchema], out: &mut Vec<&'static str>) {
    for field in schema {
        if GffLabel::new(field.label).is_err() {
            out.push(field.label);
        }
        if let Some(children) = field.children {
            oversized(children, out);
        }
    }
}

/// Collects the offending labels for one typed view.
fn offenders<T: GffSchema>() -> Vec<&'static str> {
    let mut out = Vec::new();
    oversized(T::schema(), &mut out);
    out
}

#[test]
fn no_schema_declares_a_label_a_gff_cannot_hold() {
    let mut failures: Vec<(&str, Vec<&str>)> = Vec::new();

    macro_rules! check {
        ($($view:ty),+ $(,)?) => {
            $(
                let bad = offenders::<$view>();
                if !bad.is_empty() {
                    failures.push((stringify!($view), bad));
                }
            )+
        };
    }

    check!(Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw);

    assert!(
        failures.is_empty(),
        "schemas naming labels longer than a GFF label can be: {failures:?}"
    );
}
