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
//! # Three lookups, and none of them answers the others
//!
//! A field is an address in one map. A container is a range over that map, and
//! it exists because a changed field inside a collapsed node is invisible
//! exactly when it matters most. A whole document is a question about the
//! session rather than about any map. They read alike and none substitutes for
//! another.

use rakata_formats::{Change, GffDocument, GffPath, GffPathSegment, GffValue};

use crate::session::{DocumentId, SaveSession};

/// Whether the value at exactly this address differs from the opened file.
///
/// The field-level marker. `None` when nothing at that address changed, and the
/// change itself when something did, because a marked field also wants to show
/// what the file held and offer to put it back.
pub(super) fn at<'a>(document: &'a GffDocument, path: &GffPath) -> Option<&'a Change> {
    document.changes().get(path)
}

/// Whether anything at or beneath this address differs from the opened file.
///
/// The container marker. A range rather than a scan: the change map is ordered
/// by address, and an address's descendants sort contiguously after it with
/// nothing able to sort between, so the first entry from the address onwards
/// either lies under it or the whole subtree is clean.
///
/// Segment-wise rather than on the rendered text, which is the part that is
/// easy to get wrong. `FooBar` starts with the string `Foo` and is not under
/// it, and taking the text prefix would mark a container because of a sibling
/// whose name happens to begin the same way.
pub(super) fn under(document: &GffDocument, path: &GffPath) -> bool {
    document
        .changes()
        .range(path.clone()..)
        .next()
        .is_some_and(|(candidate, _)| candidate.starts_with(path))
}

/// Whether the struct id of the list element `at` names has moved.
///
/// Derived rather than recorded, because a struct-id change lands on the list:
/// a `Change` holds a `GffValue` and no value in the tree stands for one
/// element. Without this the tree would mark the list and leave the element
/// unmarked, which reads as the panel disagreeing with what the user just did.
///
/// Answers `false` where the derivation is not sound rather than guessing. If
/// the list has gained or lost elements then `before[i]` and the element now at
/// `i` are not the same element, since a removal shifts every sibling after it,
/// and comparing them would report a move nobody made. The list itself is
/// marked in that case, so the element still sits inside something marked and
/// only the resolution is coarser than the action.
pub(super) fn element_id_moved(document: &GffDocument, at: &GffPath) -> bool {
    let (Some(GffPathSegment::Index(index)), Some(list)) = (at.segments().last(), at.parent())
    else {
        return false;
    };
    let Some(change) = document.changes().get(&list) else {
        return false;
    };
    let (Some(GffValue::List(before)), Some(GffValue::List(current))) =
        (&change.before, &change.current)
    else {
        return false;
    };
    if before.len() != current.len() {
        return false;
    }
    match (before.get(*index), current.get(*index)) {
        (Some(was), Some(now)) => was.struct_id != now.struct_id,
        _ => false,
    }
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

    /// A container is marked by what is under it, and a sibling whose name
    /// merely starts the same way does not count.
    ///
    /// The fixture's own tree is flat, so the shapes are built here. What is
    /// under test is the lookup rather than the file.
    #[test]
    fn a_container_is_marked_by_its_descendants_and_not_by_a_namesake() {
        use rakata_formats::{gff_label, GffStruct, GffValue};

        let mut inner = GffStruct::new(0);
        inner.push_field(gff_label!("Deep"), GffValue::UInt8(1));
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("Foo"), GffValue::Struct(Box::new(inner)));
        root.push_field(gff_label!("FooBar"), GffValue::UInt8(0));
        let bytes = rakata_formats::write_gff_to_vec(&rakata_formats::Gff {
            file_type: *b"IFO ",
            root,
        })
        .expect("a tree this small encodes");
        let mut document = GffDocument::open(&bytes).expect("it reads back");

        assert!(!under(&document, &path("Foo")), "clean to start");

        // Editing the namesake must not mark the container.
        document.set("FooBar", 9_u8).expect("a field");
        assert!(
            !under(&document, &path("Foo")),
            "a sibling that shares a prefix marked the container"
        );

        document.set("Foo.Deep", 9_u8).expect("a field under it");
        assert!(under(&document, &path("Foo")), "a real descendant");
        // And the container's own address is not itself a changed field.
        assert!(at(&document, &path("Foo")).is_none());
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
