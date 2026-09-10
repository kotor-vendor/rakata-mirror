//! The two panels, and what they are for.
//!
//! # Source left as a tree, destination right as a flat list
//!
//! The asymmetry is the point. A mod's folder structure is real and the
//! override has none, because the engine reads only its top level. So the
//! collapse is not something this has to explain in words: it is the difference
//! between the two panels, and the eye reads it before any prose does.
//!
//! # The right panel is the install as it will be
//!
//! Not a preview beside the plan, the plan itself. It shows the override's
//! current state before anything is chosen, which means opening the tool on a
//! messy override shows the mess for free.
//!
//! # A row says what it replaces
//!
//! The whole reason the tool exists, so it is the row's content rather than a
//! column on the end of it. The guides tell people to overwrite when prompted;
//! on a case-sensitive filesystem no prompt appears, both spellings survive,
//! and the order they followed did not happen. The row is where that prompt
//! now lives.

use std::path::{Path, PathBuf};

use eframe::egui;
use egui::Context;

use rakata_core::fs::files_beneath;
use rakata_patcher::{
    classify, Classified, Collision, Destinations, Inventory, Place, Plan, Record, Unpacked,
};

use rakata_ui::widgets;

use crate::installflow;
use crate::settings::{self, Settings};

mod choose;
mod history;
mod options;
mod panels;
mod reading;
mod setup;
mod tiers;

/// A payload that was opened, and what this makes of it.
struct Payload {
    /// What was picked: a mod folder, or the archive it came in.
    ///
    /// Shown, and used to label the install. Never the same as the unpacked
    /// files' own directory once an archive is involved, which is a scratch
    /// folder nobody chose and nobody should be reading a path from.
    picked: PathBuf,
    /// The files on disk, and whatever keeps them there.
    unpacked: Unpacked,
    /// Every file, with what it appears to be.
    files: Vec<Classified>,
    /// Which of them are selected, parallel to `files`.
    ///
    /// A separate vector rather than a field on the classification, so what the
    /// tool proposed and what the user chose stay legible apart. The opening
    /// state is the proposal; every later state is theirs.
    chosen: Vec<bool>,
    /// The reason this payload cannot be installed at all, when there is one.
    declined: Option<String>,
}

impl Payload {
    /// Sets every file's selection to what `wanted` says about its kind.
    ///
    /// The three the panel offers. Resetting to the proposal is one of them,
    /// because somebody who has ticked their way into a mess wants the way back
    /// more than they want a fourth kind of button.
    fn choose_all(&mut self, wanted: Wanted) {
        for (one, chosen) in self.files.iter().zip(&mut self.chosen) {
            *chosen = match wanted {
                Wanted::Everything => true,
                Wanted::Nothing => false,
                Wanted::WhatWasProposed => one.kind.starts_selected(),
            };
        }
    }

    /// The paths currently selected, in payload order.
    fn selected(&self) -> Vec<PathBuf> {
        self.files
            .iter()
            .zip(&self.chosen)
            .filter(|(_, chosen)| **chosen)
            .map(|(one, _)| one.path.clone())
            .collect()
    }
}

/// What the tool is showing.
pub struct InstallerApp {
    settings: Settings,
    settings_path: Option<PathBuf>,
    /// The install's directories, resolved once when it is chosen.
    destinations: Option<Destinations>,
    /// What is already in the override, for the collisions it holds.
    existing: Vec<Collision>,
    /// The record for this install, for naming who put a file there.
    record: Option<Record>,
    payload: Option<Payload>,
    /// The plan as it stands, rebuilt when the selection changes.
    plan: Option<Plan>,
    /// The collision a tier report was asked for, if one is up.
    inspecting: Option<Collision>,
    /// What the chosen install turned out to be, when anything identified it.
    ///
    /// Kept so the caveat for a game this was not measured against stays on
    /// screen while installing, rather than appearing once in a chooser
    /// somebody has closed.
    game: Option<rakata_install::Game>,
    /// The installations on this machine, once looked for.
    found: choose::Found,
    /// Whether the options window is up.
    showing_options: bool,
    /// A file somebody opened to read, while it is open.
    reading: Option<reading::Reading>,
    /// Whether the list of what this tool installed is up.
    showing_history: bool,
    /// An undo that has been worked out and not yet answered.
    proposed: Option<history::Proposed>,
    status: String,
    trouble: Option<String>,
}

impl Default for InstallerApp {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            settings_path: None,
            destinations: None,
            existing: Vec::new(),
            record: None,
            payload: None,
            plan: None,
            inspecting: None,
            game: None,
            found: choose::Found::default(),
            showing_options: false,
            reading: None,
            showing_history: false,
            proposed: None,
            status: "Open a mod to see what installing it would do.".to_owned(),
            trouble: None,
        }
    }
}

impl InstallerApp {
    /// The app as the last run left it.
    pub fn restored() -> Self {
        let settings = settings::load();
        let mut app = Self {
            settings_path: settings::file(),
            settings,
            ..Self::default()
        };
        if let Some(install) = app.settings.install.clone() {
            app.use_install(&install);
        }
        app
    }

    /// Records a chosen installation and reads what is already in it.
    fn use_install(&mut self, root: &Path) {
        match Destinations::of(root) {
            Ok(destinations) => {
                // Identified for what it changes on screen, never for whether
                // the install may proceed. `examine_directory` also answers for
                // a folder somebody browsed to, which discovery never saw.
                self.game =
                    rakata_install::examine_directory(root).map(|install| install.identified.game);
                self.existing = Self::collisions_in(&destinations);
                self.record = installflow::record_path_for(root)
                    .ok()
                    .and_then(|path| Record::read_from(&path).ok().flatten());
                self.destinations = Some(destinations);
                self.settings.install = Some(root.to_path_buf());
                self.trouble = None;
                self.status = format!("Installing into {}", root.display());
                self.persist();
            }
            Err(error) => {
                self.destinations = None;
                self.trouble = Some(error.to_string());
                self.status = "That installation could not be read".to_owned();
            }
        }
    }

    /// What the override already holds twice.
    ///
    /// Read when the install is chosen rather than when something is selected,
    /// because these are there before this tool does anything and showing them
    /// from the start is what makes a messy override visible for free.
    fn collisions_in(destinations: &Destinations) -> Vec<Collision> {
        let over = destinations.place(Place::Override);
        if !over.exists() {
            return Vec::new();
        }
        Inventory::of(over.path())
            .map(|inventory| inventory.collisions())
            .unwrap_or_default()
    }

    /// Opens a payload, unpacking it first when it is an archive.
    fn open_payload(&mut self, picked: &Path) {
        let Some(scratch) = self.scratch_folder() else {
            self.trouble = Some("Choose a backup folder before opening an archive.".to_owned());
            return;
        };
        let unpacked = match Unpacked::open(picked, &scratch) {
            Ok(unpacked) => unpacked,
            Err(error) => {
                self.trouble = Some(error.to_string());
                return;
            }
        };
        let files = match files_beneath(unpacked.root()) {
            Ok(files) => files,
            Err(error) => {
                self.trouble = Some(format!("`{}` could not be read: {error}", picked.display()));
                return;
            }
        };
        let declined = patcher_mod_in(&files);
        let classified = classify(&files);
        let chosen = classified
            .iter()
            .map(|one| one.kind.starts_selected())
            .collect();

        self.payload = Some(Payload {
            picked: picked.to_path_buf(),
            unpacked,
            files: classified,
            chosen,
            declined,
        });
        self.settings.last_payload = Some(picked.to_path_buf());
        self.trouble = None;
        self.persist();
        self.replan();
    }

    /// Where an archive is unpacked to.
    ///
    /// The backup folder, which is the one place the user has already named a
    /// disk with room on: the archives run to gigabytes and the system
    /// temporary directory is a tmpfs on an ordinary Linux desktop. Under a
    /// name of its own, so a crash leaves something obviously disposable rather
    /// than a bare `.tmp` beside the backups.
    fn scratch_folder(&self) -> Option<PathBuf> {
        self.settings
            .backup_into
            .as_ref()
            .map(|backup| backup.join("unpacking"))
    }

    /// Rebuilds the plan from what is selected.
    fn replan(&mut self) {
        let (Some(destinations), Some(payload)) = (&self.destinations, &self.payload) else {
            self.plan = None;
            return;
        };
        if payload.declined.is_some() {
            self.plan = None;
            return;
        }
        match Plan::of(&payload.selected(), destinations) {
            Ok(plan) => {
                self.plan = Some(plan);
                self.trouble = None;
            }
            Err(error) => {
                self.plan = None;
                self.trouble = Some(error.to_string());
            }
        }
    }

    /// Writes the settings, saying so if it could not.
    fn persist(&mut self) {
        let Some(path) = self.settings_path.as_deref() else {
            return;
        };
        if let Err(error) = settings::store_at(path, &self.settings) {
            self.trouble = Some(format!("That choice was not remembered: {error}"));
        }
    }

    /// Carries out the plan and records it.
    fn install(&mut self) {
        let (Some(plan), Some(payload), Some(root)) = (
            self.plan.as_ref(),
            self.payload.as_ref(),
            self.settings.install.clone(),
        ) else {
            return;
        };
        let Some(backup_into) = self.settings.backup_into.clone() else {
            self.trouble = Some("Choose a backup folder before installing.".to_owned());
            return;
        };
        let label = payload.picked.file_name().map_or_else(
            || payload.picked.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let record_path = match installflow::record_path_for(&root) {
            Ok(path) => path,
            Err(error) => {
                self.trouble = Some(error.to_string());
                return;
            }
        };

        match installflow::install(plan, &label, &root, &backup_into, &record_path) {
            Ok(done) => {
                self.status = match (&done.stopped, &done.unrecorded) {
                    (None, None) => {
                        format!("Installed {label}: {} files", done.applied.wrote.len())
                    }
                    (Some(stopped), _) => format!(
                        "{label} stopped after {} files: {stopped}",
                        done.applied.wrote.len()
                    ),
                    (None, Some(unrecorded)) => {
                        format!("{label} installed, and the record did not save: {unrecorded}")
                    }
                };
                self.trouble = (!done.is_complete()).then(|| self.status.clone());
                self.use_install(&root);
                self.replan();
            }
            Err(error) => self.trouble = Some(error.to_string()),
        }
    }
}

/// The narrowest the mod's own panel is useful at.
///
/// A folder name and a filename beside a checkbox. Below this the tree turns
/// into wrapped fragments and stops being readable as a structure.
const SOURCE_LEAST: f32 = 280.0;

/// The narrowest the installation panel is useful at.
///
/// Chosen rather than measured, and what it has to hold is a row reading
/// `Appearance.2da replaces appearance.2da`. Those two names are compared by
/// eye and the casing is the whole difference, so a row that wraps between them
/// stops answering the question the panel exists for.
const DESTINATION_LEAST: f32 = 360.0;

/// How wide the mod's panel may be drawn, given `room` for both.
///
/// Leaves the installation panel what it needs, and stops leaving it where
/// there is not enough for both: on a window too narrow to satisfy either, the
/// mod's own minimum wins and the installation panel is what gets squeezed,
/// since somebody is choosing files before they are reading results.
fn source_ceiling(room: f32) -> f32 {
    (room - DESTINATION_LEAST).max(SOURCE_LEAST)
}

/// What a select-all button asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Wanted {
    /// Every file, including the ones this would not have suggested.
    Everything,
    /// None of them.
    Nothing,
    /// Back to what the classification proposed.
    WhatWasProposed,
}

/// The file that says a payload is a patcher mod rather than a loose one.
///
/// Named rather than skipped. A `.mod` or `.rim` in a payload is the tell, and
/// a refusal is more credible with its evidence attached.
fn patcher_mod_in(files: &[PathBuf]) -> Option<String> {
    files.iter().find_map(|path| {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        if !matches!(extension.as_str(), "mod" | "rim") {
            return None;
        }
        let name = path.file_name()?.to_str()?;
        Some(format!(
            "`{name}` is a module archive, so this is a patcher mod. \
             This tool installs loose files."
        ))
    })
}

impl eframe::App for InstallerApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        let needs = self.needs();
        if needs.is_none() {
            egui::TopBottomPanel::top("toolbar").show(ctx, |ui| self.toolbar(ui));
        }
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(&self.status);
                if let Some(trouble) = &self.trouble {
                    ui.colored_label(widgets::WRONG, trouble);
                }
            });
        });
        if let Some(needs) = needs {
            egui::CentralPanel::default().show(ctx, |ui| self.setup_panel(ui, needs));
            return;
        }
        // Measured each frame rather than fixed, so the ceiling follows the
        // window instead of being right at one size. `available_rect` here is
        // what the toolbar and status bar left.
        let room = ctx.available_rect().width();
        egui::SidePanel::left("source")
            .resizable(true)
            .default_width(480.0)
            .min_width(SOURCE_LEAST)
            .max_width(source_ceiling(room))
            .show(ctx, |ui| self.source_panel(ui));
        egui::CentralPanel::default().show(ctx, |ui| self.destination_panel(ui));
        self.tier_window(ctx);
        self.options_window(ctx);
        if let Some(open) = self.reading.as_mut().map(|r| reading::render(ctx, r)) {
            if !open {
                self.reading = None;
            }
        }
        self.history_windows(ctx);
    }
}

impl InstallerApp {
    /// What still has to be chosen before the tool is usable.
    fn needs(&self) -> Option<setup::Needs> {
        setup::Needs::of(
            self.destinations.is_some(),
            self.settings.backup_into.is_some(),
        )
    }

    /// The setup panel, in place of everything else.
    fn setup_panel(&mut self, ui: &mut egui::Ui, needs: setup::Needs) {
        let asked = setup::render(
            ui,
            needs,
            &self.found,
            self.settings.install.as_deref(),
            self.destinations.is_some(),
            self.settings.backup_into.as_deref(),
        );
        self.act_on_setting(asked);
        // After the frame, so the first one draws "Looking for installations..."
        // rather than freezing on a walk of the disk before anything is on
        // screen. Does nothing once the search has run.
        self.found.ensure();
    }

    /// Carries out what the installation chooser was asked for.
    fn act_on(&mut self, chose: choose::Chose) {
        match chose {
            choose::Chose::Install(root) => {
                self.showing_options = false;
                self.use_install(&root);
            }
            choose::Chose::Browse => {
                if let Some(root) = rfd::FileDialog::new().pick_folder() {
                    self.showing_options = false;
                    self.use_install(&root);
                }
            }
            choose::Chose::Again => self.found = choose::Found::default(),
        }
    }

    /// Opening a mod, installing it, and taking one back.
    ///
    /// Nothing here changes a setting. Where the game is and where backups go
    /// are answered once, in the setup panel or the options window.
    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("Mod folder...").clicked() {
                if let Some(root) = rfd::FileDialog::new().pick_folder() {
                    self.open_payload(&root);
                }
            }
            if ui.button("Mod archive...").clicked() {
                // Named as a filter rather than enforced. What decides is the
                // file's own first bytes, and a `.7z` somebody renamed to `.zip`
                // before uploading opens either way.
                if let Some(archive) = rfd::FileDialog::new()
                    .add_filter("Mod archives", &["zip", "7z", "rar"])
                    .add_filter("Any file", &["*"])
                    .pick_file()
                {
                    self.open_payload(&archive);
                }
            }
            ui.separator();

            let ready = self
                .plan
                .as_ref()
                .is_some_and(|plan| !plan.is_blocked() && !plan.steps().is_empty());
            if ui
                .add_enabled(ready, egui::Button::new("Install"))
                .clicked()
            {
                self.install();
            }
            if ui
                .add_enabled(
                    self.settings.install.is_some(),
                    egui::Button::new("What I installed..."),
                )
                .clicked()
            {
                self.showing_history = true;
            }
            // Last, and away from the rest. Nothing here is part of installing
            // a mod, which is what every other button on this row is.
            ui.separator();
            if ui.button("Options...").clicked() {
                self.showing_options = true;
                self.found.ensure();
            }
        });
        if let Some(caveat) = self.game.and_then(choose::caveat) {
            ui.colored_label(widgets::NOTE, caveat);
        }
        // Read only, and both on one line. These are the two answers that decide
        // what Install does, so they stay in front of somebody about to press it
        // even though changing them is somewhere else.
        ui.horizontal_wrapped(|ui| {
            ui.weak("Installing into");
            match self.settings.install.as_ref() {
                Some(path) => ui.monospace(path.display().to_string()),
                None => ui.colored_label(widgets::WRONG, "nowhere"),
            };
            ui.weak("| backing up to");
            match self.settings.backup_into.as_ref() {
                Some(path) => ui.monospace(path.display().to_string()),
                None => ui.colored_label(widgets::WRONG, "nowhere"),
            };
        });
    }
}

impl InstallerApp {
    /// The settings window, over the panels.
    fn options_window(&mut self, ctx: &Context) {
        let asked = options::render(
            ctx,
            &mut self.showing_options,
            &self.found,
            self.settings.install.as_deref(),
            self.destinations.is_some(),
            self.settings.backup_into.as_deref(),
        );
        self.act_on_setting(asked);
    }

    /// Carries out whichever setting a surface asked about.
    ///
    /// Shared by the setup panel and the options window, which ask the same two
    /// questions and would otherwise answer them differently.
    fn act_on_setting(&mut self, asked: Option<options::Asked>) {
        match asked {
            Some(options::Asked::Install(chose)) => self.act_on(chose),
            Some(options::Asked::Backup) => {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    self.settings.backup_into = Some(folder);
                    self.persist();
                }
            }
            None => {}
        }
    }
}

impl InstallerApp {
    /// The list of what this tool installed, and any undo it proposed.
    fn history_windows(&mut self, ctx: &Context) {
        if let Some(history::Asked::Undo(applied)) =
            history::render(ctx, self.record.as_ref(), &mut self.showing_history)
        {
            if let Some(record) = self.record.as_ref() {
                self.proposed = Some(history::Proposed::of(record, &applied));
            }
        }

        let Some(proposed) = self.proposed.as_ref() else {
            return;
        };
        match history::confirm(ctx, proposed) {
            Some(true) => {
                self.status = history::carry_out(proposed);
                self.proposed = None;
                // Read again, since the override has changed underneath both
                // panels and the collisions it holds may have too.
                if let Some(root) = self.settings.install.clone() {
                    self.use_install(&root);
                }
                self.replan();
            }
            Some(false) => self.proposed = None,
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A payload carrying a module archive is declined, and the file is named.
    #[test]
    fn a_patcher_mod_is_declined_by_name() {
        let files = vec![
            PathBuf::from("/mods/thing/readme.txt"),
            PathBuf::from("/mods/thing/danm13.mod"),
        ];
        let declined = patcher_mod_in(&files).expect("a module archive was not spotted");

        assert!(declined.contains("danm13.mod"), "{declined}");
        assert!(declined.contains("patcher mod"), "{declined}");
    }

    /// Dragging the divider across cannot squeeze the installation panel out.
    ///
    /// It is the panel that answers what the install will do, so a divider that
    /// reaches the window's edge takes away the answer rather than the view.
    #[test]
    fn the_installation_panel_keeps_its_room_at_every_window_size() {
        for room in [1920.0, 1440.0, 1020.0, 800.0_f32] {
            let left = source_ceiling(room);
            assert!(
                room - left >= DESTINATION_LEAST,
                "at {room} wide the mod panel may reach {left}, leaving {} for the installation",
                room - left
            );
            assert!(
                left >= SOURCE_LEAST,
                "at {room} wide the mod panel may not reach its own minimum"
            );
        }
    }

    /// On a window too narrow for both, the mod panel keeps its minimum.
    ///
    /// Something has to give and it is not the panel somebody is working in.
    #[test]
    fn a_window_too_narrow_for_both_keeps_the_mod_panel_usable() {
        for room in [600.0, 400.0, 200.0_f32] {
            assert_eq!(source_ceiling(room), SOURCE_LEAST, "at {room} wide");
        }
    }

    /// Setup asks again for an installation that no longer reads as one.
    ///
    /// The settings hold a path rather than an installation, so a game that was
    /// moved, renamed or uninstalled between runs leaves a remembered path that
    /// resolves to nothing. What decides is whether its directories were found.
    #[test]
    fn a_remembered_path_that_no_longer_reads_still_needs_setup() {
        let mut app = InstallerApp {
            settings: Settings {
                install: Some(PathBuf::from("/games/gone")),
                backup_into: Some(PathBuf::from("/backups/kotor")),
                last_payload: None,
            },
            ..InstallerApp::default()
        };
        assert_eq!(
            app.needs(),
            Some(setup::Needs::Install),
            "a path that resolved to nothing was taken as an installation"
        );

        let real = tempfile::TempDir::new().expect("tempdir");
        app.destinations = Some(Destinations::of(real.path()).expect("a directory resolves"));
        assert_eq!(app.needs(), None, "setup stayed up with both answered");
    }

    /// An ordinary loose payload is not declined.
    #[test]
    fn a_loose_payload_is_not_declined() {
        let files = vec![
            PathBuf::from("/mods/thing/appearance.2da"),
            PathBuf::from("/mods/thing/n_bastila.tpc"),
        ];
        assert_eq!(patcher_mod_in(&files), None);
    }
}
