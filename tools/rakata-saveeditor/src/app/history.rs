//! What the user just did, so it can be taken back.
//!
//! # Not the change map wearing a hat
//!
//! [`changes`](rakata_formats::GffDocument::changes) answers what saving would
//! do, measured against the file, and it prunes intermediate states on purpose:
//! a field set three times leaves one entry against the value the file held. So
//! it cannot say what the previous value was, which is the only question undo
//! asks. The two hold different things and neither derives from the other.
//!
//! Nothing here is a second record of what the document keeps. A command
//! captures both sides at the moment it is applied, from the values the
//! mutators hand back, and the document keeps no history of its own.
//!
//! # One action is a gesture, not a write
//!
//! A `DragValue` reports a change on every frame of a drag, so pushing on each
//! write would put a hundred entries behind one movement of the mouse. An
//! action ends when the gesture does, which the caller decides; see
//! [`Pending`].

use rakata_formats::{GffDocument, GffPath, GffValue};

use crate::session::{DocumentId, SaveSession};

/// How many actions are kept.
///
/// Bounded because a command holds the value on both sides, and a container
/// edit holds a whole subtree: a module's dynamic state runs to tens of
/// thousands of values, so an unbounded stack of those is a leak with a
/// friendly name. Deep enough that reaching the end is a decision to reopen the
/// file rather than a surprise mid-edit.
const DEPTH: usize = 64;

/// One thing the user did, and what it takes to put it back.
///
/// Addressed at the node the document records against rather than the one the
/// user clicked, which for a list element is the list. That is read from
/// [`GffDocument::records_at`] rather than worked out here, so the two cannot
/// disagree about where an element's change lands.
///
/// `before` and `after` are optional on both sides for the same reason a
/// [`Change`](rakata_formats::Change) is: a field that was added has no before
/// and one that was removed has no after.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Command {
    /// The file it happened in, so a cross-document undo can say so.
    pub(super) id: DocumentId,
    /// Every address the action moved.
    ///
    /// Usually one. The globals panel is why this is a list: setting one
    /// variable rewrites whichever of the packed blocks it lands in, and those
    /// are separate root fields with no common parent to record against. Taking
    /// back half of that would leave the panel reading a state the user never
    /// made.
    touched: Vec<Touch>,
}

/// One address an action moved, and what it held either side.
#[derive(Debug, Clone, PartialEq)]
struct Touch {
    at: GffPath,
    before: Option<GffValue>,
    after: Option<GffValue>,
}

impl Command {
    /// What to call this when offering to undo it.
    pub(super) fn describe(&self) -> String {
        let Some(first) = self.touched.first() else {
            return format!("nothing in {}", self.id);
        };
        let verb = match (&first.before, &first.after) {
            (Some(_), Some(_)) => "change",
            (None, Some(_)) => "add",
            (Some(_), None) => "remove",
            // Nothing records a command that did not move anything; the caller
            // drops those before they reach the stack.
            (None, None) => "no change",
        };
        match self.touched.len() {
            1 => format!("{verb} {} in {}", first.at, self.id),
            more => format!("{verb} {} and {} more in {}", first.at, more - 1, self.id),
        }
    }
}

/// A gesture that has started and not yet finished.
///
/// Holds what was there when the first write landed. A drag rewrites the same
/// address on every frame, and all of those together are one action whose
/// `before` is the value from before the first of them.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Pending {
    id: DocumentId,
    at: GffPath,
    before: Option<GffValue>,
}

/// The undo and redo stacks for a whole session.
///
/// Session-wide rather than per document, because ctrl-Z means the last thing
/// the user did and the tree's file picker makes editing two files in a row
/// easy without announcing it. A command names its own file so the one that
/// crosses is legible rather than silent.
#[derive(Debug, Default)]
pub(crate) struct History {
    done: Vec<Command>,
    undone: Vec<Command>,
    pending: Option<Pending>,
}

impl History {
    /// Reads what is at `at` now, so a caller can capture a side of a command.
    ///
    /// `None` where the address holds nothing, which is a real state rather
    /// than a failure: it is what a field has before it is added.
    fn read(document: &GffDocument, at: &GffPath) -> Option<GffValue> {
        document.get_at(at).ok().cloned()
    }

    /// Records an action that happened in one step.
    ///
    /// For everything a single click does: adding a field, appending an
    /// element, deleting. `before` is read before the mutation and handed back
    /// here with the address it landed on.
    pub(super) fn did(
        &mut self,
        id: &DocumentId,
        at: &GffPath,
        before: Option<GffValue>,
        document: &GffDocument,
    ) {
        let after = Self::read(document, at);
        self.push(Command {
            id: id.clone(),
            touched: vec![Touch {
                at: at.clone(),
                before,
                after,
            }],
        });
    }

    /// Records a one-step edit around the write that makes it.
    ///
    /// For a panel that writes a field and is done, which is every typed panel:
    /// a checkbox, a combo, a button. The tree's scalar controls do not use
    /// this, because a drag is many writes and one action; see
    /// [`writing`](Self::writing).
    ///
    /// Reads the address either side of `apply` rather than trusting the
    /// caller to say what changed, so a write that turns out to touch more than
    /// the value it was given is still recorded whole.
    pub(super) fn around<T, E>(
        &mut self,
        id: &DocumentId,
        at: &GffPath,
        document: &mut GffDocument,
        apply: impl FnOnce(&mut GffDocument) -> Result<T, E>,
    ) -> Result<T, E> {
        self.around_all(id, std::slice::from_ref(at), document, apply)
    }

    /// Records a one-step edit that moves several addresses at once.
    ///
    /// One action, however many places it landed. Undoing it puts all of them
    /// back together, which is the only correct answer where the addresses are
    /// parts of one encoded structure.
    pub(super) fn around_all<T, E>(
        &mut self,
        id: &DocumentId,
        ats: &[GffPath],
        document: &mut GffDocument,
        apply: impl FnOnce(&mut GffDocument) -> Result<T, E>,
    ) -> Result<T, E> {
        let records: Vec<GffPath> = ats.iter().map(GffDocument::records_at).collect();
        let before: Vec<Option<GffValue>> =
            records.iter().map(|at| Self::read(document, at)).collect();
        let outcome = apply(document);
        if outcome.is_ok() {
            let touched = records
                .into_iter()
                .zip(before)
                .map(|(at, before)| {
                    let after = Self::read(document, &at);
                    Touch { at, before, after }
                })
                .collect();
            self.push(Command {
                id: id.clone(),
                touched,
            });
        }
        outcome
    }

    /// Notes that a gesture has begun at `at`, if one has not already.
    ///
    /// Called on every write of a drag. The first one captures `before` and the
    /// rest are ignored, so the whole drag ends up as one action.
    pub(super) fn writing(&mut self, id: &DocumentId, at: &GffPath, document: &GffDocument) {
        let starting = match &self.pending {
            Some(pending) => &pending.at != at || &pending.id != id,
            None => true,
        };
        if starting {
            // A gesture that never settled, because focus moved elsewhere
            // without egui saying so. Closed against whatever it reached
            // rather than dropped, which would lose an edit from the stack
            // while leaving it in the file.
            self.settle(document);
            self.pending = Some(Pending {
                id: id.clone(),
                at: at.clone(),
                before: Self::read(document, at),
            });
        }
    }

    /// Closes an open gesture, which is what makes it one undoable action.
    pub(super) fn settle(&mut self, document: &GffDocument) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        let after = Self::read(document, &pending.at);
        self.push(Command {
            id: pending.id,
            touched: vec![Touch {
                at: pending.at,
                before: pending.before,
                after,
            }],
        });
    }

    /// Adds a command, unless it moved nothing.
    ///
    /// A text field bound to a value writes the unchanged value on every
    /// redraw, and a drag that returns to where it started is not an action.
    /// Dropping those here is the same test [`changes`] applies.
    ///
    /// [`changes`]: rakata_formats::GffDocument::changes
    fn push(&mut self, mut command: Command) {
        command.touched.retain(|touch| touch.before != touch.after);
        if command.touched.is_empty() {
            return;
        }
        // A new action makes the redo stack describe a future that no longer
        // follows from the present, which is the usual contract.
        self.undone.clear();
        if self.done.len() == DEPTH {
            self.done.remove(0);
        }
        self.done.push(command);
    }

    /// What undo would take back, for a menu item or a tooltip.
    pub(super) fn next_undo(&self) -> Option<String> {
        self.done.last().map(Command::describe)
    }

    /// What redo would put back.
    pub(super) fn next_redo(&self) -> Option<String> {
        self.undone.last().map(Command::describe)
    }

    /// Takes back the last action.
    pub(super) fn undo(&mut self, session: &mut SaveSession) {
        let Some(command) = self.done.pop() else {
            return;
        };
        if write(session, &command, false) {
            self.undone.push(command);
        } else {
            // Put back rather than dropped. An action that would not reverse is
            // still an action that happened, and losing it here would leave the
            // stack describing a document it no longer matches.
            self.done.push(command);
        }
    }

    /// Puts back the last undone action.
    pub(super) fn redo(&mut self, session: &mut SaveSession) {
        let Some(command) = self.undone.pop() else {
            return;
        };
        if write(session, &command, true) {
            self.done.push(command);
        } else {
            self.undone.push(command);
        }
    }
}

/// Writes one side of a command back, answering whether it landed.
///
/// The three shapes are the same ones a review row reverts through, because
/// they are the same operation: an address that gained a value loses it, one
/// that lost a value gets it back, and one that changed is set.
fn write(session: &mut SaveSession, command: &Command, forwards: bool) -> bool {
    let document = match session.document(&command.id) {
        Ok(document) => document,
        Err(error) => {
            tracing::error!(id = %command.id, %error, "an undo could not open its own document");
            return false;
        }
    };
    let mut landed = true;
    for touch in &command.touched {
        let (from, to) = if forwards {
            (&touch.before, &touch.after)
        } else {
            (&touch.after, &touch.before)
        };
        let outcome = match (from, to) {
            (Some(_), Some(to)) => document.set_at(&touch.at, to.clone()).map(|_| ()),
            (None, Some(to)) => document.insert_at(&touch.at, to.clone()),
            (Some(_), None) => document.remove_at(&touch.at).map(|_| ()),
            (None, None) => Ok(()),
        };
        if let Err(error) = &outcome {
            tracing::error!(id = %command.id, at = %touch.at, %error, "an undo did not apply");
            landed = false;
        }
    }
    landed
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;
    use std::str::FromStr as _;

    use rakata_extract::GameVfs;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

    fn session() -> SaveSession {
        SaveSession::open(
            PathBuf::from(FIXTURES).join("000000 - QUICKSAVE"),
            GameVfs::new(),
        )
        .expect("the fixture mounts")
    }

    fn nfo() -> DocumentId {
        DocumentId::Sidecar("savenfo.res".to_owned())
    }

    fn path(text: &str) -> GffPath {
        GffPath::from_str(text).expect("the test's own address")
    }

    /// One drag is one action, however many frames it wrote across.
    ///
    /// The reason `writing` and `settle` are separate. A `DragValue` reports a
    /// change on every frame it moves, so recording each write would put a
    /// hundred entries behind one gesture and undo would step through them one
    /// pixel at a time.
    #[test]
    fn a_drag_of_many_frames_is_one_undo() {
        let mut session = session();
        let mut history = History::default();
        let at = path("TIMEPLAYED");

        let original = {
            let document = session.document(&nfo()).expect("the sidecar opens");
            document.get_at(&at).expect("a playtime").clone()
        };

        // Forty frames of one drag, as egui would report them.
        for step in 1..=40_u32 {
            let document = session.document(&nfo()).expect("the sidecar opens");
            history.writing(&nfo(), &at, document);
            document
                .set_at(&at, GffValue::UInt32(step))
                .expect("the address resolves");
        }
        let document = session.document(&nfo()).expect("the sidecar opens");
        history.settle(document);
        assert_eq!(history.done.len(), 1, "a drag left more than one action");

        history.undo(&mut session);
        let document = session.document(&nfo()).expect("the sidecar opens");
        assert_eq!(
            document.get_at(&at),
            Ok(&original),
            "one undo did not take back the whole drag"
        );
        assert!(!document.is_edited(), "undoing left the document edited");
    }

    /// Undo steps back one action, where reverting a review row jumps to what
    /// the file held.
    ///
    /// The distinction the stack exists for. The change map prunes intermediate
    /// values on purpose, so it cannot answer what the previous one was.
    #[test]
    fn undo_steps_back_one_action_rather_than_to_the_file() {
        let mut session = session();
        let mut history = History::default();
        let at = path("TIMEPLAYED");

        for value in [10_u32, 20, 30] {
            let document = session.document(&nfo()).expect("the sidecar opens");
            let before = document.get_at(&at).ok().cloned();
            document
                .set_at(&at, GffValue::UInt32(value))
                .expect("the address resolves");
            history.did(&nfo(), &at, before, document);
        }

        history.undo(&mut session);
        let document = session.document(&nfo()).expect("the sidecar opens");
        assert_eq!(
            document.get_at(&at),
            Ok(&GffValue::UInt32(20)),
            "undo jumped past the previous value"
        );

        // And the change map still describes the file, which is the other
        // question and a different answer.
        assert!(document.is_edited());
    }

    /// Redo puts back what undo took, and a new action clears it.
    #[test]
    fn redo_follows_undo_and_a_new_action_ends_it() {
        let mut session = session();
        let mut history = History::default();
        let at = path("TIMEPLAYED");

        let set = |session: &mut SaveSession, history: &mut History, value: u32| {
            let document = session.document(&nfo()).expect("the sidecar opens");
            let before = document.get_at(&at).ok().cloned();
            document
                .set_at(&at, GffValue::UInt32(value))
                .expect("the address resolves");
            history.did(&nfo(), &at, before, document);
        };

        set(&mut session, &mut history, 10);
        history.undo(&mut session);
        assert!(
            history.next_redo().is_some(),
            "nothing to redo after an undo"
        );

        history.redo(&mut session);
        let document = session.document(&nfo()).expect("the sidecar opens");
        assert_eq!(document.get_at(&at), Ok(&GffValue::UInt32(10)));

        history.undo(&mut session);
        set(&mut session, &mut history, 99);
        assert_eq!(
            history.next_redo(),
            None,
            "a new action left a redo describing a future that no longer follows"
        );
    }

    /// A command names the file it happened in, so an undo that crosses
    /// documents is legible rather than silent.
    #[test]
    fn an_action_says_which_file_it_was_in() {
        let mut session = session();
        let mut history = History::default();
        let at = path("TIMEPLAYED");

        let document = session.document(&nfo()).expect("the sidecar opens");
        let before = document.get_at(&at).ok().cloned();
        document
            .set_at(&at, GffValue::UInt32(1))
            .expect("the address resolves");
        history.did(&nfo(), &at, before, document);

        let described = history.next_undo().expect("an action was recorded");
        assert!(described.contains("TIMEPLAYED"), "{described}");
        assert!(described.contains("savenfo"), "{described}");
    }

    /// An action that lands in several places is taken back in one step.
    ///
    /// The globals panel is why. Setting one variable rewrites whichever
    /// packed block holds it, and those are separate root fields with no
    /// common parent, so recording them one at a time would let undo restore
    /// half of one edit.
    #[test]
    fn an_action_across_several_addresses_undoes_together() {
        let mut session = session();
        let mut history = History::default();
        let first = path("SAVEGAMENAME");
        let second = path("TIMEPLAYED");

        let (was_name, was_time) = {
            let document = session.document(&nfo()).expect("the sidecar opens");
            (
                document.get_at(&first).expect("a name").clone(),
                document.get_at(&second).expect("a playtime").clone(),
            )
        };

        let document = session.document(&nfo()).expect("the sidecar opens");
        let outcome: Result<(), std::convert::Infallible> = history.around_all(
            &nfo(),
            &[first.clone(), second.clone()],
            document,
            |document| {
                document
                    .set_at(&first, GffValue::String("changed".to_owned()))
                    .expect("a name is a string");
                document
                    .set_at(&second, GffValue::UInt32(9_999))
                    .expect("a playtime is a u32");
                Ok(())
            },
        );
        outcome.expect("the writes land");
        assert_eq!(history.done.len(), 1, "one action became several");

        history.undo(&mut session);
        let document = session.document(&nfo()).expect("the sidecar opens");
        assert_eq!(document.get_at(&first), Ok(&was_name));
        assert_eq!(document.get_at(&second), Ok(&was_time));
        assert!(
            !document.is_edited(),
            "one undo left half the action in place"
        );
    }

    /// A write that moved nothing is not an action.
    ///
    /// A text field bound to a value writes the unchanged value on every
    /// redraw, and a drag returning to where it started is not something to
    /// take back.
    #[test]
    fn a_write_that_changed_nothing_is_not_recorded() {
        let mut session = session();
        let mut history = History::default();
        let at = path("TIMEPLAYED");

        let document = session.document(&nfo()).expect("the sidecar opens");
        let held = document.get_at(&at).expect("a playtime").clone();
        history.writing(&nfo(), &at, document);
        document.set_at(&at, held).expect("the address resolves");
        history.settle(document);

        assert!(history.done.is_empty(), "a no-op write became an action");
        assert_eq!(history.next_undo(), None);
    }
}
