//! Controls this editor draws the same way wherever they appear.
//!
//! # Why these are here rather than in each panel
//!
//! A control written out once per panel is a control that drifts. The find bar
//! was written four times and three of them agreed: the fourth had no label and
//! no clear button, so the surface that searches the whole save read as a
//! different kind of thing from the ones that search a list.
//!
//! Anything a user should recognise between panels belongs here, and a panel
//! reaching for `ui.label` and `ui.text_edit_singleline` to build one of these
//! again is the thing this exists to stop.
//!
//! # A colour is named for what it means, not for what it is
//!
//! Three of the names below share a value. That is deliberate: a dirty marker,
//! an item the installation cannot name, and a note about truncated results are
//! three things a user learns separately, and they were three uses of one hex
//! literal spelled out at each site. Naming them apart is what lets one of them
//! change without a hunt through the panels for which amber meant which.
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
pub(super) const WRONG: Color32 = Color32::from_rgb(0xC0, 0x50, 0x30);

/// Changed since the file was opened, and not yet written.
pub(super) const DIRTY: Color32 = Color32::from_rgb(0xC0, 0x90, 0x30);

/// Shown, but the installation could not confirm what it is.
///
/// An item whose blueprint is not there, which is what a modded save opened
/// against vanilla looks like. Distinct from [`WRONG`]: the save is intact and
/// this editor cannot name what it holds.
pub(super) const UNRESOLVED: Color32 = Color32::from_rgb(0xC0, 0x90, 0x30);

/// A note about what is on screen rather than about the data.
///
/// Results that stopped short of everything matching, or a choice explained
/// before it is confirmed.
pub(super) const NOTE: Color32 = Color32::from_rgb(0xC0, 0x90, 0x30);

/// The row a jump sent somebody to.
pub(super) const LANDED: Color32 = Color32::from_rgb(0x50, 0xA0, 0xC0);

/// The find bar: a label, a box, and a clear that appears once there is
/// something to clear.
///
/// Answers the box's [`Response`], for a caller wanting to focus it or read
/// whether it changed.
pub(super) fn find_bar(ui: &mut Ui, needle: &mut String) -> Response {
    ui.label("Find");
    let box_ = ui.text_edit_singleline(needle);
    if !needle.is_empty() && ui.button("clear").clicked() {
        needle.clear();
    }
    box_
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs one frame with no window and no input.
    fn draw(contents: impl FnMut(&mut Ui)) {
        let mut contents = contents;
        let context = egui::Context::default();
        context.set_fonts(egui::FontDefinitions::empty());
        let _ = context.run(egui::RawInput::default(), |context| {
            egui::CentralPanel::default().show(context, &mut contents);
        });
    }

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
}
