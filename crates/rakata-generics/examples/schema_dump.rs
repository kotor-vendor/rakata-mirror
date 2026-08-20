//! Dumps a view's compiled schema, one line per entry, for diffing.
//!
//! ```text
//! cargo run -q -p rakata-generics --example schema_dump -- Uti > before.txt
//! # ... migrate the view ...
//! cargo run -q -p rakata-generics --example schema_dump -- Uti > after.txt
//! diff before.txt after.txt
//! ```
//!
//! With no argument it dumps all fourteen.
//!
//! # Why this exists
//!
//! Migrating a view onto `gff_view!` rewrites its reader, its writer and its
//! schema at once, and the test suite is a weak oracle for that. The reader
//! accepts every integer encoding that can hold the value, so a writer
//! emitting the wrong one still round-trips: making the macro write an
//! `Int32` for an `i16` field left the round trip green. Passing tests after
//! a change like this mean the change did not break what the tests happened
//! to cover.
//!
//! This covers the schema third completely and without the tests. Every axis
//! of every entry, in walk order, so the output is byte-identical before and
//! after a faithful migration. A diff is the finding, not something to
//! explain away.
//!
//! The other two thirds are covered by the emitted-bytes differential in
//! `vanilla-inspector`, which runs the reader and writer over real files.

use rakata_formats::gff_schema::{
    walk, AbsentDefault, FieldLife, FieldSchema, GffSchema, ReaderSubstitute, SchemaEntry,
};
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

/// The liveness axis, with whatever it cites.
fn life(field: &FieldSchema) -> String {
    match field.life {
        FieldLife::Live(why) => format!("live({})", why.as_str()),
        FieldLife::ReadOnlyDead(why) => format!("readonlydead({why})"),
        FieldLife::WriteOnlyDead(why) => format!("writeonlydead({why})"),
        FieldLife::Unexamined => "unexamined".to_owned(),
    }
}

/// The absent-value axis: the finding, then what a reader derives from it.
///
/// Both halves are printed because a migration can move one without the
/// other, and that is exactly the mistake worth catching.
fn absent(field: &FieldSchema) -> String {
    let substitute = |sub: ReaderSubstitute| match sub {
        ReaderSubstitute::NotDerived => "notderived".to_owned(),
        ReaderSubstitute::Invented(value) => format!("invented({value:?})"),
    };
    match field.absent {
        AbsentDefault::Stamped(value, why) => format!("stamped({value:?}) {}", why.as_str()),
        AbsentDefault::Constructed(value, why) => {
            format!("constructed({value:?}) {}", why.as_str())
        }
        AbsentDefault::NotAConstant(why, sub) => {
            format!("notaconstant/{} {}", substitute(sub), why.as_str())
        }
        AbsentDefault::Undefined(why, sub) => {
            format!("undefined/{} {}", substitute(sub), why.as_str())
        }
        AbsentDefault::Unanswered(why, sub) => {
            format!("unanswered/{} {}", substitute(sub), why.as_str())
        }
        AbsentDefault::Unexamined(sub) => format!("unexamined/{}", substitute(sub)),
    }
}

/// Whether the view stops emitting this label at its default, and against
/// what. Printed because a migration can move it as silently as anything else.
fn omit(field: &FieldSchema) -> String {
    match field.omit_at_default {
        None => "none".to_owned(),
        Some(omit) => format!("{:?}/{}", omit.when, omit.files),
    }
}

fn line(entry: &SchemaEntry) -> String {
    let field = entry.field;
    format!(
        "{path}\t{ty:?}\treq={req}\tconstraint={constraint:?}\tkids={kids}\tomit={omit}\tlife={life}\tabsent={absent}",
        path = entry.path_string(),
        ty = field.expected_type,
        req = field.required,
        constraint = field.constraint,
        kids = field.children.map_or(0, <[FieldSchema]>::len),
        omit = omit(field),
        life = life(field),
        absent = absent(field),
    )
}

fn dump<V: GffSchema>(name: &str) {
    for entry in walk(V::schema()) {
        println!("{name}\t{}", line(&entry));
    }
}

fn main() {
    let wanted = std::env::args().nth(1);
    let mut matched = false;

    macro_rules! views {
        ($($v:ident),*) => {$(
            if wanted.as_deref().is_none_or(|w| w == stringify!($v)) {
                matched = true;
                dump::<$v>(stringify!($v));
            }
        )*};
    }
    views!(Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw);

    if !matched {
        eprintln!(
            "no view named {:?}; expected one of Are Dlg Fac Git Ifo Utc Utd Ute Uti Utm Utp Uts Utt Utw",
            wanted.unwrap_or_default()
        );
        std::process::exit(2);
    }
}
