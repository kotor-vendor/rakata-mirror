//! Typed reads and writes of a `GffStruct`'s fields, by label.
//!
//! A GFF integer field is not stored at one width: the same logical value can
//! arrive as any of several encodings depending on what wrote the file, so a
//! consumer wanting an `i16` has to accept every encoding that can hold one.
//! These centralise that coercion so each view is not carrying its own.
//!
//! They live here rather than in a consumer because they are a GFF-layer
//! concern: reading an `i16` out of any compatible encoding is a property of
//! the format, not of any one resource type that uses it. Both crates that
//! model GFF resources need them, and a macro expanded in either has to be
//! able to name what it calls.

use super::{GffLabel, GffLocalizedString, GffStruct, GffValue};
use rakata_core::ResRef;

/// Updates an existing field value or inserts a new field when missing.
///
/// Updates the first field carrying `label`. On a struct that holds the label
/// more than once, such as a `.dlg` node's six `SoundExists` copies, the others
/// keep the value they had.
pub fn upsert_field(structure: &mut GffStruct, label: GffLabel, value: GffValue) {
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

/// Reads a string field.
pub fn get_string(structure: &GffStruct, label: &str) -> Option<String> {
    match structure.field(label) {
        Some(GffValue::String(value)) => Some(value.clone()),
        _ => None,
    }
}

/// Reads a `ResRef` field.
pub fn get_resref(structure: &GffStruct, label: &str) -> Option<ResRef> {
    match structure.field(label) {
        Some(GffValue::ResRef(value)) => Some(*value),
        _ => None,
    }
}

/// Reads a localized-string field by reference.
pub fn get_locstring<'a>(structure: &'a GffStruct, label: &str) -> Option<&'a GffLocalizedString> {
    match structure.field(label) {
        Some(GffValue::LocalizedString(value)) => Some(value),
        _ => None,
    }
}

/// Reads an `i8` from compatible integer field encodings.
pub fn get_i8(structure: &GffStruct, label: &str) -> Option<i8> {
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
pub fn get_i16(structure: &GffStruct, label: &str) -> Option<i16> {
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
pub fn get_i32(structure: &GffStruct, label: &str) -> Option<i32> {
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
pub fn get_u8(structure: &GffStruct, label: &str) -> Option<u8> {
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
pub fn get_u16(structure: &GffStruct, label: &str) -> Option<u16> {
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
pub fn get_u32(structure: &GffStruct, label: &str) -> Option<u32> {
    match structure.field(label) {
        Some(GffValue::UInt32(value)) => Some(*value),
        Some(GffValue::Int32(value)) => u32::try_from(*value).ok(),
        Some(GffValue::UInt16(value)) => Some(u32::from(*value)),
        Some(GffValue::UInt8(value)) => Some(u32::from(*value)),
        _ => None,
    }
}

/// Reads a `u32` with additional signed-narrow coercions for compatibility.
pub fn get_u32_extended_signed(structure: &GffStruct, label: &str) -> Option<u32> {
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
pub fn get_f32(structure: &GffStruct, label: &str) -> Option<f32> {
    match structure.field(label) {
        Some(GffValue::Single(value)) => Some(*value),
        // Intentional precision narrowing: GFF Double -> f32 for typed model fields.
        #[allow(clippy::cast_possible_truncation, clippy::as_conversions)]
        Some(GffValue::Double(value)) => Some(*value as f32),
        _ => None,
    }
}

/// Reads a `VOID` field's bytes.
///
/// No coercion ladder: nothing else in the format is a byte string, so a
/// field that is not `VOID` has no reading here.
pub fn get_binary<'a>(structure: &'a GffStruct, label: &str) -> Option<&'a [u8]> {
    match structure.field(label) {
        Some(GffValue::Binary(bytes)) => Some(bytes),
        _ => None,
    }
}

/// Reads a `u64` from compatible integer field encodings.
pub fn get_u64(structure: &GffStruct, label: &str) -> Option<u64> {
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
pub fn get_bool(structure: &GffStruct, label: &str) -> Option<bool> {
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
