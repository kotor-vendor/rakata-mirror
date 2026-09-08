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

use rakata_formats::schema::Life;
use rakata_formats::{GffDocument, GffValue};
use rakata_generics::SavedCreature;
use rakata_save::partytable::PartyTable;

use crate::app::edit::Editor;
use crate::app::wording::Words;
use crate::session::{DocumentId, SaveSession};

/// How many companion slots the engine writes, one per `npc.2da` row.
const SLOTS: usize = 9;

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
        let Some(id) = DocumentId::companion(slot) else {
            continue;
        };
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
    editor: &mut Editor,
    words: &Words,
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

    roster(ui, session, *selected, editor);
    ui.separator();
    sheet(ui, session, *selected, editor, words);
}

/// Who is recruited and who is travelling, both from the party table.
fn roster(ui: &mut Ui, session: &mut SaveSession, slot: usize, editor: &mut Editor) {
    let id = DocumentId::party_table();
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
                    editor.field(ui, &id, document, &roster_at(slot, field), |ui| {
                        ui.checkbox(&mut set, "").changed().then(|| u8::from(set))
                    });
                    ui.end_row();
                }
            }
        });
}

/// One roster flag's address.
///
/// Built from a slot and a literal, so the parse cannot fail on anything a user
/// can reach.
fn roster_at(slot: usize, field: &str) -> rakata_formats::GffPath {
    format!("PT_AVAIL_NPCS[{slot}].{field}")
        .parse()
        .expect("a slot index and a literal label")
}

/// The character sheet, read and written through the companion's own document.
fn sheet(ui: &mut Ui, session: &mut SaveSession, slot: usize, editor: &mut Editor, words: &Words) {
    let Some(id) = DocumentId::companion(slot) else {
        return;
    };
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

    egui::Grid::new("party-sheet")
        .num_columns(3)
        .striped(true)
        .show(ui, |ui| {
            for field in SHEET {
                let at = sheet_at(field);
                // The engine spelling where nobody chose a word, which is a
                // name rather than an absence.
                ui.label(words.of(document, &at).unwrap_or(field));
                let Some(value) = read_scalar(document, field) else {
                    // A snapshot that does not carry the field says so rather
                    // than drawing a control over nothing.
                    ui.weak("--");
                    ui.label("");
                    ui.end_row();
                    continue;
                };
                if recomputed(document, &at) {
                    // Shown, because a player wants to know their hit points,
                    // and not offered as a control, because the engine rebuilds
                    // it from its inputs when the save loads. A drag that the
                    // review pane lists and the commit writes and the game then
                    // discards is worse than no control at all.
                    ui.monospace(value.to_string()).on_hover_text(
                        "The engine works this out again when it loads the save, \
                         so changing it here would do nothing.",
                    );
                    ui.label("");
                    ui.end_row();
                    continue;
                }
                let mut staged = value;
                let width = document.get(field).cloned().ok();
                editor.field_checked(ui, &id, document, &at, |ui| {
                    ui.add(egui::DragValue::new(&mut staged))
                        .changed()
                        .then(|| narrow(width.as_ref(), staged))
                });
                ui.end_row();
            }
        });
}

/// One sheet field's address.
///
/// Every caller passes a literal from [`SHEET`], so the parse cannot fail on
/// anything a user can reach.
fn sheet_at(field: &str) -> rakata_formats::GffPath {
    field.parse().expect("the sheet's fields are literals")
}

/// Whether the engine rebuilds this field on load rather than reading it.
///
/// Asked of the schema rather than kept as a list here. A list would be the
/// same claim written down twice, and the second copy is the one that goes
/// stale: the schema records why it knows, and a field whose marking changes
/// changes this panel with it.
///
/// `false` where nothing is declared, which is most labels and is not a claim
/// that the engine reads them. A field nobody has examined stays editable,
/// because refusing an edit on a guess is worse than allowing one.
fn recomputed(document: &GffDocument, at: &rakata_formats::GffPath) -> bool {
    matches!(
        crate::app::schema::field_at(document, at).map(|field| &field.life),
        Some(Life::WriteOnlyDead(_) | Life::ReadOnlyDead(_))
    )
}

/// The fields the sheet shows, in the order a player reads them.
///
/// Scalars only, and deliberately not everything the snapshot carries: a
/// creature has well over a hundred labels and most of them are engine
/// bookkeeping a person has no business dragging.
/// The labels come from the wording table rather than sitting here, so the word
/// this editor uses for a field is written once and the review pane, the search
/// results and this row cannot disagree about it.
const SHEET: [&str; 11] = [
    "CurrentHitPoints",
    "MaxHitPoints",
    "CurrentForce",
    // No armour class. `Utc` does not model `ArmorClass` and should not: a
    // field is modelled where the engine reads it, and it reads none of the
    // five totals it recomputes on load from the armour tables, natural AC,
    // the Dexterity modifier, feats and the effect list. The snapshot carries
    // one for external tools, and the raw tree shows it to anybody who wants
    // to look.
    "Str",
    "Dex",
    "Con",
    "Int",
    "Wis",
    "Cha",
    "GoodEvil",
    "Experience",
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

/// A sheet value at the width the field already holds.
///
/// The document refuses a replacement of a different type, which is what stops
/// a byte attribute becoming a word and shifting every byte after it. So the
/// value read from the field decides the width written back, rather than the
/// type the control happened to use.
///
/// `Err` where the number does not fit that width. Refused rather than clamped:
/// a silently clamped value is one the user did not choose, and the reason goes
/// where they can read it.
fn narrow(current: Option<&GffValue>, value: i64) -> Result<GffValue, String> {
    let fitted = match current {
        Some(GffValue::UInt8(_)) => u8::try_from(value).map(GffValue::UInt8).ok(),
        Some(GffValue::Int8(_)) => i8::try_from(value).map(GffValue::Int8).ok(),
        Some(GffValue::UInt16(_)) => u16::try_from(value).map(GffValue::UInt16).ok(),
        Some(GffValue::Int16(_)) => i16::try_from(value).map(GffValue::Int16).ok(),
        Some(GffValue::UInt32(_)) => u32::try_from(value).map(GffValue::UInt32).ok(),
        Some(GffValue::Int32(_)) => i32::try_from(value).map(GffValue::Int32).ok(),
        Some(GffValue::UInt64(_)) => u64::try_from(value).map(GffValue::UInt64).ok(),
        Some(GffValue::Int64(_)) => Some(GffValue::Int64(value)),
        // The sheet only lists integer fields, so anything else is a label that
        // changed shape under us rather than a case to handle.
        Some(_) | None => None,
    };
    fitted.ok_or_else(|| format!("{value} does not fit this field"))
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;

    use rakata_extract::GameVfs;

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
            .document(&DocumentId::companion(0).expect("a slot"))
            .expect("the snapshot opens");

        let mut resolved = 0;
        for field in SHEET {
            let found = document.get(field);
            assert!(found.is_ok(), "`{field}` is in no snapshot");
            assert!(
                read_scalar(document, field).is_some(),
                "`{field}` is not a number the sheet can drag"
            );
            resolved += 1;
        }
        assert_eq!(resolved, SHEET.len());
    }

    /// Every field the sheet lists has a word in the wording table.
    ///
    /// The label used to live here as well as there, so changing what this
    /// editor calls a field meant changing it twice and the review pane could
    /// disagree with the row. Reading the table is what stops that, and the
    /// fallback to the engine spelling is silent, so a field with no word looks
    /// deliberate rather than forgotten.
    #[test]
    fn every_sheet_field_has_a_word() {
        let mut session = session("000008 - Game7");
        let words = Words::build();
        let document = session
            .document(&DocumentId::companion(0).expect("a slot"))
            .expect("the snapshot opens");

        let unnamed: Vec<&str> = SHEET
            .iter()
            .copied()
            .filter(|field| words.of(document, &sheet_at(field)).is_none())
            .collect();
        assert_eq!(
            unnamed,
            Vec::<&str>::new(),
            "these would draw the engine spelling as their label"
        );
    }

    /// A field the engine rebuilds on load is not offered as a control.
    ///
    /// The sheet shipped one. Dragging max hit points moved the value, marked
    /// it dirty, listed it in the review pane and wrote it, and the engine
    /// discarded it on the next load, which is the same shape as a control
    /// that clamps: the editor reporting work it did not do.
    #[test]
    fn a_field_the_engine_rebuilds_is_not_editable() {
        let mut session = session("000008 - Game7");
        let document = session
            .document(&DocumentId::companion(0).expect("a slot"))
            .expect("the snapshot opens");

        assert!(
            recomputed(document, &sheet_at("MaxHitPoints")),
            "max hit points is offered as an edit the engine throws away"
        );
        assert!(
            !recomputed(document, &sheet_at("Str")),
            "an attribute the engine reads was refused"
        );
    }

    /// Every field the sheet lists is one the engine reads, or one it shows
    /// without offering to change.
    ///
    /// The guard against the list growing another `ArmorClass`: a label the
    /// view declines to model is one the engine does not read at that path,
    /// and a control over it writes into a void.
    #[test]
    fn the_sheet_lists_nothing_the_engine_ignores_as_editable() {
        let mut session = session("000008 - Game7");
        let document = session
            .document(&DocumentId::companion(0).expect("a slot"))
            .expect("the snapshot opens");

        let offered: Vec<&str> = SHEET
            .iter()
            .copied()
            .filter(|field| !recomputed(document, &sheet_at(field)))
            .collect();
        assert!(
            !offered.contains(&"MaxHitPoints"),
            "a rebuilt field is still offered"
        );
        assert!(
            !SHEET.contains(&"ArmorClass"),
            "armour class is back on the sheet, and the engine recomputes it"
        );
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
            .document(&DocumentId::companion(0).expect("a slot"))
            .expect("the snapshot opens");

        let before = document.get("Str").expect("a strength").clone();
        let GffValue::UInt8(strength) = before else {
            unreachable!("an attribute is a byte")
        };

        assert_eq!(
            narrow(Some(&before), i64::from(strength) + 1),
            Ok(GffValue::UInt8(strength + 1)),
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
            .document(&DocumentId::companion(0).expect("a slot"))
            .expect("the snapshot opens");
        let before = document.get("Str").expect("a strength").clone();

        // Refused with a reason rather than clamped, and the reason is what
        // the panel puts beside the control.
        let refused = narrow(Some(&before), 4_000);
        assert!(
            refused.is_err(),
            "an out-of-range value was clamped into the field"
        );
        assert!(
            document.changes().is_empty(),
            "reading a field to narrow against recorded a change"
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
