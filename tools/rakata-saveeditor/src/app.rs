//! Save-editor application state and UI orchestration.
//!
//! ## Topology
//! - `SaveEditorApp`: UI state container and backend action handlers.
//! - `toolbar`: toolbar widgets and action dispatch values.
//! - `panels`: model editor panel rendering.
//!
//! ## Scope
//! This UI targets canonical K1 split-save layout editing via `rakata-save`.

mod decorate;
mod dirty;
mod panels;
mod review;
mod toolbar;

use std::path::Path;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::saveflow::{self, Hazard};
use crate::session::SaveSession;
use egui::Vec2;
use egui::{
    Align2, CentralPanel, Color32, Context, RichText, ScrollArea, TextureHandle, TopBottomPanel,
};
use rakata_extract::GameVfs;
use rakata_save::{
    discover_saves, open_save, reload, save_in_place_with_backup, validate_opened_save, OpenedSave,
    SaveDiscoveryEntry, SaveLayoutKind, SaveValidationReport, SaveValidationSeverity,
};
use rfd::FileDialog;

use panels::EditorSection;
use toolbar::{render_toolbar, ToolbarAction};

const DEFAULT_STATUS: &str = "Load a save directory to begin.";
const EMPTY_STATE_DESCRIPTION: &str =
    "Load a KotOR split save directory to edit savenfo, globalvars, and partytable fields.";
const SLOW_FRAME_LOG_THRESHOLD_MS: u64 = if cfg!(debug_assertions) { 33 } else { 16 };
const SLOW_FRAME_LOG_MIN_INTERVAL_MS: u64 = 750;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PendingUnsavedAction {
    LoadSave,
    Reload,
}

#[derive(Debug, Clone)]
struct SaveDiscoveryDialogState {
    root: PathBuf,
    entries: Vec<SaveDiscoveryEntry>,
    selected: usize,
}

/// Main GUI application state.
pub(crate) struct SaveEditorApp {
    opened: Option<OpenedSave>,
    /// The mounted save and the documents panels edit through.
    ///
    /// The ported half's own state, opened beside the flat projection above
    /// rather than derived from it. The two are independent: this holds no
    /// reference into `opened`, and the projection is what the panels that
    /// have not moved across yet still read.
    session: Option<SaveSession>,
    /// The review the save button opened, if one is up.
    ///
    /// Carries whether the hazard ahead of the list has been answered, so the
    /// question is asked once per review rather than once per frame.
    review: Option<(Option<Hazard>, bool)>,
    /// The globals panel's find box, kept across redraws.
    globals_filter: String,
    /// The inventory panel's find box, kept across redraws.
    inventory_filter: String,
    /// Names resolved out of the installation, looked up once each.
    names: decorate::Names,
    /// Which tree the raw section shows, and what is shut in it.
    raw: panels::RawState,
    /// The companion slot the party section is showing.
    party_slot: usize,
    /// Which module the world section is showing, and which list is open.
    world: panels::WorldState,
    dirty: bool,
    status: String,
    last_error: Option<String>,
    screenshot_texture: Option<TextureHandle>,
    selected_section: EditorSection,
    pending_unsaved_action: Option<PendingUnsavedAction>,
    discovery_dialog: Option<SaveDiscoveryDialogState>,
    validation_report: Option<SaveValidationReport>,
    validate_before_save: bool,
    last_backup_path: Option<PathBuf>,
    last_slow_frame_log: Option<Instant>,
}

impl Default for SaveEditorApp {
    fn default() -> Self {
        Self {
            opened: None,
            session: None,
            review: None,
            globals_filter: String::new(),
            inventory_filter: String::new(),
            names: decorate::Names::default(),
            raw: panels::RawState::default(),
            party_slot: 0,
            world: panels::WorldState::default(),
            dirty: false,
            status: DEFAULT_STATUS.to_string(),
            last_error: None,
            screenshot_texture: None,
            selected_section: EditorSection::Overview,
            pending_unsaved_action: None,
            discovery_dialog: None,
            validation_report: None,
            validate_before_save: true,
            last_backup_path: None,
            last_slow_frame_log: None,
        }
    }
}

impl SaveEditorApp {
    fn action_load_save(&mut self) {
        let Some(root) = FileDialog::new().pick_folder() else {
            return;
        };

        if let Ok(opened) = open_save(&root) {
            let report = validate_opened_save(&opened);
            self.status = format!("Loaded {}", opened.path.display());
            self.last_error = None;
            self.dirty = false;
            self.session = Self::mount(&opened.path);
            self.review = None;
            self.names.clear();
            self.opened = Some(opened);
            self.screenshot_texture = None;
            self.discovery_dialog = None;
            self.validation_report = Some(report);
            self.last_backup_path = None;
            tracing::debug!(path = %root.display(), "loaded save");
            return;
        }

        match discover_saves(&root) {
            Ok(entries) => {
                if entries.is_empty() {
                    self.status = "No save candidates found".into();
                    self.last_error = Some(format!(
                        "No split-save directories found under {}.",
                        root.display()
                    ));
                    self.discovery_dialog = None;
                    return;
                }
                self.discovery_dialog = Some(SaveDiscoveryDialogState {
                    root: root.clone(),
                    entries,
                    selected: 0,
                });
                self.status = format!("Discovered save candidates under {}", root.display());
                self.last_error = None;
            }
            Err(error) => {
                self.status = "Discovery failed".into();
                self.last_error = Some(format!(
                    "Failed scanning save directories under {}: {}",
                    root.display(),
                    error
                ));
                self.discovery_dialog = None;
                self.validation_report = None;
            }
        }
    }

    /// Mounts `folder` for the ported half of the editor.
    ///
    /// With an empty resolver, so a save opens whether or not an install has
    /// been found. What that costs is decoration rather than access: item and
    /// creature names, journal stage text and portraits all resolve out of the
    /// install, and every one of them has a raw identifier underneath that is
    /// present either way. Nothing about editing the save needs one.
    fn mount(folder: &Path) -> Option<SaveSession> {
        match SaveSession::open(folder, GameVfs::new()) {
            Ok(session) => {
                tracing::info!(
                    save = %folder.display(),
                    slot = ?session.save().slot().role,
                    damaged = session.save().is_damaged(),
                    defects = session.save().defects().len(),
                    // No install is resolved yet, so every run says so rather
                    // than leaving a reader to infer it from an absence.
                    install = "none",
                    "opened a save"
                );
                Some(session)
            }
            Err(error) => {
                tracing::error!(save = %folder.display(), %error, "the save would not mount");
                None
            }
        }
    }

    fn open_path(&mut self, path: &Path) {
        match open_save(path) {
            Ok(opened) => {
                let report = validate_opened_save(&opened);
                self.status = format!("Loaded {}", opened.path.display());
                self.last_error = None;
                self.dirty = false;
                self.session = Self::mount(&opened.path);
                self.review = None;
                self.opened = Some(opened);
                self.screenshot_texture = None;
                self.discovery_dialog = None;
                self.validation_report = Some(report);
                self.last_backup_path = None;
                tracing::debug!(path = %path.display(), "loaded save");
            }
            Err(error) => {
                self.status = "Open failed".into();
                self.last_error = Some(error.to_string());
                self.validation_report = None;
            }
        }
    }

    fn action_reload(&mut self) {
        let Some(current) = self.opened.as_ref() else {
            return;
        };
        match reload(current) {
            Ok(reloaded) => {
                let report = validate_opened_save(&reloaded);
                let reloaded_path = reloaded.path.display().to_string();
                self.status = format!("Reloaded {}", reloaded.path.display());
                self.last_error = None;
                self.dirty = false;
                self.opened = Some(reloaded);
                self.screenshot_texture = None;
                self.discovery_dialog = None;
                self.validation_report = Some(report);
                self.last_backup_path = None;
                tracing::debug!(path = %reloaded_path, "reloaded save");
            }
            Err(error) => {
                self.status = "Reload failed".into();
                self.last_error = Some(error.to_string());
                self.validation_report = None;
            }
        }
    }

    fn action_save(&mut self) {
        let Some(opened) = self.opened.as_mut() else {
            return;
        };
        if self.validate_before_save {
            let report = validate_opened_save(opened);
            let has_errors = report.has_errors();
            self.validation_report = Some(report);
            if has_errors {
                self.status = "Validation failed; save blocked".into();
                self.last_error = Some(
                    "Validation reported one or more errors. Open the Validation tab to review diagnostics."
                        .to_string(),
                );
                return;
            }
        }
        match save_in_place_with_backup(opened) {
            Ok(backup) => {
                self.status = format!("Saved. Backup created at {}", backup.display());
                self.last_error = None;
                self.dirty = false;
                self.last_backup_path = Some(backup.clone());
                tracing::debug!(backup = %backup.display(), "saved in place with backup");
            }
            Err(error) => {
                self.status = "Save failed".into();
                self.last_error = Some(error.to_string());
            }
        }
    }

    fn action_validate_now(&mut self) {
        let Some(opened) = self.opened.as_ref() else {
            self.status = "Validation unavailable".into();
            self.last_error = Some("No save is currently loaded.".into());
            return;
        };
        let report = validate_opened_save(opened);
        let error_count = report
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == SaveValidationSeverity::Error)
            .count();
        let warning_count = report
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == SaveValidationSeverity::Warning)
            .count();
        self.status = format!(
            "Validation complete: {} errors, {} warnings",
            error_count, warning_count
        );
        self.last_error = None;
        self.validation_report = Some(report);
    }

    fn handle_toolbar_action(&mut self, action: ToolbarAction) {
        if self.pending_unsaved_action.is_some() || self.discovery_dialog.is_some() {
            return;
        }

        match action {
            ToolbarAction::LoadSave => self.request_load_save(),
            ToolbarAction::Reload => self.request_reload(),
            ToolbarAction::Save => self.action_save(),
        }
    }

    fn request_load_save(&mut self) {
        if self.dirty {
            self.pending_unsaved_action = Some(PendingUnsavedAction::LoadSave);
            return;
        }
        self.action_load_save();
    }

    fn request_reload(&mut self) {
        if self.dirty {
            self.pending_unsaved_action = Some(PendingUnsavedAction::Reload);
            return;
        }
        self.action_reload();
    }

    fn run_pending_unsaved_action(&mut self, action: PendingUnsavedAction) {
        match action {
            PendingUnsavedAction::LoadSave => self.action_load_save(),
            PendingUnsavedAction::Reload => self.action_reload(),
        }
    }

    fn ensure_screenshot_texture(
        ctx: &Context,
        screenshot_texture: &mut Option<TextureHandle>,
        opened: &OpenedSave,
    ) {
        if screenshot_texture.is_some() {
            return;
        }

        let Some(screenshot) = opened.screenshot.as_ref() else {
            return;
        };

        let image = egui::ColorImage::from_rgba_unmultiplied(
            [screenshot.width, screenshot.height],
            &screenshot.rgba_pixels,
        );
        let texture_name = format!("save-preview-{}", opened.path.display());
        *screenshot_texture =
            Some(ctx.load_texture(texture_name, image, egui::TextureOptions::LINEAR));
    }

    fn render_empty_state(ui: &mut egui::Ui) {
        ui.heading("rakata-saveeditor");
        ui.label(EMPTY_STATE_DESCRIPTION);
    }

    fn render_section_tabs(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for section in EditorSection::ALL {
                // A section whose file has unsaved changes says so on the tab,
                // because a change made on a panel the user has since left is
                // the one they are most likely to forget.
                let marked = section == EditorSection::Overview
                    && self.session.as_ref().is_some_and(|session| {
                        dirty::in_document(
                            session,
                            &crate::session::DocumentId::Sidecar("savenfo.res".to_owned()),
                        )
                    });
                let label = if marked {
                    format!("{} *", section.label())
                } else {
                    section.label().to_owned()
                };
                ui.selectable_value(&mut self.selected_section, section, label);
            }
        });
    }

    /// Opens the review. Saving is never silent, so this is the only way in.
    fn action_review_and_save(&mut self) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        self.review = Some((saveflow::hazard(session), false));
    }

    /// Draws the review, and writes the save if it was confirmed.
    fn render_review(&mut self, ctx: &Context) {
        let (Some((hazard, confirmed)), Some(session)) =
            (self.review.as_mut(), self.session.as_mut())
        else {
            return;
        };
        let outcome = review::render(ctx, session, *hazard, confirmed);
        match outcome {
            review::Outcome::Pending => return,
            review::Outcome::Cancelled => {
                self.review = None;
                return;
            }
            review::Outcome::Confirmed => {}
        }
        self.review = None;

        match saveflow::save(session) {
            Ok(written) if written.replaced.is_empty() => {
                self.status = "Nothing to write".into();
            }
            Ok(written) => {
                self.status = format!(
                    "Saved {} file(s). Backup at {}",
                    written.replaced.len(),
                    written.backup.path.display()
                );
                self.last_error = None;
                self.last_backup_path = Some(written.backup.path.clone());
                // The two facts a report needs first: what the copy is called
                // and which files stopped being what they were.
                tracing::info!(
                    backup = %written.backup.path.display(),
                    backup_bytes = written.backup.bytes,
                    pruned = written.backup.pruned.len(),
                    "took a backup"
                );
                for path in &written.replaced {
                    tracing::info!(file = %path.display(), "replaced");
                }
            }
            Err(error) => {
                self.status = "Save failed".into();
                // Logged as well as shown. The label goes away when the next
                // one replaces it and this does not.
                tracing::error!(%error, "the save failed");
                self.last_error = Some(error.to_string());
            }
        }
    }

    fn render_unsaved_changes_dialog(&mut self, ctx: &Context) {
        let Some(action) = self.pending_unsaved_action else {
            return;
        };

        let target = match action {
            PendingUnsavedAction::LoadSave => "load a different save",
            PendingUnsavedAction::Reload => "reload from disk",
        };
        let mut cancel = false;
        let mut discard_and_continue = false;

        egui::Window::new("Unsaved Changes")
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label("You have unsaved changes.");
                ui.label(format!("Discard these changes and continue to {target}?"));
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                    if ui.button("Discard and Continue").clicked() {
                        discard_and_continue = true;
                    }
                });
            });

        if cancel {
            self.pending_unsaved_action = None;
            tracing::debug!("cancelled unsaved-changes action");
            return;
        }

        if discard_and_continue {
            self.pending_unsaved_action = None;
            self.run_pending_unsaved_action(action);
            tracing::debug!(action = ?action, "confirmed unsaved-changes action");
        }
    }

    fn render_discovery_dialog(&mut self, ctx: &Context) {
        let Some(dialog) = self.discovery_dialog.as_mut() else {
            return;
        };

        let mut cancel = false;
        let mut open_selected = false;

        egui::Window::new("Discovered Saves")
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .resizable(true)
            .default_size([840.0, 360.0])
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(format!("Root: {}", dialog.root.display()));
                ui.label("Select a save to open:");
                ui.separator();
                ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                    for (index, entry) in dialog.entries.iter().enumerate() {
                        let layout = match entry.layout {
                            SaveLayoutKind::Directory => "Directory",
                        };
                        let selected = dialog.selected == index;
                        if ui
                            .selectable_label(
                                selected,
                                format!("{} ({layout})", entry.input_path.display()),
                            )
                            .clicked()
                        {
                            dialog.selected = index;
                        }
                    }
                });
                ui.separator();
                if let Some(entry) = dialog.entries.get(dialog.selected) {
                    ui.label("Selected:");
                    ui.monospace(entry.input_path.display().to_string());
                }
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                    if ui.button("Open Selected").clicked() {
                        open_selected = true;
                    }
                });
            });

        if cancel {
            self.discovery_dialog = None;
            return;
        }

        if open_selected {
            let selected_path = self
                .discovery_dialog
                .as_ref()
                .and_then(|state| state.entries.get(state.selected))
                .map(|entry| entry.input_path.clone());
            self.discovery_dialog = None;
            if let Some(path) = selected_path {
                self.open_path(&path);
            }
        }
    }

    fn render_error_panel(&mut self, ui: &mut egui::Ui) {
        let Some(error) = self.last_error.as_ref() else {
            return;
        };
        let mut dismiss = false;
        let mut copy = false;
        let error_text = error.clone();
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Last Error").color(Color32::RED).strong());
                if ui.button("Copy Details").clicked() {
                    copy = true;
                }
                if ui.button("Dismiss").clicked() {
                    dismiss = true;
                }
            });
            ui.monospace(error_text.as_str());
        });
        ui.separator();

        if copy {
            ui.ctx().copy_text(error_text);
            self.status = "Copied error details to clipboard".into();
        }
        if dismiss {
            self.last_error = None;
        }
    }
}

impl eframe::App for SaveEditorApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        let frame_started = Instant::now();

        TopBottomPanel::top("toolbar").show(ctx, |ui| {
            if let Some(action) = render_toolbar(
                ui,
                self.opened.is_some(),
                self.opened.is_some() && self.dirty,
            ) {
                self.handle_toolbar_action(action);
            }
        });

        TopBottomPanel::bottom("status-footer")
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Status:").strong());
                    ui.monospace(self.status.as_str());
                    // The count a user needs at all times. The worst failure
                    // a review surface can have is not saying anything changed.
                    let changes: usize = self
                        .session
                        .as_ref()
                        .map(|session| {
                            session
                                .edited()
                                .map(|(_, document)| document.changes().len())
                                .sum()
                        })
                        .unwrap_or(0);
                    // The log's path, where a person filing a report will
                    // look for it: beside the status rather than in a menu
                    // they would have to already know about.
                    if let Some(log) = crate::logging::file() {
                        ui.separator();
                        if ui
                            .button("Copy log path")
                            .on_hover_text(log.display().to_string())
                            .clicked()
                        {
                            ui.ctx().copy_text(log.display().to_string());
                            self.status = "Copied the log path to the clipboard".into();
                        }
                    }
                    if changes > 0 {
                        ui.separator();
                        // The count is the control, so the review is one click
                        // from wherever the change was made rather than
                        // somewhere a user has to go.
                        if ui.button(format!("{changes} changes")).clicked() {
                            self.action_review_and_save();
                        }
                    }
                    if let Some(opened) = self.opened.as_ref() {
                        ui.separator();
                        ui.label("Save:");
                        ui.monospace(opened.path.display().to_string());
                    }
                    if let Some(backup) = self.last_backup_path.as_ref() {
                        ui.separator();
                        ui.label("Last Backup:");
                        ui.monospace(backup.display().to_string());
                    }
                });
            });

        if self.opened.is_some() {
            TopBottomPanel::top("section-tabs")
                .resizable(false)
                .show(ctx, |ui| {
                    self.render_section_tabs(ui);
                });
        }

        CentralPanel::default().show(ctx, |ui| {
            self.render_error_panel(ui);

            if self.screenshot_texture.is_none() {
                if let Some(opened) = self.opened.as_ref() {
                    Self::ensure_screenshot_texture(ctx, &mut self.screenshot_texture, opened);
                }
            }

            let selected_section = self.selected_section;
            if self.opened.is_none() {
                Self::render_empty_state(ui);
                return;
            }

            ui.label(if self.dirty {
                "State: modified"
            } else {
                "State: clean"
            });
            ui.separator();

            if selected_section == EditorSection::Overview {
                let Some(session) = self.session.as_mut() else {
                    ui.label("This save did not mount, so nothing here can be edited.");
                    return;
                };
                let texture = self.screenshot_texture.as_ref();
                ScrollArea::vertical()
                    .id_salt("editor-section-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| panels::render_overview(ui, session, texture));
            } else if selected_section == EditorSection::Journal {
                let Some(session) = self.session.as_mut() else {
                    ui.label("This save did not mount, so nothing here can be read.");
                    return;
                };
                ScrollArea::vertical()
                    .id_salt("editor-section-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| panels::render_journal(ui, session));
            } else if selected_section == EditorSection::Globals {
                let Some(session) = self.session.as_mut() else {
                    ui.label("This save did not mount, so nothing here can be read.");
                    return;
                };
                let filter = &mut self.globals_filter;
                ScrollArea::vertical()
                    .id_salt("editor-section-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| panels::render_globals(ui, session, filter));
            } else if selected_section == EditorSection::Inventory {
                let Some(session) = self.session.as_mut() else {
                    ui.label("This save did not mount, so nothing here can be read.");
                    return;
                };
                let (names, filter) = (&mut self.names, &mut self.inventory_filter);
                ScrollArea::vertical()
                    .id_salt("editor-section-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        panels::render_inventory(ui, session, names, filter)
                    });
            } else if selected_section == EditorSection::Party {
                let Some(session) = self.session.as_mut() else {
                    ui.label("This save did not mount, so nothing here can be read.");
                    return;
                };
                let slot = &mut self.party_slot;
                ScrollArea::vertical()
                    .id_salt("editor-section-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| panels::render_party(ui, session, slot));
            } else if selected_section == EditorSection::World {
                let Some(session) = self.session.as_mut() else {
                    ui.label("This save did not mount, so nothing here can be read.");
                    return;
                };
                let state = &mut self.world;
                panels::render_world(ui, session, state);
            } else if selected_section == EditorSection::Raw {
                let Some(session) = self.session.as_mut() else {
                    ui.label("This save did not mount, so nothing here can be read.");
                    return;
                };
                // The tree opens on the metadata sidecar, which is the
                // smallest file in the save and the one whose shape a user is
                // most likely to already recognise.
                let state = &mut self.raw;
                if state.showing.is_none() {
                    state.showing = Some(crate::session::DocumentId::Sidecar(
                        "savenfo.res".to_owned(),
                    ));
                }
                panels::render_raw(ui, session, state);
            } else if selected_section == EditorSection::Validation {
                let mut run_requested = false;
                ScrollArea::vertical()
                    .id_salt("editor-section-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        run_requested = panels::render_validation_section(
                            ui,
                            self.validation_report.as_ref(),
                            &mut self.validate_before_save,
                        );
                    });
                if run_requested {
                    self.action_validate_now();
                }
            } else if let Some(opened) = self.opened.as_mut() {
                ScrollArea::vertical()
                    .id_salt("editor-section-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let changed =
                            panels::render_section(ui, selected_section, &mut opened.model);
                        if changed {
                            self.dirty = true;
                        }
                    });
            }
        });

        self.render_review(ctx);
        self.render_unsaved_changes_dialog(ctx);
        self.render_discovery_dialog(ctx);

        {
            let elapsed = frame_started.elapsed();
            let interacting = ctx.input(|input| {
                input.pointer.any_down()
                    || input.raw_scroll_delta != Vec2::ZERO
                    || input.smooth_scroll_delta != Vec2::ZERO
            });
            if interacting && elapsed >= Duration::from_millis(SLOW_FRAME_LOG_THRESHOLD_MS) {
                let now = Instant::now();
                let can_log = self.last_slow_frame_log.is_none_or(|last| {
                    now.duration_since(last)
                        >= Duration::from_millis(SLOW_FRAME_LOG_MIN_INTERVAL_MS)
                });
                if can_log {
                    tracing::debug!(
                        section = self.selected_section.label(),
                        dirty = self.dirty,
                        elapsed_ms = elapsed.as_secs_f64() * 1000.0,
                        "slow ui frame"
                    );
                    self.last_slow_frame_log = Some(now);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_save::{SaveDiscoveryEntry, SaveLayoutKind};

    fn sample_discovery_dialog() -> SaveDiscoveryDialogState {
        SaveDiscoveryDialogState {
            root: PathBuf::from("/tmp"),
            entries: vec![SaveDiscoveryEntry {
                input_path: PathBuf::from("/tmp/000001 - Test"),
                layout: SaveLayoutKind::Directory,
            }],
            selected: 0,
        }
    }

    #[test]
    fn request_reload_sets_pending_action_when_dirty() {
        let mut app = SaveEditorApp {
            dirty: true,
            ..Default::default()
        };

        app.request_reload();

        assert_eq!(
            app.pending_unsaved_action,
            Some(PendingUnsavedAction::Reload)
        );
    }

    #[test]
    fn request_load_save_sets_pending_action_when_dirty() {
        let mut app = SaveEditorApp {
            dirty: true,
            ..Default::default()
        };

        app.request_load_save();

        assert_eq!(
            app.pending_unsaved_action,
            Some(PendingUnsavedAction::LoadSave)
        );
    }

    #[test]
    fn request_reload_without_opened_save_is_noop() {
        let mut app = SaveEditorApp::default();

        app.request_reload();

        assert_eq!(app.status, DEFAULT_STATUS);
        assert!(!app.dirty);
        assert!(app.pending_unsaved_action.is_none());
    }

    #[test]
    fn toolbar_actions_are_ignored_while_unsaved_prompt_is_active() {
        let mut app = SaveEditorApp {
            status: "unchanged".into(),
            pending_unsaved_action: Some(PendingUnsavedAction::Reload),
            ..Default::default()
        };

        app.handle_toolbar_action(ToolbarAction::Save);

        assert_eq!(app.status, "unchanged");
        assert_eq!(
            app.pending_unsaved_action,
            Some(PendingUnsavedAction::Reload)
        );
    }

    #[test]
    fn toolbar_actions_are_ignored_while_discovery_dialog_is_active() {
        let mut app = SaveEditorApp {
            status: "unchanged".into(),
            discovery_dialog: Some(sample_discovery_dialog()),
            ..Default::default()
        };

        app.handle_toolbar_action(ToolbarAction::Reload);

        assert_eq!(app.status, "unchanged");
        assert!(app.pending_unsaved_action.is_none());
        assert!(app.discovery_dialog.is_some());
    }

    #[test]
    fn validate_now_without_opened_save_reports_error() {
        let mut app = SaveEditorApp::default();

        app.action_validate_now();

        assert_eq!(app.status, "Validation unavailable");
        assert_eq!(
            app.last_error.as_deref(),
            Some("No save is currently loaded.")
        );
    }
}
