//! Toolbar rendering helpers.

use egui::Ui;

/// User action emitted by the toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ToolbarAction {
    /// Load a split-save directory.
    LoadSave,
    /// Reload current save state from disk.
    Reload,
    /// Persist current model changes.
    Save,
}

/// Render the toolbar and return the selected action, if any.
pub(super) fn render_toolbar(
    ui: &mut Ui,
    can_reload: bool,
    can_save: bool,
) -> Option<ToolbarAction> {
    let mut action = None;

    ui.horizontal(|ui| {
        if ui.button("Load Save").clicked() {
            action = Some(ToolbarAction::LoadSave);
        }

        if ui
            .add_enabled(can_reload, egui::Button::new("Reload"))
            .clicked()
        {
            action = Some(ToolbarAction::Reload);
        }

        if ui
            .add_enabled(can_save, egui::Button::new("Save"))
            .clicked()
        {
            action = Some(ToolbarAction::Save);
        }
    });

    action
}
