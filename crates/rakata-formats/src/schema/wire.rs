//! The GFF wire type set, and the mapping from a runtime value to it.
//!
//! Emitted from the one declaration in [`gff`](crate::gff) that also produces
//! the value enum and the serde DTO, so every value has a type and no value
//! has to be filed under a near-miss.

use crate::gff::{gff_field_types, GffValue};

macro_rules! emit_gff_type {
    ($($variant:ident = $id:literal, $wire:literal, $description:literal, $value:ty,
        $(#[$dto_attr:meta])* $dto:ty;)*) => {
        /// Expected GFF field type, one variant per [`GffValue`] variant.
        ///
        /// Both come from the same declaration, so every value has a type and
        /// no value has to be filed under a near-miss.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub enum GffType {
            $(
                #[doc = concat!("`", $wire, "`: ", $description, ".")]
                $variant,
            )*
        }

        impl GffType {
            /// The name the GFF wire format gives this type, such as `BYTE` or
            /// `CExoLocString`.
            pub fn name(self) -> &'static str {
                match self {
                    $(GffType::$variant => $wire,)*
                }
            }
        }

        /// Returns the [`GffType`] that a [`GffValue`] carries.
        pub fn gff_value_type(value: &GffValue) -> GffType {
            match value {
                $(GffValue::$variant(_) => GffType::$variant,)*
            }
        }
    };
}

gff_field_types!(emit_gff_type);
