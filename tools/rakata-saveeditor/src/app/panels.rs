//! Editor panel composition.

mod diagnostics;
mod globals;
mod inventory;
mod journal;
mod overview;
mod party;
mod raw;
mod screenshot;
mod world;

use egui::{TextureHandle, Ui};

use crate::session::SaveSession;

/// Editor section selected by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EditorSection {
    /// What save this is, and what about it can be edited.
    Overview,
    /// Quests, which the file keeps on the party table.
    Journal,
    /// Global variable tables.
    Globals,
    /// The crew: who is recruited, who travels, and what they are.
    Party,
    /// Inventory list.
    Inventory,
    /// Every visited module and what stands in it.
    World,
    /// The tree, as the file holds it.
    Raw,
    /// What is wrong with this save, structural and by rule.
    Diagnostics,
}

impl EditorSection {
    /// Ordered list of sections shown in the top tab strip.
    pub(super) const ALL: [Self; 8] = [
        Self::Overview,
        Self::Journal,
        Self::Globals,
        Self::Party,
        Self::Inventory,
        Self::World,
        Self::Raw,
        Self::Diagnostics,
    ];

    /// Human-readable section label.
    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Journal => "Journal",
            Self::Globals => "Globals",
            Self::Party => "Party",
            Self::Inventory => "Inventory",
            Self::World => "World",
            Self::Raw => "Raw",
            Self::Diagnostics => "Diagnostics",
        }
    }
}

/// Render the overview, which reads and writes through the session.
pub(super) fn render_overview(
    ui: &mut Ui,
    session: &mut SaveSession,
    texture: Option<&TextureHandle>,
    editor: &mut crate::app::edit::Editor,
    words: &crate::app::wording::Words,
) {
    ui.heading(EditorSection::Overview.label());
    overview::render(ui, session, texture, editor, words);
}

/// Render the journal, which reads and writes through the session.
pub(super) fn render_journal(
    ui: &mut Ui,
    session: &mut SaveSession,
    editor: &mut crate::app::edit::Editor,
    landing: Option<&mut crate::app::search::Landing>,
    words: &crate::app::wording::Words,
) {
    ui.heading(EditorSection::Journal.label());
    journal::render(ui, session, editor, landing, words);
}

/// The globals a change to one packed block actually moved.
///
/// Re-exported for the review pane, which is where the decode is read.
pub(super) fn describe_globals_change(
    document: &rakata_formats::GffDocument,
    label: &str,
    before: Option<&rakata_formats::GffValue>,
) -> Option<Vec<String>> {
    globals::describe_block_change(document, label, before)
}

/// Render the globals, which read and write through the session.
pub(super) fn render_globals(
    ui: &mut Ui,
    session: &mut SaveSession,
    filter: &mut String,
    editor: &mut crate::app::edit::Editor,
) {
    ui.heading(EditorSection::Globals.label());
    globals::render(ui, session, filter, editor);
}

/// Render the inventory, which reads and writes through the session.
pub(super) fn render_inventory(ui: &mut Ui, session: &mut SaveSession, filter: &mut String) {
    ui.heading(EditorSection::Inventory.label());
    inventory::render(ui, session, filter);
}

/// Render the raw tree, which reads and writes through the session.
pub(super) fn render_raw(
    ui: &mut Ui,
    session: &mut SaveSession,
    state: &mut raw::RawState,
    history: &mut crate::app::history::History,
    landing: Option<&mut crate::app::search::Landing>,
) {
    ui.heading(EditorSection::Raw.label());
    raw::render_panel(ui, session, state, history, landing);
}

pub(crate) use raw::RawState;

/// Render the party, which reads and writes through the session.
pub(super) fn render_party(
    ui: &mut Ui,
    session: &mut SaveSession,
    selected: &mut usize,
    editor: &mut crate::app::edit::Editor,
    words: &crate::app::wording::Words,
) {
    ui.heading(EditorSection::Party.label());
    party::render(ui, session, selected, editor, words);
}

/// Render the world, which reads through the session.
pub(super) fn render_world(ui: &mut Ui, session: &mut SaveSession, state: &mut world::WorldState) {
    ui.heading(EditorSection::World.label());
    world::render(ui, session, state);
}

pub(crate) use world::WorldState;

/// Render the diagnostics, which read through the session.
pub(super) fn render_diagnostics(ui: &mut Ui, session: &SaveSession) {
    ui.heading(EditorSection::Diagnostics.label());
    diagnostics::render(ui, session);
}
