//! Editor panel composition.

mod globals;
mod inventory;
mod journal;
mod list_controls;
mod overview;
mod party;
mod party_table;
mod raw;
mod screenshot;
mod validation;
mod world;

use egui::{TextureHandle, Ui};
use rakata_save::{SaveEditorModel, SaveValidationReport};

use crate::session::SaveSession;
use std::time::{Duration, Instant};

/// Editor section selected by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EditorSection {
    /// What save this is, and what about it can be edited.
    Overview,
    /// Quests, which the file keeps on the party table.
    Journal,
    /// Global variable tables.
    Globals,
    /// Party table.
    PartyTable,
    /// The crew: who is recruited, who travels, and what they are.
    Party,
    /// Inventory list.
    Inventory,
    /// Every visited module and what stands in it.
    World,
    /// The tree, as the file holds it.
    Raw,
    /// Validation diagnostics.
    Validation,
}

impl EditorSection {
    /// Ordered list of sections shown in the top tab strip.
    pub(super) const ALL: [Self; 9] = [
        Self::Overview,
        Self::Journal,
        Self::Globals,
        Self::PartyTable,
        Self::Party,
        Self::Inventory,
        Self::World,
        Self::Raw,
        Self::Validation,
    ];

    /// Human-readable section label.
    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Journal => "Journal",
            Self::Globals => "Globals",
            Self::PartyTable => "Party Table",
            Self::Party => "Party",
            Self::Inventory => "Inventory",
            Self::World => "World",
            Self::Raw => "Raw",
            Self::Validation => "Validation",
        }
    }
}

/// Render the selected editor section.
pub(super) fn render_section(
    ui: &mut Ui,
    section: EditorSection,
    model: &mut SaveEditorModel,
) -> bool {
    let started = Instant::now();

    ui.heading(section.label());
    let changed = match section {
        EditorSection::PartyTable => party_table::render(ui, model),
        // Both are handled by app-level orchestration, because they read
        // through the session rather than through the flat projection this
        // takes: `Overview` via `render_overview` and `Validation` via
        // `render_validation_section`.
        EditorSection::Overview
        | EditorSection::Journal
        | EditorSection::Globals
        | EditorSection::Inventory
        | EditorSection::Party
        | EditorSection::Raw
        | EditorSection::World
        | EditorSection::Validation => false,
    };

    {
        let elapsed = started.elapsed();
        let interacting = ui.input(|input| {
            input.pointer.any_down()
                || input.raw_scroll_delta != egui::Vec2::ZERO
                || input.smooth_scroll_delta != egui::Vec2::ZERO
        });
        let threshold_ms = if cfg!(debug_assertions) { 40 } else { 20 };
        if interacting && elapsed >= Duration::from_millis(threshold_ms) {
            tracing::debug!(
                section = section.label(),
                elapsed_ms = elapsed.as_secs_f64() * 1000.0,
                "slow panel render"
            );
        }
    }

    changed
}

/// Render the overview, which reads and writes through the session.
pub(super) fn render_overview(
    ui: &mut Ui,
    session: &mut SaveSession,
    texture: Option<&TextureHandle>,
) {
    ui.heading(EditorSection::Overview.label());
    overview::render(ui, session, texture);
}

/// Render the journal, which reads and writes through the session.
pub(super) fn render_journal(ui: &mut Ui, session: &mut SaveSession) {
    ui.heading(EditorSection::Journal.label());
    journal::render(ui, session);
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
pub(super) fn render_globals(ui: &mut Ui, session: &mut SaveSession, filter: &mut String) {
    ui.heading(EditorSection::Globals.label());
    globals::render(ui, session, filter);
}

/// Render the inventory, which reads and writes through the session.
pub(super) fn render_inventory(
    ui: &mut Ui,
    session: &mut SaveSession,
    names: &mut crate::app::decorate::Names,
    filter: &mut String,
) {
    ui.heading(EditorSection::Inventory.label());
    inventory::render(ui, session, names, filter);
}

/// Render the raw tree, which reads and writes through the session.
pub(super) fn render_raw(ui: &mut Ui, session: &mut SaveSession, state: &mut raw::RawState) {
    ui.heading(EditorSection::Raw.label());
    raw::render_panel(ui, session, state);
}

pub(crate) use raw::RawState;

/// Render the party, which reads and writes through the session.
pub(super) fn render_party(ui: &mut Ui, session: &mut SaveSession, selected: &mut usize) {
    ui.heading(EditorSection::Party.label());
    party::render(ui, session, selected);
}

/// Render the world, which reads through the session.
pub(super) fn render_world(ui: &mut Ui, session: &mut SaveSession, state: &mut world::WorldState) {
    ui.heading(EditorSection::World.label());
    world::render(ui, session, state);
}

pub(crate) use world::WorldState;

/// Render validation controls and diagnostics panel.
pub(super) fn render_validation_section(
    ui: &mut Ui,
    report: Option<&SaveValidationReport>,
    validate_before_save: &mut bool,
) -> bool {
    validation::render(ui, report, validate_before_save)
}
