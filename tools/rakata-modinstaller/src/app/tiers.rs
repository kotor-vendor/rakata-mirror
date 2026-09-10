//! What each tier holds for one name, as its own surface.
//!
//! Reachable from a pre-existing collision row and nowhere else, because that
//! is the moment somebody wants to know what is underneath. Three questions are
//! in play and this is only one of them: the panels answer what this install
//! will do, the record answers what this tool wrote, and this answers what is
//! installed by reading the install.

use eframe::egui;
use egui::Context;

use super::InstallerApp;
use rakata_ui::widgets::WRONG;

impl InstallerApp {
    /// Draws the tier report for whichever collision asked for it.
    pub(super) fn tier_window(&mut self, ctx: &Context) {
        let Some(collision) = self.inspecting.clone() else {
            return;
        };
        let mut open = true;
        egui::Window::new(format!("What holds {}", collision.key))
            .open(&mut open)
            .resizable(true)
            .default_width(560.0)
            .show(ctx, |ui| {
                ui.label(
                    "Both of these are really in the override. Which one the game reads \
                     depends on the order it walks the directory, which is not something \
                     anybody chose.",
                );
                ui.separator();
                for path in &collision.paths {
                    ui.horizontal_wrapped(|ui| {
                        ui.monospace(
                            path.file_name()
                                .and_then(|name| name.to_str())
                                .unwrap_or_default(),
                        );
                        match std::fs::metadata(path) {
                            Ok(meta) => {
                                ui.weak(format!("{} bytes", meta.len()));
                            }
                            Err(error) => {
                                ui.colored_label(WRONG, error.to_string());
                            }
                        }
                    });
                }
            });
        if !open {
            self.inspecting = None;
        }
    }
}
