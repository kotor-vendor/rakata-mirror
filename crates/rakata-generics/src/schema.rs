//! Which of this crate's views models a given container.
//!
//! A caller holding a parsed GFF and no idea what it is cannot name a view, and
//! every schema entry point is generic over one: `T::parts()`,
//! `routes_in::<T>()` and `FieldRoute::field_in::<T>()` all resolve at compile
//! time. A raw tree over a file the user picked at runtime is the caller that
//! cannot supply the `T`.
//!
//! # Keyed by the container's own magic
//!
//! Not by the file extension, and not by [`ResourceType`]. A GFF says what it is
//! in its first four bytes, every reader in this crate already refuses a
//! container whose magic belongs to something else, and the fourcc is the thing
//! that survives a file being renamed, stored in an archive under a resref, or
//! carried inside a save. An extension is a claim about a file; the magic is the
//! file's own claim about itself.
//!
//! [`ResourceType`]: rakata_core::ResourceType

use rakata_formats::schema::{Field, HasSchema};

use crate::{Are, Dlg, Fac, Git, Ifo, Utc, Utd, Ute, Uti, Utm, Utp, Uts, Utt, Utw};

/// The schema of the view modelling `file_type`, in parts, or `None`.
///
/// `None` means this crate models nothing for that container, which is the
/// answer for a format it does not cover and for the untyped `GFF ` magic. The
/// generic container is not a gap in the table: every reader here accepts it
/// alongside its own magic, so a `GFF ` file could be any of them and naming one
/// would be a guess. A caller wanting a schema for such a file has to be told
/// which view to use by something other than the bytes.
///
/// Parts rather than one slice, because that is how a schema holds a type that
/// flattens a shared block, and it is what [`FieldRoute::field_under`] takes.
///
/// [`FieldRoute::field_under`]: rakata_formats::schema::FieldRoute::field_under
pub fn schema_for(file_type: [u8; 4]) -> Option<&'static [&'static [Field]]> {
    Some(match &file_type {
        b"ARE " => Are::parts(),
        b"DLG " => Dlg::parts(),
        b"FAC " => Fac::parts(),
        b"GIT " => Git::parts(),
        b"IFO " => Ifo::parts(),
        b"UTC " => Utc::parts(),
        b"UTD " => Utd::parts(),
        b"UTE " => Ute::parts(),
        b"UTI " => Uti::parts(),
        b"UTM " => Utm::parts(),
        b"UTP " => Utp::parts(),
        b"UTS " => Uts::parts(),
        b"UTT " => Utt::parts(),
        b"UTW " => Utw::parts(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_formats::GENERIC_FILE_TYPE;

    /// Every magic resolves to the schema of the view that magic belongs to.
    ///
    /// Identity against the named view, not merely "something came back". A row
    /// pointing at the wrong view is the mistake fourteen near-identical arms
    /// invite, and it is silent: a `UTC ` file answered with `Utd`'s schema
    /// still hands back a schema, still declares fields, and still pre-fills a
    /// dialog. It would just be the wrong one, and the element-id policy reading
    /// it would write a struct id from another format's list.
    ///
    /// So be clear about what this does not catch: a view added to the crate and
    /// never entered in the table. A written list of magics is blind to a magic
    /// nobody wrote down, nothing enumerates this crate's views, and a caller
    /// meets that case as `None` rather than as a wrong answer.
    #[test]
    fn every_magic_resolves_to_its_own_view() {
        let declared: [([u8; 4], &'static [&'static [Field]]); 14] = [
            (*b"ARE ", Are::parts()),
            (*b"DLG ", Dlg::parts()),
            (*b"FAC ", Fac::parts()),
            (*b"GIT ", Git::parts()),
            (*b"IFO ", Ifo::parts()),
            (*b"UTC ", Utc::parts()),
            (*b"UTD ", Utd::parts()),
            (*b"UTE ", Ute::parts()),
            (*b"UTI ", Uti::parts()),
            (*b"UTM ", Utm::parts()),
            (*b"UTP ", Utp::parts()),
            (*b"UTS ", Uts::parts()),
            (*b"UTT ", Utt::parts()),
            (*b"UTW ", Utw::parts()),
        ];

        for (magic, want) in declared {
            let got = schema_for(magic)
                .unwrap_or_else(|| panic!("`{}` names a view this crate exports", as_text(&magic)));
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

    /// A magic belonging to somewhere else, and the untyped container, both
    /// answer that this crate models nothing.
    ///
    /// `GFF ` is the one worth pinning. Every reader here accepts it as well as
    /// its own magic, so the pull is to treat it as a wildcard and hand back
    /// something. Which view it would be is unknowable from the bytes.
    #[test]
    fn an_unmodelled_container_answers_nothing_rather_than_guessing() {
        for magic in [
            &GENERIC_FILE_TYPE,
            b"NFO ",
            b"PT  ",
            b"GVT ",
            b"INV ",
            b"BIC ",
            b"\0\0\0\0",
        ] {
            assert!(
                schema_for(*magic).is_none(),
                "`{}` was answered for by a crate that does not model it",
                as_text(magic)
            );
        }
    }

    /// A magic as text, for a failure message. Lossy on purpose: this only runs
    /// to report a container that was already wrong.
    fn as_text(magic: &[u8; 4]) -> String {
        String::from_utf8_lossy(magic).into_owned()
    }
}
