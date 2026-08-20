//! Write helpers that consult this crate's own omit table.
//!
//! The coercion helpers these sat beside moved to
//! [`rakata_formats::gff`](rakata_formats::gff), which owns the types they
//! work on. What stays is the omission decision, which needs
//! [`coverage`](crate::coverage) and so cannot live below this crate.

use rakata_formats::gff::{upsert_field, GffStruct, GffValue};
use rakata_formats::gff_schema::FieldSchema;

use crate::coverage;

/// Upserts a field unless the view omits it at the engine's own default.
///
/// Omission needs two facts and takes each from where it is kept. Whether the
/// label is one we stop emitting comes from
/// [`OMITTED_AT_DEFAULT`](crate::coverage::OMITTED_AT_DEFAULT), and the value
/// that counts as the default comes from the schema's audited absent-value.
/// Neither is retyped here, so a corrected constant reaches the writer without
/// anybody remembering to change a second copy. That is not hypothetical:
/// `SoundSetFile` sat at `0` and audited to `-1`.
///
/// Writes unconditionally for any label the list does not name, so a missing
/// row costs a redundant field rather than somebody's value.
pub(crate) fn upsert_unless_default(
    structure: &mut GffStruct,
    view: &'static str,
    schema: &'static [FieldSchema],
    label: &'static str,
    value: GffValue,
) {
    let omit = coverage::omit_rule(view, label) == Some(coverage::OmitWhen::AuditedConstant)
        && schema
            .iter()
            .find(|field| field.label == label)
            .and_then(|field| field.absent.value())
            .is_some_and(|default| default.matches(&value));
    if !omit {
        upsert_field(structure, label, value);
    }
}

/// Upserts a list unless the view omits it when empty.
///
/// A container has no audited constant by construction, so this is the same
/// decision as [`upsert_unless_default`] reached by the only equality test a
/// list has. The membership check is the same list and the same fail-safe: a
/// label nobody listed is written whatever it holds.
pub(crate) fn upsert_unless_empty(
    structure: &mut GffStruct,
    view: &'static str,
    label: &'static str,
    items: Vec<GffStruct>,
) {
    if items.is_empty() && coverage::omit_rule(view, label) == Some(coverage::OmitWhen::Empty) {
        return;
    }
    upsert_field(structure, label, GffValue::List(items));
}

/// Upserts a field unless it equals the sibling its absent-value chains off.
///
/// For a field whose engine default is another field's resolved value rather
/// than a literal. Omitting it reproduces exactly what the engine would have
/// done with it missing, which is to take the sibling. The row names the
/// sibling so the table records which chain the decision rests on, and the
/// name is checked against the schema rather than trusted.
pub(crate) fn upsert_unless_matching(
    structure: &mut GffStruct,
    view: &'static str,
    label: &'static str,
    value: GffValue,
    sibling: &GffValue,
) {
    let omit = matches!(
        coverage::omit_rule(view, label),
        Some(coverage::OmitWhen::Matches(_))
    ) && value == *sibling;
    if !omit {
        upsert_field(structure, label, value);
    }
}

#[cfg(test)]
mod tests {
    use super::upsert_unless_default;
    use crate::coverage::{omit_rule, OmitWhen};
    use rakata_formats::gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffType, ReaderSubstitute,
    };
    use rakata_formats::{GffStruct, GffValue};

    /// A real row in the omit table, so the omit branch is actually reachable
    /// and the test is about the absent-value rather than about membership.
    const VIEW: &str = "Are";
    const LABEL: &str = "ChanceFog";

    fn schema_with(absent: AbsentDefault) -> &'static [FieldSchema] {
        Box::leak(Box::new([FieldSchema {
            label: LABEL,
            expected_type: GffType::Int32,
            life: FieldLife::Unexamined,
            required: false,
            absent,
            children: None,
            constraint: None,
        }]))
    }

    fn written(absent: AbsentDefault) -> bool {
        let mut structure = GffStruct::new(-1);
        upsert_unless_default(
            &mut structure,
            VIEW,
            schema_with(absent),
            LABEL,
            GffValue::Int32(4),
        );
        structure.field(LABEL).is_some()
    }

    #[test]
    fn the_omit_branch_is_reachable_for_this_label() {
        // Otherwise both assertions below would pass for the wrong reason: a
        // label absent from the table is written whatever it holds.
        assert_eq!(omit_rule(VIEW, LABEL), Some(OmitWhen::AuditedConstant));
    }

    #[test]
    fn a_value_matching_an_audited_default_is_omitted() {
        assert!(!written(AbsentDefault::Stamped(
            DefaultValue::Int32(4),
            DocCitation::new("a page: the loader stamps 4")
        )));
    }

    #[test]
    fn a_value_matching_an_invented_substitute_is_written_anyway() {
        // The hazard this closes: a writer dropping a field because it matched
        // a value nobody verified turns a guess into bytes in a player's save.
        // The omit rule reaches defaults through `value()`, which answers
        // `None` wherever a substitute lives, so the omission is unreachable
        // rather than tested for. Point that lookup at `substitute()` and this
        // fails.
        assert!(written(AbsentDefault::Unanswered(
            DocCitation::new("a page: read, and it does not say what the engine holds"),
            ReaderSubstitute::Invented(DefaultValue::Int32(4)),
        )));

        // And the same value on an entry nobody has examined, which is the
        // population the split was made for.
        assert!(written(AbsentDefault::Unexamined(
            ReaderSubstitute::Invented(DefaultValue::Int32(4))
        )));
    }
}
