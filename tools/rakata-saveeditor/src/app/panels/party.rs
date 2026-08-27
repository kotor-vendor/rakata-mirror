//! The crew: who is recruited, who is travelling with you, and what they are.
//!
//! # Two questions, one panel
//!
//! "Who are my characters" and "who is in my party" are the same question to a
//! player and live in two files: a companion's own snapshot is a resource in
//! the archive, and whether they are recruited and travelling is on the party
//! table beside it. Splitting them across tabs is what makes somebody edit one
//! and wonder why the game disagrees.
//!
//! # A companion slot is an `npc.2da` row
//!
//! The engine keys companions by row, and every list here is indexed the same
//! way: the snapshot is `AVAILNPC<row>`, the recruited flags are element `row`
//! of `PT_AVAIL_NPCS`, and a party member names its row in `PT_MEMBER_ID`.
//! That shared index is what lets one picker drive all three.
//!
//! # What is not here yet
//!
//! Changing a character's class is not a field and is not offered as one. It
//! moves class, level, feats, powers and force points together, and doing some
//! of them leaves a save that loads and breaks later. It wants a named
//! operation with its own confirmation, which wants an undo stack to hang on,
//! and neither exists yet.

use egui::Ui;

use rakata_core::ResRef;
use rakata_formats::GffDocument;
use rakata_generics::SavedCreature;
use rakata_save::partytable::PartyTable;

use crate::app::dirty;
use crate::app::history::History;
use crate::session::{DocumentId, SaveSession};

/// How many companion slots the engine writes, one per `npc.2da` row.
const SLOTS: usize = 9;

/// The party table, which holds who is recruited and who is travelling.
fn party_table() -> DocumentId {
    DocumentId::Sidecar("PARTYTABLE.res".to_owned())
}

/// One companion's own snapshot, filed under its row.
fn companion(slot: usize) -> Option<DocumentId> {
    ResRef::new(format!("AVAILNPC{slot}"))
        .ok()
        .map(DocumentId::Session)
}

/// What a companion is called, or its slot when the file names it nothing.
///
/// A blank name is ordinary rather than damaged: a slot the player has not
/// recruited carries no snapshot at all, and one that does may still leave the
/// field empty.
fn name_of(creature: &SavedCreature, slot: usize) -> String {
    let first = creature
        .first_name
        .substrings
        .first()
        .map(|substring| substring.text.trim())
        .unwrap_or_default();
    if !first.is_empty() {
        return first.to_owned();
    }
    if !creature.tag.is_empty() {
        return creature.tag.clone();
    }
    format!("slot {slot}")
}

/// Every slot the save carries a snapshot for, with what it is called.
///
/// Read through each companion's own document rather than off the mount, so a
/// name edited here is the name the picker shows on the next frame.
fn recruited(session: &mut SaveSession) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for slot in 0..SLOTS {
        let Some(id) = companion(slot) else { continue };
        let Ok(document) = session.document(&id) else {
            continue;
        };
        let creature = SavedCreature::read_element(&document.gff().root);
        found.push((slot, name_of(&creature, slot)));
    }
    found
}

/// Draws the panel.
pub(super) fn render(
    ui: &mut Ui,
    session: &mut SaveSession,
    selected: &mut usize,
    history: &mut History,
) {
    let crew = recruited(session);
    if crew.is_empty() {
        ui.label("This save has recruited nobody yet.");
        return;
    }
    if !crew.iter().any(|(slot, _)| slot == selected) {
        *selected = crew[0].0;
    }

    // Names rather than portraits. The artwork is in the installation and a
    // row of faces is the faster recogniser, but a name is what there is
    // without one and it is what a save carries.
    ui.horizontal_wrapped(|ui| {
        for (slot, name) in &crew {
            ui.selectable_value(selected, *slot, name);
        }
    });
    ui.separator();

    roster(ui, session, *selected, history);
    ui.separator();
    sheet(ui, session, *selected, history);
}

/// Who is recruited and who is travelling, both from the party table.
fn roster(ui: &mut Ui, session: &mut SaveSession, slot: usize, history: &mut History) {
    let id = party_table();
    let Ok(document) = session.document(&id) else {
        ui.label("This save carries no party table, so it records no roster.");
        return;
    };
    let Ok(table) = document.view::<PartyTable>() else {
        ui.label("The party table will not read as one.");
        return;
    };

    let travelling = table
        .members
        .iter()
        .any(|member| usize::try_from(member.member_id).is_ok_and(|row| row == slot));
    let leads = table.members.iter().any(|member| {
        usize::try_from(member.member_id).is_ok_and(|row| row == slot) && member.is_leader != 0
    });

    let mut edit: Option<(&'static str, u8)> = None;
    egui::Grid::new("party-roster")
        .num_columns(3)
        .show(ui, |ui| {
            ui.label("In the party");
            // Read-only: adding or removing a member changes a list's length
            // and the engine's own count clamps against it, which is a
            // different operation from setting a flag.
            ui.monospace(if travelling { "yes" } else { "no" });
            ui.weak(if leads { "leads" } else { "" });
            ui.end_row();

            if let Some(flags) = table.available_npcs.get(slot) {
                for (label, field, value) in [
                    ("Recruited", "PT_NPC_AVAIL", flags.available),
                    ("Selectable", "PT_NPC_SELECT", flags.selectable),
                ] {
                    ui.label(label);
                    let mut set = value != 0;
                    if ui.checkbox(&mut set, "").changed() {
                        edit = Some((field, u8::from(set)));
                    }
                    let at = format!("PT_AVAIL_NPCS[{slot}].{field}");
                    if let Ok(path) = at.parse() {
                        if dirty::at(document, &path).is_some() {
                            ui.colored_label(egui::Color32::from_rgb(0xC0, 0x90, 0x30), "*");
                        } else {
                            ui.label("");
                        }
                    }
                    ui.end_row();
                }
            }
        });

    if let Some((field, value)) = edit {
        let text = format!("PT_AVAIL_NPCS[{slot}].{field}");
        let Ok(at) = text.parse::<rakata_formats::GffPath>() else {
            tracing::error!(%text, "a roster address would not parse");
            return;
        };
        if let Err(error) = history.around(&party_table(), &at, document, |document| {
            document.set_at(&at, rakata_formats::GffValue::UInt8(value))
        }) {
            tracing::error!(%at, %error, "a roster edit did not apply");
        }
    }
}

/// The character sheet, read and written through the companion's own document.
fn sheet(ui: &mut Ui, session: &mut SaveSession, slot: usize, history: &mut History) {
    let Some(id) = companion(slot) else { return };
    let Ok(document) = session.document(&id) else {
        ui.label("That companion's snapshot could not be opened.");
        return;
    };
    // The container says what it is, and a snapshot that is not a creature
    // would otherwise read as one full of zeroes.
    if document.gff().file_type != *b"UTC " {
        ui.label("That file is not a creature snapshot.");
        return;
    }

    let mut edit: Option<(&'static str, i64)> = None;
    egui::Grid::new("party-sheet")
        .num_columns(3)
        .striped(true)
        .show(ui, |ui| {
            for (label, field) in SHEET {
                ui.label(label);
                let Some(value) = read_scalar(document, field) else {
                    // A snapshot that does not carry the field says so rather
                    // than drawing a control over nothing.
                    ui.weak("--");
                    ui.label("");
                    ui.end_row();
                    continue;
                };
                let mut staged = value;
                if ui.add(egui::DragValue::new(&mut staged)).changed() {
                    edit = Some((field, staged));
                }
                if let Ok(path) = field.parse() {
                    if dirty::at(document, &path).is_some() {
                        ui.colored_label(egui::Color32::from_rgb(0xC0, 0x90, 0x30), "*");
                    } else {
                        ui.label("");
                    }
                }
                ui.end_row();
            }
        });

    if let Some((field, value)) = edit {
        write_scalar(history, &id, document, field, value);
    }
}

/// The fields the sheet shows, in the order a player reads them.
///
/// Scalars only, and deliberately not everything the snapshot carries: a
/// creature has well over a hundred labels and most of them are engine
/// bookkeeping a person has no business dragging.
const SHEET: [(&str, &str); 12] = [
    ("Hit points", "CurrentHitPoints"),
    ("Max hit points", "MaxHitPoints"),
    ("Force points", "CurrentForce"),
    ("Armour class", "ArmorClass"),
    ("Strength", "Str"),
    ("Dexterity", "Dex"),
    ("Constitution", "Con"),
    ("Intelligence", "Int"),
    ("Wisdom", "Wis"),
    ("Charisma", "Cha"),
    ("Good or evil", "GoodEvil"),
    ("Experience", "Experience"),
];

/// Reads a sheet field as a number, whatever width the file holds it at.
///
/// Not `get_as`, which reads at a type the caller names and accepts only the
/// widths that type's own readers tolerate. `i64` accepts two of them, because
/// nothing in the engine ever read a field as one, and a sheet showing a byte
/// attribute beside a word of hit points needs all of them.
///
/// `None` for a label the snapshot does not carry and for one holding
/// something that is not a number, which the sheet draws as unavailable rather
/// than as a control over nothing.
fn read_scalar(document: &GffDocument, field: &str) -> Option<i64> {
    use rakata_formats::GffValue;

    match document.get(field).ok()? {
        GffValue::UInt8(value) => Some(i64::from(*value)),
        GffValue::Int8(value) => Some(i64::from(*value)),
        GffValue::UInt16(value) => Some(i64::from(*value)),
        GffValue::Int16(value) => Some(i64::from(*value)),
        GffValue::UInt32(value) => Some(i64::from(*value)),
        GffValue::Int32(value) => Some(i64::from(*value)),
        GffValue::UInt64(value) => i64::try_from(*value).ok(),
        GffValue::Int64(value) => Some(*value),
        // Named rather than swept up, so a sheet row pointed at a string or a
        // list is a thing somebody has to look at.
        _ => None,
    }
}

/// Writes a sheet value back at the width the field already holds.
///
/// The document refuses a replacement of a different type, which is what stops
/// a byte attribute becoming a word and shifting every byte after it. So the
/// value read from the field decides the width written back, rather than the
/// type the control happened to use.
fn write_scalar(
    history: &mut History,
    id: &DocumentId,
    document: &mut GffDocument,
    field: &str,
    value: i64,
) {
    use rakata_formats::GffValue;

    let Ok(current) = document.get(field).cloned() else {
        return;
    };
    let narrowed = match current {
        GffValue::UInt8(_) => u8::try_from(value).map(GffValue::UInt8).ok(),
        GffValue::Int8(_) => i8::try_from(value).map(GffValue::Int8).ok(),
        GffValue::UInt16(_) => u16::try_from(value).map(GffValue::UInt16).ok(),
        GffValue::Int16(_) => i16::try_from(value).map(GffValue::Int16).ok(),
        GffValue::UInt32(_) => u32::try_from(value).map(GffValue::UInt32).ok(),
        GffValue::Int32(_) => i32::try_from(value).map(GffValue::Int32).ok(),
        GffValue::UInt64(_) => u64::try_from(value).map(GffValue::UInt64).ok(),
        GffValue::Int64(_) => Some(GffValue::Int64(value)),
        // The sheet only lists integer fields, so anything else is a label
        // that changed shape under us rather than a case to handle.
        _ => None,
    };
    let Some(narrowed) = narrowed else {
        // Out of range for the field's own width. Refused rather than clamped:
        // a silently clamped value is one the user did not choose.
        tracing::warn!(%field, value, "a sheet value does not fit its field");
        return;
    };
    if let Ok(path) = field.parse() {
        if let Err(error) = history.around(id, &path, document, |document| {
            document.set_at(&path, narrowed)
        }) {
            tracing::error!(%field, %error, "a sheet edit did not apply");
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

    fn session(slot: &str) -> SaveSession {
        SaveSession::open(PathBuf::from(FIXTURES).join(slot), GameVfs::new())
            .expect("the fixture mounts")
    }

    /// Every field the sheet lists resolves in a real snapshot at the width the
    /// file holds it.
    ///
    /// A label the snapshot does not carry draws as unavailable rather than as
    /// a control over nothing, so a typo in the table would be invisible: the
    /// row appears, reads `--`, and nobody knows the field exists.
    #[test]
    fn every_field_the_sheet_lists_is_one_a_snapshot_carries() {
        let mut session = session("000008 - Game7");
        let document = session
            .document(&companion(0).expect("a slot"))
            .expect("the snapshot opens");

        let mut resolved = 0;
        for (label, field) in SHEET {
            let found = document.get(field);
            assert!(found.is_ok(), "{label} (`{field}`) is in no snapshot");
            assert!(
                read_scalar(document, field).is_some(),
                "{label} (`{field}`) is not a number the sheet can drag"
            );
            resolved += 1;
        }
        assert_eq!(resolved, SHEET.len());
    }

    /// A value is written back at the width the field already holds.
    ///
    /// The engine reads a byte attribute as a byte. Writing a word there would
    /// shift every byte after it, so the control's own type must not decide the
    /// encoding: the field's does.
    #[test]
    fn a_sheet_edit_keeps_the_width_the_file_uses() {
        let mut session = session("000008 - Game7");
        let document = session
            .document(&companion(0).expect("a slot"))
            .expect("the snapshot opens");

        let before = document.get("Str").expect("a strength").clone();
        let GffValue::UInt8(strength) = before else {
            unreachable!("an attribute is a byte")
        };

        write_scalar(
            &mut History::default(),
            &companion(0).expect("a companion slot"),
            document,
            "Str",
            i64::from(strength) + 1,
        );
        assert_eq!(
            document.get("Str").expect("still there"),
            &GffValue::UInt8(strength + 1),
            "the width changed under the engine"
        );
    }

    /// A value too large for its field is refused rather than clamped.
    ///
    /// A silently clamped value is one the user did not choose, and it reads
    /// back as though they had.
    #[test]
    fn a_value_that_does_not_fit_is_not_written_at_all() {
        let mut session = session("000008 - Game7");
        let document = session
            .document(&companion(0).expect("a slot"))
            .expect("the snapshot opens");
        let before = document.get("Str").expect("a strength").clone();

        write_scalar(
            &mut History::default(),
            &companion(0).expect("a companion slot"),
            document,
            "Str",
            4_000,
        );
        assert_eq!(
            document.get("Str").expect("still there"),
            &before,
            "an out-of-range value was clamped into the field"
        );
        assert!(
            document.changes().is_empty(),
            "a refused edit still recorded a change"
        );
    }

    /// The picker lists the slots the save actually carries, keyed by row.
    #[test]
    fn the_picker_lists_recruited_slots_by_their_row() {
        let mut session = session("000008 - Game7");
        let crew = recruited(&mut session);
        assert!(!crew.is_empty(), "the fixture recruited nobody");

        // The slot is the `npc.2da` row, so it indexes the snapshot's own name.
        for (slot, name) in &crew {
            assert!(!name.is_empty(), "slot {slot} reads as nothing");
            assert!(*slot < SLOTS);
        }
        // And the mount agrees about which slots hold a snapshot.
        let from_mount: Vec<usize> = session.save().companions().map(|(slot, _)| slot).collect();
        let listed: Vec<usize> = crew.iter().map(|(slot, _)| *slot).collect();
        assert_eq!(listed, from_mount, "the picker and the mount disagree");
    }
}
