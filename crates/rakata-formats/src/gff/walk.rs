//! Every value in a tree, with the address it sits at.
//!
//! # Why this is here rather than in each consumer
//!
//! Three callers want the same traversal: a panel drawing the raw tree, a
//! search over it, and a cross-reference tool asking where a resource is
//! named. Written three times it goes wrong in the same two places each time,
//! nested lists and struct-typed fields, and the three drift apart quietly
//! because each is only ever checked against whatever its author had open.
//!
//! # The addresses are the ones everything else is keyed by
//!
//! A yielded [`GffPath`] is the same address
//! [`GffDocument::changes`](crate::GffDocument::changes) keys its map by and
//! `rakata-lint` anchors a finding on. So a search hit, a change row and a
//! diagnostic are one kind of key, and a consumer holding any of the three can
//! navigate to the others without translating.
//!
//! That is worth more than it sounds. It is also the thing most likely to rot,
//! which is why the test beside this resolves every path the walk produces
//! back through [`GffStruct::get`] and compares the value.

use super::{GffPath, GffPathSegment, GffStruct, GffValue};

/// A pending struct: where it sits, what it is, and how far through it we are.
type Frame<'a> = (GffPath, &'a GffStruct, usize);

/// Every value in a GFF tree, in the order the file carries them.
///
/// Built by [`GffStruct::walk`].
#[derive(Debug, Clone)]
pub struct GffWalk<'a> {
    /// Innermost last. A struct is pushed when its own field is yielded, so
    /// the next step descends into it before moving on to a sibling.
    stack: Vec<Frame<'a>>,
}

impl<'a> Iterator for GffWalk<'a> {
    type Item = (GffPath, &'a GffValue);

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            // The struct reference is copied out of the frame so what it lends
            // outlives the borrow of the stack, which the push below needs.
            let (structure, at, path) = {
                let frame = self.stack.last_mut()?;
                let Some(field) = frame.1.fields.get(frame.2) else {
                    self.stack.pop();
                    continue;
                };
                let path = frame.0.then(GffPathSegment::Field(field.label));
                let at = frame.2;
                frame.2 += 1;
                (frame.1, at, path)
            };

            let value = &structure.fields[at].value;
            match value {
                GffValue::Struct(nested) => self.stack.push((path.clone(), nested, 0)),
                // Reversed, because the stack is taken from the back and the
                // elements have to come out in the order the list holds them.
                GffValue::List(elements) => {
                    for (index, element) in elements.iter().enumerate().rev() {
                        self.stack
                            .push((path.then(GffPathSegment::Index(index)), element, 0));
                    }
                }
                // Every other value is a leaf. Named rather than swept up so
                // that a field type added to the wire set has to be looked at
                // here instead of silently becoming one.
                GffValue::UInt8(_)
                | GffValue::Int8(_)
                | GffValue::UInt16(_)
                | GffValue::Int16(_)
                | GffValue::UInt32(_)
                | GffValue::Int32(_)
                | GffValue::UInt64(_)
                | GffValue::Int64(_)
                | GffValue::Single(_)
                | GffValue::Double(_)
                | GffValue::String(_)
                | GffValue::ResRef(_)
                | GffValue::LocalizedString(_)
                | GffValue::Binary(_)
                | GffValue::Vector3(_)
                | GffValue::Vector4(_) => {}
            }
            return Some((path, value));
        }
    }
}

impl GffStruct {
    /// Every value beneath this struct, with the address it sits at.
    ///
    /// Depth first in the order the file holds its fields, so a consumer
    /// printing the sequence gets the tree as it is laid out rather than
    /// sorted into something else. A struct-typed field is yielded before what
    /// is inside it, and a list before its elements.
    ///
    /// # What the paths are good for
    ///
    /// Every one of them ends at a field, so every one is a path
    /// [`get`](Self::get) accepts. That is not incidental: a path ending at a
    /// list element names a struct rather than a value, which `get` refuses,
    /// so the walk never produces one. The addresses are the same ones a
    /// document's change map and a lint finding use.
    ///
    /// # Where a path does not resolve
    ///
    /// A struct may carry one label more than once, and vanilla content does:
    /// each `EntryList` and `ReplyList` node of some dialogues carries
    /// `SoundExists` six times. Every copy is yielded, since dropping one
    /// would make the walk lie about what the file holds, and their paths are
    /// identical and name no single field. [`get`](Self::get) refuses such an
    /// address, deliberately, so those paths come back
    /// [`AmbiguousLabel`](super::GffPathError::AmbiguousLabel) rather than
    /// resolving to a guess.
    ///
    /// The alternative was an occurrence number inside the address itself.
    /// That was not taken because the address type is shared with the linter,
    /// the change map and the diff, and this is not a shared problem: across
    /// every GFF in an install it happens for one label, in two lists, in one
    /// resource type. Across every save reachable from here, including the
    /// per-module resources inside their nested archives, it does not happen
    /// at all. A consumer that reads dialogue needs to expect it; a save
    /// editor never meets it.
    pub fn walk(&self) -> GffWalk<'_> {
        GffWalk {
            stack: vec![(GffPath::new(Vec::new()), self, 0)],
        }
    }
}
