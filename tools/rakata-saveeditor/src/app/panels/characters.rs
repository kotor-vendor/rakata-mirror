//! Character panel.

use egui::Ui;
use egui_probe::{EguiProbe, Probe};
use rakata_save::SaveEditorModel;

#[derive(EguiProbe)]
struct CharacterEntryPanel<'a> {
    #[egui_probe(name = "Source")]
    source: &'a mut String,
    #[egui_probe(name = "Tag")]
    tag: &'a mut String,
    #[egui_probe(name = "First Name")]
    first_name: &'a mut String,
}

/// Render character summary fields.
pub(super) fn render(ui: &mut Ui, model: &mut SaveEditorModel) -> bool {
    ui.heading("Characters");
    ui.label(format!("Entries: {}", model.characters.len()));
    ui.separator();

    if model.characters.is_empty() {
        ui.label("No character entries are present in this save.");
        return false;
    }

    let mut any_changed = false;
    for (index, entry) in model.characters.iter_mut().enumerate() {
        let entry_response = ui
            .horizontal(|ui| {
                ui.monospace(format!("#{index:02}"));
                let mut panel = CharacterEntryPanel {
                    source: &mut entry.source,
                    tag: &mut entry.tag,
                    first_name: &mut entry.first_name,
                };
                Probe::new(&mut panel).show(ui)
            })
            .inner;
        any_changed |= entry_response.changed();
        ui.separator();
    }

    any_changed
}
