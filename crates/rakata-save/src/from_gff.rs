//! The save-domain views, behind the crate-wide [`FromGff`] bound.
//!
//! Each takes a root struct where the trait takes a whole container, and
//! the container is what carries the fourcc. So the trait impl is where a
//! sidecar can tell it was handed the wrong file, which the inherent readers
//! never could: a root struct on its own says nothing about which file it came
//! out of.

use std::fmt;

use thiserror::Error;

use rakata_formats::schema::{Field, FromGff, HasSchema};
use rakata_formats::{Gff, GENERIC_FILE_TYPE};

use crate::globalvars::GlobalVars;
use crate::inventory::Inv;
use crate::nfo::Nfo;
use crate::partytable::PartyTable;

/// A sidecar view read out of a container belonging to something else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("expected a `{}` or `{}` container, found `{}`", Fourcc(*expected), Fourcc(GENERIC_FILE_TYPE), Fourcc(*found))]
pub struct WrongFileType {
    /// The magic this view's own file carries.
    pub expected: [u8; 4],
    /// The magic the container actually carried.
    pub found: [u8; 4],
}

/// Renders a four-byte magic as the text it is meant to be.
///
/// `Debug` on a `[u8; 4]` prints four decimal numbers, which is the wrong
/// answer to "which file did I hand it": nobody recognises `UTC ` as
/// `[85, 84, 67, 32]`.
struct Fourcc([u8; 4]);

impl fmt::Display for Fourcc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Lossy rather than an error: this only ever runs to report a file that
        // was already wrong, and a container holding arbitrary bytes there is
        // exactly the case worth printing.
        write!(f, "{}", String::from_utf8_lossy(&self.0))
    }
}

/// Declares this crate's sidecars, and emits what each of them owes.
///
/// The trait impl points at the inherent reader behind a check that the
/// container is the one that view belongs to. The inherent reader is
/// `from_root` rather than a second `from_gff`: two functions differing only in
/// argument type, one checking the container and one unable to, is a
/// distinction invisible at a call site holding both. So unlike the blueprint
/// views, whose own readers take a whole container and guard themselves, the
/// guard here has nowhere else to live.
///
/// [`schema_for`] comes out of the same rows, which is what stops a sidecar
/// being modelled and then left out of the lookup.
macro_rules! sidecars {
    ($($view:ty => $magic:literal;)+) => {
        $(
            impl FromGff for $view {
                type Error = WrongFileType;

                const MAGIC: [u8; 4] = *$magic;

                fn from_gff(gff: &Gff) -> Result<Self, Self::Error> {
                    if gff.file_type != Self::MAGIC && gff.file_type != GENERIC_FILE_TYPE {
                        return Err(WrongFileType {
                            expected: Self::MAGIC,
                            found: gff.file_type,
                        });
                    }
                    Ok(<$view>::from_root(&gff.root))
                }
            }
        )+

        /// The schema of the view modelling `file_type`, in parts, or `None`.
        ///
        /// The save-side half of a question `rakata-generics` answers for the
        /// blueprint and area formats. Two tables rather than one, because
        /// `rakata-lint` depends on generics and not on this crate: a table
        /// there naming a view it does not own would put the answer somewhere
        /// half its readers cannot see.
        ///
        /// # Keyed by magic, which is the only key that separates these four
        ///
        /// `GLOBALVARS.res`, `INVENTORY`, `savenfo.res` and `PARTYTABLE.res`
        /// have no resource type that tells them apart.
        /// [`ResourceType`](rakata_core::ResourceType) has no `.res` at all, and
        /// as containers they present as
        /// [`ResourceType::Gff`](rakata_core::ResourceType::Gff), whose own
        /// documentation names the `.res` sidecar as one of the things it is
        /// the typeless answer for. A save's tiers do not preserve a type
        /// either: a sidecar sits under a filename and an archive entry under a
        /// resref.
        ///
        /// `None` for anything this crate does not model, which includes the
        /// untyped magic every reader here also accepts, and a module's `IFO`,
        /// `ARE` and `GIT`, which live inside a save and belong to the other
        /// crate.
        pub fn schema_for(file_type: [u8; 4]) -> Option<&'static [&'static [Field]]> {
            match file_type {
                $(<$view as FromGff>::MAGIC => Some(<$view>::parts()),)+
                _ => None,
            }
        }

        #[cfg(test)]
        /// Every sidecar this crate declares, for a test that has to visit all.
        const DECLARED: &[([u8; 4], &str)] = &[$((*$magic, stringify!($view)),)+];
    };
}

sidecars! {
    GlobalVars => b"GVT ";
    Inv => b"INV ";
    Nfo => b"NFO ";
    PartyTable => b"PT  ";
}

#[cfg(test)]
mod tests {
    use rakata_formats::{read_gff_from_bytes, write_gff_to_vec, GffDocument};

    use super::*;

    const SAVENFO: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/saves/000007 - Game6/savenfo.res"
    ));
    const PARTYTABLE: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/saves/000007 - Game6/PARTYTABLE.res"
    ));
    const GLOBALVARS: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/saves/000007 - Game6/GLOBALVARS.res"
    ));

    /// A container none of the three belongs to.
    const TEST_UTC: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.utc"
    ));

    #[test]
    fn each_sidecar_reads_its_own_file() {
        let nfo: Nfo = GffDocument::open(SAVENFO)
            .expect("savenfo.res is a GFF")
            .view()
            .expect("and it is an NFO");
        assert!(
            !nfo.last_module.is_empty(),
            "the fixture names the module it was saved in"
        );

        let party: PartyTable = GffDocument::open(PARTYTABLE)
            .expect("PARTYTABLE.res is a GFF")
            .view()
            .expect("and it is a PT");
        assert_eq!(
            party,
            PartyTable::from_root(&read_gff_from_bytes(PARTYTABLE).expect("parse").root)
        );

        let globals: GlobalVars = GffDocument::open(GLOBALVARS)
            .expect("GLOBALVARS.res is a GFF")
            .view()
            .expect("and it is a GVT");
        assert_eq!(
            globals,
            GlobalVars::from_root(&read_gff_from_bytes(GLOBALVARS).expect("parse").root)
        );
    }

    /// Every sidecar on the roster is reachable through the lookup.
    ///
    /// The one thing the macro cannot enforce. Both sides of a row come from
    /// `$view`, so a magic cannot be paired with another view's schema, and a
    /// row cannot reach the trait impl without reaching the table. What no
    /// amount of generation catches is a sidecar modelled here and never added
    /// to the roster, which a caller meets as `None` rather than as a wrong
    /// answer.
    #[test]
    fn every_declared_sidecar_resolves_to_a_schema() {
        for (magic, view) in DECLARED {
            let parts = schema_for(*magic)
                .unwrap_or_else(|| panic!("`{view}` is on the roster and answered nothing"));
            assert!(
                parts.iter().any(|part| !part.is_empty()),
                "`{view}` resolved to a schema declaring nothing"
            );
        }
    }

    /// A container this crate does not model answers nothing, including the
    /// untyped magic its own readers accept and the other crate's formats.
    #[test]
    fn an_unmodelled_container_answers_nothing() {
        for magic in [GENERIC_FILE_TYPE, *b"UTC ", *b"GIT ", *b"ARE ", *b"IFO "] {
            assert!(
                schema_for(magic).is_none(),
                "`{}` was answered for by a crate that does not model it",
                Fourcc(magic)
            );
        }
    }

    #[test]
    fn a_sidecar_refuses_a_container_that_is_not_its_own() {
        let doc = GffDocument::open(TEST_UTC).expect("the UTC fixture is a GFF");

        let error = doc
            .view::<Nfo>()
            .expect_err("a creature blueprint is not a savenfo");
        assert_eq!(
            error,
            WrongFileType {
                expected: <Nfo as FromGff>::MAGIC,
                found: *b"UTC ",
            }
        );
        assert_eq!(
            error.to_string(),
            "expected a `NFO ` or `GFF ` container, found `UTC `"
        );

        assert!(doc.view::<PartyTable>().is_err());
        assert!(doc.view::<GlobalVars>().is_err());
    }

    /// The generic form is what the blueprint views accept alongside their own
    /// magic, so the sidecars do too. Without this the second arm of the check
    /// would never run.
    #[test]
    fn the_generic_container_is_accepted() {
        let mut gff = read_gff_from_bytes(SAVENFO).expect("parse");
        gff.file_type = GENERIC_FILE_TYPE;
        let retyped = write_gff_to_vec(&gff).expect("encode");

        let nfo: Nfo = GffDocument::open(&retyped)
            .expect("parse")
            .view()
            .expect("a `GFF ` container is still readable");
        assert_eq!(nfo, Nfo::from_root(&gff.root));
    }
}
