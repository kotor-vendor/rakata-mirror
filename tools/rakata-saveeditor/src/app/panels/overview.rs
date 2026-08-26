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
use crate::session::{DocumentId, SaveSession};

/// The load-menu metadata, which is the file this panel edits.
fn metadata() -> DocumentId {
    DocumentId::Sidecar("savenfo.res".to_owned())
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
pub(super) fn render(ui: &mut Ui, session: &mut SaveSession, texture: Option<&TextureHandle>) {
    ui.columns(2, |columns| {
        facts(&mut columns[0], session);
        columns[1].heading("Screenshot");
        columns[1].separator();
        super::screenshot::render(&mut columns[1], texture);
    });
}

/// The read-only half: what the mount already decoded.
fn facts(ui: &mut Ui, session: &mut SaveSession) {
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
    // The purse and the pool are read from the party table here and edited on
    // the panel that still owns them, so this shows one writer's value rather
    // than offering a second.
    let purse = save.party_table().map(|table| (table.gold, table.xp_pool));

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
            if let Some((gold, xp)) = purse {
                ui.label("Credits");
                ui.monospace(gold.to_string());
                ui.end_row();
                ui.label("Party XP");
                ui.monospace(xp.to_string());
                ui.end_row();
            }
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
    editable(ui, session);
}

/// The editable half, written through the session's one document.
fn editable(ui: &mut Ui, session: &mut SaveSession) {
    let id = metadata();
    let document = match session.document(&id) {
        Ok(document) => document,
        Err(error) => {
            ui.colored_label(egui::Color32::from_rgb(0xC0, 0x50, 0x30), error.to_string());
            return;
        }
    };

    // Read out of the document rather than out of the mount's decoded `Nfo`,
    // so what is drawn is what an edit will be measured against. Reading the
    // mount would show the value as it was when the save was opened and leave
    // a field that visibly ignores what was just typed into it.
    let mut name = document
        .get("SAVEGAMENAME")
        .ok()
        .and_then(|value| match value {
            rakata_formats::GffValue::String(text) => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_default();
    let mut cheated = document
        .get("CHEATUSED")
        .ok()
        .and_then(|value| match value {
            rakata_formats::GffValue::UInt8(flag) => Some(*flag != 0),
            _ => None,
        })
        .unwrap_or(false);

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
                let _ = document.set("SAVEGAMENAME", name.clone());
            }
            marker(ui, document, "SAVEGAMENAME", &mut revert);
            ui.end_row();

            ui.label("Cheat used");
            if ui.checkbox(&mut cheated, "").changed() {
                let _ = document.set("CHEATUSED", u8::from(cheated));
            }
            marker(ui, document, "CHEATUSED", &mut revert);
            ui.end_row();
        });

    if let Some(path) = revert {
        if let Some(change) = document.changes().get(&path).cloned() {
            let _ = match (change.before, change.current) {
                (Some(before), Some(_)) => document.set_at(&path, before).map(|_| ()),
                (None, Some(_)) => document.remove_at(&path).map(|_| ()),
                (Some(before), None) => document.insert_at(&path, before),
                (None, None) => Ok(()),
            };
        }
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
