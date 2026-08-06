//! Renders each view's schema as a documentation table, and fails when the
//! committed tables no longer match the schema.
//!
//! The tables are the visible half of this. The reason to generate them is
//! that they are a coverage instrument: an audit page can omit a boring field
//! and nobody notices, because a missing row looks exactly like a field not
//! worth a row. A generated table has no way to be selective, so an entry
//! nobody has examined arrives as a row saying so.
//!
//! # The three things this had to decide
//!
//! **Generated beside the page, not into it.** Each table is its own file
//! under `docs/generated/`, pulled in with mdbook's `{{#include}}`. A
//! contributor owns every line of the page they are editing and no tool
//! rewrites part of it, which also means a botched generator run cannot eat
//! prose. The cost is that the page carries an include directive whose target
//! is not obvious from the page itself.
//!
//! **Kept honest by a test rather than by a build step.** The rendered tables
//! are committed, and [`field_tables_match_the_schema`] re-renders them in
//! memory and compares. Changing the schema without regenerating fails the
//! suite, which blocks a merge. A build step that regenerated silently would
//! leave a stale page in the tree and nothing would say so until a reader hit
//! it.
//!
//! **Regenerated the way fixtures are**, since that idiom already exists here:
//!
//! ```text
//! cargo test --test gen_field_tables -- --ignored
//! ```
//!
//! # A generated table is only as honest as its defaults
//!
//! This is the second time a default here read as a finding. The absent-value
//! axis had it first: `Unexamined` was the initial state and the table printed
//! it, which is what made the gap visible. The liveness axis did not have that
//! separation, so `Live` served as both "the engine reads this" and "nobody has
//! annotated liveness", and the table printed the first meaning over a thousand
//! times while carrying the second. It contradicted eleven of the fourteen
//! pages it ships beside.
//!
//! The rule that falls out: **an axis needs a state that is not an answer, and
//! the answer states need to cost something.** `FieldLife::Live` now carries a
//! citation for the same reason the dead variants carry a reason, so asserting
//! a field is read requires saying where that was established.
//!
//! # Why the row assertion is not paranoia
//!
//! A generator that emits an empty table writes a page describing a format
//! with no fields, and it looks finished. Nothing downstream can tell that
//! apart from a format genuinely having nothing to say. So [`render`] refuses
//! to produce a table it did not put rows in, and the walk is asserted
//! non-empty before any file is touched.

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use rakata_formats::gff_schema::{
    walk, AbsentDefault, DefaultValue, FieldLife, FieldSchema, GffSchema, GffType,
};
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

/// Where the rendered tables live, as a sibling of the book source.
fn generated_dir() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/generated"))
}

/// Every view with a page, paired with the file stem its table is written to.
fn tables() -> Vec<(&'static str, String)> {
    macro_rules! render_all {
        ($($view:ident),+ $(,)?) => {
            vec![$((
                stringify!($view),
                render(stringify!($view), <$view as GffSchema>::schema()),
            )),+]
        };
    }
    render_all!(Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw)
}

/// Renders one schema as a Markdown table.
///
/// # Panics
///
/// Panics when the walk yields no entries. A view reaching this with an empty
/// schema is a defect in the view, and rendering an empty table would hide it
/// behind a page that reads as complete.
fn render(view: &str, schema: &'static [FieldSchema]) -> String {
    let entries = walk(schema);
    assert!(
        !entries.is_empty(),
        "{view}: the schema walk produced no entries, so there is no table to write"
    );

    // Citations are numbered rather than repeated. One passage routinely
    // settles a whole family, and printing it once per member buried that: a
    // reader could not see that fifteen door script slots rest on one
    // sentence, which is exactly the claim worth questioning. A repeated `[3]`
    // makes the sharing the visible thing.
    let mut sources: Vec<&'static str> = Vec::new();
    let mut number_for = |citation: &'static str| -> usize {
        if let Some(i) = sources.iter().position(|s| *s == citation) {
            i + 1
        } else {
            sources.push(citation);
            sources.len()
        }
    };

    let mut out = String::new();
    out.push_str("<!-- Generated from the schema. Edit the schema, then run\n");
    out.push_str("     cargo test --test gen_field_tables -- --ignored -->\n\n");
    out.push_str("| Field | Type | Engine | When absent | Source |\n");
    out.push_str("|---|---|---|---|---|\n");

    let mut rows = 0usize;
    for entry in &entries {
        let field = entry.field;
        let source = match field.absent.citation() {
            Some(citation) => format!("[{}]", number_for(citation)),
            None => String::new(),
        };
        let _ = writeln!(
            out,
            "| `{}` | {} | {} | {} | {} |",
            entry.path_string(),
            type_name(field.expected_type),
            life(field),
            absent(&field.absent),
            source,
        );
        rows += 1;
    }

    assert!(rows > 0, "{view}: rendered a table with no rows");

    if !sources.is_empty() {
        out.push_str(
            "\n**Sources.** Each is an audited finding, quoted rather than \
                      cited by line number. A number appearing on many rows means one \
                      passage settles all of them.\n\n",
        );
        for (i, citation) in sources.iter().enumerate() {
            let _ = writeln!(out, "{}. {}", i + 1, citation);
        }
    }

    out
}

/// The type name the container page uses, which is not always the wire name.
///
/// [`GffType::name`] returns the KotOR wire-format names, where codes 16 and 17
/// are `Quaternion` and `Vector`. The GFF page's type-code table calls them
/// `Vector4` and `Vector3`, and that table is the only thing connecting a name
/// to a code. A reader meeting `Vector` in a generated row could not look it up.
fn type_name(ty: GffType) -> &'static str {
    match ty {
        GffType::Vector4 => "Vector4",
        GffType::Vector3 => "Vector3",
        other => other.name(),
    }
}

/// What the engine does with the label, plus whether omitting it is unsafe.
fn life(field: &FieldSchema) -> String {
    let base = match field.life {
        FieldLife::Live(_) => "reads it".to_owned(),
        FieldLife::Unexamined => "**NOT EXAMINED**".to_owned(),
        FieldLife::ReadOnlyDead(why) => format!("never reads it: {}", cell(why)),
        FieldLife::WriteOnlyDead(why) => format!("writes it, never reads it back: {}", cell(why)),
    };
    if field.required {
        format!("{base}. **Required**")
    } else {
        base
    }
}

/// What the engine holds when a file omits the label.
///
/// `Unexamined` is the one state that is not an answer, so it is the one that
/// reads as a marker rather than as prose. Everything else on this axis has
/// been looked at, and a reader skimming the column should be able to find the
/// entries that have not without counting anything.
fn absent(default: &AbsentDefault) -> String {
    match default {
        AbsentDefault::Stamped(value, _) => format!("stamps `{}`", literal(value)),
        AbsentDefault::Constructed(value, _) => format!("keeps `{}`", literal(value)),
        AbsentDefault::NotAConstant(_) => "not one constant".to_owned(),
        AbsentDefault::Undefined(_) => "whatever the memory held".to_owned(),
        AbsentDefault::Unanswered(_) => "the page does not say".to_owned(),
        AbsentDefault::Unexamined => "**NOT EXAMINED**".to_owned(),
    }
}

/// A default value as it should read in a table cell.
fn literal(value: &DefaultValue) -> String {
    match value {
        DefaultValue::UInt8(v) => v.to_string(),
        DefaultValue::Int8(v) => v.to_string(),
        DefaultValue::UInt16(v) => v.to_string(),
        DefaultValue::Int16(v) => v.to_string(),
        DefaultValue::UInt32(v) => v.to_string(),
        DefaultValue::Int32(v) => v.to_string(),
        DefaultValue::UInt64(v) => v.to_string(),
        DefaultValue::Single(v) => format!("{v:?}"),
        DefaultValue::Text(v) => format!("\"{v}\""),
        DefaultValue::EmptyLocalizedString => "empty".to_owned(),
        DefaultValue::Vector3(v) => format!("({:?}, {:?}, {:?})", v[0], v[1], v[2]),
        DefaultValue::Vector4(v) => {
            format!("({:?}, {:?}, {:?}, {:?})", v[0], v[1], v[2], v[3])
        }
    }
}

/// Makes prose safe to sit in a table cell.
///
/// A citation or a dead-field reason is a sentence written for a diagnostic,
/// so it can carry a pipe or a newline that would otherwise end the cell or
/// the row.
fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

/// The empty-table guard has to fire, or it is decoration.
///
/// An empty schema is the input that would otherwise write a page describing a
/// format with no fields, so this is the one case worth constructing by hand.
#[test]
#[should_panic(expected = "produced no entries")]
fn an_empty_schema_is_a_failure_rather_than_an_empty_table() {
    let _ = render("Empty", &[]);
}

#[test]
fn field_tables_match_the_schema() {
    let dir = generated_dir();
    let mut stale = Vec::new();

    for (view, rendered) in tables() {
        let path = dir.join(format!("{}-fields.md", view.to_lowercase()));
        match fs::read_to_string(&path) {
            Ok(committed) if committed == rendered => {}
            Ok(_) => stale.push(format!("{} differs from its schema", path.display())),
            Err(err) => stale.push(format!("{}: {err}", path.display())),
        }
    }

    assert!(
        stale.is_empty(),
        "generated field tables are out of date:\n  {}\n\
         Regenerate with: cargo test --test gen_field_tables -- --ignored",
        stale.join("\n  ")
    );
}

#[test]
#[ignore = "writes into docs/generated; run explicitly to regenerate"]
fn write_field_tables() {
    let dir = generated_dir();
    fs::create_dir_all(&dir).expect("the docs tree is part of this repository");

    let tables = tables();
    assert!(!tables.is_empty(), "no views were rendered");

    for (view, rendered) in tables {
        let path = dir.join(format!("{}-fields.md", view.to_lowercase()));
        fs::write(&path, rendered).expect("the generated directory was just created");
        println!("wrote {}", path.display());
    }
}
