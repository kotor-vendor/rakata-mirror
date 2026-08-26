//! Every anchor a rule writes has to name a field its view declares.
//!
//! Nothing checked these before. A rule's anchor was a hand-typed string, so a
//! typo produced a finding that pointed at no node, navigated nowhere and
//! reported no error: it just quietly stopped being an address. They are
//! [`GffPath`](rakata_formats::gff::GffPath)s now, and this resolves each one
//! against the schema of the resource its rule fires on.
//!
//! # The population is the source, not a list somebody kept
//!
//! An anchor exists in a diagnostic only once its rule has fired, and firing
//! every rule needs an input built to trip each one. Transcribing the anchors
//! into a table here would be worse than useless: a table is built from what
//! its author noticed, so a rule left out of it reads as covered.
//!
//! So the scan reads the rule sources themselves. Every `path("...")` and
//! `at("...")` in them is an anchor, and which view it belongs to is the file
//! it sits in.
//!
//! # The scan checks itself
//!
//! A scan for a syntactic shape has one obvious failure: a call written in a
//! shape it does not recognise is not reported as missed, it is not reported
//! at all, and coverage silently drops. So it counts calls and literals
//! separately, and the difference has to equal a per-file number declared
//! below. Adding a call with a computed anchor makes this fail until somebody
//! says so, which is the point.
//!
//! # What it does not cover, stated rather than implied
//!
//! A handful of call sites pass a variable rather than a literal, so the
//! address is only known at run time and nothing static can resolve it. They
//! are counted and named. `range.rs` holds helpers several views share, so its
//! anchors belong to no single view; those must resolve somewhere among the
//! fourteen, which catches a typo without proving the caller was right.

use rakata_formats::gff::{GffPath, GffPathSegment};
use rakata_formats::schema::{routes_in, FieldRoute, HasSchema, RouteStep, Shape};
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

/// One rule source: the view its anchors belong to, its text, and how many of
/// its anchors are computed rather than written out.
struct Source {
    view: Option<&'static str>,
    file: &'static str,
    text: &'static str,
    computed: usize,
}

macro_rules! sources {
    ($( $file:literal => $view:expr, $computed:literal ; )*) => {
        vec![$(
            Source {
                view: $view,
                file: $file,
                text: include_str!(concat!("../src/rules/", $file)),
                computed: $computed,
            },
        )*]
    };
}

fn sources() -> Vec<Source> {
    sources! {
        "are.rs"       => Some("Are"), 0;
        "are_range.rs" => Some("Are"), 0;
        "dlg.rs"       => Some("Dlg"), 0;
        "dlg_range.rs" => Some("Dlg"), 0;
        "git.rs"       => Some("Git"), 1;
        "git_range.rs" => Some("Git"), 0;
        "ifo.rs"       => Some("Ifo"), 0;
        "ifo_range.rs" => Some("Ifo"), 0;
        "utc.rs"       => Some("Utc"), 0;
        "utc_range.rs" => Some("Utc"), 0;
        "utd.rs"       => Some("Utd"), 0;
        "utd_range.rs" => Some("Utd"), 0;
        "ute.rs"       => Some("Ute"), 0;
        "ute_range.rs" => Some("Ute"), 0;
        "uti.rs"       => Some("Uti"), 1;
        "uti_range.rs" => Some("Uti"), 0;
        "utm.rs"       => Some("Utm"), 0;
        "utm_range.rs" => Some("Utm"), 0;
        "utp.rs"       => Some("Utp"), 0;
        "utp_range.rs" => Some("Utp"), 0;
        "uts.rs"       => Some("Uts"), 0;
        "uts_range.rs" => Some("Uts"), 0;
        "utt.rs"       => Some("Utt"), 0;
        "utt_range.rs" => Some("Utt"), 0;
        "utw.rs"       => Some("Utw"), 0;
        // Helpers several views call, so an anchor here belongs to whichever
        // one is asking rather than to this file.
        "range.rs"     => None, 3;
    }
}

/// Whether `byte` could be part of an identifier or a field access, which is
/// what separates a call to `path` from the tail of `field_path` or `.at`.
fn joins_a_name(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'.'
}

/// Every anchor literal in `text`, and how many anchor calls it saw in all.
///
/// Stops at the file's test module. A literal a test wrote is not an address
/// the crate ships, and a placeholder like `"Field"` naming nothing is exactly
/// what a test is entitled to write.
fn scan(text: &str) -> (Vec<String>, usize) {
    let text = match text.find("\n#[cfg(test)]") {
        Some(at) => &text[..at],
        None => text,
    };
    let bytes = text.as_bytes();
    let mut literals = Vec::new();
    let mut calls = 0;

    for name in ["path(", "at("] {
        let mut from = 0;
        while let Some(offset) = text[from..].find(name) {
            let start = from + offset;
            from = start + name.len();
            if start > 0 && joins_a_name(bytes[start - 1]) {
                continue;
            }
            calls += 1;
            let after = start + name.len();
            if bytes.get(after) != Some(&b'"') {
                continue;
            }
            let Some(end) = text[after + 1..].find('"') else {
                continue;
            };
            literals.push(text[after + 1..after + 1 + end].to_owned());
        }
    }
    // Not deduplicated: the count has to line up with the calls, and two
    // rules anchoring on the same label is two calls.
    (literals, calls)
}

/// The route an anchor takes, with any index dropped.
///
/// Anchors come in both spellings: `at` is handed a route with its brackets
/// already empty, and `path` is handed an address that may carry an index. A
/// schema declares `ClassList[].Class` either way, so both arrive here as the
/// same question.
fn shape_of(anchor: &str) -> Option<FieldRoute> {
    if let Ok(route) = anchor.parse::<FieldRoute>() {
        return Some(route);
    }
    let path: GffPath = anchor.parse().ok()?;
    Some(FieldRoute::new(
        path.segments()
            .iter()
            .map(|segment| match segment {
                GffPathSegment::Field(label) => RouteStep::Field(*label),
                GffPathSegment::Index(_) => RouteStep::Element,
            })
            .collect(),
    ))
}

/// Whether `route` addresses something a view has.
///
/// Broader than [`FieldRoute::field_in`], deliberately. A finding can be about
/// a list element rather than a field of one — "the fourth creature is in
/// limbo" anchors on `Creature List[3]` — and a route ending at an element
/// names no field by design. So a trailing element is checked by asking
/// whether what it indexes is a list.
fn resolves_in(view: &str, route: &FieldRoute) -> bool {
    fn ok<T: HasSchema>(route: &FieldRoute) -> bool {
        if matches!(route.steps().last(), Some(RouteStep::Element)) {
            let holder = FieldRoute::new(route.steps()[..route.steps().len() - 1].to_vec());
            return holder.entries_in::<T>().is_ok_and(|entries| {
                entries
                    .iter()
                    .any(|entry| matches!(entry.shape, Shape::List { .. }))
            });
        }
        route.entries_in::<T>().is_ok()
    }
    match view {
        "Are" => ok::<Are>(route),
        "Dlg" => ok::<Dlg>(route),
        "Fac" => ok::<Fac>(route),
        "Git" => ok::<Git>(route),
        "Ifo" => ok::<Ifo>(route),
        "Utc" => ok::<Utc>(route),
        "Utd" => ok::<Utd>(route),
        "Ute" => ok::<Ute>(route),
        "Uti" => ok::<Uti>(route),
        "Utm" => ok::<Utm>(route),
        "Utp" => ok::<Utp>(route),
        "Uts" => ok::<Uts>(route),
        "Utt" => ok::<Utt>(route),
        "Utw" => ok::<Utw>(route),
        other => panic!("`{other}` is not a view"),
    }
}

/// Where a label this view declares actually sits, so a failure prints the
/// address the anchor was reaching for rather than only that it missed.
fn where_it_lives(view: &str, anchor: &str) -> Vec<String> {
    fn search<T: HasSchema>(leaf: &str) -> Vec<String> {
        routes_in::<T>()
            .into_iter()
            .filter(|(_, field)| field.label.as_str() == leaf)
            .map(|(route, _)| route.to_string())
            .collect()
    }
    let leaf = anchor.rsplit('.').next().unwrap_or(anchor);
    let leaf = leaf.split('[').next().unwrap_or(leaf);
    let found = match view {
        "Are" => search::<Are>(leaf),
        "Dlg" => search::<Dlg>(leaf),
        "Fac" => search::<Fac>(leaf),
        "Git" => search::<Git>(leaf),
        "Ifo" => search::<Ifo>(leaf),
        "Utc" => search::<Utc>(leaf),
        "Utd" => search::<Utd>(leaf),
        "Ute" => search::<Ute>(leaf),
        "Uti" => search::<Uti>(leaf),
        "Utm" => search::<Utm>(leaf),
        "Utp" => search::<Utp>(leaf),
        "Uts" => search::<Uts>(leaf),
        "Utt" => search::<Utt>(leaf),
        "Utw" => search::<Utw>(leaf),
        other => panic!("`{other}` is not a view"),
    };
    found
}

const EVERY_VIEW: [&str; 14] = [
    "Are", "Dlg", "Fac", "Git", "Ifo", "Utc", "Utd", "Ute", "Uti", "Utm", "Utp", "Uts", "Utt",
    "Utw",
];

#[test]
fn every_anchor_a_rule_writes_names_a_real_field() {
    let mut broken = Vec::new();
    let mut checked = 0;
    let mut shared = 0;

    for source in sources() {
        let (literals, calls) = scan(source.text);

        // The scan's own arrival check. A call it did not recognise would
        // otherwise cost coverage without costing a failure.
        assert_eq!(
            calls,
            literals.len() + source.computed,
            "{}: {calls} anchor call(s) but {} literal(s) and {} declared as computed. \
             Either a call is written in a shape the scan does not read, or a computed \
             anchor was added without declaring it.",
            source.file,
            literals.len(),
            source.computed
        );

        for anchor in literals {
            let Some(route) = shape_of(&anchor) else {
                broken.push(format!("{}: `{anchor}` is not an address", source.file));
                continue;
            };
            match source.view {
                Some(view) => {
                    checked += 1;
                    if !resolves_in(view, &route) {
                        let elsewhere = where_it_lives(view, &anchor);
                        let hint = if elsewhere.is_empty() {
                            format!("{view} declares no such label anywhere")
                        } else {
                            format!("{view} declares it at {}", elsewhere.join(", "))
                        };
                        broken.push(format!(
                            "{}: `{anchor}` does not address {view} -- {hint}",
                            source.file
                        ));
                    }
                }
                None => {
                    shared += 1;
                    if !EVERY_VIEW.iter().any(|view| resolves_in(view, &route)) {
                        broken.push(format!(
                            "{}: `{anchor}` is not a field of any view",
                            source.file
                        ));
                    }
                }
            }
        }
    }

    broken.sort();
    broken.dedup();
    assert!(broken.is_empty(), "{}", broken.join("\n"));
    assert!(
        checked > 100,
        "only {checked} anchors were attributed to a view, which is too few to \
         have read the rules"
    );
    assert!(shared > 0, "the shared helpers contributed no anchors");
}
