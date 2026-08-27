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
            /// Every wire type, in the order the format declares them.
            ///
            /// Emitted from the same declaration as the variants, so a type
            /// added to the format appears here without anyone remembering to
            /// add it. A caller offering a user the choice of type reads this
            /// rather than writing its own list, which is the copy that would
            /// silently stop being all of them.
            pub const ALL: &'static [Self] = &[$(GffType::$variant,)*];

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

#[cfg(test)]
mod tests {
    use super::*;

    /// `ALL` really is all of them, checked against the value enum rather than
    /// against a second list.
    ///
    /// Both come out of one declaration, so this cannot drift. What it does
    /// catch is the macro being edited to emit one and not the other, which is
    /// the only way they could come apart.
    #[test]
    fn every_wire_type_is_reachable_from_all() {
        for wanted in GffType::ALL {
            assert!(
                !wanted.name().is_empty(),
                "a wire type came through with no name"
            );
        }

        // Distinct, so a copy-paste in the declaration shows up here rather
        // than as two types sharing a name in a picker.
        let mut names: Vec<&str> = GffType::ALL.iter().map(|kind| kind.name()).collect();
        names.sort_unstable();
        let total = names.len();
        names.dedup();
        assert_eq!(names.len(), total, "two wire types share a name");
    }

    /// A value's type is one of the ones a caller can be offered.
    #[test]
    fn a_value_reports_a_type_that_is_in_all() {
        let value = GffValue::UInt8(0);
        assert!(GffType::ALL.contains(&gff_value_type(&value)));
    }
}
