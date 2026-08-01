//! An `Unanswered` entry must cite a page that discusses it.
//!
//! `Unanswered` claims a page was read and found silent. That claim is worth
//! nothing if the page was read about something else, and nothing in the entry
//! can report the difference: a citation is prose, it has no idea which field
//! it was attached to.
//!
//! Two modes, and the second is worse. `Utc`'s `PerceptionRange` cited the
//! section listing which engine class owns each creature field; that section
//! does not name it, so the citation pointed *away* from real content. Seven
//! `Utp` entries then cited a passage about the placeable's inventory grid,
//! and four of those fields are not named anywhere on `utp.md` at all: the
//! citation implied content that was never there. A citation can be wrong by
//! aiming at the wrong finding or by describing one that does not exist, and
//! both look identical from inside the entry.
//!
//! ## What this can check, and what it cannot
//!
//! Not whether a page answers a question, which needs a reader. What it can
//! check is cheaper and catches the case above: **a citation shared by several
//! fields is a claim about a passage, and every field sharing it should appear
//! where that passage is.** Twelve of the thirteen appeared on one line of
//! `utc.md`; the thirteenth appeared nowhere near it.
//!
//! So for each group of fields sharing a citation, this finds the line of the
//! cited page naming the most of them and reports any member missing from it.
//! A single-field citation is not checked, having no siblings to disagree
//! with.
//!
//! A hit is a review rather than a defect. A family can legitimately be split
//! across two sentences, and the fix then is to cite them separately. That is
//! cheaper than one entry falsely claiming an audit.

use std::collections::BTreeMap;
use std::fs;

use rakata_formats::gff_schema::{walk, AbsentDefault, FieldSchema, GffSchema};
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

/// Where the audited pages live, relative to this crate.
const DOCS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/src");

/// Finds the cited page on disk, or `None` for a citation naming no file.
///
/// Citations open with the file name and a colon. The pages sit in two
/// directories, so both are tried before giving up.
fn page_for(citation: &str) -> Option<String> {
    let file = citation.split(':').next()?.trim();
    if !file.ends_with(".md") {
        return None;
    }
    for dir in ["formats/gff", "internals"] {
        if let Ok(text) = fs::read_to_string(format!("{DOCS}/{dir}/{file}")) {
            return Some(text);
        }
    }
    None
}

/// Collects every `Unanswered` entry as `(citation, leaf label)`.
fn unanswered(schema: &'static [FieldSchema]) -> Vec<(&'static str, &'static str)> {
    walk(schema)
        .into_iter()
        .filter_map(|entry| match entry.field.absent {
            AbsentDefault::Unanswered(doc) => Some((doc, entry.field.label)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_shared_citation_names_every_field_that_claims_it() {
    let mut by_citation: BTreeMap<&str, Vec<&str>> = BTreeMap::new();

    macro_rules! collect {
        ($($view:ty),+ $(,)?) => {
            $(for (doc, label) in unanswered(<$view>::schema()) {
                let members = by_citation.entry(doc).or_default();
                if !members.contains(&label) {
                    members.push(label);
                }
            })+
        };
    }
    collect!(Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw);

    let mut strays: Vec<String> = Vec::new();
    let mut checked = 0;

    for (citation, members) in &by_citation {
        if members.len() < 2 {
            continue;
        }
        let Some(page) = page_for(citation) else {
            continue;
        };
        checked += 1;

        // The line naming the most of them is the passage the citation means.
        let Some(passage) = page
            .lines()
            .max_by_key(|line| members.iter().filter(|m| line.contains(**m)).count())
        else {
            continue;
        };
        let named = members.iter().filter(|m| passage.contains(**m)).count();
        if named < 2 {
            // No line gathers the family, so there is no passage to be absent
            // from and nothing to conclude.
            continue;
        }
        for label in members.iter().filter(|m| !passage.contains(**m)) {
            strays.push(format!(
                "  {label} claims a citation {named} sibling(s) share, and does not appear \
                 where they do\n    cited: {citation}"
            ));
        }
    }

    assert!(
        checked > 0,
        "no shared citation resolved to a page on disk, so this checked nothing"
    );
    assert!(
        strays.is_empty(),
        "{} field(s) cite a passage that does not mention them. Either the citation \
         points at the wrong finding, or the family is split across sentences and wants \
         citing separately:\n{}",
        strays.len(),
        strays.join("\n")
    );
}
