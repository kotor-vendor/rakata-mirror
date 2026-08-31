//! What a test needs to draw a panel without a window.
//!
//! # Why a panel is drawn at all in a test
//!
//! Some defects only exist while a widget is being rendered. A control that
//! writes to the document merely by being drawn cannot be found by reading the
//! panel's data flow, because nothing in that flow says it happened: the
//! journal shipped a stage control whose range clamped every value it was
//! handed, rewrote the save, and offered the result as the user's own edit.
//!
//! Running one frame catches that class. It does not catch anything about
//! input, focus or pointer state, which no headless frame delivers, and those
//! still want somebody exercising the build.

use egui::Ui;

/// Runs one frame with no window and no input.
///
/// Fonts are emptied because nothing here looks at pixels, and loading them
/// costs more than the frame does.
pub(in crate::app) fn draw(contents: impl FnMut(&mut Ui)) {
    let mut contents = contents;
    let context = egui::Context::default();
    context.set_fonts(egui::FontDefinitions::empty());
    let _ = context.run(egui::RawInput::default(), |context| {
        egui::CentralPanel::default().show(context, &mut contents);
    });
}
