//! What this tool installed here, and taking one of them back.
//!
//! # Only what this tool did
//!
//! The record is a receipt, never a description of the installation. A build
//! interleaves loose mods, patcher mods and files somebody copied in by hand,
//! and only the first kind is here. So this window says what it is at the top,
//! because a list that reads like the whole build will be trusted as one.
//!
//! # Decided before it is done
//!
//! An undo is planned and shown before anything is put back, the same way an
//! install is. What it restores is whatever the destination held when this tool
//! wrote over it, which may be the shipped file, a patcher's work, or an earlier
//! mod's, and the window says that rather than promising a clean install.
//!
//! # Rows that will not be touched are still shown
//!
//! A destination somebody else has written since is declined rather than
//! restored, and saying so is the point: it tells somebody their file survived
//! an uninstall on purpose, instead of leaving them to notice it did not change.

use eframe::egui;
use egui::{Context, RichText};

use rakata_patcher::{undo, undo_plan, Applied, Record, Standing, Undo};
use rakata_ui::widgets::{DIRTY, NOTE, WRONG};

/// What the history window decided.
pub enum Asked {
    /// Take this application back.
    Undo(Applied),
}

/// Draws the installs this tool made here, if the window is up.
///
/// Answers what was asked for, and whether the window is still open.
pub fn render(ctx: &Context, record: Option<&Record>, open: &mut bool) -> Option<Asked> {
    if !*open {
        return None;
    }
    let mut showing = *open;
    let mut asked = None;

    egui::Window::new("What this tool installed here")
        .open(&mut showing)
        .resizable(true)
        .default_size([760.0, 520.0])
        .show(ctx, |ui| {
            ui.colored_label(
                NOTE,
                "Only mods installed with this tool. Anything a patcher wrote, or \
                 anybody copied in by hand, is not here and cannot be.",
            );
            ui.separator();

            let Some(record) = record else {
                ui.weak("Nothing has been installed into this game with this tool.");
                return;
            };
            if record.applied().is_empty() {
                ui.weak("Nothing has been installed into this game with this tool.");
                return;
            }

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // Newest first, since taking one back is a thing somebody
                    // does to what they just did.
                    for applied in record.applied().iter().rev() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(&applied.label).strong());
                            ui.weak(&applied.at);
                            ui.weak(format!("{} files", applied.wrote.len()));
                            if ui.button("take it back").clicked() {
                                asked = Some(Asked::Undo(applied.clone()));
                            }
                        });
                    }
                });
        });
    *open = showing;
    asked
}

/// What taking an application back would do, before it is done.
pub struct Proposed {
    /// The application in question.
    pub applied: Applied,
    /// What would happen to each destination it wrote.
    pub steps: Vec<Undo>,
}

impl Proposed {
    /// Works out what taking `applied` back would do.
    pub fn of(record: &Record, applied: &Applied) -> Self {
        Self {
            applied: applied.clone(),
            steps: undo_plan(record, applied),
        }
    }

    /// How many destinations would be left alone.
    fn declined(&self) -> usize {
        self.steps.iter().filter(|step| !step.touches()).count()
    }
}

/// Draws the confirmation, answering whether it was accepted, refused, or
/// neither yet.
pub fn confirm(ctx: &Context, proposed: &Proposed) -> Option<bool> {
    let mut answer = None;
    egui::Window::new(format!("Take back {}", proposed.applied.label))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .resizable(true)
        .default_width(720.0)
        .collapsible(false)
        .show(ctx, |ui| {
            ui.label(
                "What goes back is whatever each file held when this tool wrote over it. \
                 That may be the shipped file, a patcher's work, or an earlier mod's.",
            );
            let declined = proposed.declined();
            if declined > 0 {
                ui.colored_label(
                    NOTE,
                    format!(
                        "{declined} of these will be left alone, because what is there now \
                         is not what this install left."
                    ),
                );
            }
            ui.separator();

            egui::ScrollArea::vertical()
                .max_height(320.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for step in &proposed.steps {
                        ui.horizontal_wrapped(|ui| {
                            let name = step
                                .destination()
                                .file_name()
                                .and_then(|name| name.to_str())
                                .unwrap_or_default();
                            ui.monospace(name);
                            match step {
                                Undo::Restore { .. } => {
                                    ui.colored_label(DIRTY, "put back what was there");
                                }
                                Undo::Remove { .. } => {
                                    ui.colored_label(DIRTY, "remove, since it replaced nothing");
                                }
                                Undo::Decline { found, .. } => {
                                    ui.colored_label(WRONG, declined_because(*found));
                                }
                            }
                        });
                    }
                });

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    answer = Some(false);
                }
                let any = proposed.steps.iter().any(rakata_patcher::Undo::touches);
                if ui
                    .add_enabled(any, egui::Button::new("Take it back"))
                    .clicked()
                {
                    answer = Some(true);
                }
            });
        });
    answer
}

/// Why a destination is being left alone, in words rather than a variant name.
fn declined_because(found: Standing) -> &'static str {
    match found {
        // Two different problems, and a user reading this needs to know which:
        // one means somebody else's work is in the way, the other means what
        // this kept to put back is not what it kept.
        Standing::Changed => "left alone, since something else has written this since",
        Standing::KeptCopyChanged => {
            "left alone, since the copy kept to put back is not the one kept"
        }
        Standing::Unreadable => "left alone, since it could not be read",
        Standing::Gone => "already gone, and nothing was kept for it",
        Standing::AsWritten => "left alone",
    }
}

/// Carries out an undo, answering what it did in words.
pub fn carry_out(proposed: &Proposed) -> String {
    let asked = proposed.steps.len();
    match undo(proposed.steps.clone()) {
        Ok(done) => {
            let touched = done.iter().filter(|step| step.touches()).count();
            format!(
                "Took back {}: {touched} of {asked} files put back, the rest left alone.",
                proposed.applied.label
            )
        }
        Err(error) => format!("Taking back {} stopped: {error}", proposed.applied.label),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every reason a destination is left alone says something different.
    ///
    /// Two of them are genuinely different problems: somebody else's work in
    /// the way, and a kept copy that is no longer what was kept. A user reading
    /// one sentence for both would not know which they had.
    #[test]
    fn each_reason_for_leaving_a_file_alone_reads_differently() {
        let all = [
            Standing::Changed,
            Standing::KeptCopyChanged,
            Standing::Unreadable,
            Standing::Gone,
        ];
        let said: Vec<&str> = all.iter().map(|found| declined_because(*found)).collect();

        for (at, one) in said.iter().enumerate() {
            assert!(!one.is_empty(), "{:?} says nothing", all[at]);
            assert!(
                !said[at + 1..].contains(one),
                "{:?} reads the same as another reason: {one}",
                all[at]
            );
        }
    }
}
