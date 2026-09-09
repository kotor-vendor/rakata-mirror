//! What installing a set of files would do, worked out before anything is done.
//!
//! # Inspectable means the paths are the ones that get written
//!
//! Every step names an absolute destination resolved against the install's real
//! directories. A plan that showed one path and worked out another at apply time
//! would not be a plan somebody can check.
//!
//! # Placement is by key, not by name
//!
//! An incoming file's [`FileKey`] is matched against what the destination
//! already holds. Something answers to it, the step writes to that file's path
//! and keeps its casing; nothing does, the step writes the name lowercased. So
//! an install never grows a second spelling, and every path written is one the
//! engine was already finding.
//!
//! # Selection is somebody else's job
//!
//! This takes the files to install rather than working out which files in a
//! payload are content. Four fifths of mods do not say which of their files are
//! override content, and readmes, screenshots and alternates sit beside the
//! resources, so that decision wants a person and an interface. Taking a list
//! keeps this from quietly deciding a readme is a resource.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::destination::{Destination, Destinations, Place};
use crate::inventory::{Collision, FileKey, Inventory, InventoryError};

/// Where one file would go, and what it would displace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The file to copy.
    pub source: PathBuf,
    /// Which of the install's directories it belongs in.
    pub place: Place,
    /// The absolute path it would be written to.
    pub destination: PathBuf,
    /// What is at that path now, when something is.
    ///
    /// The same path as `destination` whenever it is `Some`, since placement
    /// writes over the file it matched. Carried separately because a row saying
    /// what it replaces reads differently from one saying where it lands, and
    /// on a case-differing match the two spellings are the point.
    pub replaces: Option<PathBuf>,
}

/// Something a person has to look at before this is applied.
///
/// Kept apart from the steps rather than mixed in, because these are not things
/// that will happen. They are reasons some of it should not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Concern {
    /// Two files being installed land on one destination.
    ///
    /// Flattening a payload's subdirectories is what produces these: two files
    /// distinct in their folders are one name in the override. Whichever was
    /// copied last would win, so the plan refuses to choose.
    ///
    /// In the extracted mod corpus this is mostly not a mistake. It is how a
    /// mod shipping alternatives presents: `alts/legal`, `alts/nosubs` and
    /// `alts/whitesubs` hold the same names because they are choices, and about
    /// one payload in six is shaped that way. So this is the signal that a
    /// person has to pick a variant, rather than a defect in the payload.
    SameDestination {
        /// Where they both land.
        destination: PathBuf,
        /// The files, in the order they were given.
        sources: Vec<PathBuf>,
    },
    /// The destination already holds more than one spelling of this name.
    ///
    /// Present before this install and not caused by it, so it is reported
    /// rather than blamed on the payload. Installing over one spelling leaves
    /// the other, and which the engine reads stays down to directory order.
    AlreadyDoubled(Collision),
    /// A file whose name is not UTF-8, which cannot be keyed.
    ///
    /// Placement is by key, so there is no way to say what this would replace
    /// or whether anything else lands on it.
    Unnameable(PathBuf),
}

/// What installing a set of files would do.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    steps: Vec<Step>,
    concerns: Vec<Concern>,
}

/// A plan that could not be worked out.
#[derive(Debug, thiserror::Error)]
pub enum PlanError {
    /// A destination directory would not read.
    #[error(transparent)]
    Io(#[from] InventoryError),
}

impl Plan {
    /// What installing `sources` into `destinations` would do.
    ///
    /// Reads the destination directories and nothing else: no source file is
    /// opened, and none is parsed at any point.
    ///
    /// # Errors
    ///
    /// [`PlanError::Io`] when a destination directory will not read. A
    /// destination that does not exist yet is not an error, since applying
    /// makes it.
    pub fn of(sources: &[PathBuf], destinations: &Destinations) -> Result<Self, PlanError> {
        let mut plan = Self::default();

        // Keyed first, so an unnameable file is reported once and the places
        // that need reading are known before anything is read.
        let mut keyed = Vec::with_capacity(sources.len());
        for source in sources {
            match source.file_name().and_then(FileKey::of) {
                Some(key) => keyed.push((source, key)),
                None => plan.concerns.push(Concern::Unnameable(source.clone())),
            }
        }

        let mut held: BTreeMap<Place, BTreeMap<FileKey, PathBuf>> = BTreeMap::new();
        let wanted: BTreeSet<Place> = keyed.iter().map(|(_, key)| place_of(key)).collect();
        for place in wanted {
            let found = existing_by_key(&destinations.place(place), &mut plan)?;
            held.insert(place, found);
        }

        // Every destination lands on one path, so a second source landing there
        // is caught whether or not anything is already at it.
        let mut landing: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
        for (source, key) in keyed {
            let place = place_of(&key);
            let existing = held
                .get(&place)
                .expect("every place a source wants was read above")
                .get(&key)
                .cloned();
            let destination = existing
                .clone()
                .unwrap_or_else(|| destinations.place(place).path().join(key.as_str()));
            landing
                .entry(destination.clone())
                .or_default()
                .push(source.clone());
            plan.steps.push(Step {
                source: source.clone(),
                place,
                destination,
                replaces: existing,
            });
        }

        for (destination, sources) in landing {
            if sources.len() > 1 {
                plan.concerns.push(Concern::SameDestination {
                    destination,
                    sources,
                });
            }
        }
        Ok(plan)
    }

    /// What would be written, in the order the files were given.
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// What a person should look at, in no particular order.
    pub fn concerns(&self) -> &[Concern] {
        &self.concerns
    }

    /// Whether anything here should stop the plan being applied.
    ///
    /// A pre-existing collision does not: it was there before and installing
    /// over one spelling is still an improvement on installing over neither.
    /// The other two do, because neither has an answer this crate can pick.
    pub fn is_blocked(&self) -> bool {
        self.concerns.iter().any(|concern| {
            matches!(
                concern,
                Concern::SameDestination { .. } | Concern::Unnameable(_)
            )
        })
    }
}

/// What one destination directory already holds, by key.
///
/// Records the directory's own case collisions as concerns while it is being
/// read, since that is the one pass that sees them.
fn existing_by_key(
    directory: &Destination,
    plan: &mut Plan,
) -> Result<BTreeMap<FileKey, PathBuf>, PlanError> {
    if !directory.exists() {
        return Ok(BTreeMap::new());
    }
    let inventory = Inventory::of(directory.path())?;
    for collision in inventory.collisions() {
        plan.concerns.push(Concern::AlreadyDoubled(collision));
    }
    Ok(inventory
        .entries()
        .iter()
        .filter(|entry| !entry.is_directory)
        .filter_map(|entry| Some((entry.key.clone()?, entry.path.clone())))
        .collect())
}

/// The talk table, which sits at the install root rather than in the override.
///
/// Matched whole rather than by extension: `ResourceType::Tlk` covers the
/// extension, and a mod shipping some other `.tlk` is not shipping this one.
const TALK_TABLE: &str = "dialog.tlk";

/// The extension a movie carries.
///
/// Text rather than a [`ResourceType`](rakata_core::ResourceType), and that is
/// a fact about the engine rather than a gap here. `ResourceType`'s discriminant
/// is the engine's own resource type id, and Bink has none: movies are found by
/// walking the `movies` directory by name, so they never enter the resource
/// system that assigns those ids. A variant would mean inventing a number and
/// putting a row the engine does not have into a table that mirrors it.
const MOVIE_EXTENSION: &str = "bik";

/// Which directory a file belongs in, from its name alone.
///
/// The table the payload survey settled: measured across the extracted mod
/// corpus, none carries a `.wav`, `.mod`, `.rim` or `.mp3`, so these rows cover
/// what loose mods actually ship.
fn place_of(key: &FileKey) -> Place {
    let name = key.as_str();
    if name == TALK_TABLE {
        return Place::Root;
    }
    match name.rsplit_once('.') {
        Some((_, MOVIE_EXTENSION)) => Place::Movies,
        _ => Place::Override,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;

    use tempfile::TempDir;

    /// An install root with an override holding each named file.
    fn install(existing: &[&str]) -> TempDir {
        let temp = TempDir::new().expect("tempdir");
        let over = temp.path().join("Override");
        fs::create_dir(&over).expect("create");
        for name in existing {
            fs::write(over.join(name), name.as_bytes()).expect("write");
        }
        temp
    }

    /// A payload directory holding each named file, returned as a source list.
    fn payload(names: &[&str]) -> (TempDir, Vec<PathBuf>) {
        let temp = TempDir::new().expect("tempdir");
        let mut sources = Vec::new();
        for name in names {
            let path = temp.path().join(name);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).expect("create");
            }
            fs::write(&path, name.as_bytes()).expect("write");
            sources.push(path);
        }
        (temp, sources)
    }

    /// A file matching one already there is written at that file's own path.
    ///
    /// The whole point: the install keeps one spelling, and it is the spelling
    /// the engine was already finding.
    #[test]
    fn a_match_is_written_over_at_the_casing_already_there() {
        let install = install(&["Appearance.2da"]);
        let (_payload, sources) = payload(&["appearance.2da"]);
        let destinations = Destinations::of(install.path()).expect("resolves");

        let plan = Plan::of(&sources, &destinations).expect("plans");
        let step = &plan.steps()[0];

        assert_eq!(
            step.destination,
            install.path().join("Override").join("Appearance.2da"),
            "the step did not take the existing casing"
        );
        assert_eq!(step.replaces.as_ref(), Some(&step.destination));
        assert!(!plan.is_blocked());
    }

    /// A file matching nothing is written lowercase.
    #[test]
    fn a_new_file_is_written_lowercase() {
        let install = install(&[]);
        let (_payload, sources) = payload(&["HEADS.2da"]);
        let destinations = Destinations::of(install.path()).expect("resolves");

        let plan = Plan::of(&sources, &destinations).expect("plans");
        let step = &plan.steps()[0];
        assert_eq!(
            step.destination,
            install.path().join("Override").join("heads.2da")
        );
        assert_eq!(step.replaces, None);
    }

    /// The table sends each kind of file to its own directory.
    #[test]
    fn the_destination_table_routes_by_name() {
        let install = install(&[]);
        fs::create_dir(install.path().join("movies")).expect("create");
        let (_payload, sources) = payload(&["dialog.tlk", "intro.bik", "appearance.2da"]);
        let destinations = Destinations::of(install.path()).expect("resolves");

        let plan = Plan::of(&sources, &destinations).expect("plans");
        let places: Vec<Place> = plan.steps().iter().map(|step| step.place).collect();
        assert_eq!(
            places,
            vec![Place::Root, Place::Movies, Place::Override],
            "{:?}",
            plan.steps()
        );
        assert_eq!(
            plan.steps()[0].destination,
            install.path().join("dialog.tlk")
        );
        assert_eq!(
            plan.steps()[1].destination,
            install.path().join("movies").join("intro.bik")
        );
    }

    /// Two files from different folders landing on one name blocks.
    ///
    /// What flattening produces. Whichever was copied last would win, and
    /// nothing here can say which the user meant.
    #[test]
    fn two_sources_on_one_destination_block_the_plan() {
        let install = install(&[]);
        let (_payload, sources) = payload(&["one/appearance.2da", "two/Appearance.2da"]);
        let destinations = Destinations::of(install.path()).expect("resolves");

        let plan = Plan::of(&sources, &destinations).expect("plans");
        assert!(plan.is_blocked(), "{:?}", plan.concerns());
        let Some(Concern::SameDestination { sources: both, .. }) = plan
            .concerns()
            .iter()
            .find(|c| matches!(c, Concern::SameDestination { .. }))
        else {
            panic!("{:?}", plan.concerns());
        };
        assert_eq!(both.len(), 2);
    }

    /// A collision already in the override is reported and does not block.
    ///
    /// It was there before this install, and writing over one of the two
    /// spellings is not made worse by the other still being there.
    #[test]
    fn a_collision_already_there_is_reported_without_blocking() {
        let install = install(&["Appearance.2da", "appearance.2da"]);
        let (_payload, sources) = payload(&["heads.2da"]);
        let destinations = Destinations::of(install.path()).expect("resolves");

        let plan = Plan::of(&sources, &destinations).expect("plans");
        assert!(
            plan.concerns()
                .iter()
                .any(|c| matches!(c, Concern::AlreadyDoubled(_))),
            "{:?}",
            plan.concerns()
        );
        assert!(!plan.is_blocked());
    }

    /// A destination that is not there yet plans as new rather than failing.
    #[test]
    fn a_missing_destination_directory_plans_as_new() {
        let install = install(&[]);
        let (_payload, sources) = payload(&["intro.bik"]);
        let destinations = Destinations::of(install.path()).expect("resolves");

        let plan = Plan::of(&sources, &destinations).expect("plans");
        let step = &plan.steps()[0];
        assert_eq!(
            step.destination,
            install.path().join("movies").join("intro.bik"),
            "a movie was not planned into a movies directory that has to be made"
        );
        assert_eq!(step.replaces, None);
    }

    /// Planning reads the destinations and opens no source file.
    ///
    /// The rule the crate rests on: placement takes bytes and a path, and
    /// nothing here has read a byte of a mod to decide anything.
    #[test]
    fn planning_does_not_open_a_source_file() {
        let install = install(&["appearance.2da"]);
        let (payload, sources) = payload(&["appearance.2da"]);
        // Unreadable, so opening it would fail rather than pass unnoticed.
        let source = &sources[0];
        fs::set_permissions(source, std::os::unix::fs::PermissionsExt::from_mode(0o000))
            .expect("chmod");

        let destinations = Destinations::of(install.path()).expect("resolves");
        let plan = Plan::of(&sources, &destinations).expect("planning read a source file");
        assert_eq!(plan.steps().len(), 1);

        fs::set_permissions(source, std::os::unix::fs::PermissionsExt::from_mode(0o644))
            .expect("chmod back");
        drop(payload);
    }
}
