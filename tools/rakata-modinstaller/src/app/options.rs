//! The two settings, and the window for changing them.
//!
//! # Away from the buttons that do something
//!
//! A toolbar holding both was a row where picking a mod and picking where the
//! game lives looked like the same kind of act. One is done once and the other
//! every time, and only one of them writes to the game.
//!
//! # The same two questions the setup panel asks
//!
//! [`Asked`] is defined here and used there. The setup panel is the guided first
//! pass over these settings, so a third question would have to be added in both
//! places or it would be a setting somebody can reach one way and not the other.

use std::path::Path;

use eframe::egui;
use egui::Context;

use rakata_ui::widgets::{NOTE, WRONG};

use super::choose::{self, Chose, Found};

/// What a settings surface decided this frame.
pub enum Asked {
    /// Something about which installation.
    Install(Chose),
    /// A folder to back up into.
    Backup,
}

/// Draws the options window, if it is up.
///
/// `chosen` is the installation the settings hold and `resolved` whether it read
/// as one. The two are separate because a remembered path that has since been
/// moved or renamed is a different thing to say than never having chosen.
pub fn render(
    ctx: &Context,
    open: &mut bool,
    found: &Found,
    chosen: Option<&Path>,
    resolved: bool,
    backup: Option<&Path>,
) -> Option<Asked> {
    if !*open {
        return None;
    }
    let mut showing = *open;
    let mut asked = None;

    egui::Window::new("Options")
        .open(&mut showing)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .resizable(true)
        .default_size([760.0, 560.0])
        .collapsible(false)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.heading("The game");
                    match (chosen, resolved) {
                        (Some(path), true) => {
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Installing into");
                                ui.monospace(path.display().to_string());
                            });
                        }
                        (Some(path), false) => {
                            ui.colored_label(
                                WRONG,
                                format!(
                                    "`{}` does not read as an installation. Pick it again, \
                                     or pick another.",
                                    path.display()
                                ),
                            );
                        }
                        (None, _) => {
                            ui.colored_label(WRONG, "Nothing picked yet.");
                        }
                    }
                    ui.add_space(4.0);
                    if let Some(chose) = choose::render(ui, found, chosen) {
                        asked = Some(Asked::Install(chose));
                    }

                    ui.add_space(16.0);
                    ui.heading("Backups");
                    ui.weak(
                        "A file a mod overwrites is copied here first, and taking that mod \
                         back out restores the copy. Archives are unpacked here too.",
                    );
                    ui.add_space(4.0);
                    match backup {
                        Some(path) => {
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Backing up to");
                                ui.monospace(path.display().to_string());
                            });
                        }
                        None => {
                            ui.colored_label(
                                WRONG,
                                "Nothing picked yet, so nothing can be installed.",
                            );
                        }
                    }
                    ui.add_space(4.0);
                    if ui.button("Choose a folder...").clicked() {
                        asked = Some(Asked::Backup);
                    }

                    ui.add_space(16.0);
                    ui.colored_label(
                        NOTE,
                        "Changing the game here does not move anything. What is already \
                         installed stays where it is, and this window decides where the \
                         next install goes.",
                    );
                });
        });

    *open = showing;
    asked
}
