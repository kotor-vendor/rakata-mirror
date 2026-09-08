//! What save this is, and the handful of facts about it that are editable.
//!
//! The panel that answers "is this the one I meant" in a glance, which is what
//! the screenshot is for. Everything here reads through the session's mount and
//! writes through the session's document, so an edit made here is one the
//! review pane sees and a commit writes.

use std::str::FromStr as _;

use egui::{TextureHandle, Ui};
use rakata_formats::GffPath;

use rakata_save::slot::SlotRole;

use crate::app::edit::Editor;
use crate::app::wording::Words;
use crate::session::{DocumentId, SaveSession};

/// The containers this panel draws fields out of.
///
/// Named because the labels come from the wording table, which is keyed on the
/// container a route belongs to, and the read-only half has no document open to
/// take that from.
const METADATA: [u8; 4] = *b"NFO ";
const PARTY_TABLE: [u8; 4] = *b"PT  ";

/// What this editor calls a field, or the engine spelling where it calls it
/// nothing.
///
/// Read from the table rather than written here, so the review pane, a search
/// result and this row say the same thing.
fn word<'a>(words: &'a Words, magic: [u8; 4], field: &'a str) -> &'a str {
    words.named(magic, &at(field)).unwrap_or(field)
}

/// How the engine's own load menu names this slot.
const fn role(role: SlotRole) -> &'static str {
    match role {
        SlotRole::QuickSave => "Quicksave",
        SlotRole::AutoSave => "Autosave",
        SlotRole::Manual => "Saved game",
        SlotRole::Foreign => "Not the engine's",
    }
}

/// Seconds as the engine counts them, in the units a person reads.
fn playtime(seconds: u32) -> String {
    format!("{}h {:02}m", seconds / 3600, (seconds % 3600) / 60)
}

/// Draws the panel, and says whether anything was edited.
pub(super) fn render(
    ui: &mut Ui,
    session: &mut SaveSession,
    texture: Option<&TextureHandle>,
    editor: &mut Editor,
    words: &Words,
) {
    ui.columns(2, |columns| {
        facts(&mut columns[0], session, editor, words);
        columns[1].heading("Screenshot");
        columns[1].separator();
        super::screenshot::render(&mut columns[1], texture);
    });
}

/// The read-only half: what the mount already decoded.
fn facts(ui: &mut Ui, session: &mut SaveSession, editor: &mut Editor, words: &Words) {
    let save = session.save();
    let slot_role = save.slot().role;
    let damaged = save.is_damaged();
    let defects = save.defects().len();
    let (area, last_module, played) = save
        .nfo()
        .map(|nfo| {
            (
                nfo.area_name.clone(),
                nfo.last_module.clone(),
                nfo.time_played,
            )
        })
        .unwrap_or_default();
    egui::Grid::new("overview-facts")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("Slot");
            ui.monospace(role(slot_role));
            ui.end_row();
            ui.label(word(words, METADATA, "AREANAME"));
            ui.monospace(&area);
            ui.end_row();
            ui.label(word(words, METADATA, "LASTMODULE"));
            ui.monospace(&last_module);
            ui.end_row();
            ui.label(word(words, METADATA, "TIMEPLAYED"));
            ui.monospace(playtime(played));
            ui.end_row();
        });

    // Structural damage, from the mount rather than from a rule. A save that
    // did not unpack cleanly is a fact about the file, and saying so here is
    // the half of Diagnostics that has a backing today.
    if damaged {
        ui.separator();
        ui.colored_label(
            crate::app::widgets::WRONG,
            format!("This save did not unpack cleanly: {defects} resources unreadable"),
        );
    }

    ui.separator();
    editable(ui, session, editor, words);
}

/// The editable half, written through the session's documents.
///
/// Two files rather than one. The load-menu metadata and the party purse are
/// separate sidecars, and the cheat flag is in both of them: the engine writes
/// one value to `CHEATUSED` and to the party table's `PT_CHEAT_USED`, so a
/// control that set only one would leave the save disagreeing with itself
/// about whether it had been cheated.
fn editable(ui: &mut Ui, session: &mut SaveSession, editor: &mut Editor, words: &Words) {
    if let Some(cheated) = metadata_fields(ui, session, editor, words) {
        mirror_cheat_flag(session, cheated, editor);
    }
    ui.separator();
    purse_fields(ui, session, editor, words);
}

/// The load-menu metadata, answering with the cheat flag when it just moved.
///
/// The flag comes back rather than being written here, because its other copy
/// is in a file this cannot hold open at the same time.
fn metadata_fields(
    ui: &mut Ui,
    session: &mut SaveSession,
    editor: &mut Editor,
    words: &Words,
) -> Option<bool> {
    let id = DocumentId::metadata();
    let document = match session.document(&id) {
        Ok(document) => document,
        Err(error) => {
            crate::app::widgets::problem(ui, &error);
            return None;
        }
    };

    // Read out of the document rather than out of the mount's decoded `Nfo`,
    // so what is drawn is what an edit will be measured against. Reading the
    // mount would show the value as it was when the save was opened and leave
    // a field that visibly ignores what was just typed into it.
    let mut name: String = document.get_as("SAVEGAMENAME").unwrap_or_default();
    let was_cheated: bool = document.get_as("CHEATUSED").unwrap_or(false);
    let mut cheated = was_cheated;

    egui::Grid::new("overview-editable")
        .num_columns(3)
        .show(ui, |ui| {
            ui.label(word(words, METADATA, "SAVEGAMENAME"));
            editor.field(ui, &id, document, &at("SAVEGAMENAME"), |ui| {
                // The document drops a recording that comes back to what the
                // file held, so a field rewriting its own value every frame
                // costs one comparison rather than a change row.
                ui.text_edit_singleline(&mut name)
                    .changed()
                    .then(|| name.clone())
            });
            ui.end_row();

            ui.label(word(words, METADATA, "CHEATUSED"));
            editor.field(ui, &id, document, &at("CHEATUSED"), |ui| {
                ui.checkbox(&mut cheated, "")
                    .changed()
                    .then(|| u8::from(cheated))
            });
            ui.end_row();
        });

    // Compared either side of the grid rather than reported by the control,
    // because the checkbox is not the only thing that moves this flag: the
    // marker beside it reverts, and both copies have to follow. Reading it
    // back also means an undo, which lands outside this frame, leaves the two
    // agreeing without the mirror fighting it.
    let now: bool = document.get_as("CHEATUSED").unwrap_or(false);
    (now != was_cheated).then_some(now)
}

/// The purse and the shared pool, both on the party table.
fn purse_fields(ui: &mut Ui, session: &mut SaveSession, editor: &mut Editor, words: &Words) {
    let id = DocumentId::party_table();
    let document = match session.document(&id) {
        Ok(document) => document,
        Err(error) => {
            crate::app::widgets::problem(ui, &error);
            return;
        }
    };

    let mut credits: u32 = document.get_as("PT_GOLD").unwrap_or_default();
    let mut pool: i32 = document.get_as("PT_XP_POOL").unwrap_or_default();

    egui::Grid::new("overview-purse")
        .num_columns(3)
        .show(ui, |ui| {
            ui.label(word(words, PARTY_TABLE, "PT_GOLD"));
            editor.field(ui, &id, document, &at("PT_GOLD"), |ui| {
                ui.add(egui::DragValue::new(&mut credits))
                    .changed()
                    .then_some(credits)
            });
            ui.end_row();

            ui.label(word(words, PARTY_TABLE, "PT_XP_POOL"));
            editor.field(ui, &id, document, &at("PT_XP_POOL"), |ui| {
                ui.add(egui::DragValue::new(&mut pool))
                    .changed()
                    .then_some(pool)
            });
            ui.end_row();
        });
}

/// Writes the party table's copy of the cheat flag.
///
/// `savenfo`'s `CHEATUSED` and the party table's `PT_CHEAT_USED` are one flag
/// the engine writes into two files. The save carries both, and a save whose
/// two copies disagree is one no writer of the engine's could have produced.
fn mirror_cheat_flag(session: &mut SaveSession, cheated: bool, editor: &mut Editor) {
    let id = DocumentId::party_table();
    match session.document(&id) {
        Ok(document) => editor.mirror(&id, document, &at("PT_CHEAT_USED"), u8::from(cheated)),
        Err(error) => {
            tracing::error!(%error, "the party table would not open to follow the cheat flag");
        }
    }
}

/// One of this panel's own addresses.
///
/// Every caller passes a literal, so the parse cannot fail on anything a user
/// can reach.
fn at(field: &str) -> GffPath {
    GffPath::from_str(field).expect("the panel's addresses are literals")
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;

    use rakata_extract::GameVfs;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

    /// What an [`Editor`] borrows, owned so a test can hand out several.
    #[derive(Default)]
    struct EditorState {
        history: crate::app::history::History,
        failures: crate::app::edit::Failures,
    }

    fn editor(state: &mut EditorState) -> Editor<'_> {
        Editor::new(&mut state.history, &mut state.failures)
    }

    /// Moves the load menu's copy of the cheat flag, by whatever route.
    ///
    /// The mirror is what the tests below are about, so how the first copy
    /// moved is deliberately not part of them.
    fn set_menu_flag(session: &mut SaveSession, flag: bool) {
        session
            .document(&DocumentId::metadata())
            .expect("a savenfo")
            .set("CHEATUSED", u8::from(flag))
            .expect("the address resolves");
    }

    use crate::app::testing::draw;

    fn session() -> SaveSession {
        SaveSession::open(
            PathBuf::from(FIXTURES).join("000000 - QUICKSAVE"),
            GameVfs::new(),
        )
        .expect("the fixture mounts")
    }

    /// Both copies of the cheat flag, read from the two files that carry it.
    fn both_flags(session: &mut SaveSession) -> (bool, bool) {
        let menu = session
            .document(&DocumentId::metadata())
            .expect("a savenfo")
            .get_as("CHEATUSED")
            .expect("the load menu carries the flag");
        let table = session
            .document(&DocumentId::party_table())
            .expect("a party table")
            .get_as("PT_CHEAT_USED")
            .expect("the party table carries the flag");
        (menu, table)
    }

    /// The two copies of the cheat flag move together, which is the reason the
    /// panel opens a second document at all.
    ///
    /// The fixture is asserted to start in agreement, because a save whose two
    /// copies already differed would let a broken mirror pass.
    #[test]
    fn setting_the_cheat_flag_moves_both_copies() {
        let mut session = session();
        let mut state = EditorState::default();
        let (menu, table) = both_flags(&mut session);
        assert_eq!(
            menu, table,
            "the fixture disagrees with itself to begin with"
        );

        set_menu_flag(&mut session, !menu);
        mirror_cheat_flag(&mut session, !menu, &mut editor(&mut state));

        assert_eq!(
            both_flags(&mut session),
            (!menu, !menu),
            "one copy of the cheat flag moved without the other"
        );
    }

    /// Reverting the load menu's copy takes the party table's copy back with
    /// it. A revert is otherwise the shortest route to a save that contradicts
    /// itself.
    #[test]
    fn reverting_the_cheat_flag_moves_both_copies_back() {
        let mut session = session();
        let mut state = EditorState::default();
        let (menu, _) = both_flags(&mut session);

        set_menu_flag(&mut session, !menu);
        mirror_cheat_flag(&mut session, !menu, &mut editor(&mut state));
        assert_eq!(
            both_flags(&mut session),
            (!menu, !menu),
            "nothing had moved, so the revert below would have nothing to undo"
        );

        // However the flag got put back. What is under test is that the other
        // copy follows it, not the route the first one took.
        set_menu_flag(&mut session, menu);
        let restored = session
            .document(&DocumentId::metadata())
            .expect("a savenfo")
            .get_as("CHEATUSED")
            .expect("still there");
        mirror_cheat_flag(&mut session, restored, &mut editor(&mut state));

        assert_eq!(both_flags(&mut session), (menu, menu));
    }

    /// The purse and the pool land on the party table, and are what the review
    /// pane will list.
    ///
    /// The Rust types are the widths the file holds. A document refuses a write
    /// that would change a field's wire type, so picking the wrong one here
    /// does not truncate the value, it drops the edit.
    #[test]
    fn the_purse_and_the_pool_are_written_to_the_party_table() {
        let mut session = session();
        let mut state = EditorState::default();
        let id = DocumentId::party_table();

        draw(|ui| {
            let document = session.document(&id).expect("a party table");
            let mut editor = editor(&mut state);
            editor.field(ui, &id, document, &at("PT_GOLD"), |_ui| Some(12_345_u32));
            editor.field(ui, &id, document, &at("PT_XP_POOL"), |_ui| Some(-7_i32));
        });

        let document = session.document(&id).expect("a party table");
        assert_eq!(
            document.get_as::<u32>("PT_GOLD").expect("still there"),
            12_345
        );
        assert_eq!(
            document.get_as::<i32>("PT_XP_POOL").expect("still there"),
            -7
        );
        assert_eq!(document.changes().len(), 2, "an edit went unrecorded");
    }
}
