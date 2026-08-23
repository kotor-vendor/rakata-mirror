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
    ReaderSubstitute, SchemaEntry,
};
use rakata_formats::schema::{
    Absent, Field, HasSchema, Life, Produced, Resolution, Shape, Silence, Substitute, Taken,
};
use rakata_formats::GffValue;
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
    macro_rules! render_models {
        ($($view:ident),+ $(,)?) => {
            vec![$((
                stringify!($view),
                render_model(stringify!($view), <$view as HasSchema>::schema()),
            )),+]
        };
    }
    let mut all = render_all!(Git);
    all.extend(render_models!(
        Are, Dlg, Fac, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw
    ));
    all
}

/// Renders a view whose schema is a [`Field`] slice.
///
/// The same two sections as [`render`] and no numbered sources, because
/// provenance left the schema: a claim's grounding is on the format page,
/// keyed by the same label. What the engine does with a field and what our
/// reader substitutes therefore both read in the cell rather than in a
/// footnote.
fn render_model(view: &str, schema: &'static [Field]) -> String {
    let mut entries = Vec::new();
    walk_model(schema, "", &mut entries);
    assert!(
        !entries.is_empty(),
        "{view}: the schema walk produced no entries, so there is no table to write"
    );

    let (examined, unexamined): (Vec<_>, Vec<_>) = entries
        .iter()
        .partition(|(_, field)| !matches!(field.life, Life::Unexamined));

    let mut out = String::new();
    out.push_str("<!-- Generated from the schema. Edit the schema, then run\n");
    out.push_str("     cargo test --test gen_field_tables -- --ignored -->\n\n");

    if !examined.is_empty() {
        out.push_str("#### What the engine does with each field\n\n");
        out.push_str("| Field | Type | Engine | When absent |\n");
        out.push_str("|---|---|---|---|\n");
        for (path, field) in &examined {
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} |",
                name_model(path, field),
                shape_name(field.shape),
                cell(&life_model(field.life)),
                cell(&absent_model(field.absent)),
            );
        }
        out.push('\n');
    }

    if !unexamined.is_empty() {
        out.push_str("#### Fields nobody has examined\n\n");
        out.push_str(
            "Whether the engine reads these has not been established, which is not the \
             same as establishing that it does not. Where **When absent** carries an \
             answer, that half is settled.\n\n",
        );
        out.push_str("| Field | Type | When absent |\n");
        out.push_str("|---|---|---|\n");
        for (path, field) in &unexamined {
            let _ = writeln!(
                out,
                "| {} | {} | {} |",
                name_model(path, field),
                shape_name(field.shape),
                cell(&absent_model(field.absent)),
            );
        }
        out.push('\n');
    }

    out
}

/// Every field in a schema paired with the path it sits at.
///
/// A split's two arms are walked alongside the element schema, since both are
/// fields an element may carry and a table listing only the shared ones would
/// describe the shape rather than the format.
/// Walks a container's parts. A schema is a sequence so a shared part can be
/// referenced rather than copied; every part is walked at the same path.
fn walk_model_parts(
    parts: &'static [&'static [Field]],
    prefix: &str,
    out: &mut Vec<(String, &'static Field)>,
) {
    for part in parts {
        walk_model(part, prefix, out);
    }
}

fn walk_model(schema: &'static [Field], prefix: &str, out: &mut Vec<(String, &'static Field)>) {
    for field in schema {
        let path = if prefix.is_empty() {
            field.label.as_str().to_owned()
        } else {
            format!("{prefix}.{}", field.label.as_str())
        };
        out.push((path.clone(), field));
        match field.shape {
            Shape::Scalar(_) => {}
            Shape::Struct { fields } => walk_model_parts(fields, &path, out),
            Shape::List { element, split, .. } => {
                let inner = format!("{path}[]");
                walk_model_parts(element, &inner, out);
                if let Some(split) = split {
                    walk_model_parts(split.when_set, &inner, out);
                    walk_model_parts(split.when_clear, &inner, out);
                }
            }
        }
    }
}

/// The field's path, carrying the required marker.
fn name_model(path: &str, field: &Field) -> String {
    if field.required {
        format!("`{path}` **(required)**")
    } else {
        format!("`{path}`")
    }
}

/// The type column, which for a container names the container.
fn shape_name(shape: Shape) -> &'static str {
    match shape {
        Shape::Scalar(ty) => type_name(ty),
        Shape::Struct { .. } => "Struct",
        Shape::List { .. } => "List",
    }
}

/// What the engine does with the label, with the reason in the cell.
fn life_model(life: Life) -> String {
    match life {
        Life::Live => "reads it".to_owned(),
        Life::Unexamined => "**NOT EXAMINED**".to_owned(),
        Life::ReadOnlyDead(why) => format!("never reads it: {why}"),
        Life::WriteOnlyDead(why) => format!("writes it, never reads it back: {why}"),
    }
}

/// What the engine holds when a file omits the label, and what we hand back.
///
/// The pair is the unit. Two consumers have independently printed the finding
/// and dropped the substitute, which is how 43 rows came to be recorded in a
/// schema and invisible in the docs.
fn absent_model(absent: Absent) -> String {
    match absent {
        // The `Taken` half is our reader's, so it reads as a clause about us
        // rather than replacing what the engine does.
        Absent::Resolves(how, value, taken) => {
            let engine = match how {
                Resolution::Stamped => format!("stamps `{}`", produced(value)),
                Resolution::Constructed => format!("keeps `{}`", produced(value)),
            };
            match taken {
                Taken::Same => engine,
                Taken::PresenceKept => format!("{engine}; we keep the absence instead"),
            }
        }
        Absent::Silent(silence, substitute) => {
            let finding = match silence {
                Silence::NotAConstant => "not one constant",
                Silence::Undefined => "whatever the memory held",
                Silence::Unanswered => "the page does not say",
                Silence::Unexamined => "**NOT EXAMINED**",
            };
            match substitute {
                Substitute::TypeDefault(value) => {
                    format!("{finding}; we substitute `{}`", produced(value))
                }
                Substitute::Ours(value) => {
                    format!("{finding}; we substitute `{}`", produced(value))
                }
                Substitute::NoValue => format!("{finding}; the field holds the absence"),
                Substitute::FromSiblings => {
                    format!("{finding}; our reader works it out from other fields")
                }
            }
        }
    }
}

/// A produced value as it should read in a table cell.
fn produced(value: Produced) -> String {
    match value.get() {
        GffValue::UInt8(v) => v.to_string(),
        GffValue::Int8(v) => v.to_string(),
        GffValue::UInt16(v) => v.to_string(),
        GffValue::Int16(v) => v.to_string(),
        GffValue::UInt32(v) => v.to_string(),
        GffValue::Int32(v) => v.to_string(),
        GffValue::UInt64(v) => v.to_string(),
        GffValue::Int64(v) => v.to_string(),
        GffValue::Single(v) => format!("{v:?}"),
        GffValue::Double(v) => format!("{v:?}"),
        GffValue::String(v) => format!("\"{v}\""),
        GffValue::ResRef(v) => format!("\"{v}\""),
        GffValue::LocalizedString(v) if v.string_ref.is_invalid() && v.substrings.is_empty() => {
            "empty".to_owned()
        }
        GffValue::LocalizedString(v) => format!("strref {}", v.string_ref.raw()),
        GffValue::Binary(v) => {
            let hex: String = v.iter().map(|byte| format!("{byte:02x}")).collect();
            format!("`{hex}`")
        }
        GffValue::Vector3(v) => format!("({:?}, {:?}, {:?})", v[0], v[1], v[2]),
        GffValue::Vector4(v) => format!("({:?}, {:?}, {:?}, {:?})", v[0], v[1], v[2], v[3]),
        // A container carries no absent-value: none of the audit's list or
        // struct entries declares one, and the derive generates none.
        GffValue::Struct(_) | GffValue::List(_) => "container".to_owned(),
    }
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

    // Split by liveness. Across the fourteen views, nine rows in ten carry an
    // unexamined liveness, so a single table spends its widest column saying
    // NOT EXAMINED over and over and the handful of established answers get
    // lost in it. Both groups still list every field by name -- the gap is a
    // section rather than a repeated cell.
    let (examined, unexamined): (Vec<_>, Vec<_>) = entries
        .iter()
        .partition(|entry| !matches!(entry.field.life, FieldLife::Unexamined));

    let mut out = String::new();
    out.push_str("<!-- Generated from the schema. Edit the schema, then run\n");
    out.push_str("     cargo test --test gen_field_tables -- --ignored -->\n\n");

    let mut rows = 0usize;

    if !examined.is_empty() {
        out.push_str("#### What the engine does with each field\n\n");
        out.push_str("| Field | Type | Engine | When absent |\n");
        out.push_str("|---|---|---|---|\n");
        for entry in &examined {
            let field = entry.field;
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} |",
                name(entry),
                type_name(field.expected_type),
                life(field, &mut number_for),
                absent(&field.absent, &mut number_for),
            );
            rows += 1;
        }
        out.push('\n');
    }

    if !unexamined.is_empty() {
        out.push_str("#### Fields nobody has examined\n\n");
        out.push_str(
            "Whether the engine reads these has not been established, which is not the \
             same as establishing that it does not. Where **When absent** carries an \
             answer, that half is settled.\n\n",
        );
        out.push_str("| Field | Type | When absent |\n");
        out.push_str("|---|---|---|\n");
        for entry in &unexamined {
            let field = entry.field;
            let _ = writeln!(
                out,
                "| {} | {} | {} |",
                name(entry),
                type_name(field.expected_type),
                absent(&field.absent, &mut number_for),
            );
            rows += 1;
        }
        out.push('\n');
    }

    assert!(rows > 0, "{view}: rendered a table with no rows");

    if !sources.is_empty() {
        out.push_str(
            "**Sources.** Each is an audited finding, quoted rather than \
                      cited by line number. A number appearing on many rows means one \
                      passage settles all of them.\n\n",
        );
        for (i, citation) in sources.iter().enumerate() {
            let _ = writeln!(out, "{}. {}", i + 1, cell(&link_page(citation)));
        }
    }

    out
}

/// The field's path, carrying the required marker.
///
/// Required belongs to the field rather than to what the engine does with it,
/// and it has to survive into the table that has no engine column: 55 of the
/// 60 required labels across all views are unexamined on the liveness axis.
fn name(entry: &SchemaEntry) -> String {
    if entry.field.required {
        format!("`{}` **(required)**", entry.path_string())
    } else {
        format!("`{}`", entry.path_string())
    }
}

/// A cell's answer with its citation number appended, if it carries one.
///
/// The brackets are escaped because mdbook parses `[1]` as a shortcut reference
/// link and warns once per occurrence that nobody defined it. Escaped, the
/// marker renders identically and the build stays quiet enough for a real
/// broken link to be visible in it.
fn cited(
    answer: &str,
    citation: Option<&'static str>,
    n: &mut impl FnMut(&'static str) -> usize,
) -> String {
    match citation {
        Some(c) => format!("{answer} \\[{}\\]", n(c)),
        None => answer.to_owned(),
    }
}

/// Turns a citation's leading page reference into a link.
///
/// Every citation opens `<page>.md: `, and all but one name a page sitting
/// beside the one this table is included into, so a bare filename resolves.
/// The exception is spelled out rather than guessed at from the stem.
fn link_page(citation: &str) -> String {
    let Some((target, rest)) = citation.split_once(": ") else {
        return citation.to_owned();
    };
    // A citation may name a section as `page.md#anchor`. The anchor rides into
    // the href so the docs build validates it: a heading renamed out from under
    // a citation then fails the fragment check by name, which is the only part
    // of "somebody read that section" a machine can confirm.
    let (page, anchor) = match target.split_once('#') {
        Some((page, anchor)) => (page, Some(anchor)),
        None => (target, None),
    };
    if !page.ends_with(".md") || target.contains(' ') {
        return citation.to_owned();
    }
    let path = match page {
        "minigame_deep_dive.md" => "../../internals/minigame_deep_dive.md",
        sibling => sibling,
    };
    let href = match anchor {
        Some(anchor) => format!("{path}#{anchor}"),
        None => path.to_owned(),
    };
    format!("[{page}]({href}): {rest}")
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

/// What the engine does with the label.
///
/// `Unexamined` never reaches here: those entries render in their own table,
/// which has no engine column to fill.
fn life(field: &FieldSchema, n: &mut impl FnMut(&'static str) -> usize) -> String {
    match field.life {
        FieldLife::Live(why) => cited("reads it", Some(why.as_str()), n),
        FieldLife::Unexamined => "**NOT EXAMINED**".to_owned(),
        FieldLife::ReadOnlyDead(why) => cited("never reads it", Some(why), n),
        FieldLife::WriteOnlyDead(why) => cited("writes it, never reads it back", Some(why), n),
    }
}

/// What the engine holds when a file omits the label.
///
/// `Unexamined` is the one state that is not an answer, so it is the one that
/// reads as a marker rather than as prose. Everything else on this axis has
/// been looked at, and a reader skimming the column should be able to find the
/// entries that have not without counting anything.
fn absent(default: &AbsentDefault, n: &mut impl FnMut(&'static str) -> usize) -> String {
    let c = default.citation().map(|doc| doc.as_str());
    match default {
        AbsentDefault::Stamped(value, _) => cited(&format!("stamps `{}`", literal(value)), c, n),
        AbsentDefault::Constructed(value, _) => cited(&format!("keeps `{}`", literal(value)), c, n),
        AbsentDefault::NotAConstant(_, sub) => {
            cited(&with_substitute("not one constant", sub), c, n)
        }
        AbsentDefault::Undefined(_, sub) => {
            cited(&with_substitute("whatever the memory held", sub), c, n)
        }
        AbsentDefault::Unanswered(_, sub) => {
            cited(&with_substitute("the page does not say", sub), c, n)
        }
        // Goes through `with_substitute` like every other finding. It used to
        // return the bare marker, which hid an invented substitute behind the
        // one state that means nobody looked: the cell said the engine had not
        // been examined and said nothing about the value our reader hands back.
        AbsentDefault::Unexamined(sub) => with_substitute("**NOT EXAMINED**", sub),
    }
}

/// Appends what our own reader substitutes, where the entry records one.
///
/// The finding and the substitute are facts about different actors, so the
/// cell says both rather than letting one stand in for the other.
fn with_substitute(finding: &str, substitute: &ReaderSubstitute) -> String {
    match substitute {
        ReaderSubstitute::NotDerived => finding.to_owned(),
        ReaderSubstitute::Invented(value) => {
            format!("{finding}; we substitute `{}`", literal(value))
        }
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
        DefaultValue::Binary(v) => {
            let hex: String = v.iter().map(|byte| format!("{byte:02x}")).collect();
            format!("`{hex}`")
        }
        DefaultValue::Vector3(v) => format!("({:?}, {:?}, {:?})", v[0], v[1], v[2]),
        DefaultValue::Vector4(v) => {
            format!("({:?}, {:?}, {:?}, {:?})", v[0], v[1], v[2], v[3])
        }
    }
}

/// Makes prose safe to sit in one line of Markdown.
///
/// A citation or a dead-field reason is a sentence written for a diagnostic,
/// so it can carry a newline that would otherwise end the numbered list item
/// it now renders as, or a pipe left over from when these sat in table cells.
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
