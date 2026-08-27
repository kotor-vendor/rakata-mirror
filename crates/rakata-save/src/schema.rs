//! Which of this crate's views models a given container.
//!
//! The save-side half of a question `rakata-generics` answers for the blueprint
//! and area formats. Two tables rather than one combined table, because
//! `rakata-lint` depends on generics and not on this crate: a table here naming
//! a view it does not own would put the answer somewhere half its readers
//! cannot see. Each crate declares for what it owns, and a caller wanting both
//! asks both.
//!
//! # Keyed by magic, which is the only key that separates these four
//!
//! `GLOBALVARS.res`, `INVENTORY`, `savenfo.res` and `PARTYTABLE.res` have no
//! resource type that tells them apart. [`ResourceType`] has no `.res` at all,
//! and as containers they present as [`ResourceType::Gff`], whose own
//! documentation names the `.res` sidecar as one of the things it is the
//! typeless answer for.
//!
//! The container's own magic is what
//! [`FromGff`](rakata_formats::schema::FromGff) already refuses a wrong file on,
//! and it is what a save's tiers keep: a sidecar sits under a filename, an
//! archive entry under a resref, and neither survives as a type.
//!
//! [`ResourceType`]: rakata_core::ResourceType
//! [`ResourceType::Gff`]: rakata_core::ResourceType::Gff

use rakata_formats::schema::{Field, HasSchema};

use crate::from_gff::{GVT_FILE_TYPE, INV_FILE_TYPE, NFO_FILE_TYPE, PT_FILE_TYPE};
use crate::globalvars::GlobalVars;
use crate::inventory::Inv;
use crate::nfo::Nfo;
use crate::partytable::PartyTable;

/// The schema of the view modelling `file_type`, in parts, or `None`.
///
/// `None` for anything this crate does not model, which includes the untyped
/// `GFF ` magic: every reader here accepts it alongside its own, so a `GFF `
/// container could be any of the four and naming one would be a guess. It is
/// also `None` for a module's `IFO`, `ARE` and `GIT`, which live inside a save
/// and are modelled by `rakata-generics` rather than here.
pub fn schema_for(file_type: [u8; 4]) -> Option<&'static [&'static [Field]]> {
    match file_type {
        GVT_FILE_TYPE => Some(GlobalVars::parts()),
        INV_FILE_TYPE => Some(Inv::parts()),
        NFO_FILE_TYPE => Some(Nfo::parts()),
        PT_FILE_TYPE => Some(PartyTable::parts()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::from_gff::GENERIC_FILE_TYPE;

    /// Each magic resolves to the schema of the view whose file carries it.
    ///
    /// Identity against the named view rather than "something came back". Four
    /// arms of the same shape invite a row pointing at the wrong one, and that
    /// failure is silent: a wrong schema still declares fields and still
    /// pre-fills a dialog.
    ///
    /// The magics come from the same constants `FromGff` refuses a wrong
    /// container with, so a view's file cannot be called one thing here and
    /// another there.
    #[test]
    fn every_magic_resolves_to_its_own_view() {
        let declared: [([u8; 4], &'static [&'static [Field]]); 4] = [
            (GVT_FILE_TYPE, GlobalVars::parts()),
            (INV_FILE_TYPE, Inv::parts()),
            (NFO_FILE_TYPE, Nfo::parts()),
            (PT_FILE_TYPE, PartyTable::parts()),
        ];

        for (magic, want) in declared {
            let got = schema_for(magic)
                .unwrap_or_else(|| panic!("`{}` names a view this crate owns", as_text(&magic)));
            assert!(
                std::ptr::eq(got, want),
                "`{}` resolved to another view's schema",
                as_text(&magic)
            );
            assert!(
                want.iter().any(|part| !part.is_empty()),
                "`{}` resolved to a schema declaring nothing",
                as_text(&magic)
            );
        }
    }

    /// The untyped container, and a magic belonging to the other crate, both
    /// answer that this one models nothing.
    #[test]
    fn an_unmodelled_container_answers_nothing_rather_than_guessing() {
        for magic in [GENERIC_FILE_TYPE, *b"UTC ", *b"GIT ", *b"ARE ", *b"IFO "] {
            assert!(
                schema_for(magic).is_none(),
                "`{}` was answered for by a crate that does not model it",
                as_text(&magic)
            );
        }
    }

    /// A magic as text, for a failure message. Lossy on purpose: this only runs
    /// to report a container that was already wrong.
    fn as_text(magic: &[u8; 4]) -> String {
        String::from_utf8_lossy(magic).into_owned()
    }
}
