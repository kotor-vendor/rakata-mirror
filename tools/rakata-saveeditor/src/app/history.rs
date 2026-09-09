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
//! write would put a hundred entries behind one movement of the mouse.
//!
//! A gesture is held open while any of three things is true: this frame wrote
//! to the same address, the pointer is still down, or something still has
//! keyboard focus. It closes on the first frame none of them is. That is
//! deliberately not built on `drag_stopped` or `lost_focus`: those are single
//! frame edges, and an undo stack that mis-hears one splits a drag into a
//! hundred actions, which is what happened. The three conditions above are
//! levels rather than edges, so a missed frame costs nothing.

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
struct Pending {
    id: DocumentId,
    /// The addresses this action writes, in the order it was opened with.
    ats: Vec<GffPath>,
    /// What each held before the first write of the gesture.
    before: Vec<Option<GffValue>>,
    /// What each holds after the most recent write of the gesture.
    ///
    /// Captured as the gesture writes rather than read when it closes. The
    /// close can happen while a different file is in hand, and reading these
    /// out of that one records a removal nobody made and an undo that will not
    /// apply.
    after: Vec<Option<GffValue>>,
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
    /// Whether anything wrote during the frame now ending.
    ///
    /// Tracked here rather than passed in, because the writes come from
    /// whichever panel is drawn and there is no one place that sees them all.
    wrote: bool,
}

impl History {
    /// Reads what is at `at` now, so a gesture can capture a side of a command.
    ///
    /// `None` where the address holds nothing, which is a real state rather
    /// than a failure: it is what a field has before it is added.
    fn read(document: &GffDocument, at: &GffPath) -> Option<GffValue> {
        document.get_at(at).ok().cloned()
    }

    /// Notes a write, opening a gesture or extending the one in progress.
    ///
    /// Every mutation goes through this, whatever made it: a drag writing on
    /// each of a hundred frames, a checkbox writing once, or a panel rewriting
    /// several addresses for one logical edit. What separates them is when the
    /// gesture closes, which is [`end_frame`](Self::end_frame)'s job and not
    /// the caller's.
    ///
    /// Called before the write lands, so the first call of a gesture captures
    /// what was there before any of it.
    fn writing(&mut self, id: &DocumentId, ats: &[GffPath], document: &GffDocument) {
        let extending = self
            .pending
            .as_ref()
            .is_some_and(|pending| pending.id == *id && pending.ats == ats);
        if !extending {
            // A different address means the previous gesture is over, whatever
            // the pointer and the keyboard are doing.
            self.settle();
            let before: Vec<Option<GffValue>> =
                ats.iter().map(|at| Self::read(document, at)).collect();
            self.pending = Some(Pending {
                id: id.clone(),
                ats: ats.to_vec(),
                // Equal until the write lands, so a gesture that opened and
                // wrote nothing moves nothing and never reaches the stack.
                after: before.clone(),
                before,
            });
        }
        self.wrote = true;
    }

    /// Closes an open gesture unless something says it is still going.
    ///
    /// Called once per frame by the application, after every panel has drawn,
    /// because a write can come from any of them.
    ///
    /// `busy` is whether the pointer is down or anything holds keyboard focus.
    /// With the write flag that makes three conditions, and a gesture stays
    /// open while any holds. A drag is held by writing and by the pointer, and
    /// a slow drag that leaves a frame unchanged is held by the pointer alone.
    /// Typing is held by focus between keystrokes.
    ///
    /// All three are levels rather than edges. An earlier version closed on
    /// `drag_stopped` and `lost_focus`, which are single frames, and a stack
    /// that mishears one splits a drag into as many actions as it has frames.
    pub(super) fn end_frame(&mut self, busy: bool) {
        let wrote = std::mem::take(&mut self.wrote);
        if wrote || busy {
            return;
        }
        self.settle();
    }

    /// Closes an open gesture, which is what makes it one undoable action.
    ///
    /// Takes no document: both sides were captured while the gesture's own
    /// file was in hand.
    fn settle(&mut self) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        let touched = pending
            .ats
            .into_iter()
            .zip(pending.before)
            .zip(pending.after)
            .map(|((at, before), after)| Touch { at, before, after })
            .collect();
        self.push(Command {
            id: pending.id,
            touched,
        });
    }

    /// Records where the gesture's addresses stand after a write.
    ///
    /// Called with the document the write just landed in, which is the only
    /// point at which the right file is guaranteed to be in hand.
    fn captured(&mut self, id: &DocumentId, ats: &[GffPath], document: &GffDocument) {
        let Some(pending) = self.pending.as_mut() else {
            return;
        };
        if pending.id != *id || pending.ats != ats {
            return;
        }
        pending.after = ats.iter().map(|at| Self::read(document, at)).collect();
    }

    /// Records an edit around the write that makes it.
    ///
    /// The address is read either side of `apply` rather than the caller
    /// saying what changed, so a write that touches more than the value it was
    /// given is still recorded whole.
    pub(super) fn around<T, E>(
        &mut self,
        id: &DocumentId,
        at: &GffPath,
        document: &mut GffDocument,
        apply: impl FnOnce(&mut GffDocument) -> Result<T, E>,
    ) -> Result<T, E> {
        self.around_all(id, std::slice::from_ref(at), document, apply)
    }

    /// Records an edit that moves several addresses at once.
    ///
    /// One action however many places it landed. Undoing it puts all of them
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
        self.writing(id, &records, document);
        let outcome = apply(document);
        self.captured(id, &records, document);
        outcome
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
    ///
    /// Closes any gesture still open first, so the newest edit is on the stack
    /// to be taken back. The frame boundary cannot be relied on here: a
    /// `DragValue` or a text field keeps keyboard focus once used, which holds
    /// the gesture open for every frame after it, and a user pressing ctrl-Z
    /// has finished the edit whatever still has focus.
    pub(super) fn undo(&mut self, session: &mut SaveSession) {
        self.settle();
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
    ///
    /// Closes an open gesture first, for the reason [`undo`](Self::undo) does.
    /// A gesture left open would settle after the redo and land on the stack
    /// out of order.
    pub(super) fn redo(&mut self, session: &mut SaveSession) {
        self.settle();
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
        DocumentId::metadata()
    }

    fn path(text: &str) -> GffPath {
        GffPath::from_str(text).expect("the test's own address")
    }

    /// One complete single-frame action, as the application runs it.
    ///
    /// Two frames, because that is what it takes: the frame that writes
    /// consumes the write flag, and the next one with nothing happening is
    /// where the gesture closes.
    fn act(session: &mut SaveSession, history: &mut History, at: &GffPath, value: GffValue) {
        write(session, history, at, value);
        history.end_frame(false);
        history.end_frame(false);
    }

    /// Writes one value the way a panel does, through the public door.
    fn write(session: &mut SaveSession, history: &mut History, at: &GffPath, value: GffValue) {
        let document = session.document(&nfo()).expect("the sidecar opens");
        let outcome: Result<GffValue, rakata_formats::GffPathError> =
            history.around(&nfo(), at, document, |document| document.set_at(at, value));
        outcome.expect("the address resolves");
    }

    /// Undo keeps working while a control still holds focus.
    ///
    /// A `DragValue` or a text field keeps keyboard focus after it is used, so
    /// `busy` stays true for every frame afterwards and the frame boundary
    /// never closes the gesture. The newest edit is then not on the stack:
    /// ctrl-Z takes back an older action, and the next press finds nothing.
    #[test]
    fn undo_works_while_a_control_still_holds_focus() {
        let mut session = session();
        let mut history = History::default();
        let one = path("TIMEPLAYED");
        let two = path("SAVEGAMENAME");

        let before_one = {
            let d = session.document(&nfo()).expect("opens");
            d.get_at(&one).expect("a playtime").clone()
        };
        let before_two = {
            let d = session.document(&nfo()).expect("opens");
            d.get_at(&two).expect("a name").clone()
        };

        // Focus is held from the first click onward, so every frame is busy.
        write(&mut session, &mut history, &one, GffValue::UInt32(4321));
        history.end_frame(true);
        write(
            &mut session,
            &mut history,
            &two,
            GffValue::String("probe".into()),
        );
        history.end_frame(true);

        history.undo(&mut session);
        {
            let d = session.document(&nfo()).expect("opens");
            assert_eq!(
                d.get_at(&two),
                Ok(&before_two),
                "the first undo did not take back the newest edit"
            );
        }

        history.undo(&mut session);
        let d = session.document(&nfo()).expect("opens");
        assert_eq!(
            d.get_at(&one),
            Ok(&before_one),
            "the second undo found nothing to take back"
        );
    }

    /// Edits that alternate between two files all come back.
    ///
    /// The overview writes the metadata and the party table, so its edits
    /// alternate documents. A gesture settled against whichever file was being
    /// written next reads its `after` out of the wrong one, which records a
    /// removal that never happened and an undo that will not apply.
    #[test]
    fn edits_across_two_files_each_come_back() {
        let mut session = session();
        let mut history = History::default();
        let pt = DocumentId::party_table();
        let name = path("SAVEGAMENAME");
        let gold = path("PT_GOLD");

        let before_name = {
            let d = session.document(&nfo()).expect("opens");
            d.get_at(&name).expect("a name").clone()
        };
        let before_gold = {
            let d = session.document(&pt).expect("opens");
            d.get_at(&gold).expect("a purse").clone()
        };

        // Focus held throughout, as it is once a control has been used.
        write(
            &mut session,
            &mut history,
            &name,
            GffValue::String("one".into()),
        );
        history.end_frame(true);
        {
            let d = session.document(&pt).expect("opens");
            let out: Result<GffValue, rakata_formats::GffPathError> =
                history.around(&pt, &gold, d, |d| d.set_at(&gold, GffValue::UInt32(999)));
            out.expect("it writes");
        }
        history.end_frame(true);

        history.undo(&mut session);
        history.undo(&mut session);

        assert_eq!(
            session.document(&pt).expect("opens").get_at(&gold),
            Ok(&before_gold),
            "the purse did not come back"
        );
        assert_eq!(
            session.document(&nfo()).expect("opens").get_at(&name),
            Ok(&before_name),
            "the name did not come back"
        );
    }

    /// A drag is one action across the frame sequence the panel produces.
    ///
    /// Driven through `around` and `end_frame` rather than by hand-feeding a
    /// close, because the bug this covers was in the closing signal and a test
    /// that supplies a correct one cannot see it.
    #[test]
    fn a_drag_is_one_action_through_the_frames_the_panel_runs() {
        let mut session = session();
        let mut history = History::default();
        let at = path("TIMEPLAYED");

        let original = {
            let document = session.document(&nfo()).expect("the sidecar opens");
            document.get_at(&at).expect("a playtime").clone()
        };

        // Pointer down throughout, and some frames move the value while
        // others do not, which is what a slow drag looks like.
        for step in 1..=20_u32 {
            if step % 3 != 0 {
                write(&mut session, &mut history, &at, GffValue::UInt32(step));
            }
            history.end_frame(true);
        }
        assert!(
            history.done.is_empty(),
            "the drag was cut into actions while the pointer was still down"
        );

        history.end_frame(false);
        assert_eq!(history.done.len(), 1, "one drag left more than one action");

        history.undo(&mut session);
        let document = session.document(&nfo()).expect("the sidecar opens");
        assert_eq!(
            document.get_at(&at),
            Ok(&original),
            "one undo did not take back the whole drag"
        );
    }

    /// Typing holds its gesture open between keystrokes, which write nothing.
    #[test]
    fn typing_is_one_action_until_focus_leaves() {
        let mut session = session();
        let mut history = History::default();
        let at = path("SAVEGAMENAME");

        for text in ["a", "ab", "abc"] {
            write(
                &mut session,
                &mut history,
                &at,
                GffValue::String(text.to_owned()),
            );
            history.end_frame(true);
            // A frame between keystrokes: nothing written, focus still held.
            history.end_frame(true);
        }
        assert!(history.done.is_empty(), "typing was cut into actions");

        history.end_frame(false);
        assert_eq!(history.done.len(), 1);
        assert!(history.next_undo().is_some());
    }

    /// Writing a different address closes the gesture before it, whatever the
    /// pointer and keyboard are doing.
    #[test]
    fn moving_to_another_address_ends_the_action_before_it() {
        let mut session = session();
        let mut history = History::default();
        let first = path("TIMEPLAYED");
        let second = path("SAVEGAMENAME");

        write(&mut session, &mut history, &first, GffValue::UInt32(1));
        history.end_frame(true);
        write(
            &mut session,
            &mut history,
            &second,
            GffValue::String("moved".to_owned()),
        );
        assert_eq!(
            history.done.len(),
            1,
            "the first action was still open when a second address was written"
        );

        history.end_frame(false);
        history.end_frame(false);
        assert_eq!(history.done.len(), 2);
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
            act(&mut session, &mut history, &at, GffValue::UInt32(value));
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
            act(session, history, &at, GffValue::UInt32(value));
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

        act(&mut session, &mut history, &at, GffValue::UInt32(1));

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

        {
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
        }
        history.end_frame(false);
        history.end_frame(false);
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

        let held = {
            let document = session.document(&nfo()).expect("the sidecar opens");
            document.get_at(&at).expect("a playtime").clone()
        };
        act(&mut session, &mut history, &at, held);

        assert!(history.done.is_empty(), "a no-op write became an action");
        assert_eq!(history.next_undo(), None);
    }

    /// A deleted field comes back, which is the side of a command with no
    /// `after` at all.
    ///
    /// Every other test moves a value between two values. A deletion is the
    /// shape that has to be inserted rather than set to undo, and the tree
    /// offers it on any field.
    #[test]
    fn deleting_a_field_is_an_action_that_puts_it_back() {
        let mut session = session();
        let mut history = History::default();
        let at = path("TIMEPLAYED");

        let held = {
            let document = session.document(&nfo()).expect("the sidecar opens");
            document.get_at(&at).expect("a playtime").clone()
        };

        {
            let document = session.document(&nfo()).expect("the sidecar opens");
            history
                .around(&nfo(), &at, document, |document| document.remove_at(&at))
                .expect("the address resolves");
        }
        history.end_frame(false);
        history.end_frame(false);
        assert_eq!(
            history.done.len(),
            1,
            "a delete did not reach the undo stack"
        );

        history.undo(&mut session);
        let document = session.document(&nfo()).expect("the sidecar opens");
        assert_eq!(
            document.get_at(&at),
            Ok(&held),
            "the deleted field did not come back"
        );
    }
}
