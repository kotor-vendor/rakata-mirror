//! `survey labels`: every GFF label the corpus carries, keyed by path.
//!
//! ## Why this is not `validate gff`
//!
//! `validate gff` reports labels a view does not model, which is the same
//! question asked from inside the views: it runs each file through a view's
//! reader and writer. That makes it useless for ordering the work of
//! rebuilding those views, because it cannot outlive them. This walks the raw
//! tree and names no view, so it answers before, during and after a rebuild.
//!
//! ## What a row is
//!
//! One row per resource type and path, where a path is the chain of labels
//! from the root with list indices collapsed to `[]`. A leaf name alone is not
//! a key in this format: the same leaf resolves to different types and
//! different owners at different paths, so `Creature List[].Appearance` and
//! `Door List[].Appearance` are separate rows and must be.
//!
//! ## What it does not decide
//!
//! Nothing here says whether a field deserves modelling. `docs/src/architecture.md`
//! settles that with three fields where prevalence misleads in both
//! directions, and closes: the corpus tells you where to look, never what to
//! model. These counts order a backlog.
//!
//! ## The population, and why saves are not optional in practice
//!
//! An installed `.git` carries placement stubs; a saved one carries the full
//! object state, and most of a `GIT`'s modelled paths appear in no installed
//! file at all. Run without `--saves` and those read as absent from the corpus
//! when the truth is that the corpus was the wrong place to look. The row's
//! `of_files` is the denominator it was counted against, so a reader can tell
//! the two apart rather than inferring.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rakata_core::{ResRef, ResourceType, StrRef};
use rakata_formats::gff_schema::gff_value_type;
use rakata_formats::{read_gff_from_bytes, GffStruct, GffValue};

use crate::common::open_game;

/// What one path was seen doing across one resource type.
#[derive(Default)]
struct Observation {
    /// Files carrying this path at least once.
    files: usize,
    /// Total occurrences, which exceeds `files` for a path under a list.
    occurrences: usize,
    /// Wire types seen. A path carrying two widths stays visible instead of
    /// being averaged into whichever was read last.
    types: BTreeSet<&'static str>,
    /// Files where at least one occurrence held other than the type's empty
    /// value. Orders the backlog on its own: a path present everywhere and
    /// always empty is a different job from one that varies.
    files_with_value: usize,
    /// Occurrences holding other than the type's empty value.
    ///
    /// The file-level count above cannot answer whether a path under a list is
    /// ever written at its empty value, because one non-empty occurrence marks
    /// the whole file. That question decides whether a model has to hold the
    /// absence or can let an omission stand for it.
    occurrences_with_value: usize,
}

/// Whether a value is anything other than its type's empty form.
fn carries_something(value: &GffValue) -> bool {
    match value {
        GffValue::UInt8(v) => *v != 0,
        GffValue::Int8(v) => *v != 0,
        GffValue::UInt16(v) => *v != 0,
        GffValue::Int16(v) => *v != 0,
        GffValue::UInt32(v) => *v != 0,
        GffValue::Int32(v) => *v != 0,
        GffValue::UInt64(v) => *v != 0,
        GffValue::Int64(v) => *v != 0,
        GffValue::Single(v) => *v != 0.0,
        GffValue::Double(v) => *v != 0.0,
        GffValue::String(v) => !v.is_empty(),
        GffValue::ResRef(v) => !v.as_bytes().is_empty(),
        GffValue::LocalizedString(v) => {
            v.string_ref != StrRef::invalid() || !v.substrings.is_empty()
        }
        GffValue::Binary(v) => v.iter().any(|byte| *byte != 0),
        GffValue::Struct(v) => !v.fields.is_empty(),
        GffValue::List(v) => !v.is_empty(),
        GffValue::Vector3(v) => v.iter().any(|f| *f != 0.0),
        GffValue::Vector4(v) => v.iter().any(|f| *f != 0.0),
    }
}

/// One file's contribution, gathered before folding so `files` counts files
/// rather than occurrences.
type FilePaths = BTreeMap<String, (usize, BTreeSet<&'static str>, bool, usize)>;

fn walk(node: &GffStruct, prefix: &str, seen: &mut FilePaths) {
    for field in &node.fields {
        let path = if prefix.is_empty() {
            field.label.to_string()
        } else {
            format!("{prefix}.{}", field.label)
        };
        let entry = seen
            .entry(path.clone())
            .or_insert_with(|| (0, BTreeSet::new(), false, 0));
        entry.0 += 1;
        entry.1.insert(gff_value_type(&field.value).name());
        let held = carries_something(&field.value);
        entry.2 |= held;
        entry.3 += usize::from(held);
        match &field.value {
            GffValue::Struct(child) => walk(child, &path, seen),
            GffValue::List(items) => {
                for item in items {
                    walk(item, &format!("{path}[]"), seen);
                }
            }
            _ => {}
        }
    }
}

fn quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Folds one parsed file into the census.
fn observe(
    kind: &str,
    data: &[u8],
    census: &mut BTreeMap<(String, String), Observation>,
    files_by_type: &mut BTreeMap<String, usize>,
    unparsed: &mut usize,
) {
    // The signature rather than a list of GFF-bearing types, so nothing here
    // decides which resource types "are GFF".
    if data.len() < 8 || &data[4..8] != b"V3.2" {
        return;
    }
    let Ok(gff) = read_gff_from_bytes(data) else {
        *unparsed += 1;
        return;
    };
    *files_by_type.entry(kind.to_owned()).or_default() += 1;
    let mut seen = FilePaths::new();
    walk(&gff.root, "", &mut seen);
    for (path, (occurrences, types, had_value, with_value)) in seen {
        let row = census.entry((kind.to_owned(), path)).or_default();
        row.files += 1;
        row.occurrences += occurrences;
        row.types.extend(types);
        row.files_with_value += usize::from(had_value);
        row.occurrences_with_value += with_value;
    }
}

/// Walks the install, and the saves when given, and prints the census.
pub fn run(game_dir: &Path, saves: Option<&Path>) {
    let game = open_game(game_dir);
    let mut census: BTreeMap<(String, String), Observation> = BTreeMap::new();
    let mut files_by_type: BTreeMap<String, usize> = BTreeMap::new();
    let mut unparsed = 0_usize;

    for resource_type in ResourceType::ALL {
        let kind = format!("{resource_type:?}");
        let walked = game.for_each_resource_copy(*resource_type, |_: &ResRef, data, _| {
            observe(&kind, data, &mut census, &mut files_by_type, &mut unparsed);
        });
        if let Err(error) = walked {
            eprintln!("Cannot walk {kind}: {error}");
            std::process::exit(1);
        }
    }

    let install_files: usize = files_by_type.values().sum();

    if let Some(dir) = saves {
        crate::save::gffs::for_each(dir, None, |resource_type, bytes| {
            let kind = format!("{resource_type:?}");
            observe(&kind, bytes, &mut census, &mut files_by_type, &mut unparsed);
        });
    }

    for ((kind, path), row) in &census {
        let types: Vec<String> = row.types.iter().map(|name| quote(name)).collect();
        println!(
            "{{\"type\":{kind},\"path\":{path},\"files\":{files},\"of_files\":{of},\
             \"occurrences\":{occurrences},\"occurrences_with_value\":{occ_with_value},\
             \"files_with_value\":{with_value},\
             \"gff_types\":[{types}]}}",
            kind = quote(kind),
            path = quote(path),
            files = row.files,
            of = files_by_type.get(kind).copied().unwrap_or(0),
            occurrences = row.occurrences,
            occ_with_value = row.occurrences_with_value,
            with_value = row.files_with_value,
            types = types.join(","),
        );
    }

    // Beside the rows rather than in a separate report, because a file count
    // means nothing without the population it was counted against, and a
    // summary printed elsewhere is the one that gets read off the wrong run.
    let total: usize = files_by_type.values().sum();
    eprintln!(
        "rows={} resource_types={} files={} (install {}, saves {}) unparsed={}",
        census.len(),
        files_by_type.len(),
        total,
        install_files,
        total - install_files,
        unparsed,
    );
    assert!(
        !census.is_empty(),
        "census is empty; the walk reached no file"
    );
}
