//! Comparing a GFF tree against the one it was derived from.
//!
//! A typed view reads a GFF, models some of it, and writes it back. Two
//! questions decide whether that was faithful, and neither can be answered by
//! looking at the view alone:
//!
//! - Did every field it rewrote keep the value the original had?
//! - Did it write a label the original never had?
//!
//! Both are pure tree work: which labels are present, and whether the values
//! under them match. Nothing here knows what a module or a creature is, which
//! is why it sits in this crate rather than above it.
//!
//! Both the test suite and `vanilla-inspector` use these. That is the point:
//! if the tool and the tests grew separate implementations, the tool's verdict
//! would quietly stop meaning what the tests' verdict means, which is the same
//! parallel-definition drift that has produced real defects here before.
//!
//! ## What this does not decide
//!
//! Whether a difference is a defect. A view is a projection and is entitled to
//! drop fields, and a label written but absent from every file may be a field
//! the engine omits at its default rather than a wrong label. The caller
//! supplies that judgement; this module supplies the observation.

use std::collections::{BTreeMap, BTreeSet};

use crate::gff::{GffStruct, GffValue};
use crate::gff_schema::{gff_value_type, GffType};

/// One field whose value changed between the original and the rewrite.
#[derive(Debug, Clone, PartialEq)]
pub struct ValueDifference {
    /// Label the difference was found under. Nested fields report the label
    /// alone rather than a path, since GFF labels are the unit a reader looks
    /// a field up by.
    pub label: String,
    /// Value the original carried.
    pub before: GffValue,
    /// Value the rewrite carried.
    pub after: GffValue,
}

/// Reports every field the rewrite changed the value of.
///
/// Walks the rewritten tree and compares each field against the original's
/// field of the same label, recursing into nested structs. A label the
/// original does not carry is skipped here; that case is what [`LabelCensus`]
/// exists for.
///
/// Lists are skipped entirely. Element order in a rewrite is the view's, not
/// the file's, so a positional comparison reports differences that are not
/// defects. A caller that models a list's contents compares them directly.
pub fn value_differences(original: &GffStruct, rewritten: &GffStruct) -> Vec<ValueDifference> {
    let mut out = Vec::new();
    collect_differences(original, rewritten, &mut out);
    out
}

fn collect_differences(
    original: &GffStruct,
    rewritten: &GffStruct,
    out: &mut Vec<ValueDifference>,
) {
    for field in &rewritten.fields {
        let Some(before) = original.field(field.label.as_str()) else {
            continue;
        };
        match (before, &field.value) {
            (GffValue::List(_), _) | (_, GffValue::List(_)) => {}
            (GffValue::Struct(before_inner), GffValue::Struct(after_inner)) => {
                collect_differences(before_inner, after_inner, out);
            }
            _ if *before != field.value => out.push(ValueDifference {
                label: field.label.as_str().to_string(),
                before: before.clone(),
                after: field.value.clone(),
            }),
            _ => {}
        }
    }
}

/// Collects every label in a struct tree, nested structs and lists included.
fn collect_labels(structure: &GffStruct, out: &mut BTreeSet<String>) {
    for field in &structure.fields {
        out.insert(field.label.as_str().to_string());
        match &field.value {
            GffValue::Struct(inner) => collect_labels(inner, out),
            GffValue::List(elements) => {
                for element in elements {
                    collect_labels(element, out);
                }
            }
            _ => {}
        }
    }
}

/// Collects every label in a struct tree alongside the types it was seen
/// carrying. A label may hold different types in different files, so this
/// accumulates a set rather than overwriting.
fn collect_typed_labels(structure: &GffStruct, out: &mut BTreeMap<String, BTreeSet<GffType>>) {
    for field in &structure.fields {
        out.entry(field.label.as_str().to_string())
            .or_default()
            .insert(gff_value_type(&field.value));
        match &field.value {
            GffValue::Struct(inner) => collect_typed_labels(inner, out),
            GffValue::List(elements) => {
                for element in elements {
                    collect_typed_labels(element, out);
                }
            }
            _ => {}
        }
    }
}

/// Folds one file's labels into the running observation, counting each label
/// once per file rather than once per occurrence.
fn merge_observation(
    into: &mut BTreeMap<String, LabelObservation>,
    from: BTreeMap<String, BTreeSet<GffType>>,
) {
    for (label, types) in from {
        let entry = into.entry(label).or_default();
        entry.types.extend(types);
        entry.files += 1;
    }
}

/// Which labels a view writes that no file was seen to contain, accumulated
/// over a corpus.
///
/// [`value_differences`] cannot see a label the original lacks: it walks the
/// rewrite and skips anything the original has no field for. That means a
/// label renamed on both the read and the write side passes it unremarked,
/// which is the self-consistent case a faithfulness check exists to catch.
/// Comparing what gets written against everything the corpus was ever seen to
/// contain is what closes that.
///
/// This has to accumulate across files rather than judge one at a time,
/// because any single file may legitimately omit a field another carries.
#[derive(Debug, Clone, Default)]
pub struct LabelCensus {
    written: BTreeSet<String>,
    seen: BTreeMap<String, LabelObservation>,
    files: usize,
}

/// What a corpus was seen to carry under one label.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LabelObservation {
    /// Types the label was seen holding. A label may hold different types in
    /// different files, so this is a set rather than one value.
    pub types: BTreeSet<GffType>,
    /// How many files carried the label.
    ///
    /// This is what turns a label list into a priority order. A label in
    /// every file and a label in one are very different propositions, and
    /// without the count they read identically.
    pub files: usize,
}

/// Whether a corpus can decide the invented-label question at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InventedLabels {
    /// The corpus held no files, so everything a view writes is trivially
    /// "absent from the corpus" and the question is meaningless.
    ///
    /// This is derived from the corpus rather than configured, so it stops
    /// being reported the moment a corpus with files is handed in, and it
    /// cannot go stale the way a caller-set flag would.
    Undecidable,
    /// Labels written that no file in the corpus contained.
    ///
    /// Not a defect list. A view may write a field the engine omits when it
    /// holds its default, and it may write a field belonging to a form the
    /// corpus does not include. Judging those is the caller's.
    Labels(Vec<String>),
}

impl LabelCensus {
    /// Creates an empty census.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records one file's original tree and the tree a view rewrote from it.
    pub fn observe(&mut self, original: &GffStruct, rewritten: &GffStruct) {
        let mut in_this_file = BTreeMap::new();
        collect_typed_labels(original, &mut in_this_file);
        merge_observation(&mut self.seen, in_this_file);
        collect_labels(rewritten, &mut self.written);
        self.files += 1;
    }

    /// Number of files observed.
    pub fn files(&self) -> usize {
        self.files
    }

    /// Labels written that the corpus never contained, or
    /// [`InventedLabels::Undecidable`] when there was nothing to compare
    /// against.
    pub fn invented(&self) -> InventedLabels {
        if self.files == 0 {
            return InventedLabels::Undecidable;
        }
        InventedLabels::Labels(
            self.written
                .iter()
                .filter(|label| !self.seen.contains_key(*label))
                .cloned()
                .collect(),
        )
    }

    /// Labels the corpus contained that the view never writes, each with what
    /// was observed under it.
    ///
    /// Dropping a field is what a projection does, so this is a starting
    /// point for deciding what is worth modelling rather than a defect list.
    /// The types come along because they are what makes the follow-on
    /// modelling cheap: a label alone still needs looking up.
    pub fn unmodelled(&self) -> Vec<(&str, &LabelObservation)> {
        self.seen
            .iter()
            .filter(|(label, _)| !self.written.contains(*label))
            .map(|(label, observation)| (label.as_str(), observation))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scalar(label: &str, value: u8) -> GffStruct {
        let mut s = GffStruct::new(0);
        s.push_field(label, GffValue::UInt8(value));
        s
    }

    #[test]
    fn a_changed_value_is_reported_under_its_label() {
        let differences = value_differences(&scalar("Tag", 1), &scalar("Tag", 2));

        assert_eq!(differences.len(), 1);
        assert_eq!(differences[0].label, "Tag");
        assert_eq!(differences[0].before, GffValue::UInt8(1));
        assert_eq!(differences[0].after, GffValue::UInt8(2));
    }

    #[test]
    fn an_unchanged_value_is_not_reported() {
        assert!(value_differences(&scalar("Tag", 1), &scalar("Tag", 1)).is_empty());
    }

    #[test]
    fn a_label_the_original_lacks_is_left_to_the_census() {
        // This is the blind spot that makes LabelCensus necessary: comparing
        // values alone cannot see a label that was invented.
        assert!(value_differences(&scalar("Tag", 1), &scalar("Taag", 1)).is_empty());
    }

    #[test]
    fn nested_struct_fields_are_compared() {
        let nest = |value| {
            let mut root = GffStruct::new(0);
            root.push_field("Inner", GffValue::Struct(Box::new(scalar("Deep", value))));
            root
        };

        let differences = value_differences(&nest(1), &nest(2));

        assert_eq!(differences.len(), 1);
        assert_eq!(differences[0].label, "Deep");
    }

    #[test]
    fn lists_are_skipped_because_their_order_is_the_writers() {
        let list = |value| {
            let mut root = GffStruct::new(0);
            root.push_field("Items", GffValue::List(vec![scalar("Id", value)]));
            root
        };

        assert!(value_differences(&list(1), &list(2)).is_empty());
    }

    #[test]
    fn labels_reach_into_lists_and_structs() {
        let mut root = GffStruct::new(0);
        root.push_field("Items", GffValue::List(vec![scalar("Id", 1)]));
        root.push_field("Inner", GffValue::Struct(Box::new(scalar("Deep", 1))));

        let mut census = LabelCensus::new();
        census.observe(&root, &GffStruct::new(0));

        let found: Vec<&str> = census.unmodelled().into_iter().map(|(l, _)| l).collect();
        for label in ["Items", "Id", "Inner", "Deep"] {
            assert!(found.contains(&label), "{label} should be collected");
        }
    }

    #[test]
    fn an_invented_label_is_reported_once_a_corpus_exists() {
        let mut census = LabelCensus::new();
        census.observe(&scalar("Tag", 1), &scalar("Taag", 1));

        assert_eq!(census.files(), 1);
        assert_eq!(
            census.invented(),
            InventedLabels::Labels(vec!["Taag".to_string()])
        );
        let unmodelled = census.unmodelled();
        assert_eq!(unmodelled.len(), 1);
        assert_eq!(unmodelled[0].0, "Tag");
        assert!(unmodelled[0].1.types.contains(&GffType::UInt8));
        assert_eq!(unmodelled[0].1.files, 1);
    }

    #[test]
    fn an_empty_corpus_cannot_decide_the_question() {
        // Everything a view writes is trivially absent from no files at all,
        // so the answer is "cannot say" rather than "all of them".
        assert_eq!(LabelCensus::new().invented(), InventedLabels::Undecidable);
    }

    #[test]
    fn a_label_present_in_any_file_is_not_invented() {
        // One file omitting a field another carries must not condemn it,
        // which is why the census accumulates rather than judging per file.
        let mut census = LabelCensus::new();
        census.observe(&GffStruct::new(0), &scalar("Tag", 1));
        census.observe(&scalar("Tag", 1), &scalar("Tag", 1));

        assert_eq!(census.invented(), InventedLabels::Labels(Vec::new()));
    }
}

#[cfg(test)]
mod prevalence_tests {
    use super::*;

    #[test]
    fn an_unmodelled_label_carries_how_many_files_had_it() {
        // A label in one file of a thousand and a label in all thousand read
        // identically without the count, and they are not the same finding.
        let mut census = LabelCensus::new();
        let mut common = GffStruct::new(0);
        common.push_field("Everywhere", GffValue::UInt8(1));
        let mut rare = GffStruct::new(0);
        rare.push_field("Everywhere", GffValue::UInt8(1));
        rare.push_field("Once", GffValue::UInt8(1));

        census.observe(&common, &GffStruct::new(0));
        census.observe(&common, &GffStruct::new(0));
        census.observe(&rare, &GffStruct::new(0));

        let counts: BTreeMap<&str, usize> = census
            .unmodelled()
            .into_iter()
            .map(|(label, observation)| (label, observation.files))
            .collect();

        assert_eq!(counts.get("Everywhere"), Some(&3));
        assert_eq!(counts.get("Once"), Some(&1));
    }
}
