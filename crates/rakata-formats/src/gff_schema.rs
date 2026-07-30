//! Schema types for GFF field validation.
//!
//! Defines [`GffType`], [`FieldSchema`], and the [`GffSchema`] trait used to
//! associate engine-derived field schemas with typed GFF resource wrappers.
//!
//! These types live in `rakata-formats` (next to [`GffValue`](crate::gff::GffValue))
//! so both `rakata-generics` (schema provider) and `rakata-lint` (schema consumer)
//! can depend on them without circular imports.

use crate::gff::GffValue;

/// Expected GFF field type, mirroring the variants of [`GffValue`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GffType {
    /// `BYTE` - unsigned 8-bit integer.
    UInt8,
    /// `CHAR` - signed 8-bit integer.
    Int8,
    /// `WORD` - unsigned 16-bit integer.
    UInt16,
    /// `SHORT` - signed 16-bit integer.
    Int16,
    /// `DWORD` - unsigned 32-bit integer.
    UInt32,
    /// `INT` - signed 32-bit integer.
    Int32,
    /// `DWORD64` - unsigned 64-bit integer.
    UInt64,
    /// `INT64` - signed 64-bit integer.
    Int64,
    /// `FLOAT` - 32-bit float.
    Single,
    /// `DOUBLE` - 64-bit float.
    Double,
    /// `CExoString` - variable-length string.
    String,
    /// `CResRef` - resource reference (max 16 chars).
    ResRef,
    /// `CExoLocString` - localized string with optional StrRef.
    LocalizedString,
    /// `VOID` - raw binary data.
    Binary,
    /// Nested struct.
    Struct,
    /// List of structs.
    List,
    /// Vector3 - 3 packed f32 values (position).
    Vector3,
    /// Vector4 - 4 packed f32 values (orientation/quaternion).
    Vector4,
}

impl GffType {
    /// Human-readable name matching the KotOR GFF wire-format type names.
    pub fn name(self) -> &'static str {
        match self {
            GffType::UInt8 => "BYTE",
            GffType::Int8 => "CHAR",
            GffType::UInt16 => "WORD",
            GffType::Int16 => "SHORT",
            GffType::UInt32 => "DWORD",
            GffType::Int32 => "INT",
            GffType::UInt64 => "DWORD64",
            GffType::Int64 => "INT64",
            GffType::Single => "FLOAT",
            GffType::Double => "DOUBLE",
            GffType::String => "CExoString",
            GffType::ResRef => "CResRef",
            GffType::LocalizedString => "CExoLocString",
            GffType::Binary => "VOID",
            GffType::Struct => "Struct",
            GffType::List => "List",
            GffType::Vector3 => "Vector",
            GffType::Vector4 => "Quaternion",
        }
    }
}

/// What the engine does with a label, in each direction.
///
/// A schema answers "what can a legitimate file contain", which is a wider
/// question than "what does the engine read". Labels the engine never reads
/// still appear in files the toolset wrote and in files the engine itself
/// wrote, so they belong in the schema; leaving them out would make an
/// unrecognized-field check fire once per shipped resource.
///
/// Keeping them in without saying they are dead is not much better. A
/// diagnostic can then only say the field is unrecognized, when the useful
/// message is that setting it does nothing and here is what the engine reads
/// instead. This is the axis that carries the difference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldLife {
    /// The engine reads this label at this path.
    Live,
    /// Legitimate file content the engine never reads, with why.
    ///
    /// A modder trap: the label looks settable and has no effect. The
    /// canonical case is a value that lives on a blueprint, where the copy on
    /// an instance placement loses to the blueprint's with no overlay.
    ///
    /// The payload is the reason, phrased to finish the sentence "setting it
    /// has no effect, because ...", and it is a payload rather than an
    /// optional note so that no marking can exist without one. A diagnostic
    /// that can only say "this field is dead" tells an author less than the
    /// schema already knows; what makes it worth reading is "the engine takes
    /// a door's tag from the blueprint and ignores this".
    ///
    /// Two entries sharing a leaf label can carry different reasons, which is
    /// why the reason takes part in how diagnostics are grouped rather than
    /// only in how they read.
    ReadOnlyDead(&'static str),
    /// The engine writes this label and never reads it back, with why.
    ///
    /// Distinct from [`Self::ReadOnlyDead`] in who put it there. Editing one
    /// of these is equally pointless, but a file missing it is not a file
    /// anyone authored wrong, so a diagnostic should not treat the two the
    /// same way.
    WriteOnlyDead(&'static str),
}

/// Schema definition for a single GFF field.
///
/// Describes a field that can legitimately appear in a particular GFF
/// resource type. Whether the engine reads it is [`FieldSchema::life`], not a
/// condition of being here.
#[derive(Debug, Clone)]
pub struct FieldSchema {
    /// GFF field label (e.g., `"Tag"`, `"Appearance_Type"`).
    pub label: &'static str,
    /// Expected GFF value type.
    pub expected_type: GffType,
    /// What the engine does with this label, in each direction.
    ///
    /// [`FieldLife::Live`] for anything the engine reads, which is nearly
    /// everything here. The dead variants exist so a diagnostic can name what
    /// actually happens instead of reporting the label as unrecognized.
    pub life: FieldLife,
    /// Whether the engine misbehaves when this field is absent.
    ///
    /// Set this only where an audit says the loader does something worse than
    /// substitute a default. The one traced case aborts the containing
    /// structure outright, dropping a whole gun bank rather than loading it
    /// with a zero rate of fire, so "absent" and "absent and defaulted" are
    /// not the same outcome.
    ///
    /// An earlier version of this comment said the engine "typically falls
    /// back to a default" and treated the flag as a hint that the author
    /// probably meant to set the field. That was never audited, and the case
    /// we have since traced does the opposite. A field the loader defaults
    /// harmlessly is not required, however much an author might have meant to
    /// fill it in; leave it `false`.
    ///
    /// Consumed by `rakata-lint`'s SCHEMA-002, which warns on absence. The
    /// severity of that warning is the same for every required field, so this
    /// stays a `bool`: one audited failure mode is not two, and until there
    /// are more the type costs nothing to widen later.
    pub required: bool,
    /// Sub-schema for List elements or Struct children. `None` for leaf fields.
    ///
    /// When present, validation recurses into each list element or the inner
    /// struct, checking fields against this child schema.
    pub children: Option<&'static [FieldSchema]>,
    /// Optional bounds check for numeric types.
    ///
    /// Defines min/max constraints that the engine actually honors before truncating.
    pub constraint: Option<FieldConstraint>,
}

/// A numeric boundary constraint for engine value truncation/clamping.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldConstraint {
    /// Integer inclusive range `(min, max)`.
    RangeInt(i64, i64),
    /// Floating-point inclusive range `(min, max)`.
    RangeFloat(f64, f64),
}

/// Trait providing the engine-derived field schema for a GFF resource type.
///
/// Implemented by typed generics (e.g., `Utw`, `Utc`) to expose the full
/// engine schema - including fields not modeled as struct fields. The schema
/// is the single source of truth for GFF field validation.
///
/// # Example
///
/// ```
/// use rakata_formats::gff_schema::{FieldLife, FieldSchema, GffSchema, GffType};
///
/// struct MyType;
///
/// impl GffSchema for MyType {
///     fn schema() -> &'static [FieldSchema] {
///         &[
///             FieldSchema {
///                 label: "Tag",
///                 expected_type: GffType::String,
///                 life: FieldLife::Live,
///                 required: false,
///                 children: None,
///                 constraint: None,
///             },
///         ]
///     }
/// }
///
/// assert_eq!(MyType::schema().len(), 1);
/// ```
pub trait GffSchema {
    /// Returns the root field schema for this GFF resource type.
    fn schema() -> &'static [FieldSchema];
}

/// Map a [`GffValue`] variant to its corresponding [`GffType`].
///
/// Extension variants not part of the standard GFF V3.2 type set are mapped
/// to their logical equivalents:
/// - [`GffValue::Vector3`] -> [`GffType::Vector3`]
/// - [`GffValue::Vector4`] -> [`GffType::Vector4`]
/// - [`GffValue::StrRef`] -> [`GffType::UInt32`]
pub fn gff_value_type(value: &GffValue) -> GffType {
    match value {
        GffValue::UInt8(_) => GffType::UInt8,
        GffValue::Int8(_) => GffType::Int8,
        GffValue::UInt16(_) => GffType::UInt16,
        GffValue::Int16(_) => GffType::Int16,
        GffValue::UInt32(_) => GffType::UInt32,
        GffValue::Int32(_) => GffType::Int32,
        GffValue::UInt64(_) => GffType::UInt64,
        GffValue::Int64(_) => GffType::Int64,
        GffValue::Single(_) => GffType::Single,
        GffValue::Double(_) => GffType::Double,
        GffValue::String(_) => GffType::String,
        GffValue::ResRef(_) => GffType::ResRef,
        GffValue::LocalizedString(_) => GffType::LocalizedString,
        GffValue::Binary(_) => GffType::Binary,
        GffValue::Struct(_) => GffType::Struct,
        GffValue::List(_) => GffType::List,
        GffValue::Vector4(_) => GffType::Vector4,
        GffValue::Vector3(_) => GffType::Vector3,
        GffValue::StrRef(_) => GffType::UInt32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gff::GffLocalizedString;
    use rakata_core::StrRef;

    #[test]
    fn gff_type_name_roundtrip() {
        assert_eq!(GffType::UInt8.name(), "BYTE");
        assert_eq!(GffType::String.name(), "CExoString");
        assert_eq!(GffType::ResRef.name(), "CResRef");
        assert_eq!(GffType::LocalizedString.name(), "CExoLocString");
        assert_eq!(GffType::Binary.name(), "VOID");
        assert_eq!(GffType::List.name(), "List");
    }

    #[test]
    fn gff_value_type_maps_standard_types() {
        assert_eq!(gff_value_type(&GffValue::UInt8(0)), GffType::UInt8);
        assert_eq!(gff_value_type(&GffValue::Int32(0)), GffType::Int32);
        assert_eq!(
            gff_value_type(&GffValue::String("x".into())),
            GffType::String
        );
        assert_eq!(gff_value_type(&GffValue::resref_lit("x")), GffType::ResRef);
        assert_eq!(
            gff_value_type(&GffValue::LocalizedString(GffLocalizedString::new(
                StrRef::invalid()
            ))),
            GffType::LocalizedString
        );
        assert_eq!(gff_value_type(&GffValue::Binary(vec![])), GffType::Binary);
    }

    #[test]
    fn gff_value_type_maps_extension_types() {
        assert_eq!(
            gff_value_type(&GffValue::Vector3([0.0; 3])),
            GffType::Vector3
        );
        assert_eq!(
            gff_value_type(&GffValue::Vector4([0.0; 4])),
            GffType::Vector4
        );
        assert_eq!(
            gff_value_type(&GffValue::StrRef(StrRef::invalid())),
            GffType::UInt32
        );
    }

    #[test]
    fn gff_schema_trait_is_implementable() {
        struct TestType;
        impl GffSchema for TestType {
            fn schema() -> &'static [FieldSchema] {
                &[FieldSchema {
                    label: "Tag",
                    expected_type: GffType::String,
                    life: FieldLife::Live,
                    required: false,
                    children: None,
                    constraint: None,
                }]
            }
        }
        assert_eq!(TestType::schema().len(), 1);
        assert_eq!(TestType::schema()[0].label, "Tag");
    }
}
