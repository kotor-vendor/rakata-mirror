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

use super::{read_gff_from_bytes, write_gff_to_vec, Gff, GffBinaryError, GffValue};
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

    /// The file to write back.
    ///
    /// The bytes this document was opened with, byte for byte, until an edit
    /// has landed. After one, the tree re-serialised.
    ///
    /// # Errors
    ///
    /// Returns [`GffBinaryError`] when the edited tree cannot be encoded, which
    /// a tree read out of a file and edited through [`set`](Self::set) cannot
    /// reach: `set` refuses a width change and every other value came off disk.
    pub fn save(&self) -> Result<Vec<u8>, GffBinaryError> {
        if self.edited {
            write_gff_to_vec(&self.gff)
        } else {
            Ok(self.source.clone())
        }
    }
}
