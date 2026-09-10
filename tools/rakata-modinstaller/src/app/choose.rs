//! Finding the installations on this machine, so nobody has to type a path.
//!
//! # Discovered, and still chosen
//!
//! Anyone who mods keeps a clean copy, so several installations is the ordinary
//! case and there is no correct answer to which one is meant. The list is
//! offered and the choice stays the user's, which is the same shape
//! `rakata-install` takes with [`discover`](rakata_install::discover).
//!
//! # Browsing stays available
//!
//! An install this crate does not recognise is still an install: an extracted
//! copy, one on a drive the search does not reach, one being assembled. So the
//! chooser offers what it found and a way past it, rather than making discovery
//! the only door.
//!
//! # Every install can be chosen, and the game is said out loud
//!
//! Nothing here is refused for being the wrong game. Placing a loose file is
//! copying bytes to a path, which is not a fact about K1: the layout is shared,
//! and every extension in a K2 override is one this workspace already names.
//!
//! What is K1-derived is the classification and the destination table, both
//! measured against K1 mods. Neither blocks anything, because both degrade the
//! same way: a file this cannot name opens unselected and can be ticked. So the
//! game is shown, and what it changes is [`caveat`], not whether the row can be
//! picked.
//!
//! # The search runs once
//!
//! It walks directories and costs seconds. Kept for the session rather than
//! repeated per open, since the answer does not change while the tool is up and
//! somebody who wants it repeated can ask.

use std::path::PathBuf;

use eframe::egui;
use egui::RichText;

use rakata_install::{Game, Install};

use rakata_ui::widgets::NOTE;

use super::working::Working;

/// The installations found on this machine, once they have been looked for.
#[derive(Default)]
pub enum Found {
    /// Nobody has looked yet.
    #[default]
    Unasked,
    /// The search is running.
    Looking(Working<Vec<Install>>),
    /// The search ran and these are what it found.
    Searched(Vec<Install>),
}

impl Found {
    /// Starts the search if it has not run.
    ///
    /// Off this thread, because it walks the disk and takes seconds. Done here
    /// the window would not repaint for the whole of it, and the first thing
    /// somebody meets on a first run would be a frozen window.
    pub fn ensure(&mut self) {
        if matches!(self, Self::Unasked) {
            *self = Self::Looking(Working::start("Looking for installations", || {
                rakata_install::discover()
            }));
        }
    }

    /// Takes the answer if the search has produced one.
    ///
    /// Called every frame. A search whose thread died leaves an empty list,
    /// which the chooser already has words for, rather than a state that waits
    /// on it forever.
    pub fn settle(&mut self) {
        let Self::Looking(working) = self else {
            return;
        };
        if let Some(installs) = working.finished() {
            *self = Self::Searched(installs);
        } else if working.is_lost() {
            *self = Self::Searched(Vec::new());
        }
    }

    /// The search while it is running, for something that wants to draw it.
    pub fn looking(&self) -> Option<&Working<Vec<Install>>> {
        match self {
            Self::Looking(working) => Some(working),
            Self::Unasked | Self::Searched(_) => None,
        }
    }
}

/// What the chooser decided this frame.
pub enum Chose {
    /// This installation.
    Install(PathBuf),
    /// Somebody wants to browse instead.
    Browse,
    /// Search again, because a drive was mounted or a copy was made.
    Again,
}

/// What to say about installing into a game this tool did not measure against.
///
/// `None` for KotOR, which everything here was measured on. For anything else
/// the mechanism is unchanged and the knowledge is not, so the caveat names the
/// part that is borrowed rather than implying the install is unsound.
pub fn caveat(game: Game) -> Option<&'static str> {
    match game {
        Game::KOTOR1 => None,
        Game::KOTOR2 => Some(
            "This is KotOR II. Files are copied by name, which works the same here, \
             but what counts as content was measured against KotOR mods. Anything \
             this does not recognise opens unselected rather than being refused.",
        ),
        Game::Unrecognised => Some(
            "This holds a chitin.key and nothing said which game it is. Files are \
             copied by name either way, and what counts as content was measured \
             against KotOR mods.",
        ),
    }
}

/// Draws the list, answering what was chosen.
///
/// Nothing here mutates the search, so a caller can show it as often as it
/// likes without paying for it again.
pub fn render(
    ui: &mut egui::Ui,
    found: &Found,
    current: Option<&std::path::Path>,
) -> Option<Chose> {
    let mut chose = None;
    match found {
        Found::Unasked | Found::Looking(_) => {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new());
                ui.weak("Looking for installations...");
            });
        }
        Found::Searched(installs) if installs.is_empty() => {
            ui.colored_label(
                NOTE,
                "No installation was found in the usual places. Browse to one instead.",
            );
        }
        Found::Searched(installs) => {
            for install in installs {
                ui.horizontal_wrapped(|ui| {
                    let here = current == Some(install.root.as_path());
                    let label = if here {
                        RichText::new(install.root.display().to_string()).strong()
                    } else {
                        RichText::new(install.root.display().to_string())
                    };
                    if ui.selectable_label(here, label).clicked() {
                        chose = Some(Chose::Install(install.root.clone()));
                    }
                    match install.identified.game {
                        Game::KOTOR1 => ui.weak("KotOR"),
                        Game::KOTOR2 => ui.colored_label(NOTE, "KotOR II"),
                        Game::Unrecognised => {
                            ui.colored_label(NOTE, "an Aurora game this does not recognise")
                        }
                    };
                    if install.is_override_empty() {
                        ui.weak("nothing installed yet");
                    } else {
                        ui.weak(format!(
                            "{} files in the override",
                            install.override_entries
                        ));
                    }
                });
            }
        }
    }

    ui.separator();
    ui.horizontal(|ui| {
        if ui.button("Browse...").clicked() {
            chose = Some(Chose::Browse);
        }
        if matches!(found, Found::Searched(_)) && ui.button("Look again").clicked() {
            chose = Some(Chose::Again);
        }
    });
    chose
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every game has a caveat or is the one this was measured on, and none is
    /// refused.
    ///
    /// The row used to say KotOR II could not be installed into, which nothing
    /// in the code enforced: placing a loose file is copying bytes to a path,
    /// the layout is shared, and every extension in a K2 override is one this
    /// workspace already names. The caveat is what replaced that claim.
    #[test]
    fn no_game_is_refused_and_only_kotor_needs_no_caveat() {
        assert_eq!(caveat(Game::KOTOR1), None, "KotOR carries a caveat");
        for game in [Game::KOTOR2, Game::Unrecognised] {
            let said = caveat(game).unwrap_or_else(|| panic!("{game:?} says nothing"));
            assert!(
                !said.to_lowercase().contains("cannot"),
                "{game:?} is refused rather than qualified: {said}"
            );
            assert!(
                said.contains("copied by name"),
                "{game:?} does not say what still works: {said}"
            );
        }
    }
}
