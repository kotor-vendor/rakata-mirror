//! Controls the rakata tools draw the same way wherever they appear.
//!
//! # Why these are here rather than in each panel
//!
//! A control written out once per panel is a control that drifts. A find bar
//! that loses its label and its clear button reads as a different kind of
//! thing from the ones beside it, which is how the surface that searches the
//! whole save stops looking like the ones that search a list.
//!
//! The same holds one level up. These began in the save editor and were copied
//! into the installer by value, which is two tools keeping one vocabulary in
//! two places. Anything a user should recognise between panels, or between
//! tools, belongs here.
//!
//! # A colour is named for what it means, not for what it is
//!
//! A panel asks for the name that says what it means, so a change to what that
//! looks like lands everywhere at once.
//!
//! No two of them hold the same value, and a test keeps it that way.
//!
//! # They draw into the caller's layout
//!
//! Nothing here opens its own [`egui::Ui::horizontal`]. A panel's find bar sits
//! alone on a row and the raw tree's shares one with a file picker and an add
//! button, so the layout is the caller's to decide and only the control is
//! shared.

use egui::{Color32, Response, Ui};

/// Something did not work.
///
/// A resource that will not read, a save that did not unpack, a write the
/// document refused, a slot the load menu could not open.
pub const WRONG: Color32 = Color32::from_rgb(0xC0, 0x50, 0x30);

/// Changed since the file was opened, and not yet written.
pub const DIRTY: Color32 = Color32::from_rgb(0xC0, 0x90, 0x30);

/// A note about what is on screen rather than about the data.
///
/// Results that stopped short of everything matching, or a choice explained
/// before it is confirmed.
///
/// Violet is arbitrary. What is not arbitrary is that it shares no hue with
/// [`DIRTY`], [`WRONG`], [`LANDED`] or [`PENDING`], since a note is the one of
/// the set a user may pass over and the rest are not.
pub const NOTE: Color32 = Color32::from_rgb(0x9A, 0x86, 0xC4);

/// The row a jump sent somebody to.
pub const LANDED: Color32 = Color32::from_rgb(0x50, 0xA0, 0xC0);

/// Worked out, and not done yet.
///
/// A step in a plan the user has still to accept: the file an install would
/// add, the one it would overwrite. Distinct from [`DIRTY`], which is a change
/// that has already been made to something in memory and is waiting to be
/// written. Nothing marked with this has happened anywhere.
pub const PENDING: Color32 = Color32::from_rgb(0x5F, 0xA8, 0x6A);

/// The find bar: a label, a box, and a clear that appears once there is
/// something to clear.
///
/// Answers the box's [`Response`], for a caller wanting to focus it or read
/// whether it changed.
pub fn find_bar(ui: &mut Ui, needle: &mut String) -> Response {
    ui.label("Find");
    let box_ = ui.text_edit_singleline(needle);
    if !needle.is_empty() && ui.button("clear").clicked() {
        needle.clear();
    }
    box_
}

/// Says that something did not work, in the words it failed with.
///
/// What a panel draws in place of itself when the file it edits will not open.
/// The error's own text rather than a sentence about it, because the library
/// names the resource and the reason and a panel restating that would say less.
pub fn problem(ui: &mut Ui, error: &impl std::fmt::Display) {
    ui.colored_label(WRONG, error.to_string());
}

/// The mark beside something that differs from the file it was opened from.
///
/// A symbol rather than a word, because it sits in a column beside a value and
/// there is room for one character. Which symbol is a thing a user learns once,
/// so it is written here and not in each panel.
pub fn dirty_marker(ui: &mut Ui) {
    ui.colored_label(DIRTY, "*");
}

/// Offers to put one value back to what the file holds, and says what that is.
///
/// `was` is rendered into the hover. Somebody about to discard their own edit
/// wants to know what they are discarding it for, and the two places this was
/// written separately did not agree: one told them and the other did not.
///
/// Answers whether they asked.
#[must_use]
pub fn revert_button(ui: &mut Ui, was: &str) -> bool {
    ui.button("revert")
        .on_hover_text(format!("the file holds {was}"))
        .clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::testing::draw;

    /// Drawing the bar does not change what is in it.
    ///
    /// The bar owns a `&mut String` and clears it on a click, so it is a
    /// control that writes. A widget that writes merely by being drawn is a
    /// defect this editor has shipped once already, in a stage control whose
    /// range clamped every value it was handed.
    #[test]
    fn drawing_the_find_bar_does_not_type_into_it() {
        let mut needle = "K_STAR_MAP".to_owned();
        draw(|ui| {
            ui.horizontal(|ui| {
                find_bar(ui, &mut needle);
            });
        });
        assert_eq!(needle, "K_STAR_MAP", "drawing the bar changed the needle");
    }

    /// And an empty one stays empty, which is the state every panel opens in.
    #[test]
    fn an_empty_find_bar_stays_empty() {
        let mut needle = String::new();
        draw(|ui| {
            ui.horizontal(|ui| {
                find_bar(ui, &mut needle);
            });
        });
        assert!(needle.is_empty());
    }

    /// No two of these mean the same thing, so no two may look the same.
    ///
    /// A collision is invisible from the code: each panel asks for the name it
    /// means and the wrong one still compiles, draws and reads as deliberate.
    /// `DIRTY` and `NOTE` were the same amber, which put an unsaved edit and a
    /// truncated result list in one colour.
    #[test]
    fn no_two_signals_share_a_colour() {
        let named = [
            ("WRONG", WRONG),
            ("DIRTY", DIRTY),
            ("NOTE", NOTE),
            ("LANDED", LANDED),
            ("PENDING", PENDING),
        ];
        for (i, (one, first)) in named.iter().enumerate() {
            for (other, second) in &named[i + 1..] {
                assert_ne!(
                    first, second,
                    "{one} and {other} are the same colour, so one reads as the other"
                );
            }
        }
    }
}
