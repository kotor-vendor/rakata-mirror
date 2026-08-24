//! Dumps the migrated views' schemas as JSON Lines, one record per position.
//!
//! ```text
//! cargo run -q -p rakata-generics --example model_extract > /tmp/model.jsonl
//! ```
//!
//! # Why an example rather than a test
//!
//! It was built as one half of the migration gate, whose other half was a
//! frozen capture of the vocabulary being replaced. That capture was never in
//! the repository and could not be regenerated, so a committed test reaching
//! for it would fail on a fresh clone and one that skipped when the file was
//! missing would be a green result over nothing.
//!
//! That comparison is closed: every view has migrated, so the capture
//! describes a vocabulary nothing declares against, and a run against it would
//! report history rather than a defect. What the dump is still for is
//! comparing the schema to itself across a change. Take one before and one
//! after, and a refactor that was meant to move no schema fact has to produce
//! the same records. Drop `decl` first, which is a declaration's address and
//! varies per build.
//!
//! The trailing count on stderr reports how many positions were emitted, so a
//! truncated dump does not read as a clean one.
//!
//! # The record
//!
//! Positions sharing a `decl` are the same declaration reached down more than
//! one path. Values are normalised rather than debug-printed, because the two
//! vocabularies spell the same value differently: a resref default is `Text`
//! on the old side and a `ResRef` on this one, and a comparison over debug
//! strings would call that a mismatch.

use std::fmt::Write as _;

use rakata_formats::schema::{
    Absent, Constraint, Field, HasSchema, Life, OmitWhen, Produced, Resolution, Shape, Silence,
    Substitute, Taken,
};
use rakata_formats::GffValue;
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

fn main() {
    let mut out = String::new();
    let mut positions = 0usize;

    let mut emit = |view: &str, schema: &'static [Field]| {
        let mut found = Vec::new();
        walk(schema, &[], &mut found);
        for (path, field) in &found {
            let _ = writeln!(out, "{}", record(view, path, field));
            positions += 1;
        }
    };

    emit("Are", Are::schema());
    emit("Dlg", Dlg::schema());
    emit("Fac", Fac::schema());
    emit("Git", Git::schema());
    emit("Ifo", Ifo::schema());
    emit("Utc", Utc::schema());
    emit("Utd", Utd::schema());
    emit("Ute", Ute::schema());
    emit("Uti", Uti::schema());
    emit("Utm", Utm::schema());
    emit("Utp", Utp::schema());
    emit("Uts", Uts::schema());
    emit("Utt", Utt::schema());
    emit("Utw", Utw::schema());

    print!("{out}");
    eprintln!("positions: {positions}");
    assert!(positions > 0, "the walk reached no schema");
}

/// Every field paired with the path it sits at, parents before children.
/// Walks a container's parts. A schema is a sequence so a shared part can be
/// referenced rather than copied; every part is walked at the same path.
fn walk_parts(
    parts: &'static [&'static [Field]],
    prefix: &[String],
    out: &mut Vec<(Vec<String>, &'static Field)>,
) {
    for part in parts {
        walk(part, prefix, out);
    }
}

fn walk(schema: &'static [Field], prefix: &[String], out: &mut Vec<(Vec<String>, &'static Field)>) {
    for field in schema {
        let mut path = prefix.to_vec();
        path.push(field.label.as_str().to_owned());
        out.push((path.clone(), field));
        match field.shape {
            Shape::Scalar(_) => {}
            Shape::Struct { fields } => walk_parts(fields, &path, out),
            Shape::List { element, split, .. } => {
                walk_parts(element, &path, out);
                if let Some(split) = split {
                    walk_parts(split.when_set, &path, out);
                    walk_parts(split.when_clear, &path, out);
                }
            }
        }
    }
}

fn record(view: &str, path: &[String], field: &'static Field) -> String {
    let path_json: Vec<String> = path.iter().map(|part| quote(part)).collect();
    format!(
        "{{\"view\":{},\"decl\":{},\"path\":[{}],\"label\":{},\"type\":{},\
         \"required\":{},\"constraint\":{},\"omit\":{},\"life\":{},\"absent\":{}}}",
        quote(view),
        // The address is the declaration's identity: two positions reaching
        // one entry share it, and a rebuild that gave them separate entries
        // would show up here even with every axis still matching.
        std::ptr::from_ref(field) as usize,
        path_json.join(","),
        quote(field.label.as_str()),
        quote(&shape_name(field.shape)),
        field.required,
        constraint(field.constraint),
        omission(field),
        life(field.life),
        absent(field.absent),
    )
}

/// The variant name rather than the wire name, because that is what the
/// baseline recorded: `CResRef` on the wire is `ResRef` in the file it is
/// compared against.
fn shape_name(shape: Shape) -> String {
    match shape {
        Shape::Scalar(ty) => format!("{ty:?}"),
        Shape::Struct { .. } => "Struct".to_owned(),
        Shape::List { .. } => "List".to_owned(),
    }
}

fn constraint(constraint: Option<Constraint>) -> String {
    match constraint {
        None => "null".to_owned(),
        Some(Constraint::RangeInt(min, max)) => {
            format!("{{\"kind\":\"int\",\"min\":{min},\"max\":{max}}}")
        }
        Some(Constraint::RangeFloat(min, max)) => {
            format!("{{\"kind\":\"float\",\"min\":{min:?},\"max\":{max:?}}}")
        }
    }
}

fn omission(field: &Field) -> String {
    let Some(omission) = field.omission else {
        return "null".to_owned();
    };
    let when = match omission.when {
        OmitWhen::AuditedConstant => "audited_constant".to_owned(),
        OmitWhen::Empty => "empty".to_owned(),
        OmitWhen::Matches(sibling) => format!("matches:{}", sibling.as_str()),
        OmitWhen::Elements(why) => format!("elements:{why}"),
    };
    format!("{{\"when\":{},\"files\":{}}}", quote(&when), omission.files)
}

fn life(life: Life) -> String {
    match life {
        Life::Live => "{\"kind\":\"live\"}".to_owned(),
        Life::Unexamined => "{\"kind\":\"unexamined\"}".to_owned(),
        Life::ReadOnlyDead(why) => {
            format!("{{\"kind\":\"read_only_dead\",\"why\":{}}}", quote(why))
        }
        Life::WriteOnlyDead(why) => {
            format!("{{\"kind\":\"write_only_dead\",\"why\":{}}}", quote(why))
        }
    }
}

fn absent(absent: Absent) -> String {
    match absent {
        Absent::Resolves(how, value, taken) => {
            let how = match how {
                Resolution::Stamped => "stamped",
                Resolution::Constructed => "constructed",
            };
            let taken = match taken {
                Taken::Same => "same",
                Taken::PresenceKept => "presence_kept",
            };
            format!(
                "{{\"kind\":{},\"value\":{},\"taken\":{}}}",
                quote(how),
                normalised(value),
                quote(taken)
            )
        }
        Absent::Silent(why, substitute) => {
            let why = match why {
                Silence::NotAConstant => "not_a_constant",
                Silence::Undefined => "undefined",
                Silence::Unanswered => "unanswered",
                Silence::Unexamined => "unexamined",
            };
            let (kind, value) = match substitute {
                Substitute::TypeDefault(value) => ("type_default", Some(value)),
                Substitute::Ours(value) => ("ours", Some(value)),
                Substitute::NoValue => ("no_value", None),
                Substitute::FromSiblings => ("from_siblings", None),
            };
            let value = value.map_or_else(|| "null".to_owned(), normalised);
            format!(
                "{{\"kind\":{},\"substitute\":{{\"kind\":{},\"value\":{}}}}}",
                quote(why),
                quote(kind),
                value
            )
        }
    }
}

/// A produced value in a form both vocabularies can be read into.
fn normalised(value: Produced) -> String {
    match value.get() {
        GffValue::UInt8(v) => int("UInt8", i128::from(v)),
        GffValue::Int8(v) => int("Int8", i128::from(v)),
        GffValue::UInt16(v) => int("UInt16", i128::from(v)),
        GffValue::Int16(v) => int("Int16", i128::from(v)),
        GffValue::UInt32(v) => int("UInt32", i128::from(v)),
        GffValue::Int32(v) => int("Int32", i128::from(v)),
        GffValue::UInt64(v) => int("UInt64", i128::from(v)),
        GffValue::Int64(v) => int("Int64", i128::from(v)),
        GffValue::Single(v) => format!("{{\"kind\":\"float\",\"value\":{v:?}}}"),
        GffValue::Double(v) => format!("{{\"kind\":\"float\",\"value\":{v:?}}}"),
        GffValue::String(v) => format!("{{\"kind\":\"text\",\"value\":{}}}", quote(&v)),
        GffValue::ResRef(v) => format!("{{\"kind\":\"text\",\"value\":{}}}", quote(&v.to_string())),
        GffValue::LocalizedString(v) => format!(
            "{{\"kind\":\"locstring\",\"strref\":{},\"substrings\":{}}}",
            v.string_ref.raw(),
            v.substrings.len()
        ),
        GffValue::Binary(v) => {
            let hex: String = v.iter().map(|byte| format!("{byte:02x}")).collect();
            format!("{{\"kind\":\"bytes\",\"value\":{}}}", quote(&hex))
        }
        GffValue::Vector3(v) => format!(
            "{{\"kind\":\"vector\",\"value\":[{:?},{:?},{:?}]}}",
            v[0], v[1], v[2]
        ),
        GffValue::Vector4(v) => format!(
            "{{\"kind\":\"vector\",\"value\":[{:?},{:?},{:?},{:?}]}}",
            v[0], v[1], v[2], v[3]
        ),
        GffValue::Struct(_) | GffValue::List(_) => "{\"kind\":\"container\"}".to_owned(),
    }
}

/// The width rides along, because a field the file holds wide has to record a
/// wide absent-value: dropping it would let a narrow one compare equal.
fn int(width: &str, value: i128) -> String {
    format!("{{\"kind\":\"int\",\"width\":\"{width}\",\"value\":{value}}}")
}

/// Minimal JSON string escaping. A liveness reason is prose and carries
/// quotes and apostrophes; everything else here is an identifier.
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
