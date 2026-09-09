//! The choices that outlive a run, in one window.
//!
//! # There is no apply button
//!
//! A control here writes into the [`Config`] as it is used, and the caller
//! stores the file when [`Outcome::changed`] says to. So this window holds no
//! state of its own, and closing it keeps whatever was set.
//!
//! The installation row reaches the same chooser the header line does.

use egui::Ui;

use crate::backup::DEFAULT_KEEP_PER_SLOT;
use crate::config::Config;

/// What the window wants the application to do about it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Outcome {
    /// A setting was edited, so the file should be written.
    pub changed: bool,
    /// The installation chooser was asked for.
    pub choose_install: bool,
}

/// Draws the options window while `open`.
///
/// Edits `config` in place. Persisting it and opening the chooser are the
/// caller's, and [`Outcome`] is what asks for them.
pub(super) fn render(ctx: &egui::Context, open: &mut bool, config: &mut Config) -> Outcome {
    let mut outcome = Outcome::default();
    if !*open {
        return outcome;
    }

    let mut showing = *open;
    egui::Window::new("Options")
        .open(&mut showing)
        .resizable(true)
        .default_width(560.0)
        .collapsible(false)
        .show(ctx, |ui| {
            installation(ui, config, &mut outcome);
            ui.separator();
            retention(ui, config, &mut outcome);
            ui.separator();
            where_this_lives(ui);
        });
    *open = showing;
    outcome
}

/// Which installation game data resolves against.
fn installation(ui: &mut Ui, config: &Config, outcome: &mut Outcome) {
    ui.heading("Installation");
    ui.label(
        "Where the names come from. A save opens and edits without one; what is \
         missing is the text layered over the identifiers it carries.",
    );
    ui.horizontal(|ui| {
        match config.install.as_ref() {
            Some(root) => {
                ui.monospace(root.display().to_string());
            }
            None => {
                ui.weak("none, so names will not resolve");
            }
        }
        if ui.button("Change...").clicked() {
            outcome.choose_install = true;
        }
    });
}

/// How many copies of a slot to keep.
fn retention(ui: &mut Ui, config: &mut Config, outcome: &mut Outcome) {
    ui.heading("Backups");
    ui.label(
        "A copy of the whole save is taken before anything is written to it, as a \
         zip beside the slot. The oldest are deleted once there are more than this.",
    );

    let mut keep = config.backups_per_slot();
    let before = keep;
    ui.horizontal(|ui| {
        // A floor and no ceiling. `DragValue` clamps whatever it is handed on
        // the frame it draws and reports the clamp as a change, and this window
        // persists on change, so a bound edits a config file just by being
        // looked at. The floor never fires: the value arrives through the
        // accessor, which has already applied it.
        ui.add(egui::DragValue::new(&mut keep).range(1..=usize::MAX));
        ui.label("per slot");
        if config.backups_per_slot.is_none() {
            ui.weak(format!("(the default, {DEFAULT_KEEP_PER_SLOT})"));
        }
    });
    ui.weak("What each slot is spending on these is in the save browser.");

    if keep != before {
        config.backups_per_slot = Some(keep);
        outcome.changed = true;
    }
}

/// Where the file behind this window is, so it can be read or deleted.
fn where_this_lives(ui: &mut Ui) {
    match crate::config::file() {
        Some(path) => {
            ui.horizontal(|ui| {
                ui.weak("These are kept in");
                ui.monospace(path.display().to_string());
            });
        }
        None => {
            ui.weak("There is nowhere to keep these, so they last until the editor closes.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::app::testing::draw_ctx;

    /// Opening the window over a config nobody has touched changes nothing.
    ///
    /// The caller persists whenever [`Outcome::changed`] is set, so a control
    /// that reports a change merely by drawing rewrites the file every time
    /// this window opens, with nothing on screen to say so.
    #[test]
    fn drawing_the_window_over_defaults_edits_nothing() {
        let mut config = Config::default();
        let before = config.clone();
        let mut open = true;

        let outcome = draw_ctx(|ctx| render(ctx, &mut open, &mut config));

        assert!(!outcome.changed, "drawing the window invented a change");
        assert_eq!(config, before, "drawing the window edited the settings");
    }

    /// And over a hand-edited number far outside what the control offers.
    #[test]
    fn a_hand_edited_number_survives_being_looked_at() {
        let mut config = Config {
            backups_per_slot: Some(5000),
            ..Config::default()
        };
        let mut open = true;

        let outcome = draw_ctx(|ctx| render(ctx, &mut open, &mut config));

        assert!(!outcome.changed);
        assert_eq!(
            config.backups_per_slot,
            Some(5000),
            "opening the options window rewrote a setting nobody touched"
        );
    }

    /// And over a stored zero, which is honoured as one everywhere and so is
    /// not a value the window has anything to correct.
    #[test]
    fn a_stored_zero_is_left_where_it_is() {
        let mut config = Config {
            backups_per_slot: Some(0),
            ..Config::default()
        };
        let mut open = true;

        let outcome = draw_ctx(|ctx| render(ctx, &mut open, &mut config));

        assert!(!outcome.changed);
        assert_eq!(config.backups_per_slot, Some(0));
        assert_eq!(
            config.backups_per_slot(),
            1,
            "a zero was honoured as a zero"
        );
    }
}
