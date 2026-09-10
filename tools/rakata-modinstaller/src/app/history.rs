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
//! # A row says which directory, not just which file
//!
//! Most of what a mod installs goes to the override, and the few files that do
//! not are the ones somebody needs to know about: a talk table goes to the game
//! folder and a movie to `movies`. Shown by file name alone, those are
//! indistinguishable from override content, and an override holding a
//! `dialog.tlk` reads the same as a game folder holding one.
//!
//! # Rows that will not be touched are still shown
//!
//! A destination somebody else has written since is declined rather than
//! restored, and saying so is the point: it tells somebody their file survived
//! an uninstall on purpose, instead of leaving them to notice it did not change.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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
                            ui.weak(where_it_went(&record.install, applied));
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

/// How many files went where, in the directories' own names.
///
/// Counted per directory rather than listed, since a texture pack is hundreds
/// of files in one place and the interesting part is that one of them was not.
fn where_it_went(install: &Path, applied: &Applied) -> String {
    let mut by_directory: BTreeMap<String, usize> = BTreeMap::new();
    for wrote in &applied.wrote {
        let directory = wrote
            .destination
            .parent()
            .map(|parent| match parent.strip_prefix(install) {
                // The install root itself, where a talk table goes.
                Ok(under) if under.as_os_str().is_empty() => "the game folder".to_owned(),
                Ok(under) => under.display().to_string(),
                // Somewhere else entirely, which a record written against a
                // different install would give.
                Err(_) => parent.display().to_string(),
            })
            .unwrap_or_else(|| "somewhere unnamed".to_owned());
        *by_directory.entry(directory).or_default() += 1;
    }
    by_directory
        .into_iter()
        .map(|(directory, count)| format!("{count} in {directory}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// What taking an application back would do, before it is done.
pub struct Proposed {
    /// The application in question.
    pub applied: Applied,
    /// What would happen to each destination it wrote.
    pub steps: Vec<Undo>,
    /// The install these went into, for naming a destination against it.
    install: PathBuf,
}

impl Proposed {
    /// Works out what taking `applied` back would do.
    pub fn of(record: &Record, applied: &Applied) -> Self {
        Self {
            applied: applied.clone(),
            steps: undo_plan(record, applied),
            install: record.install.clone(),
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
                            ui.monospace(named_against(&proposed.install, step.destination()));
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

/// A destination as a path under the install, so the directory is on the row.
fn named_against(install: &Path, destination: &Path) -> String {
    destination
        .strip_prefix(install)
        .unwrap_or(destination)
        .display()
        .to_string()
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

    /// One install that wrote to three directories says so, and names them.
    ///
    /// A talk table goes to the game folder and a movie to `movies`. Shown by
    /// file name alone, those read as override content.
    #[test]
    fn a_row_names_every_directory_an_install_wrote_to() {
        let install = Path::new("/games/swkotor");
        let applied = applied_writing(&[
            "/games/swkotor/Override/n_bastila.tpc",
            "/games/swkotor/Override/appearance.2da",
            "/games/swkotor/movies/intro.bik",
            "/games/swkotor/dialog.tlk",
        ]);

        let said = where_it_went(install, &applied);

        assert!(said.contains("2 in Override"), "{said}");
        assert!(said.contains("1 in movies"), "{said}");
        assert!(said.contains("1 in the game folder"), "{said}");
    }

    /// A destination is shown under the install rather than as a bare name.
    ///
    /// A `dialog.tlk` in the override and one in the game folder are different
    /// files, and the row that offers to put one back has to say which.
    #[test]
    fn a_destination_is_named_under_the_install() {
        let install = Path::new("/games/swkotor");

        assert_eq!(
            named_against(install, Path::new("/games/swkotor/dialog.tlk")),
            "dialog.tlk"
        );
        assert_eq!(
            named_against(install, Path::new("/games/swkotor/Override/dialog.tlk")),
            "Override/dialog.tlk"
        );
        // A record written against another install, which says nothing useful
        // shortened and everything in full.
        assert_eq!(
            named_against(install, Path::new("/elsewhere/Override/thing.tpc")),
            "/elsewhere/Override/thing.tpc"
        );
    }

    /// An application that wrote the named destinations.
    fn applied_writing(destinations: &[&str]) -> Applied {
        Applied {
            label: "a mod".to_owned(),
            at: "2026-09-09 12:00:00".to_owned(),
            wrote: destinations
                .iter()
                .map(|destination| rakata_patcher::Wrote {
                    destination: PathBuf::from(destination),
                    checksum: rakata_patcher::Checksum::of_bytes(b""),
                    displaced: None,
                })
                .collect(),
        }
    }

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
