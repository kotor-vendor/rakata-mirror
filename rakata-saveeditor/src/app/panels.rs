//! Editor panel composition.

mod characters;
mod doors;
mod globals;
mod inventory;
mod list_controls;
mod party_table;
mod save_info;
mod screenshot;
mod validation;

use egui::{TextureHandle, Ui};
use rakata_save::{SaveEditorModel, SaveValidationReport};
#[cfg(feature = "tracing")]
use std::time::{Duration, Instant};

/// Editor section selected by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EditorSection {
    /// Save metadata (`savenfo`).
    SaveInfo,
    /// Global variable tables.
    Globals,
    /// Party table.
    PartyTable,
    /// Character summaries.
    Characters,
    /// Inventory list.
    Inventory,
    /// Door states.
    Doors,
    /// Validation diagnostics.
    Validation,
}

impl EditorSection {
    /// Ordered list of sections shown in the top tab strip.
    pub(super) const ALL: [Self; 7] = [
        Self::SaveInfo,
        Self::Globals,
        Self::PartyTable,
        Self::Characters,
        Self::Inventory,
        Self::Doors,
        Self::Validation,
    ];

    /// Human-readable section label.
    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::SaveInfo => "Save Info",
            Self::Globals => "Globals",
            Self::PartyTable => "Party Table",
            Self::Characters => "Characters",
            Self::Inventory => "Inventory",
            Self::Doors => "Doors",
            Self::Validation => "Validation",
        }
    }
}

/// Render the selected editor section.
pub(super) fn render_section(
    ui: &mut Ui,
    section: EditorSection,
    model: &mut SaveEditorModel,
    texture: Option<&TextureHandle>,
) -> bool {
    #[cfg(feature = "tracing")]
    let started = Instant::now();

    ui.heading(section.label());
    let changed = match section {
        EditorSection::SaveInfo => save_info::render(ui, model, texture),
        EditorSection::Globals => globals::render(ui, model),
        EditorSection::PartyTable => party_table::render(ui, model),
        EditorSection::Characters => characters::render(ui, model),
        EditorSection::Inventory => inventory::render(ui, model),
        EditorSection::Doors => doors::render(ui, model),
        // Handled by app-level orchestration via `render_validation_section`.
        EditorSection::Validation => false,
    };

    #[cfg(feature = "tracing")]
    {
        let elapsed = started.elapsed();
        let interacting = ui.input(|input| {
            input.pointer.any_down()
                || input.raw_scroll_delta != egui::Vec2::ZERO
                || input.smooth_scroll_delta != egui::Vec2::ZERO
        });
        let threshold_ms = if cfg!(debug_assertions) { 40 } else { 20 };
        if interacting && elapsed >= Duration::from_millis(threshold_ms) {
            crate::trace_debug!(
                section = section.label(),
                elapsed_ms = elapsed.as_secs_f64() * 1000.0,
                "slow panel render"
            );
        }
    }

    changed
}

/// Render validation controls and diagnostics panel.
pub(super) fn render_validation_section(
    ui: &mut Ui,
    report: Option<&SaveValidationReport>,
    validate_before_save: &mut bool,
) -> bool {
    validation::render(ui, report, validate_before_save)
}
