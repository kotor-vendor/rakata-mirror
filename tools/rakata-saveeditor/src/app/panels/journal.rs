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

use rakata_formats::{GffPath, GffValue};

use crate::app::history::History;
use crate::session::{DocumentId, SaveSession};

/// The party table, which is where the engine keeps the journal.
fn party_table() -> DocumentId {
    DocumentId::Sidecar("PARTYTABLE.res".to_owned())
}

/// The address of one entry's field, for the document to edit through.
///
/// Built from the list index rather than searched for, which is what keeps this
/// and the review pane naming the same address for the same edit.
fn entry_path(index: usize, label: &str) -> String {
    format!("JNL_Entries[{index}].{label}")
}

/// The quests as the file now stands, or `None` once a reason has been drawn.
///
/// Through the document rather than the mount. The mount describes the save as
/// it was opened and never re-reads, so binding a control to it shows the value
/// before the edit on the very next frame.
fn entries(session: &mut SaveSession) -> Result<Vec<(String, i32)>, String> {
    let document = session
        .document(&party_table())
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
pub(super) fn render(ui: &mut Ui, session: &mut SaveSession, history: &mut History) {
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

    let mut edit: Option<(usize, i32)> = None;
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
                        // The identifier is the truth and is always shown. A
                        // resolved title would sit beside it rather than
                        // replace it, for the reason every decorated value
                        // does.
                        ui.monospace(plot);
                        let mut staged = *state;
                        if ui
                            .add(egui::DragValue::new(&mut staged).range(0..=100))
                            .changed()
                        {
                            edit = Some((index, staged));
                        }
                        ui.label("");
                        ui.end_row();
                    }
                });
        });

    if let Some((index, state)) = edit {
        let path = entry_path(index, "JNL_State");
        match session.document(&party_table()) {
            // Reported rather than dropped. An edit that silently does nothing
            // is the worst outcome available here: the control moves, the
            // review pane stays empty, and the save is written without it.
            Ok(document) => {
                let at = match GffPath::from_str(&path) {
                    Ok(at) => at,
                    Err(error) => {
                        tracing::error!(%path, %error, "a journal address would not parse");
                        return;
                    }
                };
                if let Err(error) = history.around(&party_table(), &at, document, |document| {
                    document.set_at(&at, GffValue::Int32(state))
                }) {
                    tracing::error!(%path, %error, "a journal edit did not apply");
                }
            }
            Err(error) => tracing::error!(%error, "the party table would not open"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;

    use rakata_extract::GameVfs;
    use rakata_formats::GffValue;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

    /// Every address this panel builds has to resolve in the document, and to
    /// the value the typed view read at the same place.
    ///
    /// This is the join the panel rests on: it reads through `party_table()`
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

            let document = session.document(&party_table()).expect("a party table");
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

        let document = session.document(&party_table()).expect("a party table");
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
            .document(&party_table())
            .expect("a party table")
            .set(&entry_path(0, "JNL_State"), moved)
            .expect("the address resolves");

        assert_eq!(
            entries(&mut session).expect("a party table")[0].1,
            moved,
            "the panel would redraw the value the file was opened with"
        );
    }
}
