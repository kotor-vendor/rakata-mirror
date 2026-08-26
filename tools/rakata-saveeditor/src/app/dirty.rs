//! Whether a thing on screen has an unsaved change under it.
//!
//! # Derived, never flagged
//!
//! Every answer here is read out of the document's own change map. Nothing
//! sets an "I edited this" bit, because a second source of truth about what
//! changed is the same failure as two documents over one file, relocated into
//! the user's head.
//!
//! Deriving it also means it cannot lie in the one direction that matters. The
//! map drops an entry when a value comes back to what the file held, so a field
//! set and set back stops being marked with nobody doing any bookkeeping.
//!
//! # A field and a document are two different lookups
//!
//! A change map belongs to one document, so "has this field changed" is a
//! lookup in a map, and "has this file changed" is a question about the session
//! that holds the maps. They read alike and neither answers the other.

use rakata_formats::{Change, GffDocument, GffPath};

use crate::session::{DocumentId, SaveSession};

/// Whether the value at exactly this address differs from the opened file.
///
/// The field-level marker. `None` when nothing at that address changed, and the
/// change itself when something did, because a marked field also wants to show
/// what the file held and offer to put it back.
pub(super) fn at<'a>(document: &'a GffDocument, path: &GffPath) -> Option<&'a Change> {
    document.changes().get(path)
}

/// Whether this file has anything waiting to be written.
///
/// The document-level marker, for a tab strip or a module picker. The range
/// above does not answer this: a change map belongs to one document, so "which
/// files changed" is a question about the session rather than about any map.
///
/// `false` for a file no panel has opened yet, which is correct rather than
/// unknown: a document nobody opened cannot have been edited.
pub(super) fn in_document(session: &SaveSession, id: &DocumentId) -> bool {
    session.edited().any(|(candidate, _)| candidate == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;
    use std::str::FromStr as _;

    use rakata_extract::GameVfs;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

    fn nfo() -> DocumentId {
        DocumentId::Sidecar("savenfo.res".to_owned())
    }

    fn session() -> SaveSession {
        SaveSession::open(
            PathBuf::from(FIXTURES).join("000000 - QUICKSAVE"),
            GameVfs::new(),
        )
        .expect("the fixture mounts")
    }

    fn path(text: &str) -> GffPath {
        GffPath::from_str(text).expect("an address")
    }

    /// A field is marked at its own address and nowhere else, and stops being
    /// marked when it comes back to what the file held.
    #[test]
    fn a_field_is_marked_only_while_it_differs() {
        let mut session = session();
        let document = session.document(&nfo()).expect("a savenfo");
        let before = document.get("SAVEGAMENAME").expect("a name").clone();

        assert!(at(document, &path("SAVEGAMENAME")).is_none());
        document
            .set("SAVEGAMENAME", "edited".to_owned())
            .expect("a field");

        let marked = at(document, &path("SAVEGAMENAME")).expect("marked");
        assert_eq!(
            marked.before.as_ref(),
            Some(&before),
            "the file's own value"
        );
        assert!(at(document, &path("AREANAME")).is_none(), "a neighbour");

        document
            .set_at(&path("SAVEGAMENAME"), before)
            .expect("back");
        assert!(
            at(document, &path("SAVEGAMENAME")).is_none(),
            "the mark outlived the change"
        );
    }

    /// A document is marked as a whole, which is a different lookup from the
    /// range and answers for a file rather than for an address.
    #[test]
    fn a_document_is_marked_apart_from_any_address_in_it() {
        let mut session = session();
        assert!(!in_document(&session, &nfo()), "nothing opened yet");

        session.document(&nfo()).expect("a savenfo");
        assert!(!in_document(&session, &nfo()), "opened is not edited");

        session
            .document(&nfo())
            .expect("a savenfo")
            .set("SAVEGAMENAME", "edited".to_owned())
            .expect("a field");
        assert!(in_document(&session, &nfo()));
    }
}
