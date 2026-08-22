//! A type states its own GFF mapping.
//!
//! The alternative is a table inside the derive keyed by Rust type name, which
//! this layer has grown twice: nineteen width tokens in a `macro_rules!`, then
//! sixteen rows in a proc macro. Both had to be edited for every new type, and
//! both had rows nothing could reach, because a key nothing matches looks
//! exactly like a key nothing needs.
//!
//! With the mapping delegated, the derive names no type at all. Adding a
//! domain newtype is one impl beside that newtype and no edit here.

use crate::gff::{GffLocalizedString, GffValue};
use crate::gff_schema::GffType;
use rakata_core::ResRef;

/// How one Rust type maps onto a GFF value.
///
/// # Tolerance belongs in the impl
///
/// `from_gff_value` for `i16` accepting an `Int32` is that type's business,
/// stated once, rather than a coercion ladder repeated at every read site. The
/// engine tolerates more encodings than it writes, and our job includes
/// inspecting files it merely tolerates.
///
/// `to_gff_value` is the other half and is not its inverse: it emits the one
/// encoding the engine's own writer produces. A type that reads three widths
/// and writes one is behaving correctly.
pub trait GffScalar: Sized {
    /// The wire type this maps to.
    const GFF_TYPE: GffType;

    /// Reads a value, accepting every encoding this type can hold.
    ///
    /// `None` where the value is a type this cannot represent, which the
    /// caller treats as the field being absent rather than as an error.
    fn from_gff_value(value: &GffValue) -> Option<Self>;

    /// Writes the one encoding the engine's own writer emits.
    fn to_gff_value(self) -> GffValue;
}

/// Implements the trait for a type whose read accepts several widths.
///
/// The widths are listed per type rather than derived from a size, because
/// what a field tolerates is a fact about that field's readers rather than
/// about how many bits the value needs.
macro_rules! integer_scalar {
    ($rust:ty, $gff:ident, $write:ident, $( $accept:ident ),+ $(,)?) => {
        impl GffScalar for $rust {
            const GFF_TYPE: GffType = GffType::$gff;

            fn from_gff_value(value: &GffValue) -> Option<Self> {
                match value {
                    $( GffValue::$accept(v) => Self::try_from(*v).ok(), )+
                    _ => None,
                }
            }

            fn to_gff_value(self) -> GffValue {
                GffValue::$write(self)
            }
        }
    };
}

// Transcribed from the coercion ladders in `gff::coerce`, which is what these
// replace. A width one of those readers accepted and one of these did not
// would change what a migrated view reads, silently and only on the files
// carrying that width.
//
// `get_u32_extended_signed` is the one ladder with no home here: it is a
// second, wider reading of the same Rust type, so the tolerance belongs to the
// field rather than to `u32`. Resolve it when a view declaring one of those
// fields migrates.
integer_scalar!(u8, UInt8, UInt8, UInt8, Int8, UInt16, Int16, UInt32, Int32);
integer_scalar!(i8, Int8, Int8, Int8, UInt8, Int16, UInt16, Int32, UInt32);
integer_scalar!(u16, UInt16, UInt16, UInt16, Int16, UInt8, Int8, UInt32, Int32);
integer_scalar!(i16, Int16, Int16, Int16, UInt16, Int8, UInt8, Int32, UInt32);
integer_scalar!(u32, UInt32, UInt32, UInt32, Int32, UInt16, UInt8);
integer_scalar!(i32, Int32, Int32, Int32, UInt32, Int16, UInt16, Int8, UInt8);
integer_scalar!(u64, UInt64, UInt64, UInt64, UInt32, Int64, Int32, UInt16, UInt8);
// No predecessor ladder read an `i64`, so there is nothing to transcribe and
// this is the pair the format itself offers.
integer_scalar!(i64, Int64, Int64, Int32, Int64);

impl GffScalar for f32 {
    const GFF_TYPE: GffType = GffType::Single;

    fn from_gff_value(value: &GffValue) -> Option<Self> {
        match value {
            GffValue::Single(v) => Some(*v),
            // Narrowing on purpose. A `Double` where the view models an f32 is
            // a wider encoding of the same field, and refusing it would read
            // as the field being absent.
            #[allow(clippy::cast_possible_truncation, clippy::as_conversions)]
            GffValue::Double(v) => Some(*v as f32),
            _ => None,
        }
    }

    fn to_gff_value(self) -> GffValue {
        GffValue::Single(self)
    }
}

impl GffScalar for f64 {
    const GFF_TYPE: GffType = GffType::Double;

    fn from_gff_value(value: &GffValue) -> Option<Self> {
        match value {
            GffValue::Double(v) => Some(*v),
            _ => None,
        }
    }

    fn to_gff_value(self) -> GffValue {
        GffValue::Double(self)
    }
}

/// A `bool` is carried as a `UInt8` almost everywhere and as a `UInt16` once,
/// which is why the file's type is a fact to record rather than to derive from
/// the Rust type.
impl GffScalar for bool {
    const GFF_TYPE: GffType = GffType::UInt8;

    fn from_gff_value(value: &GffValue) -> Option<Self> {
        match value {
            GffValue::UInt8(v) => Some(*v != 0),
            GffValue::Int8(v) => Some(*v != 0),
            GffValue::UInt16(v) => Some(*v != 0),
            GffValue::Int16(v) => Some(*v != 0),
            GffValue::UInt32(v) => Some(*v != 0),
            GffValue::Int32(v) => Some(*v != 0),
            _ => None,
        }
    }

    fn to_gff_value(self) -> GffValue {
        GffValue::UInt8(u8::from(self))
    }
}

impl GffScalar for String {
    const GFF_TYPE: GffType = GffType::String;

    fn from_gff_value(value: &GffValue) -> Option<Self> {
        match value {
            GffValue::String(v) => Some(v.clone()),
            _ => None,
        }
    }

    fn to_gff_value(self) -> GffValue {
        GffValue::String(self)
    }
}

impl GffScalar for ResRef {
    const GFF_TYPE: GffType = GffType::ResRef;

    fn from_gff_value(value: &GffValue) -> Option<Self> {
        match value {
            GffValue::ResRef(v) => Some(*v),
            _ => None,
        }
    }

    fn to_gff_value(self) -> GffValue {
        GffValue::ResRef(self)
    }
}

impl GffScalar for GffLocalizedString {
    const GFF_TYPE: GffType = GffType::LocalizedString;

    fn from_gff_value(value: &GffValue) -> Option<Self> {
        match value {
            GffValue::LocalizedString(v) => Some(v.clone()),
            _ => None,
        }
    }

    fn to_gff_value(self) -> GffValue {
        GffValue::LocalizedString(self)
    }
}

impl GffScalar for Vec<u8> {
    const GFF_TYPE: GffType = GffType::Binary;

    fn from_gff_value(value: &GffValue) -> Option<Self> {
        match value {
            GffValue::Binary(v) => Some(v.clone()),
            _ => None,
        }
    }

    fn to_gff_value(self) -> GffValue {
        GffValue::Binary(self)
    }
}

impl GffScalar for [f32; 3] {
    const GFF_TYPE: GffType = GffType::Vector3;

    fn from_gff_value(value: &GffValue) -> Option<Self> {
        match value {
            GffValue::Vector3(v) => Some(*v),
            _ => None,
        }
    }

    fn to_gff_value(self) -> GffValue {
        GffValue::Vector3(self)
    }
}

impl GffScalar for [f32; 4] {
    const GFF_TYPE: GffType = GffType::Vector4;

    fn from_gff_value(value: &GffValue) -> Option<Self> {
        match value {
            GffValue::Vector4(v) => Some(*v),
            _ => None,
        }
    }

    fn to_gff_value(self) -> GffValue {
        GffValue::Vector4(self)
    }
}
