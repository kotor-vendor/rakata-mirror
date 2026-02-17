//! Screenshot preview panel.

use egui::{Id, ScrollArea, Sense, TextureHandle, Ui};

/// Render screenshot preview.
pub(super) fn render(ui: &mut Ui, texture: Option<&TextureHandle>) -> bool {
    if let Some(texture) = texture {
        let size = texture.size_vec2();
        let max = 320.0_f32;
        let scale = (max / size.x).min(max / size.y).min(1.0);
        let preview_size = size * scale;
        let response = ui.add(
            egui::Image::new(texture)
                .fit_to_exact_size(preview_size)
                .sense(Sense::click()),
        );
        ui.small("Click image to enlarge");

        let open_id = Id::new("save-screenshot-overlay-open");
        let zoom_id = Id::new("save-screenshot-overlay-zoom");
        let mut open = ui
            .ctx()
            .data_mut(|data| data.get_temp::<bool>(open_id).unwrap_or(false));
        let mut zoom = ui
            .ctx()
            .data_mut(|data| data.get_temp::<f32>(zoom_id).unwrap_or(1.0));

        if response.clicked() {
            open = true;
        }
        zoom = zoom.clamp(1.0, 6.0);

        if open {
            let mut window_open = true;
            egui::Window::new("Save Screenshot")
                .open(&mut window_open)
                .default_size([900.0, 700.0])
                .show(ui.ctx(), |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Zoom");
                        ui.add(egui::Slider::new(&mut zoom, 1.0..=6.0).logarithmic(true));
                    });
                    ui.separator();

                    ScrollArea::both().show(ui, |ui| {
                        let available = ui.available_size_before_wrap();
                        let fit_scale = (available.x / size.x).min(available.y / size.y).max(0.1);
                        let expanded_size = size * fit_scale * zoom;
                        ui.add(egui::Image::new(texture).fit_to_exact_size(expanded_size));
                    });
                });
            open = window_open;
        }

        ui.ctx().data_mut(|data| {
            data.insert_temp(open_id, open);
            data.insert_temp(zoom_id, zoom);
        });
    } else {
        ui.label("No screen.tga preview was found.");
    }

    false
}
