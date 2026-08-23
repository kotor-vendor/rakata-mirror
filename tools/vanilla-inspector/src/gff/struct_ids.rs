//! What vanilla writes as a list element's struct id, against what the schema
//! declares it should be.
//!
//! A struct id is read as a discriminator by several formats and by no label
//! search, so a writer inventing one changes the file with nothing reporting
//! it. The schema now states the answer per list, which makes the question
//! two-sided: a disagreement is either a wrong declaration or a wrong writer.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rakata_core::ResourceType;
use rakata_formats::gff::read_gff_from_bytes;
use rakata_formats::schema::{ElementId, Field, HasSchema, Shape};
use rakata_formats::{GffStruct, GffValue};
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

use crate::common::open_game;

/// Every list path a schema declares, with the id it says each element carries.
fn declared(parts: &[&'static [Field]], prefix: &str, out: &mut BTreeMap<String, ElementId>) {
    for field in parts.iter().flat_map(|part| part.iter()) {
        let path = if prefix.is_empty() {
            field.label.as_str().to_owned()
        } else {
            format!("{prefix}.{}", field.label.as_str())
        };
        match field.shape {
            Shape::Scalar(_) => {}
            Shape::Struct { fields } => declared(fields, &path, out),
            Shape::List {
                element,
                element_id,
                split,
            } => {
                out.insert(path.clone(), element_id);
                declared(element, &path, out);
                // A split's arms are where GIT's saved forms keep their own
                // lists, so skipping them would leave every list under a
                // saved object looking undeclared.
                if let Some(split) = split {
                    declared(split.when_set, &path, out);
                    declared(split.when_clear, &path, out);
                }
            }
        }
    }
}

/// Every list path a file carries, with the ids its elements were seen holding.
fn observed(s: &GffStruct, prefix: &str, out: &mut BTreeMap<String, BTreeMap<i32, usize>>) {
    for field in &s.fields {
        let path = if prefix.is_empty() {
            field.label.as_str().to_owned()
        } else {
            format!("{prefix}.{}", field.label.as_str())
        };
        match &field.value {
            GffValue::Struct(inner) => observed(inner, &path, out),
            GffValue::List(items) => {
                let seen = out.entry(path.clone()).or_default();
                for (index, item) in items.iter().enumerate() {
                    *seen.entry(item.struct_id).or_default() += 1;
                    let _ = index;
                }
                for item in items {
                    observed(item, &path, out);
                }
            }
            _ => {}
        }
    }
}

/// Whether the ids seen at one path are exactly `0..n` for each file, which is
/// what a positional writer produces and what no fixed id can imitate past a
/// list of one.
fn looks_positional(ids: &BTreeMap<i32, usize>) -> bool {
    ids.len() > 1
        && ids
            .keys()
            .copied()
            .eq(0..i32::try_from(ids.len()).unwrap_or(0))
}

fn verdict(declared: Option<ElementId>, ids: &BTreeMap<i32, usize>) -> String {
    // A path can be carried by files and hold no element in any of them, which
    // is a population of zero rather than a disagreement.
    if ids.is_empty() {
        return match declared {
            Some(_) => "unattested   declared, and every vanilla list is empty".to_owned(),
            None => "unattested   undeclared, and every vanilla list is empty".to_owned(),
        };
    }
    let only = (ids.len() == 1).then(|| *ids.keys().next().expect("one key"));
    match declared {
        None => match only {
            Some(id) => format!("UNDECLARED   vanilla writes {id} throughout"),
            None if looks_positional(ids) => {
                format!("UNDECLARED   vanilla writes 0..{}", ids.len() - 1)
            }
            None => format!("UNDECLARED   vanilla writes {} distinct ids", ids.len()),
        },
        Some(ElementId::Fixed(want)) => match only {
            Some(id) if id == want => "ok           fixed, and vanilla agrees".to_owned(),
            Some(id) => format!("DISAGREES    declared fixed {want}, vanilla writes {id}"),
            None if looks_positional(ids) => {
                format!(
                    "DISAGREES    declared fixed {want}, vanilla writes 0..{}",
                    ids.len() - 1
                )
            }
            None => format!(
                "DISAGREES    declared fixed {want}, vanilla writes {} distinct",
                ids.len()
            ),
        },
        Some(ElementId::Positional) => {
            if looks_positional(ids) {
                "ok           positional, and vanilla agrees".to_owned()
            } else if only == Some(0) {
                "unattested   positional, and every observed list holds one element".to_owned()
            } else {
                format!(
                    "DISAGREES    declared positional, vanilla writes {:?}",
                    ids.keys().collect::<Vec<_>>()
                )
            }
        }
        Some(ElementId::Meaningful) => format!(
            "ok           read as data, {} distinct values in vanilla",
            ids.len()
        ),
    }
}

/// Walks every view's lists, comparing the ids vanilla writes against the
/// ids the schema declares.
pub fn run(game_dir: &Path) {
    let vfs = open_game(game_dir);

    let mut plans: Vec<(&str, ResourceType, BTreeMap<String, ElementId>)> = Vec::new();
    macro_rules! plan {
        ($name:literal, $kind:expr, $view:ty) => {{
            let mut map = BTreeMap::new();
            declared(&[<$view>::schema()], "", &mut map);
            plans.push(($name, $kind, map));
        }};
    }
    plan!("Are", ResourceType::Are, Are);
    plan!("Dlg", ResourceType::Dlg, Dlg);
    plan!("Fac", ResourceType::Fac, Fac);
    plan!("Ifo", ResourceType::Ifo, Ifo);
    plan!("Utc", ResourceType::Utc, Utc);
    plan!("Utd", ResourceType::Utd, Utd);
    plan!("Ute", ResourceType::Ute, Ute);
    plan!("Uti", ResourceType::Uti, Uti);
    plan!("Utm", ResourceType::Utm, Utm);
    plan!("Utp", ResourceType::Utp, Utp);
    plan!("Uts", ResourceType::Uts, Uts);
    plan!("Utt", ResourceType::Utt, Utt);
    plan!("Utw", ResourceType::Utw, Utw);
    plan!("Git", ResourceType::Git, Git);

    let mut lists = 0usize;
    let mut disagreements = 0usize;
    for (name, kind, want) in &plans {
        let mut seen: BTreeMap<String, BTreeMap<i32, usize>> = BTreeMap::new();
        let mut files = 0usize;
        vfs.for_each_resource_copy(*kind, |_r, data, _o| {
            if let Ok(gff) = read_gff_from_bytes(data) {
                files += 1;
                observed(&gff.root, "", &mut seen);
            }
        })
        .unwrap_or_default();

        let paths: BTreeSet<&String> = want.keys().chain(seen.keys()).collect();
        println!("== {name}: {files} files, {} list paths", paths.len());
        for path in paths {
            let Some(ids) = seen.get(path) else {
                println!("  {path}: declared, no vanilla file carries an element");
                continue;
            };
            lists += 1;
            let line = verdict(want.get(path).copied(), ids);
            if line.contains("DISAGREES") || line.contains("UNDECLARED") {
                disagreements += 1;
            }
            println!("  {path}: {line}");
        }
    }
    println!("\nlist paths with elements in vanilla: {lists}");
    println!("disagreements and undeclared:        {disagreements}");
}
