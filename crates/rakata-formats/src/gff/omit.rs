//! Writes that consult the schema's own omit decision.
//!
//! Both halves of that decision come from one schema entry: whether the label
//! is one this view stops emitting, and the value that counts as its default.
//! They used to come from two places, an opt-in table keyed by view and label
//! beside the schema it described, and keeping a name in step across the two
//! was a second description of every field it covered.
//!
//! These live beside the coercions rather than in `rakata-generics` because
//! they read nothing but [`FieldSchema`], and because the code
//! [`GffView`](derive@crate::GffView) generates has to name them from
//! whichever crate it is expanded in.

use super::{upsert_field, GffLabel, GffStruct, GffValue};
use crate::gff_schema::{FieldSchema, OmitWhen};

/// The entry for a root-level label, if the schema declares one.
fn entry(schema: &'static [FieldSchema], label: &str) -> Option<&'static FieldSchema> {
    schema.iter().find(|field| field.label == label)
}

/// The equality test this label is omitted under, if any.
///
/// `None` for an entry that declares none, which is what makes forgetting one
/// cost a redundant field rather than somebody's value.
fn omit_when(schema: &'static [FieldSchema], label: &str) -> Option<OmitWhen> {
    entry(schema, label).and_then(|field| field.omit_at_default.map(|omit| omit.when))
}

/// Upserts a field unless the view omits it at the engine's own default.
///
/// Neither half of the decision is retyped here, so a corrected constant
/// reaches the writer without anybody remembering to change a second copy.
/// That is not hypothetical: `SoundSetFile` sat at `0` and audited to `-1`.
///
/// Writes unconditionally for any label whose entry declares no omission.
pub fn upsert_unless_default(
    structure: &mut GffStruct,
    schema: &'static [FieldSchema],
    label: GffLabel,
    value: GffValue,
) {
    let omit = omit_when(schema, label.as_str()) == Some(OmitWhen::AuditedConstant)
        && entry(schema, label.as_str())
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
/// list has. Same fail-safe: a label whose entry declares no omission is
/// written whatever it holds.
pub fn upsert_unless_empty(
    structure: &mut GffStruct,
    schema: &'static [FieldSchema],
    label: GffLabel,
    items: Vec<GffStruct>,
) {
    if items.is_empty() && omit_when(schema, label.as_str()) == Some(OmitWhen::Empty) {
        return;
    }
    upsert_field(structure, label, GffValue::List(items));
}

/// Upserts a field unless it equals the sibling its absent-value chains off.
///
/// For a field whose engine default is another field's resolved value rather
/// than a literal. Omitting it reproduces exactly what the engine would have
/// done with it missing, which is to take the sibling. The entry names that
/// sibling, so the schema records which chain the decision rests on rather
/// than the write site being trusted to have picked the right one.
pub fn upsert_unless_matching(
    structure: &mut GffStruct,
    schema: &'static [FieldSchema],
    label: GffLabel,
    value: GffValue,
    sibling: &GffValue,
) {
    let omit = matches!(
        omit_when(schema, label.as_str()),
        Some(OmitWhen::Matches(_))
    ) && value == *sibling;
    if !omit {
        upsert_field(structure, label, value);
    }
}

#[cfg(test)]
mod tests {
    use super::upsert_unless_default;
    use crate::gff::GffLabel;
    use crate::gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffType, OmitAtDefault,
        OmitWhen, ReaderSubstitute,
    };
    use crate::{GffStruct, GffValue};

    /// A real row in the omit table, so the omit branch is actually reachable
    /// and the test is about the absent-value rather than about membership.
    const LABEL: &str = "ChanceFog";
    const LABEL_KEY: GffLabel = GffLabel::from_static(LABEL);

    fn schema_with(
        absent: AbsentDefault,
        omit_at_default: Option<OmitAtDefault>,
    ) -> &'static [FieldSchema] {
        Box::leak(Box::new([FieldSchema {
            label: LABEL,
            expected_type: GffType::Int32,
            life: FieldLife::Unexamined,
            required: false,
            absent,
            children: None,
            constraint: None,
            omit_at_default,
        }]))
    }

    /// What the entry that carries this label in `Are` actually declares.
    fn opted_in() -> Option<OmitAtDefault> {
        Some(OmitAtDefault {
            when: OmitWhen::AuditedConstant,
            files: 1057,
        })
    }

    fn written(absent: AbsentDefault) -> bool {
        let mut structure = GffStruct::new(-1);
        upsert_unless_default(
            &mut structure,
            schema_with(absent, opted_in()),
            LABEL_KEY,
            GffValue::Int32(4),
        );
        structure.field(LABEL).is_some()
    }

    #[test]
    fn the_omit_branch_is_reachable_for_this_entry() {
        // Otherwise the assertions below would pass for the wrong reason: an
        // entry declaring no omission is written whatever it holds. Both
        // directions, so neither the opt-in nor its absence goes unexercised.
        let mut structure = GffStruct::new(-1);
        upsert_unless_default(
            &mut structure,
            schema_with(
                AbsentDefault::Stamped(
                    DefaultValue::Int32(4),
                    DocCitation::new("a page: the loader stamps 4"),
                ),
                None,
            ),
            LABEL_KEY,
            GffValue::Int32(4),
        );
        assert!(
            structure.field(LABEL).is_some(),
            "an entry with no opt-in must be written even at its default"
        );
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
