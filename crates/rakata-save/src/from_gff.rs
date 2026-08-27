//! The save-domain views, behind the crate-wide [`FromGff`] bound.
//!
//! Each takes a root struct where the trait takes a whole container, and
//! the container is what carries the fourcc. So the trait impl is where a
//! sidecar can tell it was handed the wrong file, which the inherent readers
//! never could: a root struct on its own says nothing about which file it came
//! out of.

use std::fmt;

use thiserror::Error;

use rakata_formats::schema::FromGff;
use rakata_formats::Gff;

use crate::globalvars::GlobalVars;
use crate::inventory::Inv;
use crate::nfo::Nfo;
use crate::partytable::PartyTable;

/// The magic `GLOBALVARS.res` carries.
pub(crate) const GVT_FILE_TYPE: [u8; 4] = *b"GVT ";
/// The magic `INVENTORY` carries. It appears on nothing else.
pub(crate) const INV_FILE_TYPE: [u8; 4] = *b"INV ";
/// The magic `savenfo.res` carries.
pub(crate) const NFO_FILE_TYPE: [u8; 4] = *b"NFO ";
/// The magic `PARTYTABLE.res` carries.
pub(crate) const PT_FILE_TYPE: [u8; 4] = *b"PT  ";

/// The untyped container every GFF reader in the workspace also accepts.
pub(crate) const GENERIC_FILE_TYPE: [u8; 4] = *b"GFF ";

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

/// Points the trait at the inherent reader of each sidecar named, behind a
/// check that the container is the one that view belongs to.
///
/// The inherent reader is `from_root` rather than a second `from_gff`. Two
/// functions differing only in argument type, one checking the container and
/// one unable to, is a distinction invisible at a call site holding both.
macro_rules! reads_from_root {
    ($($view:ty => $file_type:expr),+ $(,)?) => {$(
        impl FromGff for $view {
            type Error = WrongFileType;

            fn from_gff(gff: &Gff) -> Result<Self, Self::Error> {
                if gff.file_type != $file_type && gff.file_type != GENERIC_FILE_TYPE {
                    return Err(WrongFileType {
                        expected: $file_type,
                        found: gff.file_type,
                    });
                }
                Ok(<$view>::from_root(&gff.root))
            }
        }
    )+};
}

reads_from_root! {
    GlobalVars => GVT_FILE_TYPE,
    Inv => INV_FILE_TYPE,
    Nfo => NFO_FILE_TYPE,
    PartyTable => PT_FILE_TYPE,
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

    #[test]
    fn a_sidecar_refuses_a_container_that_is_not_its_own() {
        let doc = GffDocument::open(TEST_UTC).expect("the UTC fixture is a GFF");

        let error = doc
            .view::<Nfo>()
            .expect_err("a creature blueprint is not a savenfo");
        assert_eq!(
            error,
            WrongFileType {
                expected: NFO_FILE_TYPE,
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
