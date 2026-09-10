#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![warn(clippy::as_conversions)]

//! Finding the game on this machine.
//!
//! # Why this exists at all
//!
//! The save editor reads the user's own installation rather than shipping
//! extracted game data. That trade only works if finding the installation is
//! automatic; the alternative is a path to type, which is what makes the tools
//! in this space unpleasant to set up.
//!
//! # It reports candidates, it does not choose
//!
//! [`discover`] returns a list. Anyone who mods keeps a clean copy, so several
//! installations of one game is the ordinary case and a function returning
//! "the installation" would have no correct answer. Each candidate carries
//! enough to choose between, and the choice belongs to the caller.
//!
//! # It does not model layouts
//!
//! They differ, and not where a naive version looks. A Windows-layout install
//! keeps `chitin.key` at its root. Aspyr's Linux port of K2 keeps it one
//! directory down, under `steamassets`. A macOS bundle keeps it several down,
//! and which subdirectory differs per title and per build; one macOS build is
//! a wrapped Windows install nested deep inside the bundle.
//!
//! So there is one rule instead of a table: **look for `chitin.key` beneath a
//! candidate directory, and the game root is the directory holding it.** That
//! covers every layout above, and it does not come apart when a porting studio
//! moves something.
//!
//! # Which game, in order of how much the answer is worth
//!
//! A GOG installation carries a `goggame-<id>.info` at its root: self
//! describing JSON naming the game and its id. That is the strongest marker
//! available, because it survives the directory being copied to another
//! machine or another operating system.
//!
//! Steam does not put a file in the directory, but the application id is in
//! the library path it was found through, which is nearly as good.
//!
//! Failing both, `streamwaves` belongs to K1 and `streamvoice` to K2,
//! confirmed across a Windows-layout K1, a Windows-layout K2, and Aspyr's
//! Linux K2. It is reached for last because it is a guess from the shape of a
//! directory rather than a statement by the thing that installed it.
//!
//! # Case
//!
//! Every lookup here is case insensitive. Across the installations measured,
//! `Override` and `TexturePacks` are capitalised on some and lowercase on
//! others, and `StreamVoice` is capitalised on the GOG copy and lowercase on
//! the Aspyr one.
//!
//! It follows that casing says nothing about whether an install is vanilla.
//! Where it correlated, it correlated with what had edited the folder rather
//! than with the port. An empty `Override` and the module count are the
//! signals worth reading.
//!
//! # Only this crate knows about operating systems
//!
//! Nothing in `rakata-core`, `rakata-formats` or `rakata-generics` depends on
//! it. It sits beside `rakata-extract` and produces the path
//! `GameVfs::from_game_root` consumes.
//!
//! Linux is implemented, which covers a Windows installation under a
//! compatibility prefix, since that is a Windows-layout directory on a Linux
//! filesystem. Windows and macOS are [declared absent](probe::UNIMPLEMENTED)
//! rather than written and never run.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

pub mod probe;

mod identify;

pub use identify::{examine, Game, Identified, Marker};

/// How a candidate directory was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FoundBy {
    /// `RAKATA_K1_GAME_DIR` named it.
    ///
    /// Skip discovery and use this. What a scripted sweep and a CI run both
    /// want, and the reason the variable is kept rather than replaced.
    Environment {
        /// The variable that named it.
        variable: &'static str,
    },
    /// A Steam library held it, under an application directory.
    Steam {
        /// The library root it sat in.
        library: PathBuf,
    },
    /// A directory this crate looks in for installations Steam did not make.
    Folder {
        /// The directory that was searched.
        searched: PathBuf,
    },
}

/// One installation this machine holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    /// The directory discovery landed on.
    ///
    /// Not always the same as [`root`](Self::root): a port can keep its game
    /// data below the directory the store installed.
    pub found_at: PathBuf,
    /// The directory holding `chitin.key`, which is what a VFS mounts.
    pub root: PathBuf,
    /// How the candidate directory was found.
    pub found_by: FoundBy,
    /// Which game it is, and what said so.
    pub identified: Identified,
    /// How many files `modules` holds.
    pub modules: usize,
    /// How many entries `Override` holds.
    ///
    /// Zero is the cheapest signal available that nothing has been dropped
    /// into this installation, and it costs one directory listing.
    pub override_entries: usize,
    /// Whether a `TexturePacks` directory is present.
    pub has_texture_packs: bool,
}

impl Install {
    /// Which game this is.
    pub fn game(&self) -> Game {
        self.identified.game
    }

    /// Whether anything has been added to `Override`.
    ///
    /// A weak signal on its own and a cheap one. An installation somebody has
    /// modded through a patcher rather than through `Override` answers `false`
    /// here, so this narrows rather than decides.
    pub fn is_override_empty(&self) -> bool {
        self.override_entries == 0
    }
}

/// Every installation this machine appears to hold.
///
/// Ordered for somebody choosing from the list: anything the environment named
/// leads, then KotOR before KotOR II before whatever a `chitin.key` was found
/// beside, then by path so two runs agree.
///
/// Deduplicated by canonical path: on Linux `~/.steam/steam`, `~/.steam/root`
/// and `~/.local/share/Steam` are three names for one directory, and a list
/// offering the same installation three times is worse than useless.
///
/// A directory that cannot be read is skipped rather than reported. Discovery
/// runs against whatever is on somebody's disk, and one unreadable folder
/// should not decide whether the rest is found.
pub fn discover() -> Vec<Install> {
    discover_reporting().installs
}

/// Every installation, and every candidate the search gave up on.
///
/// A candidate under [`Discovery::abandoned`] was too wide to read through, so
/// it may hold an installation nobody looked at. [`discover`] drops that and
/// answers the ordinary question.
pub fn discover_reporting() -> Discovery {
    let mut found: Vec<Install> = Vec::new();
    let mut abandoned: Vec<PathBuf> = Vec::new();
    let mut seen: Vec<PathBuf> = Vec::new();

    for (directory, found_by) in probe::candidates() {
        let install = match examine_candidate(&directory, found_by) {
            Examined::Install(install) => *install,
            Examined::Nothing => continue,
            Examined::GaveUp => {
                abandoned.push(directory);
                continue;
            }
        };
        let identity = canonical(&install.root);
        if seen.contains(&identity) {
            continue;
        }
        seen.push(identity);
        found.push(install);
    }

    found.sort_by(offer_before);
    abandoned.sort();
    Discovery {
        installs: found,
        abandoned,
    }
}

/// Which of two installations is offered first.
///
/// Three keys, in this order. Anything the environment named leads, so a caller
/// who said which installation they wanted and then reads the first entry gets
/// it. Then the game, since this workspace is for KotOR and a chooser wants the
/// likely answer at the top. Then the path, so two runs agree.
fn offer_before(a: &Install, b: &Install) -> Ordering {
    let named = |install: &Install| !matches!(install.found_by, FoundBy::Environment { .. });
    named(a)
        .cmp(&named(b))
        .then_with(|| by_game(a.game()).cmp(&by_game(b.game())))
        .then_with(|| a.root.cmp(&b.root))
}

/// Where a game sits in a list somebody is choosing from.
///
/// An installation nothing identified goes last. It is the one a chooser has
/// least to say about, and the one least likely to be what was meant.
fn by_game(game: Game) -> u8 {
    match game {
        Game::KOTOR1 => 0,
        Game::KOTOR2 => 1,
        Game::Unrecognised => 2,
    }
}

/// What a discovery pass found, and where it stopped looking.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Discovery {
    /// The installations, ordered as [`discover`] describes.
    pub installs: Vec<Install>,
    /// Candidates the search abandoned, sorted so two runs agree.
    ///
    /// Not failures. Each is a directory too wide to read within the budget,
    /// which may or may not hold an installation; nobody found out.
    pub abandoned: Vec<PathBuf>,
}

/// Examines one directory a caller already has in hand.
///
/// What `--game-dir` and `RAKATA_K1_GAME_DIR` go through, so an explicitly
/// named directory is described the same way a discovered one is. Returns
/// `None` when no `chitin.key` is beneath it, which is the whole test for
/// whether a directory is an installation at all.
///
/// The budget's two answers are collapsed here on purpose, unlike in
/// [`discover_reporting`]. A caller pointing at one directory has already said
/// which one they mean, so the useful next step is the same either way: point
/// somewhere else. It is discovery, guessing at hundreds of candidates, where
/// giving up is worth reporting.
pub fn examine_directory(directory: impl AsRef<Path>) -> Option<Install> {
    let directory = directory.as_ref();
    match examine_candidate(
        directory,
        FoundBy::Folder {
            searched: directory.to_path_buf(),
        },
    ) {
        Examined::Install(install) => Some(*install),
        Examined::Nothing | Examined::GaveUp => None,
    }
}

/// What one candidate came to, keeping "not an installation" apart from
/// "abandoned before finding out".
enum Examined {
    /// The candidate held an installation.
    Install(Box<Install>),
    /// It did not, and the search finished.
    Nothing,
    /// The search gave up, so part of the candidate is unread.
    GaveUp,
}

fn examine_candidate(directory: &Path, found_by: FoundBy) -> Examined {
    let root = match identify::game_root(directory) {
        identify::Search::Found(root) => root,
        identify::Search::Absent => return Examined::Nothing,
        identify::Search::GaveUp => return Examined::GaveUp,
    };
    let identified = examine(&root, &found_by);
    Examined::Install(Box::new(Install {
        modules: identify::count_in(&root, "modules"),
        override_entries: identify::count_in(&root, "Override"),
        has_texture_packs: rakata_core::fs::find_case_insensitive_directory(&root, "TexturePacks")
            .ok()
            .flatten()
            .is_some(),
        found_at: directory.to_path_buf(),
        root,
        found_by,
        identified,
    }))
}

/// A path with symlinks resolved, or the path itself when it will not resolve.
///
/// Deduplication is the whole reason this is here: an unresolvable path is its
/// own identity, which at worst leaves a duplicate in a list rather than
/// dropping something real out of it.
fn canonical(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An installation with only the fields the ordering reads.
    fn install(root: &str, game: Game, found_by: FoundBy) -> Install {
        Install {
            found_at: PathBuf::from(root),
            root: PathBuf::from(root),
            found_by,
            identified: Identified {
                game,
                marker: Marker::Nothing,
            },
            modules: 0,
            override_entries: 0,
            has_texture_packs: false,
        }
    }

    /// A directory this crate looks in, which is the ordinary way one is found.
    fn searched() -> FoundBy {
        FoundBy::Folder {
            searched: PathBuf::from("/games"),
        }
    }

    /// KotOR leads, then KotOR II, then whatever was not identified.
    ///
    /// The paths run backwards to the wanted order. Sorted by path alone the
    /// list comes out reversed, so passing means the game key did the work and
    /// not the tie breaker under it.
    #[test]
    fn kotor_is_offered_before_kotor_two_before_the_unrecognised() {
        let mut installs = [
            install("/a-unknown", Game::Unrecognised, searched()),
            install("/m-two", Game::KOTOR2, searched()),
            install("/z-one", Game::KOTOR1, searched()),
        ];
        installs.sort_by(offer_before);

        let games: Vec<Game> = installs.iter().map(Install::game).collect();
        assert_eq!(
            games,
            [Game::KOTOR1, Game::KOTOR2, Game::Unrecognised],
            "the list is not in the order a chooser offers"
        );
    }

    /// What the environment named still leads, whatever game it is.
    ///
    /// A caller who said which installation they wanted reads the first entry,
    /// and that answer cannot depend on which game they pointed at.
    #[test]
    fn what_the_environment_named_leads_a_kotor_install() {
        let mut installs = [
            install("/a-one", Game::KOTOR1, searched()),
            install(
                "/z-two",
                Game::KOTOR2,
                FoundBy::Environment {
                    variable: "RAKATA_K2_GAME_DIR",
                },
            ),
        ];
        installs.sort_by(offer_before);

        assert_eq!(installs[0].root, PathBuf::from("/z-two"));
    }

    /// Two installations of one game come out in path order, both ways round.
    #[test]
    fn one_game_twice_is_ordered_by_path() {
        for roots in [["/a", "/b"], ["/b", "/a"]] {
            let mut installs = roots
                .iter()
                .map(|root| install(root, Game::KOTOR1, searched()))
                .collect::<Vec<_>>();
            installs.sort_by(offer_before);
            assert_eq!(installs[0].root, PathBuf::from("/a"));
        }
    }
}
