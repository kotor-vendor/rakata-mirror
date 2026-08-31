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
//! # They draw into the caller's layout
//!
//! Nothing here opens its own [`egui::Ui::horizontal`]. A panel's find bar sits
//! alone on a row and the raw tree's shares one with a file picker and an add
//! button, so the layout is the caller's to decide and only the control is
//! shared.

use egui::{Response, Ui};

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
