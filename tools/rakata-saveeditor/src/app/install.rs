//! Finding the installations on this machine, and choosing one.
//!
//! # Why the editor asks at all
//!
//! A save stores `g_w_blstrpstl001`, not `Blaster Pistol`. Every name, journal
//! stage and portrait the editor shows is looked up in an installation, so
//! without one the panels fall back to the identifiers and stay usable but
//! unreadable. Nothing about editing needs one, which is why a save can still
//! be opened on its own.
//!
//! # One installation for the program, not one per save
//!
//! A save does not record which installation it came from, so a per-save
//! setting would be a second thing to keep right rather than a fact recovered
//! from anywhere. The case it would serve diagnoses itself: when every item in
//! a save reads as missing, the installation is the wrong one, and the fix is
//! to see which one is selected and change it.
//!
//! # Discovery does not run on the UI thread
//!
//! It costs seconds. Every child of a Steam library's `common` directory is a
//! candidate and each is searched several levels down for a `chitin.key`, so
//! the work scales with how many games somebody owns rather than with how many
//! are KOTOR. Measured on a library of eighty-five games it took about three
//! seconds warm and considerably longer cold, which is far past what a frame
//! can absorb.
//!
//! So it runs on its own thread and the result is collected when it arrives.
//! One search per session, shared by every surface that shows the list, since
//! paying that twice for the same answer would be worse than paying it once.

use std::path::Path;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use rakata_install::{FoundBy, Game, Install};

/// The search for installations, across the frames it takes.
#[derive(Debug, Default)]
pub(super) enum Discovery {
    /// Not started.
    #[default]
    Idle,
    /// A thread is looking, and the result will arrive here.
    Running(Receiver<Vec<Install>>),
    /// What it found.
    Done(Vec<Install>),
    /// The thread went away without answering.
    ///
    /// Only reachable if it panicked, and worth a state of its own rather than
    /// an empty list: "no installations here" and "the search broke" send a
    /// user to different places.
    Failed,
}

impl Discovery {
    /// Starts a search, replacing any earlier result.
    pub(super) fn start() -> Self {
        Self::spawn(rakata_install::discover)
    }

    /// Runs `search` on its own thread.
    ///
    /// The search is a parameter so the states below can be tested without a
    /// filesystem walk. What is worth testing here is the handover between
    /// threads rather than what discovery finds, and paying seconds per test
    /// run to reach the same three states is a bad trade.
    fn spawn(search: impl FnOnce() -> Vec<Install> + Send + 'static) -> Self {
        let (sender, receiver) = mpsc::channel();
        // Detached. Nothing waits on the handle: if the window closes first the
        // send fails and the thread ends, which is the whole cleanup needed.
        std::thread::spawn(move || {
            let started = std::time::Instant::now();
            let found = search();
            tracing::info!(
                found = found.len(),
                elapsed_ms = started.elapsed().as_secs_f64() * 1000.0,
                "looked for installations"
            );
            let _ = sender.send(found);
        });
        Self::Running(receiver)
    }

    /// Collects the result if it has arrived.
    ///
    /// Answers whether a search is still running, which is what tells the
    /// caller to ask for another frame.
    pub(super) fn poll(&mut self) -> bool {
        let Self::Running(receiver) = self else {
            return false;
        };
        match receiver.try_recv() {
            Ok(found) => {
                *self = Self::Done(found);
                false
            }
            Err(TryRecvError::Empty) => true,
            Err(TryRecvError::Disconnected) => {
                tracing::error!("the installation search ended without an answer");
                *self = Self::Failed;
                false
            }
        }
    }

    /// What was found, or an empty slice until it is.
    pub(super) fn found(&self) -> &[Install] {
        match self {
            Self::Done(found) => found,
            Self::Idle | Self::Running(_) | Self::Failed => &[],
        }
    }

    /// Whether a search is in flight, for a surface that wants to say so.
    pub(super) const fn is_running(&self) -> bool {
        matches!(self, Self::Running(_))
    }

    /// Whether a search has finished, whatever it turned up.
    pub(super) const fn is_settled(&self) -> bool {
        matches!(self, Self::Done(_) | Self::Failed)
    }
}

/// Why this installation cannot be used, or `None` when it can.
///
/// Only KOTOR II is refused, and it is refused rather than warned about
/// because a K1 save read through it produces wrong answers rather than
/// degraded ones. Every name would resolve, to the wrong game's content, which
/// is a worse place to be than having no names at all.
///
/// This becomes a warning if K2 support lands, not in anticipation of it.
pub(super) const fn unusable(install: &Install) -> Option<&'static str> {
    match install.identified.game {
        Game::KOTOR1 | Game::Unrecognised => None,
        Game::KOTOR2 => Some("this is a KOTOR II installation, and this editor reads KOTOR saves"),
    }
}

/// What to say once an installation has been chosen, if anything.
///
/// An installation nothing identified is offered rather than refused. It holds
/// a `chitin.key`, so it is an Aurora install of something, and `rakata-install`
/// is explicit that refusing would hide an installation it merely failed to
/// name. The cost of being wrong here is names that look odd, against the cost
/// of hiding somebody's actual game folder from them.
///
/// `None` for the ordinary case, so a warning means something where it appears.
pub(super) fn misgiving(install: &Install) -> Option<String> {
    match install.identified.game {
        Game::KOTOR1 | Game::KOTOR2 => None,
        Game::Unrecognised => Some(format!(
            "Nothing identified {} as either game. It holds a chitin.key so it will mount, \
             and whether the names it gives are the right ones is unknown.",
            install.root.display()
        )),
    }
}

/// The row that should start highlighted, when any of them can be used.
///
/// Not simply the first. The list is ordered by path, so index zero is
/// whichever installation sorts first, and on a Steam library that is
/// routinely one this editor refuses: `Knights of the Old Republic II` sorts
/// ahead of `swkotor` because an upper-case `K` precedes a lower-case `s`.
/// Landing there leaves the button disabled over a highlight nobody chose.
///
/// The installation already in use wins where it is still listed, so opening
/// the chooser to look does not quietly point somewhere else.
fn preferred(found: &[Install], current: Option<&Path>) -> Option<usize> {
    let usable = |install: &Install| unusable(install).is_none();
    if let Some(current) = current {
        let in_use = found
            .iter()
            .position(|install| install.root == current && usable(install));
        if in_use.is_some() {
            return in_use;
        }
    }
    found.iter().position(usable)
}

/// Draws the list of candidates, answering one if it was chosen.
///
/// Shared by the landing page and the footer's chooser so a session pays for
/// one search. An installation this editor cannot use is drawn and disabled
/// rather than hidden: somebody looking for the KOTOR folder they know is
/// there needs to see it listed with the reason beside it, not wonder why the
/// search missed it.
pub(super) fn render_list(
    ui: &mut egui::Ui,
    discovery: &Discovery,
    selected: &mut usize,
    current: Option<&Path>,
) -> Option<Install> {
    if discovery.is_running() {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Looking for installations...");
        });
        return None;
    }
    if matches!(discovery, Discovery::Failed) {
        ui.colored_label(
            egui::Color32::from_rgb(0xC0, 0x50, 0x30),
            "The search for installations did not finish. The log has the detail.",
        );
        return None;
    }

    let found = discovery.found();
    if discovery.is_settled() && found.is_empty() {
        ui.label("No installation was found on this machine.");
        return None;
    }

    // Moved off a row this editor cannot use, every frame, so the button below
    // is never greyed out over a highlight the user did not choose.
    if found
        .get(*selected)
        .is_none_or(|install| unusable(install).is_some())
    {
        if let Some(at) = preferred(found, current) {
            *selected = at;
        }
    }

    let mut chosen = None;
    egui::Grid::new("install-candidates")
        .num_columns(4)
        .striped(true)
        .show(ui, |ui| {
            for (index, install) in found.iter().enumerate() {
                let refusal = unusable(install);
                let row = ui.add_enabled(
                    refusal.is_none(),
                    egui::Button::selectable(
                        *selected == index,
                        install.root.display().to_string(),
                    ),
                );
                if let Some(refusal) = refusal {
                    row.on_disabled_hover_text(refusal);
                } else {
                    if row.clicked() {
                        *selected = index;
                    }
                    if row.double_clicked() {
                        chosen = Some(install.clone());
                    }
                }
                ui.label(game_word(install.identified.game));
                ui.label(found_word(&install.found_by));
                // The one cheap signal about whether anything has been dropped
                // in, which is what decides whether a name a save holds will
                // resolve.
                ui.weak(if install.is_override_empty() {
                    "empty Override"
                } else {
                    "has Override content"
                });
                if current.is_some_and(|current| current == install.root) {
                    ui.weak("in use");
                }
                ui.end_row();
            }
        });

    let usable = found
        .get(*selected)
        .is_some_and(|install| unusable(install).is_none());
    if ui
        .add_enabled(usable, egui::Button::new("Use this installation"))
        .clicked()
    {
        chosen = found.get(*selected).cloned();
    }
    chosen
}

/// Which game, in the words a person would use.
pub(super) const fn game_word(game: Game) -> &'static str {
    match game {
        Game::KOTOR1 => "KOTOR",
        Game::KOTOR2 => "KOTOR II",
        Game::Unrecognised => "unidentified",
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

/// The saves directory inside an installation, when it has one.
///
/// Matched case-insensitively because it is `Saves` on a retail Windows
/// install and lower case on some ports, and joining the wrong spelling finds
/// nothing on a case-sensitive filesystem while working fine on the developer's
/// own machine.
pub(super) fn saves_directory(root: &Path) -> Option<std::path::PathBuf> {
    rakata_core::fs::find_case_insensitive_directory(root, "saves")
        .ok()
        .flatten()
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

    /// What is known to be wrong is refused; what could not be identified is
    /// allowed and warned about.
    ///
    /// The two have opposite costs when the editor is wrong. A K2 install
    /// resolves every name to the wrong game's content, which reads as a
    /// working editor showing nonsense. An unidentified one might be the very
    /// folder the user was looking for, and `rakata-install` is explicit that
    /// refusing it would hide an installation it merely failed to name.
    #[test]
    fn the_wrong_game_is_refused_and_an_unknown_one_is_only_flagged() {
        assert_eq!(unusable(&install("/games/k1", Game::KOTOR1)), None);
        assert_eq!(misgiving(&install("/games/k1", Game::KOTOR1)), None);

        let k2 = unusable(&install("/games/k2", Game::KOTOR2)).expect("K2 is refused");
        assert!(k2.contains("KOTOR II"), "{k2}");

        let unknown = install("/games/mystery", Game::Unrecognised);
        assert_eq!(
            unusable(&unknown),
            None,
            "an installation nobody could name was hidden rather than offered"
        );
        let said = misgiving(&unknown).expect("an unidentified install says something");
        assert!(said.contains("/games/mystery"), "{said}");
    }

    /// The highlight skips past installations this editor refuses.
    ///
    /// Discovery orders by path, and on a Steam library that really does put
    /// KOTOR II first: `Knights of the Old Republic II` sorts ahead of
    /// `swkotor` on an upper-case `K`. Taking index zero left the button
    /// disabled over a row nobody picked.
    #[test]
    fn the_highlight_skips_a_game_this_editor_will_not_open() {
        let found = [
            install("/steam/Knights of the Old Republic II", Game::KOTOR2),
            install("/steam/swkotor", Game::KOTOR1),
            install("/steam/swkotor.orig", Game::KOTOR1),
        ];
        assert_eq!(
            preferred(&found, None),
            Some(1),
            "the first row is one that cannot be used, so it must not be the default"
        );
    }

    /// The installation in use keeps the highlight, so opening the chooser to
    /// look does not quietly point somewhere else.
    #[test]
    fn the_one_already_in_use_keeps_the_highlight() {
        let found = [
            install("/steam/swkotor", Game::KOTOR1),
            install("/steam/swkotor.orig", Game::KOTOR1),
        ];
        assert_eq!(
            preferred(&found, Some(Path::new("/steam/swkotor.orig"))),
            Some(1)
        );

        // One that is no longer listed falls back to the first usable row
        // rather than to nothing.
        assert_eq!(preferred(&found, Some(Path::new("/gone"))), Some(0));
    }

    /// A list with nothing usable in it highlights nothing, rather than
    /// settling on a row the button would refuse anyway.
    ///
    /// Only KOTOR II is refused, so a list of refusals is a list of those.
    #[test]
    fn a_list_of_refusals_highlights_nothing() {
        let found = [
            install("/steam/k2", Game::KOTOR2),
            install("/steam/k2 again", Game::KOTOR2),
        ];
        assert_eq!(preferred(&found, None), None);
        assert_eq!(preferred(&[], None), None);

        // And an unidentified one is not a refusal, so it takes the highlight
        // ahead of a K2 install that sorts before it.
        let mixed = [
            install("/steam/k2", Game::KOTOR2),
            install("/steam/mystery", Game::Unrecognised),
        ];
        assert_eq!(preferred(&mixed, None), Some(1));
    }

    /// Two installations of one game are told apart by where they came from,
    /// which is the column that exists for somebody with Steam and GOG copies.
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

    /// A search that has not been started has nothing and is not running, so a
    /// surface drawing it says neither "none found" nor "searching".
    #[test]
    fn an_unstarted_search_is_neither_running_nor_settled() {
        let idle = Discovery::default();
        assert!(!idle.is_running());
        assert!(!idle.is_settled());
        assert!(idle.found().is_empty());
    }

    /// A search runs, then settles on what it found, and the result survives
    /// being polled again.
    #[test]
    fn a_search_settles_once_and_keeps_its_answer() {
        let mut discovery = Discovery::spawn(|| vec![install("/games/k1", Game::KOTOR1)]);
        // Polled until it lands rather than slept on, which is what the UI
        // does a frame at a time.
        while discovery.poll() {
            std::thread::yield_now();
        }
        assert!(discovery.is_settled(), "the search never finished");
        assert_eq!(discovery.found().len(), 1);

        assert!(
            !discovery.poll(),
            "a settled search reported itself running"
        );
        assert_eq!(
            discovery.found().len(),
            1,
            "the answer changed on a re-poll"
        );
    }

    /// A search that dies without answering is its own state rather than an
    /// empty result, because "nothing is installed" and "the search broke"
    /// send somebody to different places.
    #[test]
    fn a_search_that_dies_is_not_the_same_as_finding_nothing() {
        let mut discovery = Discovery::spawn(|| panic!("the search fell over"));
        while discovery.poll() {
            std::thread::yield_now();
        }
        assert!(matches!(discovery, Discovery::Failed), "{discovery:?}");
        assert!(discovery.is_settled(), "a failed search never settles");
        assert!(discovery.found().is_empty());

        // And it is distinguishable from a search that ran and found nothing.
        let mut empty = Discovery::spawn(Vec::new);
        while empty.poll() {
            std::thread::yield_now();
        }
        assert!(matches!(empty, Discovery::Done(_)), "{empty:?}");
    }

    /// The saves directory is found whatever case it carries, which is the
    /// half that a developer on one filesystem never sees fail.
    #[test]
    fn the_saves_directory_is_found_by_either_spelling() {
        for spelling in ["Saves", "saves"] {
            let temp = tempfile::TempDir::new().expect("tempdir");
            std::fs::create_dir(temp.path().join(spelling)).expect("create");
            assert_eq!(
                saves_directory(temp.path()),
                Some(temp.path().join(spelling)),
                "{spelling} was not found"
            );
        }

        let bare = tempfile::TempDir::new().expect("tempdir");
        assert_eq!(saves_directory(bare.path()), None);
    }
}
