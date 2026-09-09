//! The one way to put an editable field on screen.
//!
//! # Why a wrapper and not four helpers
//!
//! A panel showing an editable field owes four things: the write goes through
//! the document, it is recorded so ctrl-Z can take it back, the value is marked
//! as differing from the file, and a write that did not land says so. As four
//! separate calls, leaving one out was invisible at the call site and only
//! turned up in an audit.
//!
//! [`Editor::field`] is the only way to render an editable field, so the four
//! are what rendering one *is* rather than four things to remember. A panel
//! that forgets does not compile.
//!
//! This is the move [`GffDocument::edit`](rakata_formats::GffDocument) makes one
//! layer down: a single funnel with no way around it, which is why the change
//! map cannot fall behind whatever the tree is doing.
//!
//! # What the panel still decides
//!
//! The control. A drag value, a text field and a combo box are genuinely
//! different widgets and nothing here tries to unify them. The panel draws
//! whatever it wants inside the closure and hands back a value when the user
//! moved it.
//!
//! # Two cells, always in that order
//!
//! [`field`](Editor::field) emits the control and then the marker, so a caller
//! inside an [`egui::Grid`] budgets two columns for it. The marker is drawn
//! even when there is nothing to mark, because a grid with a cell missing is a
//! grid with its remaining rows shifted left.

use std::collections::BTreeMap;

use egui::Ui;

use rakata_formats::schema::GffScalar;
use rakata_formats::{Change, GffDocument, GffPath};

use crate::app::dirty;
use crate::app::history::History;
use crate::session::DocumentId;

use crate::app::widgets::WRONG;

/// The places whose last write did not land, and why.
///
/// Kept across frames because a write happens on one frame and is not retried
/// on the next, so nothing about the failure is still true by the time the
/// panel redraws. An entry lives until a write at the same place succeeds.
///
/// A place is usually an address, rendered as text. It is not always: a global
/// variable is a name inside a packed block, and several of them share the
/// address the write lands on, so filing by address would put one variable's
/// refusal beside every other variable in its block.
///
/// Session-wide and keyed by document as well, since the same address means
/// different things in two files and the editor has several open at once.
#[derive(Debug, Default)]
pub(crate) struct Failures {
    seen: BTreeMap<(DocumentId, String), String>,
}

impl Failures {
    /// Whether anything is currently refused, for a caller that wants to know
    /// without naming an address.
    #[cfg(test)]
    fn len(&self) -> usize {
        self.seen.len()
    }
}

/// Puts one address back to what its document was opened holding.
///
/// The four cases are the four shapes a [`Change`] takes: a value that moved
/// goes back, one that was added is removed, one that was removed is inserted,
/// and a pair that agree is already where it belongs.
///
/// Recorded through `history`, so a revert is a step the undo stack can take
/// back like any other.
///
/// A free function because two surfaces need it and only one of them holds an
/// [`Editor`]: the raw tree carries a bare [`History`] and files no refusals.
///
/// # Errors
///
/// Whatever the document refused, for the caller to report however it reports
/// a failed write.
pub(super) fn revert_through(
    history: &mut History,
    id: &DocumentId,
    document: &mut GffDocument,
    at: &GffPath,
    change: &Change,
) -> Result<(), rakata_formats::GffPathError> {
    history.around(id, at, document, |document| {
        match (change.before.clone(), &change.current) {
            (Some(before), Some(_)) => document.set_at(at, before).map(|_| ()),
            (None, Some(_)) => document.remove_at(at).map(|_| ()),
            (Some(before), None) => document.insert_at(at, before),
            (None, None) => Ok(()),
        }
    })
}

/// Draws editable fields, and owes what an editable field owes.
///
/// Borrows rather than owns both halves, because the history is the session's
/// and the failures outlive any one panel's frame.
pub(super) struct Editor<'a> {
    history: &'a mut History,
    failures: &'a mut Failures,
}

impl<'a> Editor<'a> {
    /// Wraps the two pieces of state a field needs beyond its own document.
    pub(super) fn new(history: &'a mut History, failures: &'a mut Failures) -> Self {
        Self { history, failures }
    }

    /// Draws one editable field: the control, then its marker.
    ///
    /// `control` draws whatever widget suits the field and returns the value
    /// when the user moved it, or `None` on every frame they did not. What it
    /// returns is written at `at` through the history, so a drag across a
    /// hundred frames is still one thing to undo.
    ///
    /// Emits exactly two cells.
    pub(super) fn field<T: GffScalar>(
        &mut self,
        ui: &mut Ui,
        id: &DocumentId,
        document: &mut GffDocument,
        at: &GffPath,
        control: impl FnOnce(&mut Ui) -> Option<T>,
    ) {
        self.field_checked(ui, id, document, at, |ui| {
            control(ui).map(|value| Ok(value.to_gff_value()))
        });
    }

    /// A field whose control decides the value's type, and can refuse it.
    ///
    /// For a control that cannot know at compile time what it is writing. The
    /// party sheet is the case: it writes back at whatever width the field
    /// already holds, so that a byte attribute cannot silently become a word,
    /// and a value too large for that width is something it refuses itself
    /// rather than clamping.
    ///
    /// A refusal the control makes is surfaced exactly like one the document
    /// makes, because from where the user sits they are the same event.
    pub(super) fn field_checked(
        &mut self,
        ui: &mut Ui,
        id: &DocumentId,
        document: &mut GffDocument,
        at: &GffPath,
        control: impl FnOnce(&mut Ui) -> Option<Result<rakata_formats::GffValue, String>>,
    ) {
        ui.horizontal(|ui| {
            match control(ui) {
                Some(Ok(value)) => {
                    let outcome = self
                        .history
                        .around(id, at, document, |document| document.set_at(at, value));
                    self.record(id, &at.to_string(), outcome.map(|_| ()));
                }
                Some(Err(reason)) => self.record(id, &at.to_string(), Err(reason)),
                None => {}
            }
            self.refusal(ui, id, &at.to_string());
        });
        self.marker(ui, id, document, at);
    }

    /// A field whose edit is not one address.
    ///
    /// The globals panel is the case, and so far the only one. A global
    /// variable lives inside one of four packed blocks, so setting it rewrites
    /// whole blocks: the addresses written are not the thing edited, and
    /// several variables share them. Everything else is unchanged. The write is
    /// one action across every block it lands in, a refusal is filed against
    /// the variable rather than the blocks, and the marker is over the
    /// variable's own value.
    ///
    /// `control` returns the addresses to write and what to put at each.
    /// `was` is what the file holds, when this differs from it, which is the
    /// panel's job to work out because only the panel knows how to compare two
    /// of whatever it is showing.
    ///
    /// Answers whether the user asked to put it back. The revert itself is the
    /// panel's, since restoring a variable means re-encoding a block rather
    /// than setting an address.
    ///
    /// Emits exactly two cells.
    #[must_use]
    pub(super) fn packed_field(
        &mut self,
        ui: &mut Ui,
        id: &DocumentId,
        document: &mut GffDocument,
        spot: &str,
        was: Option<&str>,
        control: impl FnOnce(&mut Ui) -> Option<Vec<(GffPath, rakata_formats::GffValue)>>,
    ) -> bool {
        ui.horizontal(|ui| {
            if let Some(writes) = control(ui) {
                self.write_packed(id, document, spot, writes);
            }
            self.refusal(ui, id, spot);
        });
        // The same cell as [`marker`](Self::marker) draws, for the same
        // reason: a packed field is changed or it is not, and a user should
        // not have to tell which surface they are on to know how that looks.
        match was {
            Some(was) => {
                let mut putting_back = false;
                ui.horizontal(|ui| {
                    crate::app::widgets::dirty_marker(ui);
                    putting_back = crate::app::widgets::revert_button(ui, was);
                });
                putting_back
            }
            None => {
                ui.label("");
                false
            }
        }
    }

    /// Writes several addresses as one action, filed against one place.
    ///
    /// The half of [`packed_field`](Self::packed_field) a panel needs on its
    /// own when it puts a value back: a revert re-encodes the same blocks the
    /// control would have, and it is still one action and still records a
    /// refusal.
    pub(super) fn write_packed(
        &mut self,
        id: &DocumentId,
        document: &mut GffDocument,
        spot: &str,
        writes: Vec<(GffPath, rakata_formats::GffValue)>,
    ) {
        let ats: Vec<GffPath> = writes.iter().map(|(at, _)| at.clone()).collect();
        // One action across every address it lands in. Recording them
        // separately would let undo take back half of one edit and leave the
        // panel reading a state nobody made.
        let outcome = self.history.around_all(id, &ats, document, |document| {
            for (at, value) in writes {
                document.set_at(&at, value)?;
            }
            Ok(())
        });
        self.record::<rakata_formats::GffPathError>(id, spot, outcome);
    }

    /// Writes a value the user changed somewhere else.
    ///
    /// For a field the save keeps two copies of, where editing the control over
    /// one has to move the other. There is no marker because there is no
    /// control here to put one beside; the copy the user actually touched has
    /// its own. The write is still recorded and a refusal is still kept, so
    /// undoing the edit takes both copies back together.
    pub(super) fn mirror<T: GffScalar>(
        &mut self,
        id: &DocumentId,
        document: &mut GffDocument,
        at: &GffPath,
        value: T,
    ) {
        self.write(id, document, at, value);
    }

    /// Writes one value, and remembers the refusal if there is one.
    fn write<T: GffScalar>(
        &mut self,
        id: &DocumentId,
        document: &mut GffDocument,
        at: &GffPath,
        value: T,
    ) {
        let outcome = self.history.around(id, at, document, |document| {
            document.set_at(at, value.to_gff_value())
        });
        self.record(id, &at.to_string(), outcome.map(|_| ()));
    }

    /// The mark beside a field that differs from the file it was opened from.
    ///
    /// Read out of the document rather than out of a flag a panel keeps. A
    /// second record of what changed is the failure the change map exists to
    /// prevent, moved into the UI.
    ///
    /// Nothing is drawn for a clean field, so the ordinary case is quiet and
    /// the mark means something when it appears.
    fn marker(&mut self, ui: &mut Ui, id: &DocumentId, document: &mut GffDocument, at: &GffPath) {
        // Cloned to end the borrow before the revert needs the document back.
        let Some(change) = dirty::at(document, at).cloned() else {
            ui.label("");
            return;
        };
        let was = change
            .before
            .as_ref()
            .map_or_else(|| "(absent)".to_owned(), crate::app::review::render_value);
        // The mark and the action share one cell, so a panel's grid keeps the
        // column count `field` and `packed_field` promise. The mark is what a
        // user scans a screen for; the button is what they reach for once they
        // have found it, and a panel showing only the button asks them to read
        // every row to find what moved.
        let mut putting_back = false;
        ui.horizontal(|ui| {
            crate::app::widgets::dirty_marker(ui);
            putting_back = crate::app::widgets::revert_button(ui, &was);
        });
        if putting_back {
            self.revert_at(id, document, at, &change);
        }
    }

    /// Puts one field back to what the file it was opened from held.
    ///
    /// Recorded like any other action. Putting a field back is something the
    /// user did, and an undo stack with a hole in it is worse than none: they
    /// cannot predict what the key does.
    ///
    /// Public for the review pane, which offers the same operation over a row
    /// rather than beside a control and so has no marker to reach it through.
    pub(super) fn revert_at(
        &mut self,
        id: &DocumentId,
        document: &mut GffDocument,
        at: &GffPath,
        change: &Change,
    ) {
        let outcome = revert_through(self.history, id, document, at, change);
        self.record(id, &at.to_string(), outcome);
    }

    /// Files or clears the refusal at one address.
    fn record<E: std::fmt::Display>(
        &mut self,
        id: &DocumentId,
        spot: &str,
        outcome: Result<(), E>,
    ) {
        match outcome {
            Ok(()) => {
                self.failures.seen.remove(&key(id, spot));
            }
            Err(error) => {
                self.failures.seen.insert(key(id, spot), error.to_string());
            }
        }
    }

    /// Draws the refusal filed against one place, if there is one.
    fn refusal(&self, ui: &mut Ui, id: &DocumentId, spot: &str) {
        // Beside the control that made it rather than in a status bar, and as
        // text rather than an icon: the reason is the useful part and a symbol
        // the user has to hover to read is one they will not.
        if let Some(reason) = self.failures.seen.get(&key(id, spot)) {
            ui.colored_label(WRONG, reason)
                .on_hover_text(format!("{spot} was not written"));
        }
    }
}

/// How one place in one document is filed.
fn key(id: &DocumentId, spot: &str) -> (DocumentId, String) {
    (id.clone(), spot.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;
    use std::str::FromStr as _;

    use rakata_extract::GameVfs;
    use rakata_formats::GffValue;

    use crate::session::SaveSession;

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
        GffPath::from_str(text).expect("the address parses")
    }

    use crate::app::testing::draw;

    /// A field whose control moves writes through the history, so the value
    /// lands and ctrl-Z has something to take back.
    ///
    /// The two halves are asserted separately: a write that lands without being
    /// recorded is the exact defect this wrapper exists to make impossible, and
    /// it looks like success from the document's side alone.
    #[test]
    fn a_field_that_moves_writes_and_records() {
        let mut session = session();
        let mut history = History::default();
        let mut failures = Failures::default();
        let at = path("TIMEPLAYED");

        let held: u32 = session
            .document(&nfo())
            .expect("the sidecar opens")
            .get_as("TIMEPLAYED")
            .expect("a playtime");
        let moved = held.wrapping_add(60);

        draw(|ui| {
            let document = session.document(&nfo()).expect("the sidecar opens");
            Editor::new(&mut history, &mut failures)
                .field(ui, &nfo(), document, &at, |_ui| Some(moved));
        });
        history.end_frame(&mut session, false);
        history.end_frame(&mut session, false);

        let document = session.document(&nfo()).expect("the sidecar opens");
        assert_eq!(
            document.get_at(&at),
            Ok(&GffValue::UInt32(moved)),
            "the write did not land"
        );
        assert!(
            history.next_undo().is_some(),
            "the write landed without being recorded"
        );
    }

    /// A control that did not move writes nothing, which is every frame of a
    /// field nobody is touching.
    #[test]
    fn a_field_nobody_touched_writes_nothing() {
        let mut session = session();
        let mut history = History::default();
        let mut failures = Failures::default();
        let at = path("TIMEPLAYED");

        draw(|ui| {
            let document = session.document(&nfo()).expect("the sidecar opens");
            Editor::new(&mut history, &mut failures).field::<u32>(
                ui,
                &nfo(),
                document,
                &at,
                |_ui| None,
            );
        });

        assert!(
            !session
                .document(&nfo())
                .expect("the sidecar opens")
                .is_edited(),
            "drawing a field edited the document"
        );
        assert_eq!(failures.len(), 0);
    }

    /// A write the document refuses is remembered and drawn, rather than
    /// logged and dropped.
    ///
    /// The address is one no save has, so the document refuses it for the
    /// ordinary reason rather than one contrived here. What matters is that the
    /// refusal outlives the frame that caused it: the write is not retried on
    /// the next redraw, so a failure held only for the frame it happened on is
    /// one nobody can see.
    #[test]
    fn a_refused_write_is_remembered_past_the_frame_that_made_it() {
        let mut session = session();
        let mut history = History::default();
        let mut failures = Failures::default();
        let nowhere = path("NoSuchStruct.NoSuchField");

        draw(|ui| {
            let document = session.document(&nfo()).expect("the sidecar opens");
            Editor::new(&mut history, &mut failures)
                .field(ui, &nfo(), document, &nowhere, |_ui| Some(1_u32));
        });
        assert_eq!(failures.len(), 1, "a refused write was dropped");

        // The frame after, with nobody touching the control. The refusal is
        // still there to draw, which is the whole point of keeping it.
        draw(|ui| {
            let document = session.document(&nfo()).expect("the sidecar opens");
            Editor::new(&mut history, &mut failures).field::<u32>(
                ui,
                &nfo(),
                document,
                &nowhere,
                |_ui| None,
            );
        });
        assert_eq!(failures.len(), 1, "the refusal did not survive a redraw");
    }

    /// A write that lands clears whatever the address was refused for before.
    #[test]
    fn a_write_that_lands_clears_an_earlier_refusal() {
        let mut session = session();
        let mut history = History::default();
        let mut failures = Failures::default();
        let at = path("TIMEPLAYED");

        failures
            .seen
            .insert(key(&nfo(), &at.to_string()), "something earlier".to_owned());

        draw(|ui| {
            let document = session.document(&nfo()).expect("the sidecar opens");
            Editor::new(&mut history, &mut failures)
                .field(ui, &nfo(), document, &at, |_ui| Some(1234_u32));
        });

        assert_eq!(failures.len(), 0, "a stale refusal outlived a good write");
    }

    /// Reverting from the marker is an action the undo stack can take back.
    ///
    /// Revert is a kind of edit, restore this address to what the file holds,
    /// so it belongs on the stack exactly like typing does. Undo of a revert
    /// re-applies the change, which is what the user asked for both times.
    #[test]
    fn a_revert_is_an_action_like_any_other() {
        let mut session = session();
        let mut history = History::default();
        let mut failures = Failures::default();
        let at = path("TIMEPLAYED");

        let held: u32 = session
            .document(&nfo())
            .expect("the sidecar opens")
            .get_as("TIMEPLAYED")
            .expect("a playtime");

        {
            let document = session.document(&nfo()).expect("the sidecar opens");
            document
                .set_at(&at, GffValue::UInt32(held.wrapping_add(60)))
                .expect("the address resolves");
        }

        let change = session
            .document(&nfo())
            .expect("the sidecar opens")
            .changes()
            .get(&at)
            .cloned()
            .expect("the edit is in the change map");
        {
            let document = session.document(&nfo()).expect("the sidecar opens");
            Editor::new(&mut history, &mut failures).revert_at(&nfo(), document, &at, &change);
        }
        history.end_frame(&mut session, false);
        history.end_frame(&mut session, false);

        let document = session.document(&nfo()).expect("the sidecar opens");
        assert_eq!(
            document.get_at(&at),
            Ok(&GffValue::UInt32(held)),
            "the revert did not put the file's value back"
        );

        history.undo(&mut session);
        let document = session.document(&nfo()).expect("the sidecar opens");
        assert_eq!(
            document.get_at(&at),
            Ok(&GffValue::UInt32(held.wrapping_add(60))),
            "undoing a revert did not re-apply the change"
        );
    }
}
