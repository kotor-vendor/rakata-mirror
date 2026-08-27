//! The page shown until a save is open.
//!
//! # Three ways in, in the order somebody needs them
//!
//! Coming back is the common case after the first session, so what the last
//! run chose sits at the top and costs one click. Below it, choosing an
//! installation, which is what turns the identifiers a save stores into names.
//! Below that, a folder on its own: a save somebody was sent, or lifted off
//! another machine, does not sit inside an installation and should not need
//! one.
//!
//! # Coming back does not wait for a search
//!
//! Discovery takes seconds, and running it to offer a choice that has already
//! been made is time spent to tell somebody what they told us last time. It is
//! started here only when there is nothing remembered; otherwise it waits for
//! the button that says to look again.
//!
//! Every route ends in the same browser, because "which of these saves" is one
//! question however the folder was arrived at.

use std::path::Path;

use egui::Ui;
use rakata_install::Install;

use super::install::{self, Discovery};

/// What the landing page was asked to do.
#[derive(Debug)]
pub(super) enum Action {
    /// Nothing yet.
    Idle,
    /// Use this installation, and list the saves inside it.
    UseInstall(Box<Install>),
    /// List the saves in the installation already chosen.
    SavesOfCurrent,
    /// Open this folder, which the last session had open.
    Reopen,
    /// Ask for a folder and open whatever is in it.
    OpenFolder,
    /// Look for installations.
    Search,
}

/// What the last session left behind, for the section that offers it back.
#[derive(Debug, Clone, Copy)]
pub(super) struct Remembered<'a> {
    /// The installation that was in use.
    pub(super) install: Option<&'a Path>,
    /// The save folder that was open.
    pub(super) save: Option<&'a Path>,
}

impl Remembered<'_> {
    /// Whether there is anything to offer back.
    fn is_empty(&self) -> bool {
        self.install.is_none() && self.save.is_none()
    }
}

/// Draws it.
pub(super) fn render(
    ui: &mut Ui,
    discovery: &Discovery,
    selected: &mut usize,
    remembered: Remembered<'_>,
) -> Action {
    let mut action = Action::Idle;

    ui.add_space(8.0);
    ui.heading("rakata-saveeditor");
    ui.label("Edit a KOTOR save: its party, journal, inventory, globals and world state.");
    ui.add_space(16.0);

    if !remembered.is_empty() {
        ui.group(|ui| {
            ui.heading("Carry on");
            ui.separator();
            if let Some(save) = remembered.save {
                ui.horizontal(|ui| {
                    // The folder name rather than the whole path, which is
                    // what the engine's own load menu shows and what somebody
                    // recognises. The path is on the button for the case where
                    // two slots share a name.
                    let name = save.file_name().map_or_else(
                        || save.display().to_string(),
                        |name| name.to_string_lossy().into_owned(),
                    );
                    if ui
                        .button(format!("Reopen {name}"))
                        .on_hover_text(save.display().to_string())
                        .clicked()
                    {
                        action = Action::Reopen;
                    }
                });
            }
            if let Some(install) = remembered.install {
                ui.horizontal(|ui| {
                    if ui.button("Saves in this installation").clicked() {
                        action = Action::SavesOfCurrent;
                    }
                    ui.monospace(install.display().to_string());
                });
            }
        });
        ui.add_space(16.0);
    }

    ui.group(|ui| {
        ui.heading("Installations");
        ui.label(
            "Opening a save through an installation is what turns the identifiers it stores \
             into names.",
        );
        ui.separator();

        if matches!(discovery, Discovery::Idle) {
            // Not started on its own here, because reaching this branch means
            // something was remembered and the search would be answering a
            // question already answered.
            if ui.button("Find installations").clicked() {
                action = Action::Search;
            }
        } else {
            if let Some(chosen) = install::render_list(ui, discovery, selected, remembered.install)
            {
                action = Action::UseInstall(Box::new(chosen));
            }
            // Offered once the search has settled rather than while it runs,
            // so the button cannot start a second search on top of the first.
            if discovery.is_settled() && ui.button("Search again").clicked() {
                action = Action::Search;
            }
        }
    });

    ui.add_space(16.0);

    ui.group(|ui| {
        ui.heading("A save on its own");
        ui.label(
            "A save folder, or a folder holding several. Names will not resolve without an \
             installation, and everything else works.",
        );
        ui.separator();
        if ui.button("Open a folder...").clicked() {
            action = Action::OpenFolder;
        }
    });

    action
}
