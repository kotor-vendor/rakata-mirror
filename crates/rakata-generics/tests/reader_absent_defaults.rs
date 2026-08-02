//! Every reader fallback must match the engine default its schema declares.
//!
//! A typed view's `from_gff` substitutes a value wherever a field is absent,
//! written as `unwrap_or(...)` at the read site. Nothing checked those against
//! what the engine actually does, and the first nine that were checked by hand
//! turned up two wrong.
//!
//! ## Why the round-trip guard cannot find these
//!
//! `round_trip_symmetry` reads a file, writes it back, and reads again. When
//! the reader substitutes `0.0` the writer emits `0.0` and the second read
//! returns `0.0`, so it passes. It is comparing a reader against a writer that
//! shares its constants, and both being wrong together looks identical to both
//! being right.
//!
//! This guard compares against
//! [`AbsentDefault`](rakata_formats::gff_schema::AbsentDefault), which is
//! populated from the audited format pages rather than from the reader. That
//! is the whole mechanism: an independent source is one that can disagree.
//!
//! ## How it builds the case
//!
//! Start from a file carrying every label the schema declares, drop exactly
//! one, and round-trip it. Whatever the writer emits under that label is what
//! the reader resolved for an absent field, so it can be compared to the
//! declared constant without needing to reach into the view's Rust fields.
//!
//! Reading the answer back out of the output rather than off the struct keeps
//! this working after the omit-at-default rule lands: a field missing from the
//! output means the writer omitted it because it equalled the default, which
//! is the passing case anyway.
//!
//! ## What it deliberately does not check
//!
//! [`AbsentDefault::NotAConstant`](rakata_formats::gff_schema::AbsentDefault::NotAConstant)
//! and the two unaudited variants yield no constant, so entries carrying them
//! are skipped
//! rather than failed. They mean opposite things and are skipped for different
//! reasons. `NotAConstant` is an audited answer this comparison cannot express:
//! `Uti::MaxCharges` reuses whatever `Charges` resolved to, `Utc`'s
//! `MovementRate` and `WalkRate` fall back to each other's label, and an absent
//! `Utc::SkillList` leaves eight ranks at eight zeroes. Those want per-field
//! tests with the siblings set, not a sweep. `Unanswered` records a page read
//! and found silent, and `Unexamined` a page not yet read; skipping both is
//! what lets the audited entries mean something.
//!
//! `required` entries are skipped too. Absence there aborts the containing
//! structure rather than producing a default, which is a different outcome and
//! already has its own rule.
//!
//! ## The floor, and why one assertion was not enough
//!
//! Skipping is how this guard would silently become useless: with nothing
//! populated it iterates zero fields and reports success, which is the failure
//! mode already recorded five times over in `contributing.md`.
//!
//! The obvious guard against that is "everything found was reached", and it is
//! asserted here, but on its own it is vacuous. A view with no audited entries
//! satisfies `0 == 0` and passes as loudly as one that checked forty. Ten of
//! the fourteen views are in exactly that state right now, so the assertion
//! that looks like a floor would have been reporting success for ten views it
//! had never examined.
//!
//! ## The other thing this measures
//!
//! Round-tripping a fully populated file also answers a question no other
//! guard asks: which schema paths does the view have nowhere to put? That
//! belongs here because this is already the only place holding a file with
//! every declared label in it, and because the absent-field audit needs the
//! answer. An engine default on a path the view drops is unreachable rather
//! than wrong, and counting it among the fallbacks that matter overstates what
//! is left to trace.
//!
//! The answer is declared in
//! [`coverage::NOT_CARRIED`](rakata_generics::coverage::NOT_CARRIED) and
//! checked here in both directions, so the corpus survey can read one list
//! rather than grow a second opinion.
//!
//! So the real floor is [`POPULATED`], a per-view record of how many audited
//! entries exist today. It fails when a count drops, which is what catches an
//! entry quietly reverting to `Unverified` or a schema edit dropping one. It
//! cannot catch a view that has never been populated, because there is nothing
//! there to arrive at; what it can do is name that view as a zero rather than
//! let it hide among the passes.

use rakata_formats::gff_schema::{
    walk, AbsentDefault, DefaultValue, FieldLife, FieldSchema, GffSchema, GffType, SchemaEntry,
};
use rakata_formats::{Gff, GffStruct, GffValue};
use rakata_generics::coverage;
use rakata_generics::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

mod support;
use support::populated_variants;

/// What each view's absent-default audit covers today, at every depth.
///
/// The guard's real floor. A view is allowed to gain entries without touching
/// this table, since the point is catching loss rather than policing growth,
/// but it may not lose them silently.
///
/// Two numbers because they catch different regressions. `comparable` is what
/// this guard can actually compare a reader against, so it falls when a valued
/// entry is downgraded. `examined` counts everything that is not
/// `Unexamined`, so it also falls when an `Unanswered` or `NotAConstant` entry
/// reverts. Without the second, a page pass that concluded "no answer here"
/// could be silently undone and nothing would notice, because it never
/// contributed a value in the first place.
///
/// A number here only ever goes down deliberately, and so far only once: the
/// four transition fields on each of `Utd` and `Utt` were reclassified dead,
/// and a dead field carries no absent-value because nothing downstream can
/// observe one. That is the ruling being applied rather than coverage being
/// lost, which is the distinction this table exists to force somebody to make
/// out loud.
///
/// The zeros are the honest state of the audit rather than a coverage claim:
/// those views are still entirely `Unexamined`, so the guard passes on them by
/// having nothing to check. Reading the pages is what turns a zero into
/// coverage.
struct Coverage {
    view: &'static str,
    /// Entries whose absent-value is a literal this guard can compare.
    comparable: usize,
    /// Entries somebody has looked at: everything but `Unexamined`.
    examined: usize,
}

const POPULATED: &[Coverage] = &[
    Coverage {
        view: "Are",
        comparable: 120,
        examined: 174,
    },
    Coverage {
        view: "Dlg",
        comparable: 62,
        examined: 62,
    },
    Coverage {
        view: "Fac",
        comparable: 5,
        examined: 7,
    },
    Coverage {
        view: "Git",
        comparable: 204,
        examined: 293,
    },
    Coverage {
        view: "Ifo",
        comparable: 51,
        examined: 59,
    },
    Coverage {
        view: "Utc",
        comparable: 81,
        examined: 115,
    },
    Coverage {
        view: "Utd",
        comparable: 48,
        examined: 51,
    },
    Coverage {
        view: "Ute",
        comparable: 30,
        examined: 40,
    },
    Coverage {
        view: "Uti",
        comparable: 20,
        examined: 36,
    },
    Coverage {
        view: "Utm",
        comparable: 8,
        examined: 13,
    },
    Coverage {
        view: "Utp",
        comparable: 60,
        examined: 71,
    },
    Coverage {
        view: "Uts",
        comparable: 22,
        examined: 22,
    },
    Coverage {
        view: "Utt",
        comparable: 26,
        examined: 34,
    },
    Coverage {
        view: "Utw",
        comparable: 8,
        examined: 12,
    },
];

/// One reader fallback that disagreed with its schema.
struct Mismatch {
    path: String,
    declared: String,
    produced: String,
}

/// Every schema entry, at any depth, whose absent-value is a known constant.
///
/// `NotAConstant` and `Undefined` are audited but excluded: there is no
/// literal to compare a reader against, so counting them would inflate the
/// floor with entries this guard cannot check.
fn audited(schema: &'static [FieldSchema]) -> Vec<SchemaEntry> {
    walk(schema)
        .into_iter()
        .filter(|e| !e.field.required && e.field.absent.value().is_some())
        .collect()
}

/// Removes the leaf named by `path` everywhere it occurs.
///
/// Descends struct fields and every element of a list, so a nested leaf is
/// gone from all siblings rather than just the first. Leaving one behind would
/// let the reader pick that element up and report a value for an entry the
/// probe believed it had emptied.
fn without(root: &GffStruct, path: &[&str]) -> GffStruct {
    let mut stripped = root.clone();
    strip(&mut stripped, path);
    stripped
}

fn strip(structure: &mut GffStruct, path: &[&str]) {
    let Some((leaf, containers)) = path.split_last() else {
        return;
    };
    if containers.is_empty() {
        structure.fields.retain(|f| f.label != *leaf);
        return;
    }
    for field in &mut structure.fields {
        if field.label != containers[0] {
            continue;
        }
        match &mut field.value {
            GffValue::Struct(inner) => strip(inner, &path[1..]),
            GffValue::List(items) => {
                for item in items {
                    strip(item, &path[1..]);
                }
            }
            _ => {}
        }
    }
}

/// Reads the leaf named by `path`, taking a list's first element.
fn value_at(structure: &GffStruct, path: &[&str]) -> Option<GffValue> {
    let (leaf, containers) = path.split_last()?;
    if containers.is_empty() {
        return structure
            .fields
            .iter()
            .find(|f| f.label == *leaf)
            .map(|f| f.value.clone());
    }
    let field = structure.fields.iter().find(|f| f.label == containers[0])?;
    match &field.value {
        GffValue::Struct(inner) => value_at(inner, &path[1..]),
        GffValue::List(items) => value_at(items.first()?, &path[1..]),
        _ => None,
    }
}

/// Drops one label, round-trips, and reports what the reader resolved.
///
/// `None` when the writer does not emit the label at all. That is a gap in the
/// view rather than a wrong constant, and `schema_covers_writer` owns the
/// converse direction, so it is counted as unchecked rather than failed.
fn resolved_without(
    baseline: &Gff,
    view_read: &dyn Fn(&Gff) -> Option<Gff>,
    path: &[&str],
) -> Option<GffValue> {
    let mut probe = baseline.clone();
    probe.root = without(&baseline.root, path);
    let written = view_read(&probe)?;
    value_at(&written.root, path)
}

/// Schema paths this branch's round trip carried through.
///
/// Measured on the populated file as handed over, no label removed. Removing
/// one first answers a different question: an absent optional container makes
/// the reader yield nothing and the writer emit nothing, which is the `Option`
/// working rather than a path the view has no slot for.
fn carried_paths(
    schema: &'static [FieldSchema],
    baseline: &Gff,
    read: &dyn Fn(&Gff) -> Option<Gff>,
) -> Vec<Vec<&'static str>> {
    let Some(written) = read(baseline) else {
        return Vec::new();
    };
    walk(schema)
        .into_iter()
        .map(|entry| entry.path)
        .filter(|path| find_at_path(&written.root, path).is_some())
        .collect()
}

/// Fails when the views' modelling gap has moved in either direction.
///
/// `carried` is the union across a view's dispatch branches, so a blueprint
/// field that only the non-template reading of `Git` carries still counts.
fn assert_not_carried_table_is_current(
    view: &str,
    schema: &'static [FieldSchema],
    carried: &[Vec<&str>],
) {
    let listed: Vec<String> = coverage::NOT_CARRIED
        .iter()
        .filter(|row| row.view == view)
        .map(|row| row.path.join("."))
        .collect();
    let missing: Vec<String> = walk(schema)
        .into_iter()
        .filter(|entry| !carried.iter().any(|path| path == &entry.path))
        .map(|entry| entry.path_string())
        .collect();

    let unlisted: Vec<&String> = missing.iter().filter(|p| !listed.contains(p)).collect();
    let stale: Vec<&String> = listed.iter().filter(|p| !missing.contains(p)).collect();

    assert!(
        unlisted.is_empty(),
        "{view}: {} schema path(s) the view no longer carries and coverage::NOT_CARRIED \
         does not list. A field dropped from a typed view is invisible from either \
         side on its own:\n  {}",
        unlisted.len(),
        unlisted
            .iter()
            .map(|p| p.as_str())
            .collect::<Vec<_>>()
            .join("\n  ")
    );
    assert!(
        stale.is_empty(),
        "{view}: {} path(s) listed in coverage::NOT_CARRIED that the view now carries. \
         Leaving the row behind after closing a gap shrinks what the absent-field audit \
         believes it reaches:\n  {}",
        stale.len(),
        stale
            .iter()
            .map(|p| p.as_str())
            .collect::<Vec<_>>()
            .join("\n  ")
    );
}

/// Checks every audited entry on one view.
fn check(
    view: &str,
    schema: &'static [FieldSchema],
    baseline: &Gff,
    read: &dyn Fn(&Gff) -> Option<Gff>,
    branch: &str,
) {
    assert_valued_entries_cite_a_page(view, schema);
    assert_declared_types_agree(view, schema);
    assert_dead_fields_carry_no_value(view, schema);
    let entries = audited(schema);
    let mut mismatches = Vec::new();
    let mut compared = 0usize;
    let mut unwritten: Vec<String> = Vec::new();

    for entry in &entries {
        let declared = entry
            .field
            .absent
            .value()
            .expect("audited() kept only entries whose absent-value is a constant");
        match resolved_without(baseline, read, &entry.path) {
            // Absent from the output: the writer omitted it, which under the
            // omit-at-default rule means the reader produced the default.
            None if omits_at_default(view, &entry.path) => compared += 1,
            None => unwritten.push(entry.path_string()),
            Some(produced) => {
                compared += 1;
                if !declared.matches(&produced) {
                    mismatches.push(Mismatch {
                        path: format!("{view}.{}", entry.path_string()),
                        declared: format!("{declared:?}"),
                        produced: format!("{produced:?}"),
                    });
                }
            }
        }
    }

    // Both halves of the floor, before the mismatch report, so a guard that
    // stopped reaching its subject fails as a coverage problem rather than
    // passing as a clean run.
    let coverage = POPULATED
        .iter()
        .find(|row| row.view == view)
        .expect("every view under test has a row in POPULATED");
    assert!(
        entries.len() >= coverage.comparable,
        "{view} {branch}: {} comparable absent-defaults, down from {}. An entry \
         reverting to an unaudited state silently shrinks what this guard covers.",
        entries.len(),
        coverage.comparable
    );
    // The second half catches what the first cannot: an `Unanswered` or
    // `NotAConstant` entry reverting to `Unexamined` costs a page pass and
    // never showed up as a value, so nothing above would notice.
    let examined = walk(schema)
        .into_iter()
        .filter(|e| !matches!(e.field.absent, AbsentDefault::Unexamined))
        .count();
    assert!(
        examined >= coverage.examined,
        "{view} {branch}: {examined} examined absent-defaults, down from {}. Somebody \
         read a page to establish each of these.",
        coverage.examined
    );
    assert_eq!(
        compared + unwritten.len(),
        entries.len(),
        "{view}: {} audited entries, only {} reached. A guard that stops \
         arriving reports success for the wrong reason.",
        entries.len(),
        compared + unwritten.len()
    );

    assert!(
        mismatches.is_empty(),
        "{view}: {} reader fallback(s) disagree with the engine default the \
         schema declares:\n{}",
        mismatches.len(),
        mismatches
            .iter()
            .map(|m| format!(
                "  {}\n     docs say {}\n     reader gives {}",
                m.path, m.declared, m.produced
            ))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// Every entry that claims to know something has to say where it learned it.
///
/// The axis is only worth more than the reader because it comes from an
/// independent source. An uncited entry is indistinguishable from someone
/// having copied the `unwrap_or` into the schema, and once one of those lands
/// the guard is checking the reader against itself for that field.
///
/// `Unexamined` is exempt, having nothing to cite. That is the whole content
/// of the variant.
fn assert_valued_entries_cite_a_page(view: &str, schema: &'static [FieldSchema]) {
    let uncited: Vec<String> = walk(schema)
        .into_iter()
        .filter(|e| !matches!(e.field.absent, AbsentDefault::Unexamined))
        .filter(|e| {
            e.field
                .absent
                .citation()
                .is_none_or(|doc| !doc.contains(".md"))
        })
        .map(|e| format!("  {view}.{}", e.path_string()))
        .collect();

    assert!(
        uncited.is_empty(),
        "{view}: {} audited entr(y/ies) with no page cited, which makes them \
         indistinguishable from a copy of the reader:\n{}",
        uncited.len(),
        uncited.join("\n")
    );
}

/// A dead field carries no absent-value.
///
/// The axis answers what a consumer sees when a field is missing, and for a
/// field the engine reads and then discards there is nothing to see: the
/// read's own result is an intermediate the projection never exposes. So the
/// two questions are ordered rather than independent, and `life` decides
/// whether the second one is asked at all.
///
/// It is also what keeps the omit rule honest. Omission keys on an audited
/// constant, so a dead field carrying one looks omittable, and omitting a
/// dead label would drop it from files that legitimately carry it. Barring
/// the combination outright is cheaper than remembering the interaction at
/// every call site.
///
/// This held at zero by accident before it held by rule. Eight fields were
/// reclassified dead while their values stayed, which is exactly the state
/// this now rejects.
fn assert_dead_fields_carry_no_value(view: &str, schema: &'static [FieldSchema]) {
    let valued: Vec<String> = walk(schema)
        .into_iter()
        .filter(|e| !matches!(e.field.life, FieldLife::Live))
        .filter(|e| e.field.absent.value().is_some())
        .map(|e| format!("  {view}.{}", e.path_string()))
        .collect();

    assert!(
        valued.is_empty(),
        "{view}: {} dead field(s) carrying an audited absent-value. A field the \
         engine discards has no observable absent-value, and one that declares a \
         constant reads as omittable:\n{}",
        valued.len(),
        valued.join("\n")
    );
}

/// A declared default has to be a value of the type the entry declares.
///
/// Its own check because a width mismatch is not a finding about the reader.
/// A `UInt16(0)` default on an `Int16` field never matches anything, so it
/// reports as a fallback disagreement on every run and reads exactly like a
/// real one. Three went in that way while populating and cost a triage pass
/// each.
fn assert_declared_types_agree(view: &str, schema: &'static [FieldSchema]) {
    let wrong: Vec<String> = walk(schema)
        .into_iter()
        .filter_map(|e| {
            let entry = e.field;
            let declared = entry.absent.value()?;
            // A resref default carries the same literal a string one does, and
            // `matches` accepts either, so `Text` answers for both.
            let compatible = declared.gff_type() == entry.expected_type
                || (matches!(declared, DefaultValue::Text(_))
                    && entry.expected_type == GffType::ResRef);
            (!compatible).then(|| {
                format!(
                    "  {view}.{}: field is {}, default is {}",
                    e.path_string(),
                    entry.expected_type.name(),
                    declared.gff_type().name()
                )
            })
        })
        .collect();

    assert!(
        wrong.is_empty(),
        "{view}: {} declared default(s) are the wrong type for their field, \
         which would report as a reader mismatch forever:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Whether a missing label in the output is the omit rule working.
///
/// This was a hardcoded `false` with a note saying it existed so that landing
/// the omit rule would not silently turn passing entries into unchecked ones.
/// The omit rule has landed, and pointing it at the same list the writers use
/// is what that note was waiting for: without it, forty-six entries would drop
/// out of the compared set the moment omission started working, and the guard
/// would report a smaller success.
///
/// Root-level only, matching the list. A nested path is never omitted, so an
/// absent one is still a gap in the view.
fn omits_at_default(view: &str, path: &[&str]) -> bool {
    matches!(path, [label] if coverage::omits_at_default(view, label))
}

/// A view's `Default` must agree with the constructed values its schema records.
///
/// `Uts::default()` built an inactive, silent, non-positional sound at zero
/// distance: the same wrong values the reader was substituting, arrived at
/// independently. Fixing the reader alone would have left `Uts::new()`
/// producing a sound the engine would never construct.
///
/// Only the [`AbsentDefault::Constructed`] subset applies.
/// [`AbsentDefault::Stamped`] records the literal a loader writes over the
/// object, which says nothing about what a freshly constructed one holds, and
/// asserting it here would demand `Default` match a value the constructor
/// never had.
///
/// No floor of its own: the sibling guard's `POPULATED` table already fails
/// when audited entries are lost, and a second copy of that assertion would
/// only mean two places to update.
/// The value at a dotted schema path in a written tree, descending structs and
/// taking a list's first element.
///
/// `None` where the path is not written, which a projection is entitled to do.
fn find_at_path<'a>(structure: &'a GffStruct, path: &[&str]) -> Option<&'a GffValue> {
    let (label, rest) = path.split_first()?;
    let value = &structure.fields.iter().find(|f| f.label == *label)?.value;
    if rest.is_empty() {
        return Some(value);
    }
    match value {
        GffValue::Struct(inner) => find_at_path(inner, rest),
        GffValue::List(elements) => find_at_path(elements.first()?, rest),
        _ => None,
    }
}

fn assert_default_matches_constructed(
    view: &str,
    schema: &'static [FieldSchema],
    written: &GffStruct,
) {
    let mut wrong = Vec::new();
    // Walked rather than iterated. Reading the slice directly reaches the top
    // level only, the same opt-out-of-descent shape that defeated three
    // earlier guards.
    //
    // Descending is necessary and not sufficient: a path under an `Option`
    // container that defaults to `None` is never written, so it is skipped
    // here however deep the walk goes. `GitAreaProperties` is that case and
    // carries its own test beside its `Default`.
    for entry in walk(schema) {
        let AbsentDefault::Constructed(declared, _) = entry.field.absent else {
            continue;
        };
        let Some(field) = find_at_path(written, &entry.path) else {
            continue;
        };
        if !declared.matches(field) {
            wrong.push(format!(
                "  {view}.{}\n     constructor holds {declared:?}\n     Default gives {field:?}",
                entry.path_string()
            ));
        }
    }

    assert!(
        wrong.is_empty(),
        "{view}: {} field(s) where Default disagrees with the value the engine's \
         own constructor holds:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

macro_rules! constructed {
    ($name:ident, $view:ty) => {
        #[test]
        fn $name() {
            let written = <$view>::default().to_gff();
            assert_default_matches_constructed(stringify!($view), <$view>::schema(), &written.root);
        }
    };
}

constructed!(are_default_matches_the_constructor, Are);
constructed!(dlg_default_matches_the_constructor, Dlg);
constructed!(fac_default_matches_the_constructor, Fac);
constructed!(git_default_matches_the_constructor, Git);
constructed!(ifo_default_matches_the_constructor, Ifo);
constructed!(utc_default_matches_the_constructor, Utc);
constructed!(utd_default_matches_the_constructor, Utd);
constructed!(ute_default_matches_the_constructor, Ute);
constructed!(uti_default_matches_the_constructor, Uti);
constructed!(utm_default_matches_the_constructor, Utm);
constructed!(utp_default_matches_the_constructor, Utp);
constructed!(uts_default_matches_the_constructor, Uts);
constructed!(utt_default_matches_the_constructor, Utt);
constructed!(utw_default_matches_the_constructor, Utw);

macro_rules! defaults {
    ($name:ident, $view:ty) => {
        #[test]
        fn $name() {
            // Every branch, because a saved-form fallback is unreachable
            // from a baseline that read as static placements.
            let mut carried: Vec<Vec<&str>> = Vec::new();
            for (branch, baseline) in populated_variants::<$view>() {
                let read = |gff: &Gff| <$view>::from_gff(gff).ok().map(|v| v.to_gff());
                check(
                    stringify!($view),
                    <$view>::schema(),
                    &baseline,
                    &read,
                    &branch,
                );
                carried.extend(carried_paths(<$view>::schema(), &baseline, &read));
            }
            // Unioned over the branches rather than checked inside `check`,
            // since a path only one reading carries is still one the view
            // models.
            assert_not_carried_table_is_current(stringify!($view), <$view>::schema(), &carried);
        }
    };
}

defaults!(are_reader_matches_documented_defaults, Are);
defaults!(dlg_reader_matches_documented_defaults, Dlg);
defaults!(fac_reader_matches_documented_defaults, Fac);
defaults!(git_reader_matches_documented_defaults, Git);
defaults!(ifo_reader_matches_documented_defaults, Ifo);
defaults!(utc_reader_matches_documented_defaults, Utc);
defaults!(utd_reader_matches_documented_defaults, Utd);
defaults!(ute_reader_matches_documented_defaults, Ute);
defaults!(uti_reader_matches_documented_defaults, Uti);
defaults!(utm_reader_matches_documented_defaults, Utm);
defaults!(utp_reader_matches_documented_defaults, Utp);
defaults!(uts_reader_matches_documented_defaults, Uts);
defaults!(utt_reader_matches_documented_defaults, Utt);
defaults!(utw_reader_matches_documented_defaults, Utw);
