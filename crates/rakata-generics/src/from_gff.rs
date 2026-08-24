//! Each view's inherent reader, behind the crate-wide [`FromGff`] bound.
//!
//! The impls live together rather than beside their types because they are one
//! decision made fourteen times, and a view added without one would otherwise
//! be invisible until somebody tried to read it out of a document.

use rakata_formats::schema::FromGff;
use rakata_formats::Gff;

use crate::{
    Are, AreError, Dlg, DlgError, Fac, FacError, Git, GitError, Ifo, IfoError, Utc, UtcError, Utd,
    UtdError, Ute, UteError, Uti, UtiError, Utm, UtmError, Utp, UtpError, Uts, UtsError, Utt,
    UttError, Utw, UtwError,
};

/// Points the trait at the inherent reader of each view named.
///
/// An inherent associated function wins the name against a trait's, so the
/// body is the inherent `from_gff` and not the recursion it reads as. Deleting
/// an inherent `from_gff` would turn its impl here into an infinite loop rather
/// than a compile error.
macro_rules! reads_from_gff {
    ($($view:ty => $error:ty),+ $(,)?) => {$(
        impl FromGff for $view {
            type Error = $error;

            fn from_gff(gff: &Gff) -> Result<Self, Self::Error> {
                <$view>::from_gff(gff)
            }
        }
    )+};
}

reads_from_gff! {
    Are => AreError,
    Dlg => DlgError,
    Fac => FacError,
    Git => GitError,
    Ifo => IfoError,
    Utc => UtcError,
    Utd => UtdError,
    Ute => UteError,
    Uti => UtiError,
    Utm => UtmError,
    Utp => UtpError,
    Uts => UtsError,
    Utt => UttError,
    Utw => UtwError,
}
