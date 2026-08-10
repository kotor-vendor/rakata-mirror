//! Internal shared helpers for reading/writing typed values from GFF structs.
//!
//! These helpers centralize common coercion behavior used across generic
//! wrappers to reduce duplication and drift.

use rakata_core::ResRef;
use rakata_formats::gff_schema::FieldSchema;
use rakata_formats::{GffLocalizedString, GffStruct, GffValue};

use crate::coverage;

/// Updates an existing field value or inserts a new field when missing.
pub(crate) fn upsert_field(structure: &mut GffStruct, label: &str, value: GffValue) {
    if let Some(field) = structure
        .fields
        .iter_mut()
        .find(|field| field.label == label)
    {
        field.value = value;
    } else {
        structure.push_field(label, value);
    }
}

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

/// Reads a string field.
pub(crate) fn get_string(structure: &GffStruct, label: &str) -> Option<String> {
    match structure.field(label) {
        Some(GffValue::String(value)) => Some(value.clone()),
        _ => None,
    }
}

/// Reads a `ResRef` field.
pub(crate) fn get_resref(structure: &GffStruct, label: &str) -> Option<ResRef> {
    match structure.field(label) {
        Some(GffValue::ResRef(value)) => Some(*value),
        _ => None,
    }
}

/// Reads a localized-string field by reference.
pub(crate) fn get_locstring<'a>(
    structure: &'a GffStruct,
    label: &str,
) -> Option<&'a GffLocalizedString> {
    match structure.field(label) {
        Some(GffValue::LocalizedString(value)) => Some(value),
        _ => None,
    }
}

/// Reads an `i8` from compatible integer field encodings.
pub(crate) fn get_i8(structure: &GffStruct, label: &str) -> Option<i8> {
    match structure.field(label) {
        Some(GffValue::Int8(value)) => Some(*value),
        Some(GffValue::UInt8(value)) => i8::try_from(*value).ok(),
        Some(GffValue::Int16(value)) => i8::try_from(*value).ok(),
        Some(GffValue::UInt16(value)) => i8::try_from(*value).ok(),
        Some(GffValue::Int32(value)) => i8::try_from(*value).ok(),
        Some(GffValue::UInt32(value)) => i8::try_from(*value).ok(),
        _ => None,
    }
}

/// Reads an `i16` from compatible integer field encodings.
pub(crate) fn get_i16(structure: &GffStruct, label: &str) -> Option<i16> {
    match structure.field(label) {
        Some(GffValue::Int16(value)) => Some(*value),
        Some(GffValue::UInt16(value)) => i16::try_from(*value).ok(),
        Some(GffValue::Int8(value)) => Some(i16::from(*value)),
        Some(GffValue::UInt8(value)) => Some(i16::from(*value)),
        Some(GffValue::Int32(value)) => i16::try_from(*value).ok(),
        Some(GffValue::UInt32(value)) => i16::try_from(*value).ok(),
        _ => None,
    }
}

/// Reads an `i32` from compatible integer field encodings.
pub(crate) fn get_i32(structure: &GffStruct, label: &str) -> Option<i32> {
    match structure.field(label) {
        Some(GffValue::Int32(value)) => Some(*value),
        Some(GffValue::UInt32(value)) => i32::try_from(*value).ok(),
        Some(GffValue::Int16(value)) => Some(i32::from(*value)),
        Some(GffValue::UInt16(value)) => Some(i32::from(*value)),
        Some(GffValue::Int8(value)) => Some(i32::from(*value)),
        Some(GffValue::UInt8(value)) => Some(i32::from(*value)),
        _ => None,
    }
}

/// Reads a `u8` from compatible integer field encodings.
pub(crate) fn get_u8(structure: &GffStruct, label: &str) -> Option<u8> {
    match structure.field(label) {
        Some(GffValue::UInt8(value)) => Some(*value),
        Some(GffValue::Int8(value)) => u8::try_from(*value).ok(),
        Some(GffValue::UInt16(value)) => u8::try_from(*value).ok(),
        Some(GffValue::Int16(value)) => u8::try_from(*value).ok(),
        Some(GffValue::UInt32(value)) => u8::try_from(*value).ok(),
        Some(GffValue::Int32(value)) => u8::try_from(*value).ok(),
        _ => None,
    }
}

/// Reads a `u16` from compatible integer field encodings.
pub(crate) fn get_u16(structure: &GffStruct, label: &str) -> Option<u16> {
    match structure.field(label) {
        Some(GffValue::UInt16(value)) => Some(*value),
        Some(GffValue::Int16(value)) => u16::try_from(*value).ok(),
        Some(GffValue::UInt8(value)) => Some(u16::from(*value)),
        Some(GffValue::Int8(value)) => u16::try_from(*value).ok(),
        Some(GffValue::UInt32(value)) => u16::try_from(*value).ok(),
        Some(GffValue::Int32(value)) => u16::try_from(*value).ok(),
        _ => None,
    }
}

/// Reads a `u32` from canonical integer encodings.
pub(crate) fn get_u32(structure: &GffStruct, label: &str) -> Option<u32> {
    match structure.field(label) {
        Some(GffValue::UInt32(value)) => Some(*value),
        Some(GffValue::Int32(value)) => u32::try_from(*value).ok(),
        Some(GffValue::UInt16(value)) => Some(u32::from(*value)),
        Some(GffValue::UInt8(value)) => Some(u32::from(*value)),
        _ => None,
    }
}

/// Reads a `u32` with additional signed-narrow coercions for compatibility.
pub(crate) fn get_u32_extended_signed(structure: &GffStruct, label: &str) -> Option<u32> {
    match structure.field(label) {
        Some(GffValue::UInt32(value)) => Some(*value),
        Some(GffValue::Int32(value)) => u32::try_from(*value).ok(),
        Some(GffValue::UInt16(value)) => Some(u32::from(*value)),
        Some(GffValue::Int16(value)) => u32::try_from(*value).ok(),
        Some(GffValue::UInt8(value)) => Some(u32::from(*value)),
        Some(GffValue::Int8(value)) => u32::try_from(*value).ok(),
        _ => None,
    }
}

/// Reads an `f32` from single/double fields.
pub(crate) fn get_f32(structure: &GffStruct, label: &str) -> Option<f32> {
    match structure.field(label) {
        Some(GffValue::Single(value)) => Some(*value),
        // Intentional precision narrowing: GFF Double -> f32 for typed model fields.
        #[allow(clippy::cast_possible_truncation, clippy::as_conversions)]
        Some(GffValue::Double(value)) => Some(*value as f32),
        _ => None,
    }
}

/// Reads a `u64` from compatible integer field encodings.
pub(crate) fn get_u64(structure: &GffStruct, label: &str) -> Option<u64> {
    match structure.field(label) {
        Some(GffValue::UInt64(value)) => Some(*value),
        Some(GffValue::UInt32(value)) => Some(u64::from(*value)),
        Some(GffValue::Int64(value)) => u64::try_from(*value).ok(),
        Some(GffValue::Int32(value)) => u64::try_from(*value).ok(),
        Some(GffValue::UInt16(value)) => Some(u64::from(*value)),
        Some(GffValue::UInt8(value)) => Some(u64::from(*value)),
        _ => None,
    }
}

/// Reads a boolean from numeric fields (non-zero is true).
pub(crate) fn get_bool(structure: &GffStruct, label: &str) -> Option<bool> {
    match structure.field(label) {
        Some(GffValue::UInt8(value)) => Some(*value != 0),
        Some(GffValue::Int8(value)) => Some(*value != 0),
        Some(GffValue::UInt16(value)) => Some(*value != 0),
        Some(GffValue::Int16(value)) => Some(*value != 0),
        Some(GffValue::UInt32(value)) => Some(*value != 0),
        Some(GffValue::Int32(value)) => Some(*value != 0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::upsert_unless_default;
    use crate::coverage::{omit_rule, OmitWhen};
    use rakata_formats::gff_schema::{
        AbsentDefault, DefaultValue, DocCitation, FieldLife, FieldSchema, GffType,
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
    fn a_value_matching_a_provisional_default_is_written_anyway() {
        // The hazard this closes: a writer dropping a field because it matched
        // a value nobody verified turns a guess into bytes in a player's save.
        // The omit rule reaches defaults through `value()`, which answers
        // `None` for `Provisional`, so the omission is unreachable rather than
        // tested for. Point that lookup at `substitute()` and this fails.
        assert!(written(AbsentDefault::Provisional(
            DefaultValue::Int32(4),
            DocCitation::new("a page: no constant established for this label")
        )));
    }
}
