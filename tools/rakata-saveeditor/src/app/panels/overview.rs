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

use crate::app::dirty;
use crate::app::history::History;
use crate::session::{DocumentId, SaveSession};

/// The load-menu metadata, one of the two files this panel edits.
fn metadata() -> DocumentId {
    DocumentId::Sidecar("savenfo.res".to_owned())
}

/// The party table, which holds the purse, the pool and the cheat flag.
fn party_table() -> DocumentId {
    DocumentId::Sidecar("PARTYTABLE.res".to_owned())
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
    history: &mut History,
) {
    ui.columns(2, |columns| {
        facts(&mut columns[0], session, history);
        columns[1].heading("Screenshot");
        columns[1].separator();
        super::screenshot::render(&mut columns[1], texture);
    });
}

/// The read-only half: what the mount already decoded.
fn facts(ui: &mut Ui, session: &mut SaveSession, history: &mut History) {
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
            ui.label("Area");
            ui.monospace(&area);
            ui.end_row();
            ui.label("Last module");
            ui.monospace(&last_module);
            ui.end_row();
            ui.label("Playtime");
            ui.monospace(playtime(played));
            ui.end_row();
        });

    // Structural damage, from the mount rather than from a rule. A save that
    // did not unpack cleanly is a fact about the file, and saying so here is
    // the half of Diagnostics that has a backing today.
    if damaged {
        ui.separator();
        ui.colored_label(
            egui::Color32::from_rgb(0xC0, 0x50, 0x30),
            format!("This save did not unpack cleanly: {defects} resources unreadable"),
        );
    }

    ui.separator();
    editable(ui, session, history);
}

/// The editable half, written through the session's documents.
///
/// Two files rather than one. The load-menu metadata and the party purse are
/// separate sidecars, and the cheat flag is in both of them: the engine writes
/// one value to `CHEATUSED` and to the party table's `PT_CHEAT_USED`, so a
/// control that set only one would leave the save disagreeing with itself
/// about whether it had been cheated.
fn editable(ui: &mut Ui, session: &mut SaveSession, history: &mut History) {
    if let Some(cheated) = metadata_fields(ui, session, history) {
        mirror_cheat_flag(session, cheated, history);
    }
    ui.separator();
    purse_fields(ui, session, history);
}

/// The load-menu metadata, answering with the cheat flag when it just moved.
///
/// The flag comes back rather than being written here, because its other copy
/// is in a file this cannot hold open at the same time.
fn metadata_fields(ui: &mut Ui, session: &mut SaveSession, history: &mut History) -> Option<bool> {
    let id = metadata();
    let document = match session.document(&id) {
        Ok(document) => document,
        Err(error) => {
            ui.colored_label(egui::Color32::from_rgb(0xC0, 0x50, 0x30), error.to_string());
            return None;
        }
    };

    // Read out of the document rather than out of the mount's decoded `Nfo`,
    // so what is drawn is what an edit will be measured against. Reading the
    // mount would show the value as it was when the save was opened and leave
    // a field that visibly ignores what was just typed into it.
    let mut name: String = document.get_as("SAVEGAMENAME").unwrap_or_default();
    let mut cheated: bool = document.get_as("CHEATUSED").unwrap_or(false);
    let mut moved = None;

    // Collected while the grid is drawn and applied after, because reverting
    // mutates the map the marker is read out of.
    let mut revert: Option<GffPath> = None;

    egui::Grid::new("overview-editable")
        .num_columns(3)
        .show(ui, |ui| {
            ui.label("Save name");
            if ui.text_edit_singleline(&mut name).changed() {
                // The document drops a recording that comes back to what the
                // file held, so a field rewriting its own value every frame
                // costs one comparison rather than a change row.
                write(history, &id, document, "SAVEGAMENAME", name.clone());
            }
            marker(ui, document, "SAVEGAMENAME", &mut revert);
            ui.end_row();

            ui.label("Cheat used");
            if ui.checkbox(&mut cheated, "").changed() {
                write(history, &id, document, "CHEATUSED", u8::from(cheated));
                moved = Some(cheated);
            }
            marker(ui, document, "CHEATUSED", &mut revert);
            ui.end_row();
        });

    if let Some(path) = revert {
        let flag = path.to_string() == "CHEATUSED";
        revert_at(history, &id, document, &path);
        // Putting one copy back has to put the other back too, or a revert is
        // how the two come apart.
        if flag {
            moved = Some(document.get_as("CHEATUSED").unwrap_or(false));
        }
    }
    moved
}

/// The purse and the shared pool, both on the party table.
fn purse_fields(ui: &mut Ui, session: &mut SaveSession, history: &mut History) {
    let id = party_table();
    let document = match session.document(&id) {
        Ok(document) => document,
        Err(error) => {
            ui.colored_label(egui::Color32::from_rgb(0xC0, 0x50, 0x30), error.to_string());
            return;
        }
    };

    let mut credits: u32 = document.get_as("PT_GOLD").unwrap_or_default();
    let mut pool: i32 = document.get_as("PT_XP_POOL").unwrap_or_default();
    let mut revert: Option<GffPath> = None;

    egui::Grid::new("overview-purse")
        .num_columns(3)
        .show(ui, |ui| {
            ui.label("Credits");
            if ui.add(egui::DragValue::new(&mut credits)).changed() {
                write(history, &id, document, "PT_GOLD", credits);
            }
            marker(ui, document, "PT_GOLD", &mut revert);
            ui.end_row();

            ui.label("Party XP");
            if ui.add(egui::DragValue::new(&mut pool)).changed() {
                write(history, &id, document, "PT_XP_POOL", pool);
            }
            marker(ui, document, "PT_XP_POOL", &mut revert);
            ui.end_row();
        });

    if let Some(path) = revert {
        revert_at(history, &id, document, &path);
    }
}

/// Writes the party table's copy of the cheat flag.
///
/// `savenfo`'s `CHEATUSED` and the party table's `PT_CHEAT_USED` are one flag
/// the engine writes into two files. The save carries both, and a save whose
/// two copies disagree is one no writer of the engine's could have produced.
fn mirror_cheat_flag(session: &mut SaveSession, cheated: bool, history: &mut History) {
    let id = party_table();
    match session.document(&id) {
        Ok(document) => write(history, &id, document, "PT_CHEAT_USED", u8::from(cheated)),
        Err(error) => {
            tracing::error!(%error, "the party table would not open to follow the cheat flag");
        }
    }
}

/// Writes one field, and says so in the log when it does not land.
///
/// A refused edit is otherwise silent: the control springs back on the next
/// frame with nothing on screen saying why.
fn write<T: rakata_formats::schema::GffScalar>(
    history: &mut History,
    id: &DocumentId,
    document: &mut rakata_formats::GffDocument,
    field: &str,
    value: T,
) {
    let Ok(at) = GffPath::from_str(field) else {
        tracing::error!(field, "an overview address would not parse");
        return;
    };
    if let Err(error) = history.around(id, &at, document, |document| document.set(field, value)) {
        tracing::error!(field, %error, "an overview edit did not apply");
    }
}

/// Puts one field back to what the file it was opened from held.
fn revert_at(
    history: &mut History,
    id: &DocumentId,
    document: &mut rakata_formats::GffDocument,
    path: &GffPath,
) {
    let Some(change) = document.changes().get(path).cloned() else {
        return;
    };
    // Recorded like any other action. Putting a field back to what the file
    // held is something the user did, and ctrl-Z has to be able to take it
    // back like anything else.
    let outcome = history.around(id, path, document, |document| {
        match (change.before, change.current) {
            (Some(before), Some(_)) => document.set_at(path, before).map(|_| ()),
            (None, Some(_)) => document.remove_at(path).map(|_| ()),
            (Some(before), None) => document.insert_at(path, before),
            (None, None) => Ok(()),
        }
    });
    if let Err(error) = outcome {
        tracing::error!(%path, %error, "a revert did not apply");
    }
}

/// The mark beside a field that differs from the file it was opened from.
///
/// Read out of the document rather than out of a flag this panel keeps. A
/// second record of what changed is the failure the change map exists to
/// prevent, moved into the panel.
///
/// Nothing is drawn for a clean field, so the ordinary case is quiet and the
/// mark means something when it appears.
fn marker(
    ui: &mut Ui,
    document: &rakata_formats::GffDocument,
    label: &str,
    revert: &mut Option<GffPath>,
) {
    let Ok(path) = GffPath::from_str(label) else {
        return;
    };
    let Some(change) = dirty::at(document, &path) else {
        ui.label("");
        return;
    };
    let was = change
        .before
        .as_ref()
        .map_or_else(|| "(absent)".to_owned(), crate::app::review::render_value);
    if ui
        .button("revert")
        .on_hover_text(format!("the file holds {was}"))
        .clicked()
    {
        *revert = Some(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;

    use rakata_extract::GameVfs;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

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
            .document(&metadata())
            .expect("a savenfo")
            .get_as("CHEATUSED")
            .expect("the load menu carries the flag");
        let table = session
            .document(&party_table())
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
        let (menu, table) = both_flags(&mut session);
        assert_eq!(
            menu, table,
            "the fixture disagrees with itself to begin with"
        );

        write(
            &mut History::default(),
            &metadata(),
            session.document(&metadata()).expect("a savenfo"),
            "CHEATUSED",
            u8::from(!menu),
        );
        mirror_cheat_flag(&mut session, !menu, &mut History::default());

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
        let (menu, _) = both_flags(&mut session);

        write(
            &mut History::default(),
            &metadata(),
            session.document(&metadata()).expect("a savenfo"),
            "CHEATUSED",
            u8::from(!menu),
        );
        mirror_cheat_flag(&mut session, !menu, &mut History::default());
        assert_eq!(
            both_flags(&mut session),
            (!menu, !menu),
            "nothing had moved, so the revert below would have nothing to undo"
        );

        let path = GffPath::from_str("CHEATUSED").expect("an address");
        revert_at(
            &mut History::default(),
            &metadata(),
            session.document(&metadata()).expect("a savenfo"),
            &path,
        );
        let restored = session
            .document(&metadata())
            .expect("a savenfo")
            .get_as("CHEATUSED")
            .expect("still there");
        mirror_cheat_flag(&mut session, restored, &mut History::default());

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
        let document = session.document(&party_table()).expect("a party table");

        let history = &mut History::default();
        let id = party_table();
        write(history, &id, document, "PT_GOLD", 12_345_u32);
        write(history, &id, document, "PT_XP_POOL", -7_i32);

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
