//! The two choices this tool cannot start without.
//!
//! # It takes the whole window
//!
//! Neither choice has a default worth guessing: a machine with one installation
//! usually has three, and where a build's worth of backups should live is a
//! question about which disk has room. So the panel asks, and the two panels
//! that do the work are not drawn until it has both answers.
//!
//! # A backup folder is not optional
//!
//! An install that overwrites a file and keeps no backup cannot be taken back,
//! and this tool is for builds that get redone. The folder is chosen rather than
//! picked for the user, because the backups are theirs to keep, move or delete
//! and a build's worth of them is measured in gigabytes.

use std::path::Path;

use eframe::egui;

use rakata_ui::widgets::{NOTE, WRONG};

use super::choose::{self, Found};
use super::options::Asked;

/// What setup is still waiting on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needs {
    /// Neither has been chosen.
    Both,
    /// An installation to write into.
    Install,
    /// Somewhere to back up the files an install overwrites.
    Backup,
}

impl Needs {
    /// What is still missing, or `None` once there is nothing left to ask.
    ///
    /// `install` is whether one was chosen *and* read, so an installation that
    /// stopped being readable between runs puts this panel back up rather than
    /// leaving two empty panels and a grey Install button.
    pub fn of(install: bool, backup: bool) -> Option<Self> {
        match (install, backup) {
            (true, true) => None,
            (false, false) => Some(Self::Both),
            (false, true) => Some(Self::Install),
            (true, false) => Some(Self::Backup),
        }
    }
}

/// Draws the setup panel, answering what was asked for.
///
/// `chosen` is the installation the settings hold and `resolved` whether it read
/// as one. The two are separate because a remembered path that has since been
/// moved or renamed is a different thing to say than never having chosen.
pub fn render(
    ui: &mut egui::Ui,
    needs: Needs,
    found: &Found,
    chosen: Option<&Path>,
    resolved: bool,
    backup: Option<&Path>,
) -> Option<Asked> {
    let mut asked = None;

    ui.add_space(8.0);
    ui.heading("Set this up before installing");
    ui.label(
        "This installs mods that come as loose files: a folder of `.2da`, `.tpc`, `.uti` \
         and the like, which the guides tell you to drop into Override. Two answers and \
         it is ready.",
    );
    ui.label(waiting_on(needs));
    ui.add_space(12.0);

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.group(|ui| {
                ui.heading("1. Which copy of the game");
                ui.label(
                    "Pick the one you are modding. Several is normal, and a clean copy \
                     kept beside a modded one is the usual reason for it. If yours is not \
                     listed, use Browse and point at the folder holding `swkotor.exe`.",
                );
                ui.add_space(4.0);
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
                                "`{}` was chosen before and does not read as an installation \
                                 now. Pick it again, or pick another.",
                                path.display()
                            ),
                        );
                    }
                    (None, _) => {
                        ui.colored_label(WRONG, "Nothing picked yet. Choose one below.");
                    }
                }
                ui.add_space(4.0);
                if let Some(chose) = choose::render(ui, found, chosen) {
                    asked = Some(Asked::Install(chose));
                }
            });

            ui.add_space(12.0);
            ui.group(|ui| {
                ui.heading("2. A backup folder");
                ui.label(
                    "Mods overwrite files the game shipped. Each one is backed up here \
                     first, and taking a mod back out means restoring those backups.",
                );
                ui.label(
                    "Any empty folder on a disk with room will do. Keep it outside the \
                     game's own folders, so the backups are not themselves sitting in \
                     Override.",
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
                            "Nothing picked yet, so nothing can be installed. \
                             Choose a folder below.",
                        );
                    }
                }
                ui.add_space(4.0);
                if ui.button("Choose a folder...").clicked() {
                    asked = Some(Asked::Backup);
                }
            });

            ui.add_space(12.0);
            ui.group(|ui| {
                ui.heading("3. Then open a mod");
                ui.label(
                    "This panel goes away once both are answered. What replaces it is the \
                     mod on the left and the install on the right.",
                );
                ui.label(
                    "Use `Mod archive...` on the toolbar to open a zip, 7z or rar as it \
                     downloaded, or `Mod folder...` if you unzipped it yourself. Nothing \
                     is written until you press Install.",
                );
            });

            ui.add_space(12.0);
            ui.colored_label(
                NOTE,
                "Both answers are remembered, and both can be changed later under Options.",
            );
        });

    asked
}

/// The line under the heading, naming what is still outstanding.
fn waiting_on(needs: Needs) -> &'static str {
    match needs {
        Needs::Both => "Neither is answered yet. Start with the game below.",
        Needs::Backup => {
            "The game is picked. Still needed: a folder to back up overwritten files into."
        }
        Needs::Install => {
            "The backup folder is picked. Still needed: which installation mods go into."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_ui::testing::draw;

    /// The panel is up until both are answered, and gone once they are.
    #[test]
    fn setup_is_over_only_when_both_have_been_chosen() {
        assert_eq!(Needs::of(true, true), None);
        assert_eq!(Needs::of(false, false), Some(Needs::Both));
        assert_eq!(Needs::of(false, true), Some(Needs::Install));
        assert_eq!(Needs::of(true, false), Some(Needs::Backup));
    }

    /// Each state says which of the two is outstanding.
    ///
    /// The panel is what somebody reads when nothing is working yet, so a line
    /// that says the same thing whichever is missing sends them to both.
    #[test]
    fn each_state_names_what_is_outstanding() {
        let install = waiting_on(Needs::Install);
        let backup = waiting_on(Needs::Backup);

        assert!(install.contains("installation"), "{install}");
        assert!(backup.contains("back up"), "{backup}");
        assert_ne!(install, backup);
        assert_ne!(waiting_on(Needs::Both), install);
        assert_ne!(waiting_on(Needs::Both), backup);
    }

    /// Drawing it chooses nothing.
    ///
    /// It opens a folder dialog and rewrites the settings on a click, so a
    /// widget reporting a click merely by being drawn would pick an installation
    /// nobody asked for on the first frame of a first run.
    #[test]
    fn drawing_the_panel_chooses_nothing() {
        let found = Found::Searched(Vec::new());
        let mut anything = false;
        draw(|ui| {
            anything |= render(ui, Needs::Both, &found, None, false, None).is_some();
        });
        assert!(!anything, "the panel asked for something nobody clicked");
    }
}
