//! The roster of formats this crate models, and everything derived from it.
//!
//! One list names each view, the error its reader answers with, and the magic
//! its container carries. From that come the [`FromGff`] impls and the
//! magic-to-schema lookup, so adding a format is one edit and a view cannot
//! reach the roster without also reaching the lookup.
//!
//! The impls live together rather than beside their types because they are one
//! decision made fourteen times, and a view added without one would otherwise
//! be invisible until somebody tried to read it out of a document.

use rakata_formats::schema::{Field, FromGff, HasSchema};
use rakata_formats::Gff;

use crate::{
    Are, AreError, Dlg, DlgError, Fac, FacError, Git, GitError, Ifo, IfoError, Utc, UtcError, Utd,
    UtdError, Ute, UteError, Uti, UtiError, Utm, UtmError, Utp, UtpError, Uts, UtsError, Utt,
    UttError, Utw, UtwError,
};

/// Declares this crate's formats, and emits what each of them owes.
///
/// The trait impl points at the inherent reader. An inherent associated
/// function wins the name against a trait's, so the body is the inherent
/// `from_gff` and not the recursion it reads as. Deleting an inherent
/// `from_gff` would turn its impl here into an infinite loop rather than a
/// compile error.
///
/// [`schema_for`] comes out of the same rows, which is what stops a view
/// being modelled and then left out of the lookup. Pairing a magic with the
/// wrong view's schema is not expressible either, since both sides of a row
/// read `$view`.
macro_rules! formats {
    ($($view:ty => $error:ty, $magic:literal;)+) => {
        $(
            impl FromGff for $view {
                type Error = $error;

                const MAGIC: [u8; 4] = *$magic;

                fn from_gff(gff: &Gff) -> Result<Self, Self::Error> {
                    <$view>::from_gff(gff)
                }
            }
        )+

        /// The schema of the view modelling `file_type`, in parts, or `None`.
        ///
        /// A caller holding a parsed GFF and no idea what it is cannot name a
        /// view, and every schema entry point is generic over one: `T::parts()`,
        /// `routes_in::<T>()` and `FieldRoute::field_in::<T>()` all resolve at
        /// compile time. A raw tree over a file the user picked at runtime is
        /// the caller that cannot supply the `T`.
        ///
        /// `None` means this crate models nothing for that container, which is
        /// the answer for a format it does not cover and for the untyped
        /// [`GENERIC_FILE_TYPE`](rakata_formats::GENERIC_FILE_TYPE). The generic
        /// container is not a gap: every reader here accepts it alongside its
        /// own magic, so such a file could be any of them and naming one would
        /// be a guess. A caller wanting a schema for one has to be told which
        /// view by something other than the bytes.
        ///
        /// Parts rather than one slice, because that is how a schema holds a
        /// type that flattens a shared block, and it is what
        /// [`FieldRoute::field_under`](rakata_formats::schema::FieldRoute::field_under)
        /// takes.
        pub fn schema_for(file_type: [u8; 4]) -> Option<&'static [&'static [Field]]> {
            match file_type {
                $(<$view as FromGff>::MAGIC => Some(<$view>::parts()),)+
                _ => None,
            }
        }

        #[cfg(test)]
        /// Every format this crate declares, for a test that has to visit all.
        const DECLARED: &[([u8; 4], &str)] = &[$((*$magic, stringify!($view)),)+];
    };
}

formats! {
    Are => AreError, b"ARE ";
    Dlg => DlgError, b"DLG ";
    Fac => FacError, b"FAC ";
    Git => GitError, b"GIT ";
    Ifo => IfoError, b"IFO ";
    Utc => UtcError, b"UTC ";
    Utd => UtdError, b"UTD ";
    Ute => UteError, b"UTE ";
    Uti => UtiError, b"UTI ";
    Utm => UtmError, b"UTM ";
    Utp => UtpError, b"UTP ";
    Uts => UtsError, b"UTS ";
    Utt => UttError, b"UTT ";
    Utw => UtwError, b"UTW ";
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_formats::GENERIC_FILE_TYPE;

    /// Every format on the roster is reachable through the lookup.
    ///
    /// The one thing the macro cannot enforce, and the reason this survives.
    /// Both sides of a row come from `$view`, so a magic cannot be paired with
    /// another view's schema, and a row cannot reach the trait impl without
    /// reaching the table. What no amount of generation catches is a format
    /// modelled in this crate and never added to the roster at all, which a
    /// caller meets as `None` rather than as a wrong answer.
    #[test]
    fn every_declared_format_resolves_to_a_schema() {
        for (magic, view) in DECLARED {
            let parts = schema_for(*magic)
                .unwrap_or_else(|| panic!("`{view}` is on the roster and answered nothing"));
            assert!(
                parts.iter().any(|part| !part.is_empty()),
                "`{view}` resolved to a schema declaring nothing"
            );
        }
    }

    /// A container this crate does not model answers nothing rather than
    /// guessing, and the untyped magic is the case worth pinning.
    ///
    /// Every reader here accepts `GFF ` as well as its own, so the pull is to
    /// treat it as a wildcard and hand back something. Which view it would be
    /// is unknowable from the bytes.
    #[test]
    fn an_unmodelled_container_answers_nothing() {
        for magic in [
            GENERIC_FILE_TYPE,
            *b"NFO ",
            *b"PT  ",
            *b"BIC ",
            *b"\0\0\0\0",
        ] {
            assert!(
                schema_for(magic).is_none(),
                "`{}` was answered for by a crate that does not model it",
                String::from_utf8_lossy(&magic)
            );
        }
    }
}
