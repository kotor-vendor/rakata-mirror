//! The save sidecar views, behind the crate-wide [`FromGff`] bound.
//!
//! These three take a root struct and cannot fail, where the trait takes a
//! whole container and returns a `Result`. The gap is exactly this file: the
//! root comes off the container and the error type is [`Infallible`].

use std::convert::Infallible;

use rakata_formats::schema::FromGff;
use rakata_formats::Gff;

use crate::globalvars::GlobalVars;
use crate::nfo::Nfo;
use crate::partytable::PartyTable;

/// Points the trait at the inherent reader of each sidecar named.
///
/// An inherent associated function wins the name against a trait's, so the
/// body is the inherent `from_gff` and not the recursion it reads as.
macro_rules! reads_from_root {
    ($($view:ty),+ $(,)?) => {$(
        impl FromGff for $view {
            type Error = Infallible;

            fn from_gff(gff: &Gff) -> Result<Self, Self::Error> {
                Ok(<$view>::from_gff(&gff.root))
            }
        }
    )+};
}

reads_from_root!(GlobalVars, Nfo, PartyTable);

#[cfg(test)]
mod tests {
    use rakata_formats::GffDocument;

    use super::*;

    const SAVENFO: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/saves/000007 - Game6/savenfo.res"
    ));

    /// The one thing this file adds that a direct `Nfo::from_gff` call does
    /// not: reaching a sidecar view through the generic bound, which is where
    /// the root-versus-container mismatch would show up.
    #[test]
    fn a_sidecar_reads_out_of_a_document() {
        let doc = GffDocument::open(SAVENFO).expect("savenfo.res is a GFF");
        let nfo: Nfo = doc.view().expect("infallible");

        assert_eq!(nfo, Nfo::from_gff(&doc.gff().root));
        assert!(
            !nfo.last_module.is_empty(),
            "the fixture names the module it was saved in"
        );
    }
}
