//! The page shown until a save is open.
//!
//! # Two ways in, and they are not the same way
//!
//! Opening through an installation gives the editor somewhere to resolve the
//! identifiers a save stores, so items, quests and companions read as names.
//! Opening a folder on its own gives none of that and still works: every panel
//! falls back to the identifier underneath. The second is there because a save
//! somebody was sent, or lifted off another machine, does not sit inside an
//! installation and should not need one.
//!
//! Both routes end in the same browser, because "which of these saves" is one
//! question however the folder was arrived at.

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
    /// Ask for a folder and open whatever is in it.
    OpenFolder,
    /// Look for installations again.
    Search,
}

/// Draws it.
pub(super) fn render(
    ui: &mut Ui,
    discovery: &Discovery,
    selected: &mut usize,
    current: Option<&std::path::Path>,
) -> Action {
    let mut action = Action::Idle;

    ui.add_space(8.0);
    ui.heading("rakata-saveeditor");
    ui.label("Edit a KOTOR save: its party, journal, inventory, globals and world state.");
    ui.add_space(16.0);

    ui.group(|ui| {
        ui.heading("Installations");
        ui.label(
            "Opening a save through an installation is what turns the identifiers it stores \
             into names.",
        );
        ui.separator();

        if let Some(chosen) = install::render_list(ui, discovery, selected, current) {
            action = Action::UseInstall(Box::new(chosen));
        }

        // Offered once the search has settled rather than while it runs, so
        // the button cannot start a second search on top of the first.
        if discovery.is_settled() && ui.button("Search again").clicked() {
            action = Action::Search;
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
