//! Extracts every schema entry to JSON Lines, one record per walk position.
//!
//! ```text
//! cargo run -q -p rakata-generics --example schema_extract > audit.jsonl
//! ```
//!
//! # Why this exists rather than reusing `schema_dump`
//!
//! `schema_dump` carries the citations verbatim, but its line format is built
//! for `diff`, not for reading back: an absent-value prints as a debug-formatted
//! value, a space, then the citation, so recovering the two halves means
//! splitting on the first `") "`. That works on today's entries and is a
//! property of the text rather than of the format. A citation is the half of an
//! entry nobody can re-derive, so the file it lives in should not need guessing
//! where it starts.
//!
//! # What "verbatim" means here
//!
//! Citations are emitted exactly as declared, with no attempt to pull an engine
//! function name out of the prose. Reducing them is a separate pass that can be
//! re-run when its rules turn out to be wrong; a reduction done while
//! extracting would lose whatever it failed to match, with nothing left to
//! re-derive from.
//!
//! # Sharing
//!
//! One declaration can be reached at more than one path inside a view, so
//! records carry a `decl` key: positions sharing a key are the same
//! declaration, and a rebuild that gives them separate entries has changed the
//! shape even if every axis still matches.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use rakata_formats::gff_schema::{
    walk, AbsentDefault, DefaultValue, FieldConstraint, FieldLife, FieldSchema, GffSchema,
    OmitWhen, ReaderSubstitute,
};
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

/// Minimal JSON string escaping. Citations are prose and carry quotes and
/// backslashes; everything else here is an identifier or a number.
fn quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn value_json(value: DefaultValue) -> String {
    format!("{{\"debug\":{}}}", quote(&format!("{value:?}")))
}

fn substitute_json(substitute: ReaderSubstitute) -> String {
    match substitute {
        ReaderSubstitute::NotDerived => "{\"kind\":\"not_derived\"}".to_owned(),
        ReaderSubstitute::Invented(value) => {
            format!("{{\"kind\":\"invented\",\"value\":{}}}", value_json(value))
        }
    }
}

fn life_json(life: FieldLife) -> String {
    match life {
        FieldLife::Live(why) => format!("{{\"kind\":\"live\",\"cite\":{}}}", quote(why.as_str())),
        FieldLife::ReadOnlyDead(why) => {
            format!("{{\"kind\":\"read_only_dead\",\"cite\":{}}}", quote(why))
        }
        FieldLife::WriteOnlyDead(why) => {
            format!("{{\"kind\":\"write_only_dead\",\"cite\":{}}}", quote(why))
        }
        FieldLife::Unexamined => "{\"kind\":\"unexamined\"}".to_owned(),
    }
}

fn absent_json(absent: AbsentDefault) -> String {
    let valued = |kind: &str, value: DefaultValue, why: &'static str| {
        format!(
            "{{\"kind\":\"{kind}\",\"value\":{},\"cite\":{}}}",
            value_json(value),
            quote(why)
        )
    };
    let cited = |kind: &str, why: &'static str, sub: ReaderSubstitute| {
        format!(
            "{{\"kind\":\"{kind}\",\"cite\":{},\"substitute\":{}}}",
            quote(why),
            substitute_json(sub)
        )
    };
    match absent {
        AbsentDefault::Stamped(value, why) => valued("stamped", value, why.as_str()),
        AbsentDefault::Constructed(value, why) => valued("constructed", value, why.as_str()),
        AbsentDefault::NotAConstant(why, sub) => cited("not_a_constant", why.as_str(), sub),
        AbsentDefault::Undefined(why, sub) => cited("undefined", why.as_str(), sub),
        AbsentDefault::Unanswered(why, sub) => cited("unanswered", why.as_str(), sub),
        AbsentDefault::Unexamined(sub) => format!(
            "{{\"kind\":\"unexamined\",\"substitute\":{}}}",
            substitute_json(sub)
        ),
    }
}

fn constraint_json(constraint: Option<&FieldConstraint>) -> String {
    match constraint {
        None => "null".to_owned(),
        Some(FieldConstraint::RangeInt(low, high)) => {
            format!("{{\"kind\":\"range_int\",\"low\":{low},\"high\":{high}}}")
        }
        Some(FieldConstraint::RangeFloat(low, high)) => {
            format!("{{\"kind\":\"range_float\",\"low\":{low},\"high\":{high}}}")
        }
    }
}

fn omit_json(field: &FieldSchema) -> String {
    match field.omit_at_default {
        None => "null".to_owned(),
        Some(omit) => {
            let when = match omit.when {
                OmitWhen::AuditedConstant => "{\"kind\":\"audited_constant\"}".to_owned(),
                OmitWhen::Empty => "{\"kind\":\"empty\"}".to_owned(),
                OmitWhen::Matches(sibling) => {
                    format!("{{\"kind\":\"matches\",\"sibling\":{}}}", quote(sibling))
                }
            };
            format!("{{\"when\":{when},\"files\":{}}}", omit.files)
        }
    }
}

fn extract<V: GffSchema>(view: &str, decls: &mut BTreeMap<usize, usize>) -> usize {
    let mut positions = 0;
    for entry in walk(V::schema()) {
        let field = entry.field;
        let next = decls.len();
        let decl = *decls
            .entry(std::ptr::from_ref(field) as usize)
            .or_insert(next);
        let path: Vec<String> = entry.path.iter().map(|part| quote(part)).collect();
        println!(
            "{{\"view\":{view},\"decl\":{decl},\"path\":[{path}],\"label\":{label},\
             \"type\":{ty},\"required\":{required},\"children\":{children},\
             \"constraint\":{constraint},\"omit\":{omit},\"life\":{life},\"absent\":{absent}}}",
            view = quote(view),
            path = path.join(","),
            label = quote(field.label),
            // The variant, not `name()`: the wire name is derived from this and
            // reading it back the other way would need a table.
            ty = quote(&format!("{:?}", field.expected_type)),
            required = field.required,
            children = field.children.map_or(0, <[FieldSchema]>::len),
            constraint = constraint_json(field.constraint.as_ref()),
            omit = omit_json(field),
            life = life_json(field.life),
            absent = absent_json(field.absent),
        );
        positions += 1;
    }
    positions
}

fn main() {
    let mut decls = BTreeMap::new();
    let mut positions = 0;

    macro_rules! views {
        ($($v:ident),*) => {$( positions += extract::<$v>(stringify!($v), &mut decls); )*};
    }
    views!(Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw);

    // Not a summary line: a reader of the file has no other way to tell a
    // complete extraction from one that stopped early, and a short file diffs
    // clean against itself.
    eprintln!("positions={positions} declarations={}", decls.len());
    assert!(positions > 0, "extracted nothing; the walk reached no view");
}
