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
use rakata_core::StrRef;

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
fn collect_typed_labels(
    structure: &GffStruct,
    out: &mut BTreeMap<String, (BTreeSet<GffType>, bool)>,
) {
    for field in &structure.fields {
        let entry = out.entry(field.label.as_str().to_string()).or_default();
        entry.0.insert(gff_value_type(&field.value));
        entry.1 |= is_informative(&field.value);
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
    from: BTreeMap<String, (BTreeSet<GffType>, bool)>,
) {
    for (label, (types, informative)) in from {
        let entry = into.entry(label).or_default();
        entry.types.extend(types);
        entry.files += 1;
        if informative {
            entry.files_with_value += 1;
        }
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
    /// How many files carried the label holding something other than its
    /// zero value.
    ///
    /// Prevalence alone misranks: a label present in every file and empty in
    /// all of them carries no information, while a label in a handful of
    /// files holding real values does. Ranking needs both.
    ///
    /// # This orders work; it does not decide what to model
    ///
    /// Neither this count nor the file count predicts whether a field is
    /// worth modelling, and both have now been wrong in both directions:
    ///
    /// - A `.utc` `TemplateList` is in nearly every creature and empty in all
    ///   of them. High prevalence, no value, and no runtime consumer.
    /// - A swoop-track `.are`'s rate-of-fire fields sit at their defaults in
    ///   every file that has them. No value, and read by real code.
    /// - `module.ifo`'s `Mod_VO_ID` carries a string in most modules. High
    ///   value, and the label does not exist in the executable at all.
    ///
    /// Only what the loader does with a field settles it. These counts are
    /// for deciding what to look at first.
    pub files_with_value: usize,
}

/// Whether a value carries anything beyond the type's zero.
///
/// Deliberately shallow. This is a triage signal for deciding which labels
/// are worth investigating, not a claim about what the engine treats as
/// meaningful: a field's real default may be something other than zero, and
/// only an audit of the loader can say.
fn is_informative(value: &GffValue) -> bool {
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
        GffValue::StrRef(v) => *v != StrRef::invalid(),
    }
}

/// A family of labels that differ only by letter case.
///
/// GFF label lookup is case-sensitive, so a view reading one spelling sees
/// nothing in a file that uses another. Vanilla does ship such families, and
/// the crate already carries a hand-written tolerant read for one of them, so
/// the question is how many more there are rather than whether any exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseVariantGroup {
    /// Each spelling found in the corpus, with what was seen under it.
    pub spellings: Vec<(String, LabelObservation)>,
    /// The spellings the view writes. A family where this holds fewer than
    /// every spelling is one the view reads in only some of its forms.
    pub written: BTreeSet<String>,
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

    /// Families of labels in the corpus differing only by letter case.
    ///
    /// Returns only families with more than one spelling, since a lone
    /// spelling has nothing to disagree with. What makes a family worth
    /// attention is when [`CaseVariantGroup::written`] does not cover every
    /// spelling: the view then reads some files' copy of that field and not
    /// others'.
    pub fn case_variants(&self) -> Vec<CaseVariantGroup> {
        let mut families: BTreeMap<String, Vec<&String>> = BTreeMap::new();
        for label in self.seen.keys() {
            families
                .entry(label.to_lowercase())
                .or_default()
                .push(label);
        }

        families
            .into_values()
            .filter(|spellings| spellings.len() > 1)
            .map(|spellings| CaseVariantGroup {
                written: spellings
                    .iter()
                    .filter(|label| self.written.contains(**label))
                    .map(|label| (*label).clone())
                    .collect(),
                spellings: spellings
                    .into_iter()
                    .map(|label| {
                        (
                            label.clone(),
                            self.seen.get(label).cloned().unwrap_or_default(),
                        )
                    })
                    .collect(),
            })
            .collect()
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
        assert_eq!(unmodelled[0].1.files_with_value, 1);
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
