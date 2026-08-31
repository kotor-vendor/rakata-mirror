//! Quests, which the file keeps as a list on the party table.
//!
//! # Why this is not a tab called "party table"
//!
//! `JNL_Entries` lives in `PARTYTABLE.res` beside the party's gold and its
//! roster, because that is where the engine's writer put it. Nobody thinks of a
//! quest as a fact about a party table, so the file's arrangement is not the
//! panel's.
//!
//! # This is the panel that degrades worst without an installation
//!
//! An entry is a plot identifier and a stage number. The text a player read in
//! their journal is not in the save at all: it is looked up in the game's own
//! data by that pair. So without an install this is a list of identifiers and
//! integers, which is honest and nearly meaningless, and it says so rather than
//! presenting the numbers as though they were the content.

use egui::Ui;

use std::str::FromStr as _;

use rakata_formats::GffPath;

use crate::app::edit::Editor;

/// What a row somebody was sent to is drawn in.
///
/// Distinct from the amber a dirty marker uses and the red a refusal uses,
/// because arriving somewhere is not a warning about it.
const LANDED: egui::Color32 = egui::Color32::from_rgb(0x50, 0xA0, 0xC0);
use crate::session::{DocumentId, SaveSession};

/// The address of one entry's field, for the document to edit through.
///
/// Built from the list index rather than searched for, which is what keeps this
/// and the review pane naming the same address for the same edit.
fn entry_path(index: usize, label: &str) -> String {
    format!("JNL_Entries[{index}].{label}")
}

/// The same address, parsed.
///
/// The text is built here out of an index and a literal, so the parse cannot
/// fail on anything a user can reach.
fn entry_at(index: usize, label: &str) -> GffPath {
    GffPath::from_str(&entry_path(index, label)).expect("an index and a literal label")
}

/// The quests as the file now stands, or `None` once a reason has been drawn.
///
/// Through the document rather than the mount. The mount describes the save as
/// it was opened and never re-reads, so binding a control to it shows the value
/// before the edit on the very next frame.
fn entries(session: &mut SaveSession) -> Result<Vec<(String, i32)>, String> {
    let document = session
        .document(&DocumentId::party_table())
        .map_err(|error| error.to_string())?;
    let table = document
        .view::<rakata_save::partytable::PartyTable>()
        .map_err(|error| error.to_string())?;
    Ok(table
        .journal
        .into_iter()
        .map(|entry| (entry.plot_id, entry.state))
        .collect())
}

/// [`entries`], with a reason drawn in place of a list.
///
/// Absent is not broken and broken is not absent: a save carrying no party
/// table records no quests, and one whose party table will not read is a
/// different thing that says so.
fn entries_or_message(ui: &mut Ui, session: &mut SaveSession) -> Option<Vec<(String, i32)>> {
    match entries(session) {
        Ok(entries) => Some(entries),
        Err(reason) => {
            ui.label(reason);
            None
        }
    }
}

/// Draws the journal.
pub(super) fn render(
    ui: &mut Ui,
    session: &mut SaveSession,
    editor: &mut Editor,
    landing: Option<&mut crate::app::search::Landing>,
) {
    let Some(entries) = entries_or_message(ui, session) else {
        return;
    };

    if entries.is_empty() {
        ui.label("No quests have been started yet.");
        return;
    }

    let resolved = session.save().vfs().game_root().is_some();
    if !resolved {
        ui.label(
            "Without an installation the journal is plot identifiers and stage \
             numbers. The text a player read is in the game's own data, not in \
             the save.",
        );
        ui.separator();
    }

    let id = DocumentId::party_table();
    // Taken here so the closures below borrow a plain option rather than the
    // application's own state.
    let mut landing = landing;
    let document = match session.document(&id) {
        Ok(document) => document,
        Err(error) => {
            ui.colored_label(egui::Color32::from_rgb(0xC0, 0x50, 0x30), error.to_string());
            return;
        }
    };

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Grid::new("journal-entries")
                .num_columns(3)
                .striped(true)
                .show(ui, |ui| {
                    ui.label("Quest");
                    ui.label("Stage");
                    ui.label("");
                    ui.end_row();

                    for (index, (plot, state)) in entries.iter().enumerate() {
                        let at = entry_at(index, "JNL_State");
                        // The row somebody was sent to, tinted so they can see
                        // which of forty quests they asked for. Scrolled to
                        // once: repeating it would drag the view back every
                        // time they scrolled away.
                        let landed = landing.as_ref().is_some_and(|l| l.marks(&id, &at));
                        if let Some(landing) = landing.as_mut() {
                            if landing.take_scroll(&id, &at) {
                                ui.scroll_to_cursor(Some(egui::Align::Center));
                            }
                        }
                        if landed {
                            ui.visuals_mut().override_text_color = Some(LANDED);
                        }
                        // The identifier is the truth and is always shown. A
                        // resolved title would sit beside it rather than
                        // replace it, for the reason every decorated value
                        // does.
                        ui.monospace(plot);
                        let mut staged = *state;
                        editor.field(ui, &id, document, &at, |ui| {
                            // No range. A stage is an entry `ID` from the
                            // game's own journal, so the numbers a plot uses
                            // are whatever its author picked: the shipped
                            // `global.jrl` runs past 100 and a mod's journal
                            // can go anywhere in the field's `INT`. A
                            // `DragValue` clamps an existing value to its range
                            // on the frame it is drawn and reports the clamp as
                            // a change, so any bound narrower than the type
                            // rewrites a save just by being looked at.
                            ui.add(egui::DragValue::new(&mut staged))
                                .changed()
                                .then_some(staged)
                        });
                        ui.visuals_mut().override_text_color = None;
                        ui.end_row();
                    }
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;

    use rakata_extract::GameVfs;
    use rakata_formats::GffValue;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

    /// What an [`Editor`] borrows, owned so a test can hand out several.
    #[derive(Default)]
    struct EditorState {
        history: crate::app::history::History,
        failures: crate::app::edit::Failures,
    }

    /// Runs one frame of a panel with no window and no user input.
    ///
    /// Enough to catch a widget that writes merely by being drawn, which is
    /// not something reading the panel's data flow can tell you. Fonts are
    /// emptied because nothing here looks at the pixels.
    fn draw(contents: impl FnMut(&mut Ui)) {
        let mut contents = contents;
        let context = egui::Context::default();
        context.set_fonts(egui::FontDefinitions::empty());
        let _ = context.run(egui::RawInput::default(), |context| {
            egui::CentralPanel::default().show(context, &mut contents);
        });
    }

    /// Every address this panel builds has to resolve in the document, and to
    /// the value the typed view read at the same place.
    ///
    /// This is the join the panel rests on: it reads through `DocumentId::party_table()`
    /// and writes through the document, and nothing else checks that the two
    /// agree about where an entry is. A silent disagreement would move a
    /// control and change a different quest.
    #[test]
    fn every_address_the_panel_builds_names_the_entry_it_read() {
        let mut checked = 0;
        for slot in [
            "000000 - QUICKSAVE",
            "000001 - AUTOSAVE",
            "000007 - Game6",
            "000008 - Game7",
        ] {
            let mut session = SaveSession::open(PathBuf::from(FIXTURES).join(slot), GameVfs::new())
                .expect("the fixture mounts");
            let read: Vec<(String, i32)> = session
                .save()
                .party_table()
                .expect("a party table")
                .journal
                .iter()
                .map(|entry| (entry.plot_id.clone(), entry.state))
                .collect();
            assert!(!read.is_empty(), "{slot} records no quests");

            let document = session
                .document(&DocumentId::party_table())
                .expect("a party table");
            for (index, (plot, state)) in read.iter().enumerate() {
                let at = entry_path(index, "JNL_State");
                assert_eq!(
                    document.get(&at).expect("the address resolves"),
                    &GffValue::Int32(*state),
                    "{slot}: {at} is not the stage the view read"
                );
                let named = entry_path(index, "JNL_PlotID");
                assert_eq!(
                    document.get(&named).expect("the address resolves"),
                    &GffValue::String(plot.clone()),
                    "{slot}: {named} is a different quest from the one shown"
                );
                checked += 1;
            }
        }
        assert!(
            checked > 20,
            "only {checked} entries, too few to have read the corpus"
        );
    }

    /// An edit lands at the entry it was made on, and leaves its neighbours
    /// alone. Off-by-one here would silently rewrite a different quest.
    #[test]
    fn editing_one_entry_leaves_the_others_untouched() {
        let mut session = SaveSession::open(
            PathBuf::from(FIXTURES).join("000000 - QUICKSAVE"),
            GameVfs::new(),
        )
        .expect("the fixture mounts");
        let before: Vec<i32> = session
            .save()
            .party_table()
            .expect("a party table")
            .journal
            .iter()
            .map(|entry| entry.state)
            .collect();

        let document = session
            .document(&DocumentId::party_table())
            .expect("a party table");
        document
            .set(&entry_path(1, "JNL_State"), 42_i32)
            .expect("the address resolves");

        assert_eq!(document.changes().len(), 1, "more than one quest moved");
        for (index, was) in before.iter().enumerate() {
            let found = document
                .get(&entry_path(index, "JNL_State"))
                .expect("still resolves");
            let expected = if index == 1 { 42 } else { *was };
            assert_eq!(found, &GffValue::Int32(expected), "entry {index}");
        }
    }

    /// What the panel would draw after an edit is the edited value.
    ///
    /// The mount describes the file as opened and never re-reads, so a control
    /// bound to it shows the old value on the next redraw: the edit lands in
    /// the document, the frame after reads the mount, and the control springs
    /// back. Nothing about that fails, which is why it wants a test.
    #[test]
    fn a_stage_that_was_just_changed_is_the_one_shown() {
        let mut session = SaveSession::open(
            PathBuf::from(FIXTURES).join("000000 - QUICKSAVE"),
            GameVfs::new(),
        )
        .expect("the fixture mounts");

        let before = entries(&mut session).expect("a party table");
        assert!(!before.is_empty(), "the fixture records quests");
        let moved = before[0].1.wrapping_add(1);

        session
            .document(&DocumentId::party_table())
            .expect("a party table")
            .set(&entry_path(0, "JNL_State"), moved)
            .expect("the address resolves");

        assert_eq!(
            entries(&mut session).expect("a party table")[0].1,
            moved,
            "the panel would redraw the value the file was opened with"
        );
    }

    /// Drawing the panel over a stage the shipped journal really uses does not
    /// rewrite it.
    ///
    /// The regression this exists for: a `DragValue` carrying a range clamps
    /// whatever it is handed on the frame it draws, before the check that
    /// decides whether its response counts as changed. With a range of
    /// `0..=100` on this control, opening a save at `kas23_mainwookplot` stage
    /// 150 silently moved it to 100 and offered the result as an edit the user
    /// had made. Reverting it did not help, because the next frame drew the
    /// same clamp again.
    ///
    /// So this renders the panel for real rather than testing the address
    /// arithmetic, which was never the part that was wrong.
    #[test]
    fn drawing_a_stage_the_journal_uses_does_not_move_it() {
        let mut session = SaveSession::open(
            PathBuf::from(FIXTURES).join("000000 - QUICKSAVE"),
            GameVfs::new(),
        )
        .expect("the fixture mounts");
        let mut state = EditorState::default();

        // Above every committed fixture, and a stage the shipped `global.jrl`
        // defines: its entry ids run to 150.
        let staged = 150_i32;
        session
            .document(&DocumentId::party_table())
            .expect("a party table")
            .set(&entry_path(0, "JNL_State"), staged)
            .expect("the address resolves");
        let deliberate = session
            .document(&DocumentId::party_table())
            .expect("a party table")
            .changes()
            .len();

        draw(|ui| {
            render(
                ui,
                &mut session,
                &mut Editor::new(&mut state.history, &mut state.failures),
                None,
            )
        });

        let document = session
            .document(&DocumentId::party_table())
            .expect("a party table");
        assert_eq!(
            document.get(&entry_path(0, "JNL_State")),
            Ok(&GffValue::Int32(staged)),
            "drawing the panel moved a stage nobody touched"
        );
        assert_eq!(
            document.changes().len(),
            deliberate,
            "drawing the panel invented an edit"
        );
    }
}
