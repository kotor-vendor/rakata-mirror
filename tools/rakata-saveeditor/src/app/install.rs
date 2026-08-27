//! Choosing which installation a save's identifiers resolve against.
//!
//! # Why the editor asks at all
//!
//! A save stores `g_w_blstrpstl001`, not `Blaster Pistol`. Every name, journal
//! stage and portrait the editor shows is looked up in an installation, so
//! without one the panels fall back to the identifiers and stay usable but
//! unreadable. Nothing about editing needs one, which is why this is offered
//! rather than demanded.
//!
//! # One installation for the program, not one per save
//!
//! A save does not record which installation it came from, so a per-save
//! setting would be a second thing to keep right rather than a fact recovered
//! from anywhere. The case it would serve diagnoses itself: when every item in
//! a save reads as missing, the installation is the wrong one, and the fix is
//! to see which one is selected and change it. So the choice is shown where it
//! can be read at a glance and changed from there.

use std::path::Path;

use rakata_install::{FoundBy, Game, Install};

/// The chooser, while it is up.
#[derive(Debug)]
pub(super) struct Picker {
    /// What discovery turned up, in the order it reports them.
    found: Vec<Install>,
    /// Which row is highlighted.
    selected: usize,
}

/// What the user did with the chooser.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Choice {
    /// Still open.
    Pending,
    /// Closed without changing anything.
    Dismissed,
    /// Use this installation.
    ///
    /// The whole [`Install`] rather than its root, because what discovery
    /// worked out about it is what the caller needs to say something useful:
    /// a root alone cannot tell anyone they just chose a K2 folder.
    Use(Box<Install>),
}

impl Picker {
    /// Runs discovery and opens on the result.
    ///
    /// Discovery walks the filesystem, so it happens here on a click rather
    /// than at startup: a tool that spends seconds probing disks before its
    /// window appears is worse than one that asks when it needs to know.
    pub(super) fn discover() -> Self {
        let found = rakata_install::discover();
        tracing::info!(found = found.len(), "looked for installations");
        Self { found, selected: 0 }
    }

    /// Draws it, and answers what the user did.
    pub(super) fn render(&mut self, ctx: &egui::Context, current: Option<&Path>) -> Choice {
        let mut choice = Choice::Pending;

        egui::Window::new("Installation")
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .resizable(true)
            .default_size([760.0, 400.0])
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(
                    "Saves are edited without one. An installation is what turns the \
                     identifiers a save stores into names.",
                );
                ui.separator();

                if self.found.is_empty() {
                    ui.label("No installation was found on this machine.");
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(240.0)
                        .show(ui, |ui| {
                            egui::Grid::new("install-candidates")
                                .num_columns(4)
                                .striped(true)
                                .show(ui, |ui| {
                                    for (index, install) in self.found.iter().enumerate() {
                                        if ui
                                            .selectable_label(
                                                self.selected == index,
                                                install.root.display().to_string(),
                                            )
                                            .clicked()
                                        {
                                            self.selected = index;
                                        }
                                        ui.label(game_word(install.game()));
                                        ui.label(found_word(&install.found_by));
                                        // The one cheap signal about whether
                                        // anything has been dropped in, which
                                        // is what decides whether a name a save
                                        // holds will resolve.
                                        ui.weak(if install.is_override_empty() {
                                            "empty Override"
                                        } else {
                                            "has Override content"
                                        });
                                        ui.end_row();
                                    }
                                });
                        });
                }

                ui.separator();
                if let Some(current) = current {
                    ui.horizontal(|ui| {
                        ui.label("Currently:");
                        ui.monospace(current.display().to_string());
                    });
                }

                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        choice = Choice::Dismissed;
                    }
                    if ui
                        .add_enabled(!self.found.is_empty(), egui::Button::new("Use Selected"))
                        .clicked()
                    {
                        if let Some(install) = self.found.get(self.selected) {
                            choice = Choice::Use(Box::new(install.clone()));
                        }
                    }
                    // Discovery looks where installations usually are. Somebody
                    // whose copy is somewhere else is not stuck.
                    if ui.button("Browse...").clicked() {
                        if let Some(picked) = rfd::FileDialog::new().pick_folder() {
                            match rakata_install::examine_directory(&picked) {
                                Some(install) => choice = Choice::Use(Box::new(install)),
                                None => {
                                    // Refused rather than accepted: a directory
                                    // with no `chitin.key` under it is not an
                                    // installation, and mounting it would fail
                                    // later with something less obvious.
                                    tracing::warn!(
                                        path = %picked.display(),
                                        "the chosen folder holds no chitin.key"
                                    );
                                    self.found.clear();
                                }
                            }
                        }
                    }
                });
            });

        choice
    }
}

/// Which game, in the words a person would use.
pub(super) const fn game_word(game: Game) -> &'static str {
    match game {
        Game::KOTOR1 => "KOTOR",
        Game::KOTOR2 => "KOTOR II (not supported)",
        Game::Unrecognised => "Aurora, unrecognised",
    }
}

/// What to warn about after an installation is chosen, if anything.
///
/// The picker labels each row, but a label in a list somebody has closed is
/// not a thing they were told. This is what gets said once the choice is made,
/// and it is `None` for the ordinary case so the ordinary case stays quiet.
pub(super) fn misgiving(install: &Install) -> Option<String> {
    match install.game() {
        Game::KOTOR1 => None,
        // Not refused. It resolves, and it resolves the wrong game's content,
        // so a K1 save opened against it reads as though half its items had
        // been uninstalled.
        Game::KOTOR2 => Some(format!(
            "{} is a KOTOR II installation. This editor reads KOTOR saves, so names \
             looked up here will be the wrong game's or missing.",
            install.root.display()
        )),
        Game::Unrecognised => Some(format!(
            "Nothing identified {} as either game. It holds a chitin.key, so it will \
             mount, and whether the names it gives are the right ones is unknown.",
            install.root.display()
        )),
    }
}

/// Where the candidate came from, so two copies of one game are tellable
/// apart by more than their path.
fn found_word(found_by: &FoundBy) -> String {
    match found_by {
        FoundBy::Environment { variable } => format!("named by {variable}"),
        FoundBy::Steam { .. } => "Steam".to_owned(),
        FoundBy::Folder { .. } => "on disk".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;

    use rakata_install::{Identified, Marker};

    fn install(root: &str, game: Game) -> Install {
        Install {
            found_at: PathBuf::from(root),
            root: PathBuf::from(root),
            found_by: FoundBy::Folder {
                searched: PathBuf::from(root),
            },
            identified: Identified {
                game,
                marker: Marker::Nothing,
            },
            modules: 0,
            override_entries: 0,
            has_texture_packs: false,
        }
    }

    /// Every game a candidate can be identified as reads as something, and K2
    /// says it is not supported rather than looking like a usable choice.
    #[test]
    fn each_game_is_named_and_k2_says_it_is_not_supported() {
        assert_eq!(game_word(Game::KOTOR1), "KOTOR");
        assert!(game_word(Game::KOTOR2).contains("not supported"));
        assert_ne!(game_word(Game::Unrecognised), game_word(Game::KOTOR1));
    }

    /// Two installations of one game are told apart by where they came from,
    /// which is the column that exists for a person with Steam and GOG copies.
    #[test]
    fn candidates_from_different_sources_read_differently() {
        let steam = FoundBy::Steam {
            library: PathBuf::from("/steam"),
        };
        let disk = FoundBy::Folder {
            searched: PathBuf::from("/games"),
        };
        assert_ne!(found_word(&steam), found_word(&disk));
        assert!(found_word(&FoundBy::Environment {
            variable: "RAKATA_K1_GAME_DIR"
        })
        .contains("RAKATA_K1_GAME_DIR"));
    }

    /// Choosing the right game says nothing, and choosing either of the other
    /// two says which one and what it costs.
    ///
    /// Silence on the ordinary case is the point: a warning that appears every
    /// time is one nobody reads by the third time.
    #[test]
    fn only_the_wrong_game_is_worth_saying_something_about() {
        assert_eq!(misgiving(&install("/games/k1", Game::KOTOR1)), None);

        let k2 = misgiving(&install("/games/k2", Game::KOTOR2)).expect("K2 says something");
        assert!(k2.contains("/games/k2"), "the path is not named: {k2}");
        assert!(k2.contains("KOTOR II"), "which game is not named: {k2}");

        let unknown = misgiving(&install("/games/x", Game::Unrecognised))
            .expect("an unidentified install says something");
        assert_ne!(
            unknown, k2,
            "an unidentified install and a K2 one are different situations"
        );
    }

    /// The selection indexes the list it was drawn from.
    #[test]
    fn the_selection_names_the_row_it_points_at() {
        let picker = Picker {
            found: vec![install("/one", Game::KOTOR1), install("/two", Game::KOTOR2)],
            selected: 1,
        };
        assert_eq!(
            picker.found[picker.selected].root,
            PathBuf::from("/two"),
            "the highlighted row is not the one that would be used"
        );
    }
}
