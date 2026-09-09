//! Save-editor application state and UI orchestration.
//!
//! ## Topology
//! - `SaveEditorApp`: UI state container and backend action handlers.
//! - `toolbar`: toolbar widgets and action dispatch values.
//! - `panels`: model editor panel rendering.
//!
//! ## Scope
//! This UI targets canonical K1 split-save layout editing via `rakata-save`.

mod dirty;
mod edit;
mod history;
mod install;
mod landing;
mod options;
mod panels;
mod review;
mod schema;
mod search;
#[cfg(test)]
mod testing;
mod toolbar;
mod widgets;
mod wording;

use std::path::Path;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::config::{self, Config};
use crate::saveflow::{self, Hazard};
use crate::session::SaveSession;
use egui::Vec2;
use egui::{
    Align2, CentralPanel, Color32, Context, RichText, ScrollArea, TextureHandle, TopBottomPanel,
};
use rakata_extract::GameVfs;
use rakata_save::mounted::MountedSaveError;
use rakata_save::slot::SlotRole;
use rakata_save::SaveSlot;
use rfd::FileDialog;

use panels::EditorSection;
use toolbar::{render_toolbar, ToolbarAction};

const DEFAULT_STATUS: &str = "Choose an installation, or open a save folder.";
const SLOW_FRAME_LOG_THRESHOLD_MS: u64 = if cfg!(debug_assertions) { 33 } else { 16 };
const SLOW_FRAME_LOG_MIN_INTERVAL_MS: u64 = 750;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PendingUnsavedAction {
    LoadSave,
    Reload,
}

/// The saves under a folder the user picked, waiting for one to be chosen.
///
/// Read without opening any archive, so a folder of a hundred slots lists as
/// fast as one and a slot that will not mount still appears with whatever it
/// still says about itself.
#[derive(Debug, Clone)]
struct SaveBrowser {
    root: PathBuf,
    slots: Vec<SaveSlot>,
    selected: usize,
    /// What each slot's backups come to, by folder name.
    ///
    /// Taken once when the list is built. A backup is only written by a save,
    /// which closes this window, so nothing can change these while they are on
    /// screen.
    spend: std::collections::BTreeMap<String, crate::backup::Spend>,
}

/// A byte count in the units a person reads.
///
/// One decimal place above a megabyte, in integer arithmetic: the remainder is
/// under the divisor, so scaling it by ten cannot overflow and the tenth is
/// exact.
fn size_word(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = KIB * 1024;
    const GIB: u64 = MIB * 1024;
    let tenths = |unit: u64| format!("{}.{}", bytes / unit, (bytes % unit) * 10 / unit);
    match bytes {
        0..KIB => format!("{bytes} B"),
        KIB..MIB => format!("{} KiB", bytes / KIB),
        MIB..GIB => format!("{} MiB", tenths(MIB)),
        _ => format!("{} GiB", tenths(GIB)),
    }
}

/// How the engine's own load menu names a slot.
const fn role_word(role: SlotRole) -> &'static str {
    match role {
        SlotRole::QuickSave => "Quicksave",
        SlotRole::AutoSave => "Autosave",
        SlotRole::Manual => "Saved game",
        SlotRole::Foreign => "Not the engine's",
    }
}

/// Seconds as the engine counts them, in the units a person reads.
fn playtime(seconds: u32) -> String {
    format!("{}h {:02}m", seconds / 3600, (seconds % 3600) / 60)
}

/// Whether a section holds an unsaved change, for the mark on its tab.
///
/// A section is not a file. Overview edits the metadata and the party table,
/// the party sheet edits the table and each companion's snapshot, and the tree
/// edits whichever file it is showing, so the question is per section rather
/// than per document.
///
/// [`EditorSection::Diagnostics`] edits nothing, so it is never marked.
fn section_is_edited(
    section: EditorSection,
    session: &SaveSession,
    raw: &panels::RawState,
) -> bool {
    use crate::session::DocumentId;

    let edited = |id: DocumentId| dirty::in_document(session, &id);
    // The slots the mount found, so a save with an empty roster asks about
    // nothing and one with a full roster asks about each.
    let companions = || {
        session
            .save()
            .companions()
            .filter_map(|(slot, _)| DocumentId::companion(slot))
            .any(edited)
    };
    match section {
        EditorSection::Overview => {
            edited(DocumentId::metadata()) || edited(DocumentId::party_table())
        }
        EditorSection::Journal => edited(DocumentId::party_table()),
        EditorSection::Party => edited(DocumentId::party_table()) || companions(),
        EditorSection::Globals => edited(DocumentId::globals()),
        EditorSection::Inventory => edited(DocumentId::stash()) || companions(),
        // Every module's saved state, since the panel reaches all of them.
        EditorSection::World => session.edited().any(|(id, _)| id.is_module()),
        // Whichever file the tree has open, which is the one its rows are
        // drawn from.
        EditorSection::Raw => raw.showing.as_ref().is_some_and(|id| edited(id.clone())),
        EditorSection::Diagnostics => false,
    }
}

/// What a slot's row is labelled with, which is never empty.
///
/// The save's own name where it has one, then the name half of the folder, then
/// the folder. A save the engine names by its role carries a present-but-empty
/// `SAVEGAMENAME`, and a row labelled with an empty string is a zero-width
/// button: the slot draws but cannot be clicked, so it cannot be opened.
fn slot_label(slot: &SaveSlot) -> &str {
    for candidate in [slot.display_name(), slot.folder_suffix.as_str()] {
        if !candidate.trim().is_empty() {
            return candidate;
        }
    }
    slot.path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("(this folder's name will not print)")
}

/// What is wrong with a slot, in the space of one column.
///
/// Empty for a slot with nothing wrong, so the column is quiet down a list of
/// intact saves and means something where it is not.
fn trouble(slot: &SaveSlot) -> &'static str {
    match (slot.corrupt_marker, slot.is_intact()) {
        (true, _) => "unpack failed",
        (false, false) => "unreadable",
        (false, true) => "",
    }
}

/// Main GUI application state.
pub(crate) struct SaveEditorApp {
    /// The mounted save and the documents panels edit through.
    ///
    /// `None` until a save is opened, and the answer to whether one is: there
    /// is no second record of what is loaded to disagree with it.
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
    /// Which tree the raw section shows, and what is shut in it.
    raw: panels::RawState,
    /// What the user has done, so it can be taken back.
    ///
    /// One per session rather than per document: ctrl-Z means the last thing
    /// they did, and the tree's file picker makes editing two files in a row
    /// easy without announcing it.
    history: history::History,
    /// The addresses whose last write was refused, so a panel can say so.
    ///
    /// Beside the history rather than inside it for the reason the two are
    /// separate ideas: the stack holds what the user did and this holds what
    /// the document would not let them do.
    failures: edit::Failures,
    /// The words this editor uses for fields.
    ///
    /// Built once at startup: resolving it enumerates every route in every
    /// schema the workspace declares, which is not a per-frame cost.
    words: wording::Words,
    /// The find surface and what was last typed into it.
    search: search::SearchState,
    /// The row the last jump sent somebody to, so its panel can point at it.
    landing: Option<search::Landing>,
    /// The companion slot the party section is showing.
    party_slot: usize,
    /// Which module the world section is showing, and which list is open.
    world: panels::WorldState,
    status: String,
    last_error: Option<String>,
    screenshot_texture: Option<TextureHandle>,
    selected_section: EditorSection,
    pending_unsaved_action: Option<PendingUnsavedAction>,
    browser: Option<SaveBrowser>,
    /// The search for installations, and what it found.
    ///
    /// One per session, shared by the landing page and the footer's chooser.
    /// It costs seconds, so paying for it twice to answer the same question
    /// would be the wrong trade in both directions.
    discovery: install::Discovery,
    /// Which row of the installation list is highlighted.
    install_slot: usize,
    /// Whether the footer's chooser window is up.
    choosing_install: bool,
    /// Whether the settings window is up.
    showing_options: bool,
    /// What the last run chose, and what this run will write back.
    config: Config,
    /// Where this run's configuration is written, when it is written at all.
    ///
    /// Held rather than looked up at each write, so a program built by
    /// [`Default`] persists nothing. A test that reached the real path would
    /// replace the configuration of whoever ran the suite, and it did before
    /// this was here.
    config_path: Option<PathBuf>,
    last_backup_path: Option<PathBuf>,
    last_slow_frame_log: Option<Instant>,
}

impl Default for SaveEditorApp {
    fn default() -> Self {
        Self {
            session: None,
            review: None,
            globals_filter: String::new(),
            inventory_filter: String::new(),
            raw: panels::RawState::default(),
            history: history::History::default(),
            failures: edit::Failures::default(),
            words: wording::Words::build(),
            search: search::SearchState::default(),
            landing: None,
            party_slot: 0,
            world: panels::WorldState::default(),
            status: DEFAULT_STATUS.to_string(),
            last_error: None,
            screenshot_texture: None,
            selected_section: EditorSection::Overview,
            pending_unsaved_action: None,
            browser: None,
            discovery: install::Discovery::default(),
            install_slot: 0,
            choosing_install: false,
            showing_options: false,
            config: Config::default(),
            config_path: None,
            last_backup_path: None,
            last_slow_frame_log: None,
        }
    }
}

impl SaveEditorApp {
    /// The app as the last run left it.
    ///
    /// Separate from [`Default`] so tests get a program that reads nothing
    /// from the machine it runs on, while the real entry point gets the
    /// installation somebody chose.
    pub(crate) fn restored() -> Self {
        let config = config::load();
        match config.install.as_ref() {
            Some(install) => {
                tracing::info!(install = %install.display(), "installation from config")
            }
            None => tracing::info!("no installation chosen; identifiers will not resolve to names"),
        }
        Self {
            config,
            config_path: config::file(),
            ..Self::default()
        }
    }

    /// Takes ctrl-Z and ctrl-shift-Z, and applies them to the session.
    ///
    /// Read before the panels draw, so an undo lands in the same frame the key
    /// was pressed rather than showing up on the next one.
    /// Opens the find surface, which is a thing you do while looking at a
    /// panel rather than a place you go instead of one.
    fn handle_find_key(&mut self, ctx: &Context) {
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
            self.search.open = true;
        }
    }

    /// Puts a search hit on screen.
    ///
    /// Selecting the tab is not enough for the panels that list hundreds of
    /// things: a global among several hundred and an item among a stash are
    /// found by setting that panel's own filter, which is the control the user
    /// would otherwise have to use themselves.
    fn go_to(&mut self, going: search::Destination) {
        // Set before the move, because a destination that marks nothing has to
        // clear whatever the last jump left tinted.
        self.landing = search::landing(&going);
        match going {
            search::Destination::Overview => self.selected_section = EditorSection::Overview,
            search::Destination::Journal(_) => self.selected_section = EditorSection::Journal,
            search::Destination::Globals(name) => {
                self.selected_section = EditorSection::Globals;
                self.globals_filter = name;
            }
            search::Destination::Party(slot) => {
                self.selected_section = EditorSection::Party;
                self.party_slot = slot;
            }
            search::Destination::Inventory(needle) => {
                self.selected_section = EditorSection::Inventory;
                self.inventory_filter = needle;
            }
            search::Destination::Raw(id, at) => {
                self.selected_section = EditorSection::Raw;
                self.raw.showing = Some(id);
                // Every ancestor reopened, or the row is inside something shut
                // and the tree would scroll to where it is not.
                self.raw.collapsed.retain(|shut| !at.starts_with(shut));
            }
        }
    }

    fn handle_history_keys(&mut self, ctx: &Context) {
        let (undo, redo) = ctx.input_mut(|input| {
            (
                input.consume_key(egui::Modifiers::COMMAND, egui::Key::Z),
                input.consume_key(
                    egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                    egui::Key::Z,
                ),
            )
        });
        let Some(session) = self.session.as_mut() else {
            return;
        };
        // Redo first, and the order is load-bearing. egui matches a modifier
        // pattern by rejecting only what the pattern demands and the press
        // lacks, so a shifted press satisfies the unshifted pattern too:
        // ctrl-shift-Z sets both of these. Taking undo first would make redo
        // unreachable.
        if redo {
            self.history.redo(session);
        } else if undo {
            self.history.undo(session);
        }
    }

    /// The resolver a save mounts against.
    ///
    /// Falls back to serving the save alone when there is no installation or
    /// the one recorded will not mount. That is a working editor rather than a
    /// failure: what is lost is the names layered over the identifiers, and a
    /// tool that refused to open a save because a game folder moved would be
    /// worse than one that opens it and says so.
    fn vfs(&self) -> GameVfs {
        let Some(root) = self.config.install.as_ref() else {
            return GameVfs::new();
        };
        match GameVfs::from_game_root(root) {
            Ok(vfs) => vfs,
            Err(error) => {
                tracing::error!(
                    install = %root.display(),
                    %error,
                    "the chosen installation would not mount; names will not resolve"
                );
                GameVfs::new()
            }
        }
    }

    /// Records a chosen installation, then shows what it holds.
    ///
    /// An open save is reopened against it rather than patched, because the
    /// resolver is handed to the mount and is not swappable afterwards. With
    /// nothing open, the installation's own saves are listed, which is the
    /// question somebody who just picked one is about to ask.
    fn use_install(&mut self, chosen: &rakata_install::Install) {
        self.config.install = Some(chosen.root.clone());
        // Said once, at the moment of choosing. An installation nothing could
        // identify is usable and worth a word; a label in a list somebody has
        // closed is not something they were told.
        self.last_error = install::misgiving(chosen);
        tracing::info!(
            install = %chosen.root.display(),
            game = install::game_word(chosen.identified.game),
            "installation chosen"
        );
        // Said out loud: a choice that silently fails to stick is one the user
        // makes again every session without being told why.
        if let Err(error) = self.persist() {
            self.last_error = Some(format!(
                "The installation was not remembered for next time: {error}"
            ));
        }

        if let Some(folder) = self
            .session
            .as_ref()
            .map(|session| session.save().folder().to_path_buf())
        {
            if let Err(error) = self.open_path(&folder) {
                self.status = "Reopen failed".into();
                self.last_error = Some(error.to_string());
            }
            return;
        }

        // An installation with no saves directory is ordinary rather than
        // wrong: a copy nobody has played yet has none, and the standalone
        // route is still there.
        self.open_current_installs_saves();
    }

    /// Records the save that is open, so the next session can offer it back.
    ///
    /// Written on open rather than on close, because a program that is killed
    /// or crashes never reaches a close, and those are exactly the sessions
    /// somebody wants to resume.
    fn remember_save(&mut self, folder: &Path) {
        if self.config.last_save.as_deref() == Some(folder) {
            return;
        }
        self.config.last_save = Some(folder.to_path_buf());
        // Not surfaced. Failing to remember a convenience costs one click next
        // time, and the user is in the middle of opening a save.
        let _: Result<(), config::ConfigError> = self.persist();
    }

    /// Writes the configuration, if this program has somewhere to write it.
    ///
    /// A program with no path does nothing and says it succeeded, which is
    /// what a test wants and what a machine with no home directory gets.
    ///
    /// # Errors
    ///
    /// Whatever stopped the write, already logged. The caller decides whether
    /// it is worth a user's attention.
    fn persist(&self) -> Result<(), config::ConfigError> {
        let Some(path) = self.config_path.as_deref() else {
            return Ok(());
        };
        match config::store_at(path, &self.config) {
            Ok(()) => {
                tracing::debug!(config = %path.display(), "wrote the configuration");
                Ok(())
            }
            Err(error) => {
                tracing::error!(config = %path.display(), %error, "the configuration would not write");
                Err(error)
            }
        }
    }

    fn action_load_save(&mut self) {
        let Some(root) = FileDialog::new().pick_folder() else {
            return;
        };
        self.open_folder(&root);
    }

    /// Opens a picked folder, which is either a save or a folder of them.
    ///
    /// Mounting is the test rather than the folder's name. A save manager can
    /// call a slot anything, so what makes a folder a save is that the archive
    /// inside it reads; only when that fails is the folder treated as a
    /// container and listed.
    fn open_folder(&mut self, root: &Path) {
        let Err(mount) = self.open_path(root) else {
            return;
        };
        match SaveSlot::discover(root) {
            Ok(slots) if slots.is_empty() => {
                self.status = "No saves found".into();
                // The mount error travels with it, because "there are no saves
                // here" and "this is a save and it would not open" send a user
                // to different places and the empty list cannot say which.
                self.last_error = Some(format!(
                    "Nothing under {} looks like a save. Opening it as one failed: {mount}",
                    root.display()
                ));
                self.browser = None;
            }
            Ok(slots) => {
                self.status = format!("Listing saves under {}", root.display());
                self.last_error = None;
                self.browser = Some(SaveBrowser {
                    spend: crate::backup::sizes_under(root),
                    root: root.to_path_buf(),
                    slots,
                    selected: 0,
                });
            }
            Err(error) => {
                self.status = "Discovery failed".into();
                self.last_error = Some(format!("Could not read {}: {error}", root.display()));
                self.browser = None;
            }
        }
    }

    /// Mounts one save folder, replacing whatever was open.
    ///
    /// Every per-save view state goes with it. A module the last save visited
    /// or a companion slot it filled need not exist in the next one, and a
    /// panel restored onto a selection from the wrong save is how somebody
    /// ends up looking at an empty list and concluding the save is broken.
    ///
    /// # Errors
    ///
    /// Whatever stopped the folder mounting. Nothing is replaced when it
    /// fails, so the previously open save stays open.
    fn open_path(&mut self, folder: &Path) -> Result<(), MountedSaveError> {
        let vfs = self.vfs();
        let resolving = vfs.game_root().map(Path::to_path_buf);
        let session = SaveSession::open(folder, vfs)?;
        tracing::info!(
            save = %folder.display(),
            slot = ?session.save().slot().role,
            damaged = session.save().is_damaged(),
            defects = session.save().defects().len(),
            // Named on every open, because "the item names are all missing" is
            // answered by which installation this mounted against and by
            // nothing else in the log.
            install = resolving.as_ref().map_or_else(
                || "none".to_owned(),
                |root| root.display().to_string()
            ),
            "opened a save"
        );

        self.session = Some(session);
        self.status = format!("Loaded {}", folder.display());
        self.last_error = None;
        self.review = None;
        self.screenshot_texture = None;
        self.browser = None;
        self.last_backup_path = None;
        self.raw = panels::RawState::default();
        self.world = panels::WorldState::default();
        self.party_slot = 0;
        self.remember_save(folder);
        Ok(())
    }

    fn action_reload(&mut self) {
        let Some(folder) = self
            .session
            .as_ref()
            .map(|session| session.save().folder().to_path_buf())
        else {
            return;
        };
        match self.open_path(&folder) {
            Ok(()) => {
                self.status = format!("Reloaded {}", folder.display());
                tracing::debug!(path = %folder.display(), "reloaded save");
            }
            Err(error) => {
                self.status = "Reload failed".into();
                self.last_error = Some(error.to_string());
            }
        }
    }

    fn handle_toolbar_action(&mut self, action: ToolbarAction) {
        if self.pending_unsaved_action.is_some() || self.browser.is_some() {
            return;
        }

        match action {
            ToolbarAction::LoadSave => self.request_load_save(),
            ToolbarAction::Reload => self.request_reload(),
            ToolbarAction::Find => self.search.open = true,
            ToolbarAction::Options => self.showing_options = true,
            ToolbarAction::Save => self.action_review_and_save(),
            ToolbarAction::Undo => {
                if let Some(session) = self.session.as_mut() {
                    self.history.undo(session);
                }
            }
            ToolbarAction::Redo => {
                if let Some(session) = self.session.as_mut() {
                    self.history.redo(session);
                }
            }
        }
    }

    /// Whether anything in the open save is waiting to be written.
    ///
    /// Asked of the session rather than kept beside it. A flag is a second
    /// record of what changed, and the one that goes stale is always the flag:
    /// a field set and then set back leaves the document clean and the flag
    /// still saying otherwise.
    fn is_edited(&self) -> bool {
        self.session.as_ref().is_some_and(SaveSession::is_edited)
    }

    /// Holds an action back until the user answers about unsaved edits.
    ///
    /// Answers whether it was held. Separate from the actions it guards
    /// because `action_load_save` opens a modal folder picker: a test of the
    /// guard that fell through to the action would stop the run on a system
    /// dialog and wait for somebody to click it.
    fn defer(&mut self, action: PendingUnsavedAction) -> bool {
        if !self.is_edited() {
            return false;
        }
        self.pending_unsaved_action = Some(action);
        true
    }

    fn request_load_save(&mut self) {
        if !self.defer(PendingUnsavedAction::LoadSave) {
            self.action_load_save();
        }
    }

    fn request_reload(&mut self) {
        if !self.defer(PendingUnsavedAction::Reload) {
            self.action_reload();
        }
    }

    fn run_pending_unsaved_action(&mut self, action: PendingUnsavedAction) {
        match action {
            PendingUnsavedAction::LoadSave => self.action_load_save(),
            PendingUnsavedAction::Reload => self.action_reload(),
        }
    }

    /// Uploads the save's preview once, if it has one that decodes.
    ///
    /// Absence and damage are different answers and neither draws anything, so
    /// the damaged one is logged: a preview that will not decode is a fact
    /// about the save, and silence here would be the only place it went.
    fn ensure_screenshot_texture(
        ctx: &Context,
        screenshot_texture: &mut Option<TextureHandle>,
        session: &SaveSession,
    ) {
        if screenshot_texture.is_some() {
            return;
        }
        let screenshot = match session.save().screenshot() {
            Ok(Some(screenshot)) => screenshot,
            Ok(None) => return,
            Err(defect) => {
                tracing::warn!(?defect, "the save's preview would not decode");
                return;
            }
        };

        let image = egui::ColorImage::from_rgba_unmultiplied(
            [
                usize::from(screenshot.header.width),
                usize::from(screenshot.header.height),
            ],
            &screenshot.rgba_pixels,
        );
        let texture_name = format!("save-preview-{}", session.save().folder().display());
        *screenshot_texture =
            Some(ctx.load_texture(texture_name, image, egui::TextureOptions::LINEAR));
    }

    /// The page shown until a save is open, and what it was asked to do.
    fn render_landing(&mut self, ui: &mut egui::Ui) {
        // A first run has nothing to offer back, so the search starts here and
        // the page fills in. A later one already knows where to go, and paying
        // seconds to re-answer that would be the slowest part of getting in.
        if matches!(self.discovery, install::Discovery::Idle)
            && self.config.install.is_none()
            && self.config.last_save.is_none()
        {
            self.discovery = install::Discovery::start();
        }

        let remembered = landing::Remembered {
            install: self.config.install.as_deref(),
            // Offered only while it is still there. A folder that has been
            // moved or deleted since the last session would otherwise be a
            // button whose only outcome is an error.
            save: self
                .config
                .last_save
                .as_deref()
                .filter(|folder| folder.is_dir()),
        };

        match landing::render(ui, &self.discovery, &mut self.install_slot, remembered) {
            landing::Action::Idle => {}
            landing::Action::UseInstall(chosen) => self.use_install(&chosen),
            landing::Action::SavesOfCurrent => self.open_current_installs_saves(),
            landing::Action::Reopen => {
                if let Some(folder) = self.config.last_save.clone() {
                    self.open_folder(&folder);
                }
            }
            landing::Action::OpenFolder => self.action_load_save(),
            landing::Action::Search => self.discovery = install::Discovery::start(),
        }
    }

    /// Lists the saves inside the installation already chosen.
    fn open_current_installs_saves(&mut self) {
        let Some(root) = self.config.install.clone() else {
            return;
        };
        match install::saves_directory(&root) {
            Some(saves) => self.open_folder(&saves),
            None => {
                self.status = "No saves there".into();
                self.last_error = Some(format!(
                    "{} holds no saves directory, so there is nothing to list.",
                    root.display()
                ));
            }
        }
    }

    fn render_section_tabs(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for section in EditorSection::ALL {
                // A section whose file has unsaved changes says so on the tab,
                // because a change made on a panel the user has since left is
                // the one they are most likely to forget.
                let marked = self
                    .session
                    .as_ref()
                    .is_some_and(|session| section_is_edited(section, session, &self.raw));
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
        let editor = &mut edit::Editor::new(&mut self.history, &mut self.failures);
        let words = &self.words;
        let outcome = review::render(ctx, session, editor, words, *hazard, confirmed);
        match outcome {
            review::Outcome::Pending => return,
            review::Outcome::Cancelled => {
                self.review = None;
                return;
            }
            review::Outcome::Confirmed => {}
        }
        self.review = None;

        match saveflow::save(session, self.config.backups_per_slot()) {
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

    /// Lists the saves found under a folder, so one can be picked.
    ///
    /// Every row is read from the slot's own sidecar without opening its
    /// archive, and a slot that could not be read still lists: what the engine
    /// itself shows for a damaged save is whatever is still legible about it,
    /// and hiding the row is the one outcome that helps nobody.
    fn render_browser(&mut self, ctx: &Context) {
        let Some(browser) = self.browser.as_mut() else {
            return;
        };

        let mut cancel = false;
        let mut open_selected = false;

        egui::Window::new("Saves")
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .resizable(true)
            .default_size([840.0, 420.0])
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(format!("Under: {}", browser.root.display()));
                ui.separator();
                ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    egui::Grid::new("save-browser")
                        .num_columns(6)
                        .striped(true)
                        .show(ui, |ui| {
                            for (index, slot) in browser.slots.iter().enumerate() {
                                if ui
                                    .selectable_label(browser.selected == index, slot_label(slot))
                                    .clicked()
                                {
                                    browser.selected = index;
                                }
                                ui.label(role_word(slot.role));
                                match slot.nfo.as_ref() {
                                    Some(entry) => {
                                        ui.monospace(&entry.area_name);
                                        ui.monospace(playtime(entry.time_played));
                                    }
                                    // The folder name is all that is left when
                                    // the sidecar is gone.
                                    None => {
                                        ui.weak("--");
                                        ui.weak("--");
                                    }
                                }
                                match slot
                                    .path
                                    .file_name()
                                    .and_then(|name| name.to_str())
                                    .and_then(|name| browser.spend.get(name))
                                {
                                    Some(spend) => {
                                        let copies = match spend.copies {
                                            1 => "1 backup".to_owned(),
                                            many => format!("{many} backups"),
                                        };
                                        ui.weak(format!("{copies}, {}", size_word(spend.bytes)));
                                    }
                                    // A slot nobody has saved from, drawn empty
                                    // so the column is quiet down a fresh
                                    // folder.
                                    None => {
                                        ui.weak("");
                                    }
                                }
                                ui.colored_label(widgets::WRONG, trouble(slot));
                                ui.end_row();
                            }
                        });
                });
                ui.separator();
                if let Some(slot) = browser.slots.get(browser.selected) {
                    ui.monospace(slot.path.display().to_string());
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
            self.browser = None;
            return;
        }

        if open_selected {
            let selected = self
                .browser
                .as_ref()
                .and_then(|browser| browser.slots.get(browser.selected))
                .map(|slot| slot.path.clone());
            self.browser = None;
            if let Some(folder) = selected {
                if let Err(error) = self.open_path(&folder) {
                    self.status = "Open failed".into();
                    self.last_error = Some(error.to_string());
                }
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

    /// The installation line, and the click that changes it.
    ///
    /// Always shown, including when nothing is chosen. "Every item in this
    /// save reads as missing" is answered by which installation is mounted,
    /// and a line that only appeared once one was set would hide the answer in
    /// exactly the case somebody needs it.
    fn render_install_line(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Installation:").strong());
        match self.config.install.as_ref() {
            Some(root) => {
                ui.monospace(root.display().to_string());
            }
            None => {
                ui.weak("none, so names will not resolve");
            }
        }
        if ui.button("Change...").clicked() {
            self.choosing_install = true;
            if matches!(self.discovery, install::Discovery::Idle) {
                self.discovery = install::Discovery::start();
            }
        }
    }

    /// The settings window, and whatever it decided.
    ///
    /// Persisted here rather than in the window, so every write of the config
    /// file goes through the one place that reports a failure to store it.
    fn render_options(&mut self, ctx: &Context) {
        let outcome = options::render(ctx, &mut self.showing_options, &mut self.config);
        if outcome.choose_install {
            self.choosing_install = true;
            if matches!(self.discovery, install::Discovery::Idle) {
                self.discovery = install::Discovery::start();
            }
        }
        if outcome.changed {
            if let Err(error) = self.persist() {
                self.last_error = Some(format!("That setting was not remembered: {error}"));
            }
        }
    }

    /// The same list the landing page shows, in a window over an open save.
    fn render_install_chooser(&mut self, ctx: &Context) {
        if !self.choosing_install {
            return;
        }
        let mut chosen = None;
        let mut close = false;
        let mut research = false;
        let settled = self.discovery.is_settled();

        egui::Window::new("Installation")
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .resizable(true)
            .default_size([760.0, 400.0])
            .collapsible(false)
            .show(ctx, |ui| {
                chosen = install::render_list(
                    ui,
                    &self.discovery,
                    &mut self.install_slot,
                    self.config.install.as_deref(),
                );
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                    if settled && ui.button("Search again").clicked() {
                        research = true;
                    }
                });
            });

        if research {
            self.discovery = install::Discovery::start();
            return;
        }
        if let Some(chosen) = chosen {
            self.choosing_install = false;
            self.use_install(&chosen);
            return;
        }
        if close {
            self.choosing_install = false;
        }
    }
}

impl eframe::App for SaveEditorApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        let frame_started = Instant::now();

        // The search runs on its own thread and this is where its answer is
        // collected. While it is out, a frame is asked for so the result is
        // drawn when it lands rather than at the next thing the user happens
        // to click.
        if self.discovery.poll() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        self.handle_history_keys(ctx);
        self.handle_find_key(ctx);

        TopBottomPanel::top("toolbar").show(ctx, |ui| {
            let undo = self.history.next_undo();
            let redo = self.history.next_redo();
            if let Some(action) =
                render_toolbar(ui, self.session.is_some(), self.is_edited(), undo, redo)
            {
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
                    ui.separator();
                    self.render_install_line(ui);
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
                    if let Some(session) = self.session.as_ref() {
                        ui.separator();
                        ui.label("Save:");
                        ui.monospace(session.save().folder().display().to_string());
                    }
                    if let Some(backup) = self.last_backup_path.as_ref() {
                        ui.separator();
                        ui.label("Last Backup:");
                        ui.monospace(backup.display().to_string());
                    }
                });
            });

        if self.session.is_some() {
            TopBottomPanel::top("section-tabs")
                .resizable(false)
                .show(ctx, |ui| {
                    self.render_section_tabs(ui);
                });
        }

        CentralPanel::default().show(ctx, |ui| {
            self.render_error_panel(ui);

            if self.screenshot_texture.is_none() {
                if let Some(session) = self.session.as_ref() {
                    Self::ensure_screenshot_texture(ctx, &mut self.screenshot_texture, session);
                }
            }

            let selected_section = self.selected_section;
            if self.session.is_none() {
                ScrollArea::vertical()
                    .id_salt("landing-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.render_landing(ui));
                return;
            }

            ui.label(if self.is_edited() {
                "State: modified"
            } else {
                "State: clean"
            });
            ui.separator();

            if selected_section == EditorSection::Diagnostics {
                let Some(session) = self.session.as_ref() else {
                    ui.label("This save did not mount, so nothing here can be read.");
                    return;
                };
                ScrollArea::vertical()
                    .id_salt("editor-section-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| panels::render_diagnostics(ui, session));
            } else if selected_section == EditorSection::Overview {
                let Some(session) = self.session.as_mut() else {
                    ui.label("This save did not mount, so nothing here can be edited.");
                    return;
                };
                let editor = &mut edit::Editor::new(&mut self.history, &mut self.failures);
                let texture = self.screenshot_texture.as_ref();
                let words = &self.words;
                ScrollArea::vertical()
                    .id_salt("editor-section-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        panels::render_overview(ui, session, texture, editor, words)
                    });
            } else if selected_section == EditorSection::Journal {
                let Some(session) = self.session.as_mut() else {
                    ui.label("This save did not mount, so nothing here can be read.");
                    return;
                };
                let editor = &mut edit::Editor::new(&mut self.history, &mut self.failures);
                let landing = self.landing.as_mut();
                let words = &self.words;
                ScrollArea::vertical()
                    .id_salt("editor-section-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        panels::render_journal(ui, session, editor, landing, words)
                    });
            } else if selected_section == EditorSection::Globals {
                let Some(session) = self.session.as_mut() else {
                    ui.label("This save did not mount, so nothing here can be read.");
                    return;
                };
                let editor = &mut edit::Editor::new(&mut self.history, &mut self.failures);
                let filter = &mut self.globals_filter;
                ScrollArea::vertical()
                    .id_salt("editor-section-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| panels::render_globals(ui, session, filter, editor));
            } else if selected_section == EditorSection::Inventory {
                let Some(session) = self.session.as_mut() else {
                    ui.label("This save did not mount, so nothing here can be read.");
                    return;
                };
                let filter = &mut self.inventory_filter;
                ScrollArea::vertical()
                    .id_salt("editor-section-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| panels::render_inventory(ui, session, filter));
            } else if selected_section == EditorSection::Party {
                let Some(session) = self.session.as_mut() else {
                    ui.label("This save did not mount, so nothing here can be read.");
                    return;
                };
                let editor = &mut edit::Editor::new(&mut self.history, &mut self.failures);
                let slot = &mut self.party_slot;
                let words = &self.words;
                ScrollArea::vertical()
                    .id_salt("editor-section-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        panels::render_party(ui, session, slot, editor, words)
                    });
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
                let history = &mut self.history;
                // The tree opens on the metadata sidecar, which is the
                // smallest file in the save and the one whose shape a user is
                // most likely to already recognise.
                let state = &mut self.raw;
                if state.showing.is_none() {
                    state.showing = Some(crate::session::DocumentId::metadata());
                }
                panels::render_raw(ui, session, state, history, self.landing.as_mut());
            }
        });

        // Closed here rather than in any panel, because a write can come from
        // whichever one is drawn and this is the only place that is past all
        // of them. A gesture stays open while the pointer is down or anything
        // holds focus, which is what keeps a drag and a typed word each to one
        // action.
        let busy = ctx.input(|input| input.pointer.any_down())
            || ctx.memory(|memory| memory.focused().is_some());
        if let Some(session) = self.session.as_mut() {
            self.history.end_frame(session, busy);
        }

        if let Some(session) = self.session.as_mut() {
            let going = search::render(ctx, session, &self.words, &mut self.search);
            if let Some(going) = going {
                self.go_to(going);
            }
        }
        self.render_review(ctx);
        self.render_unsaved_changes_dialog(ctx);
        self.render_browser(ctx);
        self.render_install_chooser(ctx);
        self.render_options(ctx);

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
                        dirty = self.is_edited(),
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

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

    /// An app holding a mounted save with one field edited.
    ///
    /// A real edit rather than a flag, because the unsaved prompt now asks the
    /// session and the session answers from its documents' change maps.
    fn app_with_an_edit() -> SaveEditorApp {
        let mut session = SaveSession::open(
            PathBuf::from(FIXTURES).join("000000 - QUICKSAVE"),
            GameVfs::new(),
        )
        .expect("the fixture mounts");
        session
            .document(&crate::session::DocumentId::Sidecar(
                "savenfo.res".to_owned(),
            ))
            .expect("a savenfo")
            .set("SAVEGAMENAME", "edited by a test".to_owned())
            .expect("the name is a field");
        assert!(session.is_edited(), "the edit did not stage");
        SaveEditorApp {
            session: Some(session),
            ..Default::default()
        }
    }

    /// Every slot in the corpus produces a label with something in it.
    ///
    /// A slot labelled with an empty string draws a zero-width button, so the
    /// row is visible, looks ordinary, and cannot be selected or opened. The
    /// committed corpus carries the case: the engine names a save by its role
    /// and leaves `SAVEGAMENAME` present and empty.
    ///
    /// Covers [`slot_label`] and not the row that calls it, so a browser going
    /// back to `display_name` passes this and shows the defect again.
    #[test]
    fn every_slot_has_a_label_that_can_be_clicked() {
        let slots = SaveSlot::discover(Path::new(FIXTURES)).expect("the fixture folder reads");
        assert!(!slots.is_empty(), "the fixture folder holds no saves");

        let unnamed = slots
            .iter()
            .filter(|slot| slot.display_name().trim().is_empty())
            .count();
        assert!(
            unnamed > 0,
            "no fixture carries an empty name, so this proves nothing about the fallback"
        );

        for slot in &slots {
            assert!(
                !slot_label(slot).trim().is_empty(),
                "{} draws a row nothing can click",
                slot.path.display()
            );
        }
    }

    /// An empty save name falls back to the folder's name half, which is
    /// where a role-named save gets `QUICKSAVE` from.
    #[test]
    fn an_empty_save_name_falls_back_to_the_folder_suffix() {
        let mut slots = SaveSlot::discover(Path::new(FIXTURES)).expect("the fixture folder reads");
        let slot = slots
            .iter_mut()
            .find(|slot| !slot.folder_suffix.is_empty())
            .expect("a fixture whose folder carries a name half");
        let suffix = slot.folder_suffix.clone();
        if let Some(nfo) = slot.nfo.as_mut() {
            nfo.save_name = String::new();
        }

        assert_eq!(slot_label(slot), suffix);
    }

    /// With nothing at all to go on, the folder is the label.
    #[test]
    fn a_slot_with_no_name_anywhere_falls_back_to_its_folder() {
        let mut slots = SaveSlot::discover(Path::new(FIXTURES)).expect("the fixture folder reads");
        let slot = slots.first_mut().expect("a fixture");
        slot.folder_suffix = String::new();
        if let Some(nfo) = slot.nfo.as_mut() {
            nfo.save_name = String::new();
        }

        let label = slot_label(slot);
        assert!(!label.trim().is_empty());
        assert_eq!(
            Some(label),
            slot.path.file_name().and_then(|name| name.to_str())
        );
    }

    /// Editing a file marks every section that edits it, and no others.
    ///
    /// The tab mark is the only thing that says a change was made on a panel
    /// the user has since left. It was wired for the overview alone, so an edit
    /// anywhere else left every tab clean and read as a save with nothing
    /// staged.
    #[test]
    fn every_section_that_edits_a_file_is_marked_when_it_changes() {
        use crate::session::DocumentId;

        let mut session = SaveSession::open(
            PathBuf::from(FIXTURES).join("000000 - QUICKSAVE"),
            GameVfs::new(),
        )
        .expect("the fixture mounts");
        let raw = panels::RawState::default();

        for section in EditorSection::ALL {
            assert!(
                !section_is_edited(section, &session, &raw),
                "{:?} is marked on a save nobody has edited",
                section
            );
        }

        // The party table, which three sections read and write through.
        session
            .document(&DocumentId::party_table())
            .expect("the party table opens")
            .set("PT_GOLD", 4321_u32)
            .expect("the address resolves");

        let marked: Vec<EditorSection> = EditorSection::ALL
            .into_iter()
            .filter(|section| section_is_edited(*section, &session, &raw))
            .collect();
        assert_eq!(
            marked,
            vec![
                EditorSection::Overview,
                EditorSection::Journal,
                EditorSection::Party
            ],
            "the party table's sections are not the ones marked"
        );
    }

    /// The tree is marked for the file it is showing, and not for another.
    #[test]
    fn the_tree_is_marked_only_for_the_file_it_has_open() {
        use crate::session::DocumentId;

        let mut session = SaveSession::open(
            PathBuf::from(FIXTURES).join("000000 - QUICKSAVE"),
            GameVfs::new(),
        )
        .expect("the fixture mounts");
        session
            .document(&DocumentId::party_table())
            .expect("the party table opens")
            .set("PT_GOLD", 4321_u32)
            .expect("the address resolves");

        let mut raw = panels::RawState::default();
        assert!(
            !section_is_edited(EditorSection::Raw, &session, &raw),
            "the tree is marked with no file open"
        );

        raw.showing = Some(DocumentId::metadata());
        assert!(
            !section_is_edited(EditorSection::Raw, &session, &raw),
            "the tree is marked for a file that has not been edited"
        );

        raw.showing = Some(DocumentId::party_table());
        assert!(section_is_edited(EditorSection::Raw, &session, &raw));
    }

    fn sample_browser() -> SaveBrowser {
        let root = PathBuf::from(FIXTURES);
        let slots = SaveSlot::discover(&root).expect("the fixture folder reads");
        assert!(!slots.is_empty(), "the fixture folder holds no saves");
        SaveBrowser {
            spend: crate::backup::sizes_under(&root),
            root,
            slots,
            selected: 0,
        }
    }

    /// A folder that is itself a save opens, and does not put up a list.
    #[test]
    fn a_save_folder_opens_rather_than_listing() {
        let mut app = SaveEditorApp::default();
        let folder = PathBuf::from(FIXTURES).join("000000 - QUICKSAVE");

        app.open_folder(&folder);

        assert!(app.browser.is_none(), "a save was listed instead of opened");
        assert_eq!(
            app.session
                .as_ref()
                .map(|session| session.save().folder().to_path_buf()),
            Some(folder)
        );
        assert!(app.last_error.is_none(), "{:?}", app.last_error);
    }

    /// A folder of saves lists them, and opening one of the rows opens it.
    ///
    /// Which one is not asserted by name: the fixture set can grow, and what
    /// is under test is that the row the browser points at is the save that
    /// ends up mounted.
    #[test]
    fn a_folder_of_saves_lists_them_and_a_row_opens() {
        let mut app = SaveEditorApp::default();

        app.open_folder(Path::new(FIXTURES));

        let browser = app.browser.as_ref().expect("the fixtures were not listed");
        assert!(browser.slots.len() > 1, "one row is not a list");
        assert!(app.session.is_none(), "a container mounted as a save");

        let chosen = browser.slots[browser.selected].path.clone();
        app.open_path(&chosen).expect("the listed save mounts");
        assert_eq!(
            app.session
                .as_ref()
                .map(|session| session.save().folder().to_path_buf()),
            Some(chosen)
        );
    }

    /// A folder that is neither says so, and says what failed to open too.
    #[test]
    fn a_folder_that_is_no_save_reports_both_failures() {
        let empty = tempfile::TempDir::new().expect("tempdir");
        let mut app = SaveEditorApp::default();

        app.open_folder(empty.path());

        assert!(app.browser.is_none());
        assert!(app.session.is_none());
        let reported = app.last_error.expect("nothing was reported");
        assert!(
            reported.contains("looks like a save"),
            "the empty folder was not named: {reported}"
        );
    }

    /// A failed open leaves the save that was already loaded alone.
    #[test]
    fn a_failed_open_does_not_close_what_is_open() {
        let mut app = SaveEditorApp::default();
        let folder = PathBuf::from(FIXTURES).join("000000 - QUICKSAVE");
        app.open_folder(&folder);

        let nowhere = PathBuf::from(FIXTURES).join("no such save");
        app.open_path(&nowhere)
            .expect_err("a folder that is not there mounted");

        assert_eq!(
            app.session
                .as_ref()
                .map(|session| session.save().folder().to_path_buf()),
            Some(folder),
            "a failed open closed the save that was already loaded"
        );
    }

    /// The save that was opened is the one the next session is offered.
    ///
    /// Recorded on open rather than on close, because a session that is killed
    /// or crashes never reaches a close and is exactly the one somebody wants
    /// back.
    #[test]
    fn the_save_that_was_opened_is_the_one_remembered() {
        let mut app = SaveEditorApp::default();
        assert_eq!(app.config.last_save, None, "nothing has been opened yet");

        let folder = PathBuf::from(FIXTURES).join("000000 - QUICKSAVE");
        app.open_folder(&folder);
        assert_eq!(app.config.last_save.as_ref(), Some(&folder));

        let second = PathBuf::from(FIXTURES).join("000001 - AUTOSAVE");
        app.open_folder(&second);
        assert_eq!(
            app.config.last_save.as_ref(),
            Some(&second),
            "the remembered save is the first one opened rather than the last"
        );
    }

    /// A program built for a test writes nothing to the machine running it.
    ///
    /// This is not hypothetical: before the path was held rather than looked
    /// up, running the suite replaced the configuration of whoever ran it.
    #[test]
    fn a_test_program_does_not_write_anybody_s_configuration() {
        // Read first, so what follows checks that nothing changed rather than
        // that nothing exists: a developer with a configuration of their own
        // must still have it after running the suite. Asserting only that
        // `persist` succeeded would pass while it wrote to the real path.
        let real = crate::config::file();
        let before = real.as_ref().map(|path| std::fs::read(path).ok());

        let mut app = SaveEditorApp::default();
        assert_eq!(app.config_path, None, "a default program has a config path");

        app.open_folder(&PathBuf::from(FIXTURES).join("000000 - QUICKSAVE"));

        assert!(
            app.config.last_save.is_some(),
            "nothing was recorded at all"
        );
        assert!(
            app.persist().is_ok(),
            "a program with nowhere to write reported a failure"
        );

        let after = real.as_ref().map(|path| std::fs::read(path).ok());
        assert_eq!(
            before, after,
            "running the suite changed the real configuration file"
        );
    }

    /// With somewhere to write, what is remembered reaches the file.
    #[test]
    fn a_program_with_a_path_writes_what_it_remembers() {
        let temp = tempfile::TempDir::new().expect("tempdir");
        let path = temp.path().join("config.json");
        let mut app = SaveEditorApp {
            config_path: Some(path.clone()),
            ..Default::default()
        };

        let folder = PathBuf::from(FIXTURES).join("000000 - QUICKSAVE");
        app.open_folder(&folder);

        let written: crate::config::Config =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("the file is there"))
                .expect("it parses");
        assert_eq!(written.last_save.as_ref(), Some(&folder));
    }

    /// A folder that failed to open is not what gets offered back, since the
    /// only thing that button could then do is fail again.
    #[test]
    fn a_save_that_would_not_open_is_not_remembered() {
        let mut app = SaveEditorApp::default();
        let folder = PathBuf::from(FIXTURES).join("000000 - QUICKSAVE");
        app.open_folder(&folder);

        app.open_path(&PathBuf::from(FIXTURES).join("no such save"))
            .expect_err("a folder that is not there mounted");

        assert_eq!(
            app.config.last_save.as_ref(),
            Some(&folder),
            "a failed open overwrote what was remembered"
        );
    }

    /// Opening a second save drops the first one's per-save view state, which
    /// names resources the second save need not have.
    #[test]
    fn opening_another_save_forgets_where_the_last_one_was() {
        let mut app = SaveEditorApp::default();
        app.open_folder(&PathBuf::from(FIXTURES).join("000000 - QUICKSAVE"));

        app.party_slot = 5;
        app.raw.showing = Some(crate::session::DocumentId::Sidecar(
            "PARTYTABLE.res".to_owned(),
        ));

        app.open_folder(&PathBuf::from(FIXTURES).join("000001 - AUTOSAVE"));

        assert_eq!(app.party_slot, 0, "a companion slot survived the open");
        assert!(
            app.raw.showing.is_none(),
            "the raw panel still points into the previous save"
        );
    }

    #[test]
    fn request_reload_sets_pending_action_when_dirty() {
        let mut app = app_with_an_edit();

        assert!(app.defer(PendingUnsavedAction::Reload));

        assert_eq!(
            app.pending_unsaved_action,
            Some(PendingUnsavedAction::Reload)
        );
    }

    #[test]
    fn request_load_save_sets_pending_action_when_dirty() {
        let mut app = app_with_an_edit();

        assert!(app.defer(PendingUnsavedAction::LoadSave));

        assert_eq!(
            app.pending_unsaved_action,
            Some(PendingUnsavedAction::LoadSave)
        );
    }

    #[test]
    fn request_reload_without_opened_save_is_noop() {
        let mut app = SaveEditorApp::default();

        assert!(
            !app.defer(PendingUnsavedAction::Reload),
            "a save with nothing staged asked the user anyway"
        );

        assert_eq!(app.status, DEFAULT_STATUS);
        assert!(!app.is_edited());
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
    fn toolbar_actions_are_ignored_while_the_browser_is_up() {
        let mut app = SaveEditorApp {
            status: "unchanged".into(),
            browser: Some(sample_browser()),
            ..Default::default()
        };

        app.handle_toolbar_action(ToolbarAction::Reload);

        assert_eq!(app.status, "unchanged");
        assert!(app.pending_unsaved_action.is_none());
        assert!(app.browser.is_some());
    }
}
