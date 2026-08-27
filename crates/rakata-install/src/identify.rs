//! What a directory is, once something has pointed at it.
//!
//! Two questions, and they are separate. Where the game root is, which is
//! answered by finding `chitin.key`. And which game it holds, which is
//! answered by whatever marker the thing that installed it left behind.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use rakata_core::fs::find_case_insensitive_directory;

use crate::FoundBy;

/// How deep beneath a candidate directory `chitin.key` is looked for.
///
/// One, which is what Aspyr's Linux port needs: its key sits under
/// `steamassets` where every other layout has it at the root. A caller whose
/// installation is not found points at it directly.
const SEARCH_DEPTH: usize = 1;

/// How many directories one candidate may be read before giving up on it.
///
/// A backstop rather than the real bound, which is [`SEARCH_DEPTH`]. It exists
/// because a candidate's cost is one read per subdirectory it holds, and
/// nothing about KotOR limits that.
const SEARCH_BUDGET: usize = 1024;

/// What looking for `chitin.key` beneath a candidate came to.
///
/// Three answers rather than an [`Option`], because the last two want opposite
/// responses and `None` cannot tell them apart. A directory that is not an
/// installation is ordinary. A directory the search abandoned may hold one
/// nobody has looked at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Search {
    /// The directory holding `chitin.key`.
    Found(PathBuf),
    /// The search finished and there was no key within [`SEARCH_DEPTH`].
    Absent,
    /// [`SEARCH_BUDGET`] ran out first, so part of this candidate is unread.
    GaveUp,
}

/// The Steam application ids for the two games.
///
/// A Steam library path carries the id of what it installed, which identifies
/// the game without opening anything.
const STEAM_KOTOR1: &str = "32370";
const STEAM_KOTOR2: &str = "208580";

/// The GOG product ids, as they appear in `goggame-<id>.info`.
///
/// Each is confirmed by its own source rather than both resting on one. K2 is
/// checked against a copy on this machine, whose `goggame-1421404581.info`
/// names the id in its own JSON; K1 against GOG's product catalogue.
const GOG_KOTOR1: &str = "1207666283";
const GOG_KOTOR2: &str = "1421404581";

/// Which game an installation holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Game {
    /// Knights of the Old Republic.
    KOTOR1,
    /// Knights of the Old Republic II, which this project does not support.
    ///
    /// Reported rather than skipped. Somebody who points a tool at their K2
    /// folder should be told what it is, instead of meeting an obscure failure
    /// several layers down.
    KOTOR2,
    /// A game root nothing here recognised.
    ///
    /// `chitin.key` is there, so it is an Aurora installation of something,
    /// and no marker said which. Not an error: a caller can still open it and
    /// find out, and refusing would hide an installation this crate merely
    /// failed to name.
    Unrecognised,
}

/// What said which game it is.
///
/// Kept beside the answer because the three are not equally worth trusting,
/// and a caller weighing two candidates wants to know which one was told
/// rather than guessed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marker {
    /// A `goggame-<id>.info` at the root named it.
    ///
    /// The strongest available: it is a statement by the installer, and it
    /// survives the directory being copied to another machine or another
    /// operating system.
    GogManifest,
    /// The Steam library path carried the application id.
    ///
    /// As reliable as the manifest while the directory stays where Steam put
    /// it, and worth nothing once it is moved.
    SteamAppId,
    /// `streamwaves` or `streamvoice` sat beside the game root.
    ///
    /// A guess from the shape of a directory rather than a statement about it,
    /// so it is reached for only when neither marker above is present. That is
    /// the case for a copied folder or a retail disc installation, where it is
    /// the only thing there is.
    VoiceDirectory,
    /// Nothing identified it.
    Nothing,
}

/// Which game a root holds, and what said so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Identified {
    /// The game.
    pub game: Game,
    /// What decided it.
    pub marker: Marker,
}

/// The directory holding `chitin.key` at or beneath `directory`.
///
/// The one rule that replaces a table of layouts. Holding the key within
/// [`SEARCH_DEPTH`] is the whole test for whether a directory is an
/// installation; see [`Search`] for why not finding one has two answers.
pub(crate) fn game_root(directory: &Path) -> Search {
    // Breadth first, which is both the faster order and the right answer.
    //
    // Faster because every real installation answers within a few directories
    // of the one it was found at, so a search that widens before it deepens
    // stops almost at once, where one that deepens first walks a whole
    // unrelated subtree before coming back up.
    //
    // Right because it finds the shallowest key. A directory holding both an
    // installation and a copy of one inside it should resolve to the outer,
    // and depth first would take whichever the filesystem happened to sort
    // first.
    let mut queue: VecDeque<(PathBuf, usize)> = VecDeque::new();
    queue.push_back((directory.to_path_buf(), 0));
    let mut budget = SEARCH_BUDGET;

    while let Some((directory, depth)) = queue.pop_front() {
        if budget == 0 {
            // Reported rather than folded into "no installation here". Part of
            // this candidate was never read, so an answer of absent would be a
            // claim nobody checked.
            return Search::GaveUp;
        }
        budget -= 1;

        // One listing answers both questions. Asking whether the key is here
        // and then asking what the children are used to read the directory
        // twice, and the second read is over exactly the entries the first one
        // already had in hand. On a Steam library that doubling is most of the
        // cost, because almost every directory visited is some other game's.
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        let mut children: Vec<PathBuf> = Vec::new();
        let mut holds_key = false;
        for entry in entries.flatten() {
            let path = entry.path();
            // Symlinked children are not descended into. A compatibility
            // prefix keeps a `dosdevices` directory whose entries map drive
            // letters onto real paths, and on this machine one of them maps
            // `x:` to the whole home directory. Following it walks out of the
            // prefix and finds whatever else is on the disk: it reported a
            // stray `chitin.key` in a downloads folder as an installation. A
            // symlink is never the only way to reach a real install, so
            // refusing to follow one costs nothing.
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_dir() {
                children.push(path);
            } else if entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.eq_ignore_ascii_case("chitin.key"))
            {
                holds_key = true;
            }
        }
        if holds_key {
            return Search::Found(directory);
        }
        if depth == SEARCH_DEPTH {
            continue;
        }

        // Sorted, so a directory holding two installations answers the same
        // way twice rather than however the filesystem felt like listing them.
        children.sort();
        for child in children {
            queue.push_back((child, depth + 1));
        }
    }
    Search::Absent
}

/// Which game the root holds, asking the strongest marker first.
pub fn examine(root: &Path, found_by: &FoundBy) -> Identified {
    if let Some(game) = from_gog_manifest(root) {
        return Identified {
            game,
            marker: Marker::GogManifest,
        };
    }
    if let Some(game) = from_steam_path(root, found_by) {
        return Identified {
            game,
            marker: Marker::SteamAppId,
        };
    }
    if let Some(game) = from_voice_directory(root) {
        return Identified {
            game,
            marker: Marker::VoiceDirectory,
        };
    }
    Identified {
        game: Game::Unrecognised,
        marker: Marker::Nothing,
    }
}

/// The game a `goggame-<id>.info` at the root names.
///
/// Read as JSON for its `gameId` rather than pattern-matched on the filename,
/// because the filename and the contents can only disagree if somebody renamed
/// the file, and then the contents are the ones telling the truth.
fn from_gog_manifest(root: &Path) -> Option<Game> {
    let entries = std::fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy().to_ascii_lowercase();
        if !name.starts_with("goggame-") || !name.ends_with(".info") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(entry.path()) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let id = manifest.get("gameId").and_then(serde_json::Value::as_str);
        match id {
            Some(GOG_KOTOR1) => return Some(Game::KOTOR1),
            Some(GOG_KOTOR2) => return Some(Game::KOTOR2),
            // A GOG manifest for something else entirely, which is possible in
            // a directory holding more than one game's leftovers.
            _ => continue,
        }
    }
    None
}

/// The game the Steam application directory in the path names.
///
/// Steam leaves nothing in the directory, so the id has to come from where the
/// directory sits. That makes this worth nothing once the folder is moved,
/// which is why the manifest is asked first.
fn from_steam_path(root: &Path, found_by: &FoundBy) -> Option<Game> {
    let FoundBy::Steam { library } = found_by else {
        return None;
    };
    let manifests = library.join("steamapps");
    let entries = std::fs::read_dir(manifests).ok()?;
    let installed = root.canonicalize().ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Some(id) = name
            .strip_prefix("appmanifest_")
            .and_then(|rest| rest.strip_suffix(".acf"))
        else {
            continue;
        };
        let game = match id {
            STEAM_KOTOR1 => Game::KOTOR1,
            STEAM_KOTOR2 => Game::KOTOR2,
            _ => continue,
        };
        // The manifest names its own directory, and matching it against the
        // root is what stops one game's id being read off a sibling's folder.
        let Ok(text) = std::fs::read_to_string(entry.path()) else {
            continue;
        };
        let Some(folder) = installdir(&text) else {
            continue;
        };
        let expected = entry
            .path()
            .parent()
            .map(|steamapps| steamapps.join("common").join(folder));
        let matches = expected
            .and_then(|path| path.canonicalize().ok())
            .is_some_and(|path| installed.starts_with(&path));
        if matches {
            return Some(game);
        }
    }
    None
}

/// The `installdir` a Steam application manifest declares.
fn installdir(manifest: &str) -> Option<String> {
    for line in manifest.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("\"installdir\"") else {
            continue;
        };
        let mut quoted = rest.split('"');
        quoted.next();
        return quoted.next().map(str::to_owned);
    }
    None
}

/// The game the voice directory beside the root implies.
///
/// K1 ships `streamwaves` and K2 ships `streamvoice`, confirmed across a
/// Windows-layout K1, a Windows-layout K2 and Aspyr's Linux K2. The
/// executable is deliberately not used: Aspyr's Linux port carries none at
/// all, so a check for one would answer "not a game" for a real installation.
fn from_voice_directory(root: &Path) -> Option<Game> {
    let has = |name: &str| {
        find_case_insensitive_directory(root, name)
            .ok()
            .flatten()
            .is_some()
    };
    match (has("streamwaves"), has("streamvoice")) {
        (true, false) => Some(Game::KOTOR1),
        (false, true) => Some(Game::KOTOR2),
        // Neither says nothing, and both would be a folder somebody merged.
        _ => None,
    }
}

/// How many entries a named directory under the root holds.
///
/// Zero for a directory that is absent as well as one that is empty. The
/// difference does not change what a caller does with the number, and
/// reporting it would mean an option on every count.
pub(crate) fn count_in(root: &Path, name: &str) -> usize {
    find_case_insensitive_directory(root, name)
        .ok()
        .flatten()
        .and_then(|path| std::fs::read_dir(path).ok())
        .map_or(0, |entries| entries.flatten().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Absent and gave-up are different answers, and the difference is the
    /// whole reason [`Search`] is not an `Option`.
    #[test]
    fn gives_up_rather_than_reporting_absence() {
        let temp = tempfile::TempDir::new().expect("tempdir");
        for index in 0..=SEARCH_BUDGET {
            std::fs::create_dir_all(temp.path().join(format!("filler{index:04}"))).expect("create");
        }
        assert_eq!(
            game_root(temp.path()),
            Search::GaveUp,
            "a candidate the search abandoned reported itself as simply empty"
        );

        // The same shape one directory narrower finishes, so what fired above
        // is the budget and not the width in itself.
        let within = tempfile::TempDir::new().expect("tempdir");
        for index in 0..SEARCH_BUDGET - 1 {
            std::fs::create_dir_all(within.path().join(format!("filler{index:04}")))
                .expect("create");
        }
        assert_eq!(game_root(within.path()), Search::Absent);
    }

    /// A candidate wide enough to have exhausted an earlier budget still
    /// answers, so the bound is the depth rather than the width.
    #[test]
    fn a_wide_candidate_still_answers() {
        let temp = tempfile::TempDir::new().expect("tempdir");
        for index in 0..91 {
            std::fs::create_dir_all(temp.path().join(format!("filler{index:04}"))).expect("create");
        }
        let game = temp.path().join("zzz_game");
        std::fs::create_dir_all(&game).expect("create");
        std::fs::write(game.join("chitin.key"), b"").expect("write");

        assert_eq!(game_root(temp.path()), Search::Found(game));
    }
}
