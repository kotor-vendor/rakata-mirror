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
    /// Take back the last action.
    Undo,
    /// Put back the last undone action.
    Redo,
    /// Open the find surface.
    Find,
    /// Open the settings window.
    Options,
}

/// Render the toolbar and return the selected action, if any.
///
/// `undo` and `redo` are what each would take back, and their absence is what
/// disables the button. The text is the tooltip rather than the label: it names
/// the file the action happened in, which is the thing a user cannot otherwise
/// tell once an edit in one document is undone from a view of another.
pub(super) fn render_toolbar(
    ui: &mut Ui,
    can_reload: bool,
    can_save: bool,
    undo: Option<String>,
    redo: Option<String>,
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
            .add_enabled(can_reload, egui::Button::new("Find"))
            .on_hover_text("Search this save (ctrl-F)")
            .clicked()
        {
            action = Some(ToolbarAction::Find);
        }

        if ui
            .add_enabled(can_save, egui::Button::new("Save"))
            .clicked()
        {
            action = Some(ToolbarAction::Save);
        }

        ui.separator();
        let stepped = |ui: &mut Ui, label: &str, what: Option<String>| -> bool {
            let button = ui.add_enabled(what.is_some(), egui::Button::new(label));
            match what {
                Some(what) => button.on_hover_text(what).clicked(),
                None => button.clicked(),
            }
        };
        if stepped(ui, "Undo", undo) {
            action = Some(ToolbarAction::Undo);
        }
        if stepped(ui, "Redo", redo) {
            action = Some(ToolbarAction::Redo);
        }

        ui.separator();
        if ui.button("Options").clicked() {
            action = Some(ToolbarAction::Options);
        }
    });

    action
}
