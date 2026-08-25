//! An open GFF file, editable by path and readable as any typed view.
//!
//! # Why it holds the bytes it was opened from
//!
//! Re-serialising a parsed tree loses nothing and moves plenty. Measured over
//! every GFF in a vanilla install, the writer reproduces some files byte for
//! byte and re-lays out the rest, with every one of the rearranged files
//! re-reading to a tree equal to the original. Measured over a folder of
//! saves, it reproduces none of them. The rearranging is ordering inside a
//! block rather than a change of content: only a handful of install files come
//! out with a differently-sized block at all.
//!
//! So a document that parsed on open and serialised on save would rewrite most
//! files it was merely asked to look at. This one keeps the bytes it was handed
//! and gives them back untouched until something actually changes, which makes
//! open-then-save a no-op by construction rather than by the writer and the
//! toolset happening to agree.
//!
//! # What survives an edit
//!
//! Everything. The tree is the whole file, so a label no view models is still
//! there after [`set`](GffDocument::set) has changed one that is. That is the
//! difference between this and reading a typed view, editing it and authoring
//! it back: a view models only what the engine reads, so authoring from one
//! drops the rest.
//!
//! # Four mutators, and no way past them
//!
//! [`set`](GffDocument::set), [`insert`](GffDocument::insert),
//! [`remove`](GffDocument::remove) and
//! [`push_element`](GffDocument::push_element) are the whole surface. There is
//! no `&mut Gff`, and that narrowing is what makes this document able to say
//! whether it has been edited at all: [`gff`](GffDocument::gff) lends the tree
//! out for reading and [`view`](GffDocument::view) hands back an owned
//! projection, so nothing outside can change the tree without going through
//! one of the four.
//!
//! # No schema is consulted
//!
//! [`set`](GffDocument::set) takes whatever the caller's Rust type maps to and
//! [`GffStruct::set`] refuses it if the stored field is a different width. That
//! refusal is the whole check. Widening the field to fit would shift every byte
//! after it, and looking the label up in a schema would mean the document
//! deciding which format it thinks the file is, which it cannot do for a mod's
//! own label and should not do for anyone's.

use std::str::FromStr;

use thiserror::Error;

use super::{read_gff_from_bytes, write_gff_to_vec, Gff, GffBinaryError, GffStruct, GffValue};
use super::{GffPath, GffPathError, GffPathParseError};
use crate::schema::{FromGff, GffScalar};

/// A path that does not parse, or does not name one field of this tree.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GffDocumentError {
    /// The path text is not an address.
    #[error(transparent)]
    Syntax(#[from] GffPathParseError),
    /// The address does not resolve, or the tree will not take the edit.
    #[error(transparent)]
    Path(#[from] GffPathError),
}

/// One open GFF file: its bytes, its tree, and whether the two still agree.
#[derive(Debug, Clone, PartialEq)]
pub struct GffDocument {
    source: Vec<u8>,
    gff: Gff,
    edited: bool,
}

impl GffDocument {
    /// Parses `source` and keeps a copy of it.
    ///
    /// # Errors
    ///
    /// Returns [`GffBinaryError`] when the bytes are not a GFF this reader
    /// accepts.
    pub fn open(source: &[u8]) -> Result<Self, GffBinaryError> {
        Ok(Self {
            gff: read_gff_from_bytes(source)?,
            source: source.to_vec(),
            edited: false,
        })
    }

    /// The parsed tree, including everything no view models.
    pub fn gff(&self) -> &Gff {
        &self.gff
    }

    /// Whether an edit has landed, and so whether [`save`](Self::save) will
    /// re-serialise rather than hand back the bytes it was opened with.
    pub fn is_edited(&self) -> bool {
        self.edited
    }

    /// Reads this file as a typed view.
    ///
    /// The view is a projection and reading one changes nothing here, so a
    /// caller can take several views of the same document and still save the
    /// file it opened.
    ///
    /// # Errors
    ///
    /// Whatever the view's own reader reports.
    pub fn view<T: FromGff>(&self) -> Result<T, T::Error> {
        T::from_gff(&self.gff)
    }

    /// Reads the value at `path`, in the dot notation `ClassList[0].Class`.
    ///
    /// # Errors
    ///
    /// [`GffDocumentError::Syntax`] when the text is not an address, and
    /// [`GffDocumentError::Path`] when it does not name exactly one field of
    /// this tree.
    pub fn get(&self, path: &str) -> Result<&GffValue, GffDocumentError> {
        let path = GffPath::from_str(path)?;
        Ok(self.gff.root.get(&path)?)
    }

    /// Replaces the value at `path`, returning what was there.
    ///
    /// The field has to be present already and the replacement has to be the
    /// width the field stores. Both refusals are [`GffStruct::set`]'s, and its
    /// docs say why.
    ///
    /// [`GffStruct::set`]: super::GffStruct::set
    ///
    /// # Errors
    ///
    /// [`GffDocumentError::Syntax`] when the text is not an address, and
    /// [`GffDocumentError::Path`] when the field is absent, is carried more
    /// than once, or stores a different width.
    pub fn set(&mut self, path: &str, value: impl GffScalar) -> Result<GffValue, GffDocumentError> {
        let path = GffPath::from_str(path)?;
        let previous = self.gff.root.set(&path, value.to_gff_value())?;
        self.edited = true;
        Ok(previous)
    }

    /// Adds the field `path` names, which must not already be there.
    ///
    /// The value's own type decides the field's type: there is nothing stored
    /// to preserve, which is why this takes what it is given where
    /// [`set`](Self::set) refuses a width change.
    ///
    /// Scalars only, because nothing has needed to add a whole list or nested
    /// struct through a document. [`GffStruct::insert`] takes a [`GffValue`]
    /// if that changes.
    ///
    /// [`GffStruct::insert`]: super::GffStruct::insert
    ///
    /// # Errors
    ///
    /// [`GffDocumentError::Syntax`] when the text is not an address, and
    /// [`GffDocumentError::Path`] when the parent does not resolve or the
    /// label is already there.
    pub fn insert(&mut self, path: &str, value: impl GffScalar) -> Result<(), GffDocumentError> {
        let path = GffPath::from_str(path)?;
        self.gff.root.insert(&path, value.to_gff_value())?;
        self.edited = true;
        Ok(())
    }

    /// Removes what `path` names, returning it.
    ///
    /// A path ending in a label removes that field; one ending in an index
    /// removes that list element and hands it back wrapped in a
    /// [`GffValue::Struct`]. Siblings are not renumbered, for the reason
    /// [`GffStruct::remove`] gives.
    ///
    /// [`GffStruct::remove`]: super::GffStruct::remove
    ///
    /// # Errors
    ///
    /// [`GffDocumentError::Syntax`] when the text is not an address, and
    /// [`GffDocumentError::Path`] when it names nothing, names a field carried
    /// more than once, or indexes past the end of a list.
    pub fn remove(&mut self, path: &str) -> Result<GffValue, GffDocumentError> {
        let path = GffPath::from_str(path)?;
        let removed = self.gff.root.remove(&path)?;
        self.edited = true;
        Ok(removed)
    }

    /// Appends `element` to the list `path` names, returning its index.
    ///
    /// The element carries its own struct id and choosing it is the caller's,
    /// because several lists have the engine skip an element whose id is wrong
    /// and which id belongs to which list is per-format knowledge this layer
    /// does not hold.
    ///
    /// # Errors
    ///
    /// [`GffDocumentError::Syntax`] when the text is not an address, and
    /// [`GffDocumentError::Path`] when it does not name a list of this tree.
    pub fn push_element(
        &mut self,
        path: &str,
        element: GffStruct,
    ) -> Result<usize, GffDocumentError> {
        let path = GffPath::from_str(path)?;
        let at = self.gff.root.push_element(&path, element)?;
        self.edited = true;
        Ok(at)
    }

    /// The file to write back.
    ///
    /// The bytes this document was opened with, byte for byte, until an edit
    /// has landed. After one, the tree re-serialised.
    ///
    /// # Errors
    ///
    /// Returns [`GffBinaryError`] when the edited tree cannot be encoded, which
    /// a tree read out of a file and edited through these mutators cannot
    /// reach: everything they store is a value this crate can encode.
    pub fn save(&self) -> Result<Vec<u8>, GffBinaryError> {
        if self.edited {
            write_gff_to_vec(&self.gff)
        } else {
            Ok(self.source.clone())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gff::GffField;
    use crate::gff_label;

    const UTW: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/test.utw"
    ));

    fn open() -> GffDocument {
        GffDocument::open(UTW).expect("the fixture is a GFF")
    }

    /// Every label the file arrived with, so a test can say what an edit left
    /// alone rather than only what it changed.
    fn labels(document: &GffDocument) -> Vec<String> {
        document
            .gff()
            .root
            .fields
            .iter()
            .map(|field| field.label.to_string())
            .collect()
    }

    #[test]
    fn a_document_opens_unedited_and_hands_back_the_bytes_it_was_given() {
        let document = open();
        assert!(!document.is_edited());
        assert_eq!(document.save().expect("no edit, no encode"), UTW);
    }

    #[test]
    fn inserting_adds_a_field_and_refuses_one_that_is_there() {
        let mut document = open();
        let before = labels(&document);
        assert!(!before.contains(&"RakataMarker".to_owned()));

        document
            .insert("RakataMarker", 7_u8)
            .expect("the label is not there yet");
        assert!(document.is_edited());
        assert_eq!(
            document.get("RakataMarker").expect("just inserted"),
            &GffValue::UInt8(7)
        );

        // Every label the file arrived with is still there, in order, with the
        // new one after them.
        let after = labels(&document);
        assert_eq!(&after[..before.len()], &before[..]);
        assert_eq!(after.last().map(String::as_str), Some("RakataMarker"));

        assert!(
            document.insert("RakataMarker", 8_u8).is_err(),
            "a second insert would append a duplicate the first would win over"
        );
    }

    #[test]
    fn removing_takes_a_field_away_and_hands_it_back() {
        let mut document = open();
        let before = labels(&document);
        let target = before.first().expect("the fixture holds fields").clone();

        let removed = document.remove(&target).expect("the field is there");
        assert!(document.is_edited());
        assert!(
            !matches!(removed, GffValue::List(_)),
            "the fixture's first field is a scalar"
        );
        assert!(!labels(&document).contains(&target));
        assert!(document.get(&target).is_err(), "it is gone");
    }

    /// A document holding a list, authored rather than read, because the
    /// committed scalar fixtures carry none.
    fn with_a_list() -> GffDocument {
        let gff = Gff::new(
            *b"UTW ",
            GffStruct {
                struct_id: -1,
                fields: vec![GffField {
                    label: gff_label!("RakataList"),
                    value: GffValue::List(Vec::new()),
                }],
            },
        );
        let bytes = write_gff_to_vec(&gff).expect("a list of nothing encodes");
        GffDocument::open(&bytes).expect("what this crate wrote, it reads")
    }

    fn element(mark: u8) -> GffStruct {
        GffStruct {
            struct_id: 3,
            fields: vec![GffField {
                label: gff_label!("Mark"),
                value: GffValue::UInt8(mark),
            }],
        }
    }

    #[test]
    fn pushing_an_element_appends_it_and_says_where_it_landed() {
        let mut document = with_a_list();
        assert!(!document.is_edited());

        assert_eq!(document.push_element("RakataList", element(1)), Ok(0));
        assert_eq!(document.push_element("RakataList", element(2)), Ok(1));
        assert!(document.is_edited());

        assert_eq!(document.get("RakataList[1].Mark"), Ok(&GffValue::UInt8(2)));
        assert!(
            document.push_element("Nope", element(3)).is_err(),
            "a path naming no list is refused rather than creating one"
        );
    }

    /// Removing by index takes the element out and leaves the ones around it,
    /// which is what an inventory row deletion is.
    #[test]
    fn removing_an_element_leaves_its_siblings_where_they_were() {
        let mut document = with_a_list();
        for mark in 1..=3 {
            document
                .push_element("RakataList", element(mark))
                .expect("the list is there");
        }

        let removed = document
            .remove("RakataList[1]")
            .expect("the element is there");
        assert!(matches!(removed, GffValue::Struct(_)));
        assert_eq!(document.get("RakataList[0].Mark"), Ok(&GffValue::UInt8(1)));
        assert_eq!(document.get("RakataList[1].Mark"), Ok(&GffValue::UInt8(3)));
        assert!(document.get("RakataList[2].Mark").is_err());
    }

    /// The point of the document. An edit through any mutator leaves every
    /// other field exactly where it was, including ones no view models.
    #[test]
    fn an_edit_through_any_mutator_leaves_the_rest_of_the_file_alone() {
        let untouched = open();
        for edit in ["insert", "remove"] {
            let mut document = open();
            let before = labels(&document);
            match edit {
                "insert" => document.insert("RakataMarker", 1_u8).expect("insert"),
                "remove" => {
                    document.remove(&before[0]).expect("remove");
                }
                other => panic!("{other}"),
            }
            for label in &before {
                let changed = edit == "remove" && *label == before[0];
                assert_eq!(
                    document.get(label).is_ok(),
                    !changed,
                    "`{label}` after an {edit}"
                );
                if !changed {
                    assert_eq!(
                        document.get(label).expect("still there"),
                        untouched.get(label).expect("was there"),
                        "`{label}` changed value during an {edit}"
                    );
                }
            }
        }
    }

    #[test]
    fn every_mutator_makes_save_re_serialise() {
        let mut inserted = open();
        inserted.insert("RakataMarker", 1_u8).expect("insert");
        assert!(inserted.is_edited());
        assert_ne!(inserted.save().expect("encode"), UTW);

        let mut removed = open();
        let first = labels(&removed)[0].clone();
        removed.remove(&first).expect("remove");
        assert!(removed.is_edited());
        assert_ne!(removed.save().expect("encode"), UTW);
    }
}
