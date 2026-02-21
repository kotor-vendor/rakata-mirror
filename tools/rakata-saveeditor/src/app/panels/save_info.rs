//! Save-info panel.

use egui::TextureHandle;
use egui::Ui;
use egui_probe::{EguiProbe, Probe};
use rakata_save::SaveEditorModel;

#[derive(EguiProbe)]
struct SaveInfoPanel<'a> {
    #[egui_probe(name = "Save Name")]
    save_name: &'a mut String,
    #[egui_probe(name = "Area Name")]
    area_name: &'a mut String,
    #[egui_probe(name = "Last Module")]
    last_module: &'a mut String,
    #[egui_probe(name = "Cheat Used")]
    cheat_used: &'a mut bool,
    #[egui_probe(name = "Time Played")]
    time_played: &'a mut u32,
}

fn effective_pc_name(model: &SaveEditorModel) -> &str {
    if let Some(pc_name) = model
        .nfo
        .pc_name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        return pc_name;
    }

    model
        .characters
        .first()
        .map(|character| character.first_name.trim())
        .filter(|name| !name.is_empty())
        .unwrap_or("(unknown)")
}

/// Render save-info fields.
pub(super) fn render(
    ui: &mut Ui,
    model: &mut SaveEditorModel,
    texture: Option<&TextureHandle>,
) -> bool {
    let mut changed = false;

    ui.columns(2, |columns| {
        columns[0].horizontal(|ui| {
            ui.label("Effective PC Name");
            ui.monospace(effective_pc_name(model));
        });
        columns[0].separator();

        let mut panel = SaveInfoPanel {
            save_name: &mut model.nfo.save_name,
            area_name: &mut model.nfo.area_name,
            last_module: &mut model.nfo.last_module,
            cheat_used: &mut model.nfo.cheat_used,
            time_played: &mut model.nfo.time_played,
        };
        changed = Probe::new(&mut panel).show(&mut columns[0]).changed();

        columns[1].heading("Save Screenshot");
        columns[1].separator();
        super::screenshot::render(&mut columns[1], texture);
    });

    changed
}
